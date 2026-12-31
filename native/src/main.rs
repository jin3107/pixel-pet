// Native Clawd: the animations of the Electron pet without a browser. Drag to pick up; the tray icon has the menu.
//
// The window covers the whole pixel grid. It is layered with a colour key, so every cell painted in KEY is
// invisible and lets clicks through.
#![windows_subsystem = "windows"]

mod accessories;
mod autostart;
mod awareness;
mod brain;
mod bubble;
mod clips;
mod config;
mod http;
mod instance;
mod lang;
mod migrate;
mod pet;
mod pose;
mod secret;
mod settings;
mod settings_file;
mod theme;
mod tray;
mod update;
mod window;

use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use softbuffer::{Context, Surface};
use windows_sys::Win32::Foundation::{POINT, RECT, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SPI_GETWORKAREA, SystemParametersInfoW};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use accessories::{Moment, Outfit};
use awareness::Category;
use brain::{Brain, Model};
use settings::Form;
use lang::tr;
use bubble::Bubble;
use clips::{COLS, Library, ROWS};
use pet::{Pet, Senses, State};
use config::Config;
use tray::{Command, Tray};
use update::{Event, Updater};
use window::{KEY, key_window, message, overlay_attributes};
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_ICONWARNING};

const TICK: Duration = Duration::from_millis(30);
// Where the 66x66 box of the Electron pet sits on the grid: its centre column and the row the feet stand on.
const CENTRE_COL: f64 = 24.0;
const FEET_ROW: f64 = 44.0;
// Rows from the ground to the top of the raised claw in the talking pose: the bubble goes above it.
const TALK_ROWS: i32 = 22;

struct View {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    /// device pixels per grid cell
    cell: i32,
    scale: f64,
    library: Library,
    pet: Pet,
    grid: Vec<u32>,
    shown: Vec<u32>,
    position: (i32, i32),
    config: Config,
    started: Instant,
    bubble: Option<Bubble>,
    /// the message waiting for its bubble
    message: Option<String>,
    next_care: Instant,
    seed: u64,
    memory: awareness::Memory,
    next_look: Instant,
    brain: Brain,
    activity: Category,
}

