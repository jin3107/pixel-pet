// Native Clawd: the animations of the Electron pet without a browser. Drag to pick up; the tray icon has the menu.
//
// The window covers the whole pixel grid. It is layered with a colour key, so every cell painted in KEY is
// invisible and lets clicks through.
#![windows_subsystem = "windows"]

mod accessories;
mod autostart;
mod clips;
mod config;
mod pet;
mod pose;
mod tray;

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use softbuffer::{Context, Surface};
use windows_sys::Win32::Foundation::{POINT, RECT, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, LWA_COLORKEY, SPI_GETWORKAREA, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SystemParametersInfoW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId, WindowLevel};

use accessories::{Moment, Outfit};
use clips::{COLS, Library, ROWS};
use pet::{Pet, Senses, State};
use tray::{Command, Tray};

const TICK: Duration = Duration::from_millis(30);
const KEY: u32 = 0x00FF00FF;
// Where the 66x66 box of the Electron pet sits on the grid: its centre column and the row the feet stand on.
const CENTRE_COL: f64 = 24.0;
const FEET_ROW: f64 = 44.0;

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
    outfit: Outfit,
    started: Instant,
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

        compose(&mut self.grid, &self.library, &self.pet, self.outfit, self.started.elapsed().as_millis() as u64);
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

fn make_colour_keyed(window: &Window) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
    // COLORREF is 0x00BBGGRR; magenta reads the same either way.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let extra = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra as isize);
        SetLayeredWindowAttributes(hwnd, KEY, 0, LWA_COLORKEY);
    }
}

#[derive(Default)]
struct App {
    view: Option<View>,
    tray: Option<Tray>,
    next_tick: Option<Instant>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Pixel Pet")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(false)
            .with_active(false)
            .with_inner_size(PhysicalSize::new(COLS as u32 * 2, ROWS as u32 * 2));
        let window = Rc::new(event_loop.create_window(attributes).expect("window"));
        let scale = window.scale_factor();
        // Whole device pixels per cell, the same size the Electron pet uses.
        let cell = ((1.345 * scale).round() as i32).max(1);
        let _ = window.request_inner_size(PhysicalSize::new((COLS * cell) as u32, (ROWS * cell) as u32));
        make_colour_keyed(&window);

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
            outfit: config::load(),
            started: Instant::now(),
        };
        view.pet = Pet::new(seed, view.senses().area);
        view.step();
        self.tray = Tray::new(&view.library, view.outfit);
        if self.tray.is_none() {
            // Without the menu there would be no way to quit.
            event_loop.exit();
        }
        self.view = Some(view);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_mut() else { return };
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
                        view.outfit = outfit;
                        config::save(outfit);
                    }
                    Command::Play(trick) => {
                        let area = view.senses().area;
                        view.pet.play(trick, area);
                    }
                }
            }
            view.step();
            // Keep the beat, but do not try to catch up after the machine was asleep.
            let next = due + TICK;
            self.next_tick = Some(if next < now { now + TICK } else { next });
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_tick.unwrap_or(now + TICK)));
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut App::default()).expect("run");
}

#[cfg(test)]
mod tests {
    use super::*;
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