impl View {
    fn senses(&self) -> Senses {
        let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut point = POINT { x: 0, y: 0 };
        let mut input = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let mut time: SYSTEMTIME = unsafe { std::mem::zeroed() };
        let idle_ms = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0);
            GetCursorPos(&mut point);
            GetLocalTime(&mut time);
            if GetLastInputInfo(&mut input) != 0 { GetTickCount().wrapping_sub(input.dwTime) } else { 0 }
        };
        let s = self.scale;
        Senses {
            cursor: (point.x as f64 / s, point.y as f64 / s),
            area: (area.left as f64 / s, area.top as f64 / s, area.right as f64 / s, area.bottom as f64 / s),
            idle_seconds: idle_ms as f64 / 1000.0,
            date: (time.wYear, time.wMonth as u8, time.wDay as u8),
            hour: time.wHour as u8,
        }
    }

    /// Somewhere between the chosen interval and a quarter more.
    fn schedule_care(&mut self) {
        let (min, max) = self.config.interval;
        let span = u64::from(max - min) * 60;
        self.next_care = Instant::now() + Duration::from_secs(u64::from(min) * 60 + self.random() % (span + 1));
    }

    fn random(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed
    }

    /// Glances at the window in front every so often, when that is switched on.
    fn look(&mut self, now: Instant) {
        if !self.config.watch || now < self.next_look {
            return;
        }
        self.next_look = now + Duration::from_millis(awareness::POLL_MS);
        let senses = self.senses();
        let Some(sample) = awareness::sample(senses.idle_seconds) else { return };
        let at = self.started.elapsed().as_millis() as u64;
        let category = sample.category;
        self.memory.push(sample, at);
        self.activity = category;
        self.pet.observe(category, senses.area);
        let random = self.random();
        if let Some((reason, line)) = self.memory.remark(at, senses.hour, random)
            && self.announce(line.clone())
        {
            self.memory.said(reason, &line, at);
        }
    }

    /// Hands the pet the brain's latest answer, and asks for the next one when the pet has just made a choice.
    fn think(&mut self) {
        let deciding = std::mem::take(&mut self.pet.deciding);
        if !self.config.brain {
            return;
        }
        if let Some(decision) = self.brain.take()
            && !decision.say.is_some_and(|line| self.announce(line))
        {
            self.pet.suggest(decision.state);
        }
        if deciding {
            let random = self.random();
            let state = self.pet.clip_name();
            let context = brain::Context { name: &self.config.name, hour: self.senses().hour, activity: self.activity.name(), state: &state };
            self.brain.request(context, pet::brain_states(), random);
        }
    }

    /// Takes over what the settings window saved.
    fn apply(&mut self, form: Form) {
        config::save_messages(&form.own);
        form.model.save();
        if form.forget_key {
            secret::forget();
        }
        if let Some(key) = &form.key {
            let saved = form.model.target_host().ok_or(tr("Địa chỉ endpoint không hợp lệ.", "The endpoint address is not valid.")).and_then(|host| secret::save(&host, key));
            if let Err(reason) = saved {
                std::thread::spawn(move || message(reason, MB_ICONWARNING));
            }
        }
        self.config.name = form.name;
        self.config.interval = form.interval;
        self.config.off = form.off;
        self.config.brain = form.brain;
        self.config.english = form.english;
        self.config.theme = form.theme;
        lang::set(form.english);
        config::save(&self.config);
        self.brain = Brain::default();
        self.schedule_care();
        if self.config.brain
            && let Err(reason) = form.model.target()
        {
            std::thread::spawn(move || message(reason, MB_ICONWARNING));
        }
    }

    fn set_watch(&mut self, on: bool) {
        self.config.watch = on;
        config::save(&self.config);
        self.next_look = Instant::now();
        if !on {
            self.memory = awareness::Memory::default();
            let area = self.senses().area;
            self.activity = Category::Other;
            self.pet.observe(Category::Other, area);
        }
    }

    fn say(&mut self) {
        let mut messages = config::messages(self.config.off);
        let message = messages.swap_remove((self.seed >> 8) as usize % messages.len());
        self.announce(message);
    }

    /// False when the pet was in no position to say it.
    fn announce(&mut self, message: String) -> bool {
        let said = self.pet.say(message.chars().count());
        if said {
            self.bubble = None;
            self.message = Some(message);
        }
        said
    }

    /// Shows the bubble once the pet has stopped to talk, and drops it when the pet does something else.
    fn update_bubble(&mut self, event_loop: &ActiveEventLoop) {
        if !self.pet.talking {
            self.bubble = None;
            self.message = None;
        } else if let Some(message) = self.message.take() {
            let area = self.senses().area;
            let anchor = (
                ((self.pet.x + 33.0) * self.scale).round() as i32,
                ((self.pet.y + 62.0) * self.scale).round() as i32 - TALK_ROWS * self.cell,
            );
            let sides = ((area.0 * self.scale) as i32, (area.2 * self.scale) as i32);
            self.bubble = Bubble::new(event_loop, &message, anchor, sides, self.scale, self.config.theme.dark());
        }
    }

    fn step(&mut self) {
        let senses = self.senses();
        self.pet.tick(&senses, &self.library);

        let position = (
            ((self.pet.x + 33.0) * self.scale - CENTRE_COL * self.cell as f64).round() as i32,
            ((self.pet.y + 62.0) * self.scale - FEET_ROW * self.cell as f64).round() as i32,
        );
        if position != self.position {
            self.position = position;
            self.window.set_outer_position(PhysicalPosition::new(position.0, position.1));
        }

        compose(&mut self.grid, &self.library, &self.pet, self.config.outfit, self.started.elapsed().as_millis() as u64);
        if self.grid != self.shown {
            self.shown.copy_from_slice(&self.grid);
            self.window.request_redraw();
        }
    }

    fn draw(&mut self) {
        let width = (COLS * self.cell) as usize;
        let (Some(w), Some(h)) = (NonZeroU32::new(width as u32), NonZeroU32::new((ROWS * self.cell) as u32)) else { return };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        let cell = self.cell as usize;
        for (y, line) in buffer.chunks_exact_mut(width).enumerate() {
            let row = &self.shown[(y / cell) * COLS as usize..];
            for (x, pixel) in line.iter_mut().enumerate() {
                *pixel = row[x / cell];
            }
        }
        let _ = buffer.present();
    }
}

/// One frame: the animation for what the pet is doing, then its outfit on top.
fn compose(grid: &mut [u32], library: &Library, pet: &Pet, outfit: Outfit, clock: u64) {
    grid.fill(KEY);
    let mirrored = pet.facing < 0.0;
    let ms = (pet.age * TICK.as_millis() as u64) as u32;
    if pet.state == State::Held {
        pet.pose.paint(grid, f64::from(ms) / 1000.0, pet.facing);
    } else {
        let rocket = pet.state == State::Rocket && accessories::rides(outfit.hat);
        let name = if rocket { "rocket-bare".into() } else { pet.clip_name() };
        library.unpack(library.clip(&name).image_at(ms), grid, mirrored);
    }
    let chute = pet.clip_name().contains("-chute");
    let moment = Moment {
        walking: pet.state == State::Walk,
        chute: chute && pet.state == State::Fall,
        collapse: chute && matches!(pet.state, State::Land | State::Relax),
        rocket: pet.state == State::Rocket,
        flip: mirrored,
        ms: clock,
    };
    accessories::dress(grid, KEY, outfit, moment);
}

#[derive(Default)]
struct App {
    view: Option<View>,
    tray: Option<Tray>,
    updater: Option<Updater>,
    /// a newer version, to keep offering after the menu is rebuilt
    found: Option<String>,
    /// what the settings window saves
    forms: Option<(Sender<Form>, Receiver<Form>)>,
    next_tick: Option<Instant>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let attributes = overlay_attributes().with_inner_size(PhysicalSize::new(COLS as u32 * 2, ROWS as u32 * 2));
        let window = Rc::new(event_loop.create_window(attributes).expect("window"));
        let scale = window.scale_factor();
        // Whole device pixels per cell, the same size the Electron pet uses.
        let cell = ((1.345 * scale).round() as i32).max(1);
        let _ = window.request_inner_size(PhysicalSize::new((COLS * cell) as u32, (ROWS * cell) as u32));
        key_window(&window, 0);

        let context = Context::new(window.clone()).expect("context");
        let surface = Surface::new(&context, window.clone()).expect("surface");
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let cells = (COLS * ROWS) as usize;
        let mut view = View {
            window,
            surface,
            cell,
            scale,
            library: Library::load(),
            pet: Pet::new(seed, (0.0, 0.0, 0.0, 0.0)),
            grid: vec![KEY; cells],
            shown: vec![0; cells],
            position: (i32::MIN, i32::MIN),
            config: config::load(),
            started: Instant::now(),
            bubble: None,
            message: None,
            next_care: Instant::now(),
            seed: seed | 1,
            memory: awareness::Memory::default(),
            next_look: Instant::now(),
            brain: Brain::default(),
            activity: Category::Other,
        };
        view.pet = Pet::new(seed, view.senses().area);
        view.schedule_care();
        view.step();
        self.tray = Tray::new(&view.library, &view.config);
        if self.tray.is_none() {
            // Without the menu there would be no way to quit.
            event_loop.exit();
        }
        self.updater = Some(Updater::start());
        self.forms = Some(channel());
        self.view = Some(view);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_mut() else { return };
        if let Some(bubble) = view.bubble.as_mut().filter(|b| b.id() == id) {
            if event == WindowEvent::RedrawRequested {
                bubble.draw();
            }
            return;
        }
        if id != view.window.id() {
            return; // a bubble that is already gone
        }
        match event {
            WindowEvent::RedrawRequested => view.draw(),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let senses = view.senses();
                if state == ElementState::Pressed {
                    view.pet.grab(senses.cursor);
                } else {
                    view.pet.release(&senses);
                }
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = self.view.as_mut() else { return };
        let now = Instant::now();
        let due = self.next_tick.unwrap_or(now);
        if now >= due {
            while let Some(command) = self.tray.as_ref().and_then(Tray::poll) {
                match command {
                    Command::Quit => {
                        self.tray = None; // take the icon out of the tray before leaving
                        event_loop.exit();
                        return;
                    }
                    Command::Wear(outfit) => {
                        view.config.outfit = outfit;
                        config::save(&view.config);
                    }
                    Command::Settings => {
                        if let Some((sender, _)) = &self.forms {
                            settings::open(sender.clone());
                        }
                    }
                    Command::Care(on) => {
                        view.config.care = on;
                        config::save(&view.config);
                        view.schedule_care();
                    }
                    Command::Every(minutes) => {
                        view.config.interval = config::preset(minutes);
                        config::save(&view.config);
                        view.schedule_care();
                    }
                    Command::SayNow => view.say(),
                    Command::Watch(on) => view.set_watch(on),
                    Command::Brain(on) => {
                        view.config.brain = on;
                        config::save(&view.config);
                        view.brain = Brain::default();
                        if on && let Err(reason) = Model::load().target() {
                            let reason = reason.to_string();
                            std::thread::spawn(move || message(&reason, MB_ICONWARNING));
                        }
                    }
                    Command::SaveKey => {
                        // Read here, on the thread that owns the clipboard access; only the report waits.
                        let saved = match Model::load().target_host() {
                            Some(host) => secret::save_from_clipboard(&host).map(|()| if lang::english() { format!("Saved the key for {host} and cleared the clipboard.") } else { format!("Đã lưu key cho {host} và xóa khỏi clipboard.") }),
                            None => Err(tr("Địa chỉ endpoint không hợp lệ.", "The endpoint address is not valid.")),
                        };
                        view.brain = Brain::default();
                        std::thread::spawn(move || match saved {
                            Ok(text) => message(&text, MB_ICONINFORMATION),
                            Err(text) => message(text, MB_ICONWARNING),
                        });
                    }
                    Command::ForgetKey => secret::forget(),
                    Command::TestBrain => {
                        std::thread::spawn(|| match brain::test(&Model::load(), None) {
                            Ok(()) => message(tr("Kết nối thành công.", "Connected."), MB_ICONINFORMATION),
                            Err(reason) => message(&reason, MB_ICONWARNING),
                        });
                    }
                    Command::CheckUpdate => {
                        if let Some(updater) = &self.updater {
                            updater.check_now();
                        }
                    }
                    Command::Play(trick) => {
                        let area = view.senses().area;
                        view.pet.play(trick, area);
                    }
                }
            }
            while let Some(event) = self.updater.as_ref().and_then(|u| u.events.try_recv().ok()) {
                match event {
                    Event::Found(version) => {
                        let version = update::text(version);
                        if let Some(tray) = &self.tray {
                            tray.offer_update(&version);
                        }
                        view.announce(if lang::english() {
                            format!("Version {version} is out! Open the tray menu to update.")
                        } else {
                            format!("Có bản {version} rồi đó! Mở menu ở khay hệ thống để cập nhật nha.")
                        });
                        self.found = Some(version);
                    }
                    Event::Quit => {
                        self.tray = None;
                        event_loop.exit();
                        return;
                    }
                }
            }
            while let Some(form) = self.forms.as_ref().and_then(|f| f.1.try_recv().ok()) {
                view.apply(form);
                // Built again, so a change of language reaches every item. The old icon has to go first.
                self.tray = None;
                self.tray = Tray::new(&view.library, &view.config);
                match (&self.tray, &self.found) {
                    (Some(tray), Some(version)) => tray.offer_update(version),
                    (None, _) => event_loop.exit(),
                    _ => {}
                }
            }
            if view.config.care && now >= view.next_care {
                // While the pet is watching, it speaks about what it sees; the blind timer would be noise on top.
                if !view.config.watch {
                    view.say();
                }
                view.schedule_care();
            }
            view.look(now);
            view.step();
            view.think();
            view.update_bubble(event_loop);
            // Keep the beat, but do not try to catch up after the machine was asleep.
            let next = due + TICK;
            self.next_tick = Some(if next < now { now + TICK } else { next });
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick.unwrap_or(now + TICK)));
    }
}

fn main() {
    // The installer asks for this while no pet is running.
    if std::env::args().any(|arg| arg == "--migrate") {
        migrate::run();
        return;
    }
    if !instance::claim(instance::NAME) {
        return;
    }
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut App::default()).expect("run");
}

#[cfg(test)]
mod tests {
    use super::*;
    use window::KEY;
    use accessories::Hat;
    use std::io::Write;

    /// Writes rows of hats x states as a PPM, to compare by eye with the Electron pet.
    #[test]
    #[ignore]
    fn outfit_sheet() {
        let library = Library::load();
        let states = [State::Idle, State::Walk, State::Rocket, State::Rocket, State::Fall, State::Land, State::Held, State::Emote("dance")];
        let (cols, rows) = (COLS as usize, ROWS as usize);
        let mut sheet = vec![0u32; cols * rows * states.len() * 3];
        for (row, hat) in [Hat::Witch, Hat::Helmet, Hat::Beanie].into_iter().enumerate() {
            for (column, state) in states.into_iter().enumerate() {
                let mut pet = Pet::new(1, (0.0, 0.0, 1536.0, 816.0));
                pet.force(state, if column == 3 { -1.0 } else { 1.0 });
                let mut grid = vec![KEY; cols * rows];
                compose(&mut grid, &library, &pet, Outfit { hat, cape: true }, 5000);
                for (at, colour) in grid.into_iter().enumerate() {
                    let (x, y) = (column * cols + at % cols, row * rows + at / cols);
                    sheet[y * cols * states.len() + x] = if colour == KEY { 0x2B2F37 } else { colour };
                }
            }
        }
        let mut file = std::fs::File::create(std::env::var("SHEET").expect("SHEET")).unwrap();
        write!(file, "P6 {} {} 255\n", cols * states.len(), rows * 3).unwrap();
        for colour in sheet {
            file.write_all(&colour.to_be_bytes()[1..]).unwrap();
        }
    }
}
