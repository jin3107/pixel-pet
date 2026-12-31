//! Behaviour, ported from the tick() state machine in main.js. Positions are logical pixels and describe the same
//! 66x66 box the Electron window occupies, so every distance and speed keeps its original value.

use crate::awareness::Category;
use crate::clips::Library;
use crate::pose::Pose;

const PET_W: f64 = 66.0;
const PET_H: f64 = 66.0;
const PET_BODY_H: f64 = 42.0;
const GROUND_PAD: f64 = 4.0;
const WALK_SPEED: f64 = 3.2; // every second tick
const SURF_SPEED: f64 = 4.5;
const SKATE_SPEED: f64 = 2.0;
const SKATE_STOP_TICKS: f64 = 17.0;
const ROCKET_SPEED: f64 = 10.0;
const ROCKET_WARMUP: u32 = 8;
const ROCKET_MIN_DIST: f64 = 250.0;
const CLIMB_SPEED: f64 = 1.2;
const CLIMB_H: f64 = 90.0;
const DODGE_MARGIN: f64 = 8.0;
const DODGE_DIST: f64 = 260.0;
const POINT_REACH: f64 = 220.0;
const SLEEP_AFTER_S: f64 = 180.0;
const TICK_MS: f64 = 30.0;
/// How often the pet copies what the user is doing instead of picking for itself.
const MIRROR_CHANCE: f64 = 0.7;
/// A suggestion older than 20 seconds is stale.
const THOUGHT_TICKS: u64 = 667;
const MUSIC_TRICKS: [&str; 3] = ["dance", "hula", "sway"];

/// Seated coding: each pose and how many ticks it lasts (typing picks its own length).
const CODE: [(&str, f64); 12] = [
    ("code-prep", 14.0),
    ("code-raise", 3.0),
    ("code-hold", 6.0),
    ("code-swing", 3.0),
    ("code-land", 6.0),
    ("code-ears", 3.0),
    ("code-sit", 3.0),
    ("code-typing", 0.0),
    ("code-up", 3.0),
    ("code-carry", 3.0),
    ("code-away", 9.0),
    ("code-relax", 3.0),
];

/// Emotes that can be dealt at random, with their length in seconds.
const EMOTES: [(&str, f64); 18] = [
    ("wave", 28.0 / 12.0),
    ("hula", 54.0 / 12.0),
    ("dance", 68.0 / 12.0),
    ("breakdance", 147.0 / 14.0),
    ("confetti", 32.0 / 12.0),
    ("happyjump", 18.0 / 14.0),
    ("excited", 20.0 / 14.0),
    ("meditate", 58.0 / 12.0),
    ("lightbulb", 47.0 / 12.0),
    ("spark", 67.0 / 13.0),
    ("desktop", 86.0 / 12.0),
    ("facepalm", 32.0 / 12.0),
    ("disappointed", 41.0 / 12.0),
    ("dizzy", 41.0 / 12.0),
    ("lookaround", 27.0 / 12.0),
    ("sway", 45.0 / 12.0),
    ("snowman", 77.0 / 12.0),
    ("skate", 154.0 / 24.0),
];
const SPECIAL: [(&str, f64); 4] = [("point", 40.0 / 12.0), ("noel", 42.0 / 12.0), ("tet", 66.0 / 12.0), ("trungthu", 90.0 / 12.0)];
const BASIC: [&str; 7] = ["code", "jump", "soccer", "climb", "surf", "think", "stretch"];
const RARE: [&str; 6] = ["breakdance", "confetti", "spark", "desktop", "snowman", "skate"];

/// Everything the tray can replay, with its menu label.
pub const TRICK_MENU: [(&str, &str, &str); 30] = [
    ("code", "Ngồi code", "Code"),
    ("jump", "Nhảy", "Jump"),
    ("soccer", "Đá bóng", "Play soccer"),
    ("climb", "Leo", "Climb"),
    ("surf", "Lướt ván", "Surf"),
    ("think", "Suy nghĩ", "Think"),
    ("stretch", "Vươn vai", "Stretch"),
    ("sleep", "Ngủ gật", "Doze off"),
    ("wave", "Vẫy tay", "Wave"),
    ("hula", "Nhảy hula", "Hula"),
    ("dance", "Nhảy múa", "Dance"),
    ("breakdance", "Breakdance", "Breakdance"),
    ("confetti", "Pháo giấy", "Confetti"),
    ("happyjump", "Nhảy mừng", "Happy jump"),
    ("excited", "Phấn khích", "Excited"),
    ("meditate", "Thiền", "Meditate"),
    ("lightbulb", "Loé ý tưởng", "Bright idea"),
    ("spark", "Châm ngòi", "Spark"),
    ("desktop", "Máy bàn", "Desktop computer"),
    ("facepalm", "Che mặt", "Facepalm"),
    ("disappointed", "Thất vọng", "Disappointed"),
    ("dizzy", "Chóng mặt", "Dizzy"),
    ("lookaround", "Ngó quanh", "Look around"),
    ("sway", "Lắc lư", "Sway"),
    ("snowman", "Đắp người tuyết", "Build a snowman"),
    ("skate", "Trượt băng", "Ice skate"),
    ("point", "Chỉ con trỏ", "Point at the cursor"),
    ("noel", "Noel", "Christmas"),
    ("tet", "Tết", "Lunar New Year"),
    ("trungthu", "Trung thu", "Mid-Autumn"),
];

/// What the Mini brain may choose from.
pub fn brain_states() -> Vec<&'static str> {
    let basic = ["idle", "walk", "code", "jump", "soccer", "climb", "surf", "think"];
    basic.into_iter().chain(EMOTES.iter().map(|e| e.0)).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Idle,
    Walk,
    Surf,
    Climb(Climb),
    Code(usize),
    Jump,
    Soccer,
    Think,
    Sleep,
    Stretch,
    Emote(&'static str),
    Pat,
    Held,
    Fall,
    Rocket,
    Land,
    Relax,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Climb {
    Up,
    Pause,
    Down,
}

/// What the pet can see of the machine on this tick.
pub struct Senses {
    pub cursor: (f64, f64),
    /// left, top, right, bottom of the work area
    pub area: (f64, f64, f64, f64),
    /// seconds since the last keyboard or mouse input
    pub idle_seconds: f64,
    pub date: (u16, u8, u8),
    pub hour: u8,
}

pub struct Pet {
    pub state: State,
    pub x: f64,
    pub y: f64,
    pub facing: f64,
    pub pose: Pose,
    /// ticks spent in the current animation
    pub age: u64,
    pub blinking: bool,
    /// a care message is showing
    pub talking: bool,
    /// what the user is doing, when the pet is allowed to look
    activity: Category,
    music_turn: usize,
    /// what the Mini brain suggested for the next decision, and until which tick it holds
    thought: Option<(&'static str, u64)>,
    /// set when the pet reaches a decision, so the next suggestion can be asked for
    pub deciding: bool,
    frames: f64,
    target_x: f64,
    vy: f64,
    grab: (f64, f64),
    fall_chute: bool,
    fall_scared: bool,
    fall_soft: bool,
    land_chute: bool,
    rocket: (f64, f64),
    rocket_warm: u32,
    napping: bool,
    fleeing: bool,
    ticks: u64,
    blink_in: u32,
    blink_left: u32,
    deck: Vec<&'static str>,
    decks_dealt: u32,
    recent: Vec<&'static str>,
    just_performed: bool,
    cursor_at: (f64, f64),
    cursor_moved: u64,
    pointed_at: u64,
    seed: u64,
}

impl Pet {
    pub fn new(seed: u64, area: (f64, f64, f64, f64)) -> Self {
        Pet {
            state: State::Idle,
            x: (area.0 + area.2 - PET_W) / 2.0,
            y: area.3 - PET_H + GROUND_PAD,
            facing: 1.0,
            pose: Pose::default(),
            age: 0,
            blinking: false,
            talking: false,
            activity: Category::Other,
            music_turn: 0,
            thought: None,
            deciding: false,
            frames: 60.0,
            target_x: 0.0,
            vy: 0.0,
            grab: (0.0, 0.0),
            fall_chute: false,
            fall_scared: false,
            fall_soft: false,
            land_chute: false,
            rocket: (0.0, 0.0),
            rocket_warm: 0,
            napping: false,
            fleeing: false,
            ticks: 0,
            blink_in: 150,
            blink_left: 0,
            deck: Vec::new(),
            decks_dealt: 0,
            recent: Vec::new(),
            just_performed: false,
            cursor_at: (0.0, 0.0),
            cursor_moved: 0,
            pointed_at: 0,
            seed: seed | 1,
        }
    }

    /// Uniform in [0, 1).
    fn random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The name of the exported animation for the current state.
    pub fn clip_name(&self) -> String {
        let chute = if self.land_chute { "-chute" } else { "" };
        match self.state {
            State::Idle if self.blinking => "idle-blink".into(),
            State::Idle => "idle".into(),
            State::Walk => "walk".into(),
            State::Surf => "surf".into(),
            State::Climb(Climb::Up) => "climb-up".into(),
            State::Climb(Climb::Pause) => "climb-pause".into(),
            State::Climb(Climb::Down) => "climb-down".into(),
            State::Code(phase) => CODE[phase].0.into(),
            State::Jump => "jump".into(),
            State::Soccer => "soccer".into(),
            State::Think if self.talking => "talk".into(),
            State::Think => "think".into(),
            State::Sleep => "sleep".into(),
            State::Stretch => "stretch".into(),
            State::Emote(name) => name.into(),
            State::Pat => "pat".into(),
            State::Held => "idle".into(), // drawn by Pose instead
            State::Fall => format!("fall{}{}", if self.fall_chute { "-chute" } else { "" }, if self.fall_scared { "-scared" } else { "" }),
            State::Rocket => "rocket".into(),
            State::Land => format!("land{chute}"),
            State::Relax => format!("relax{chute}"),
        }
    }

    /// Puts the pet straight into a state, with its parachute out where that state can have one.
    #[cfg(test)]
    pub fn force(&mut self, state: State, facing: f64) {
        self.facing = facing;
        self.fall_chute = true;
        self.land_chute = true;
        self.enter(state);
        self.age = 40;
    }

    pub fn grab(&mut self, cursor: (f64, f64)) {
        self.grab = (cursor.0 - self.x, cursor.1 - self.y);
        self.pose = Pose::default();
        self.fleeing = false;
        self.enter(State::Held);
    }

    pub fn release(&mut self, senses: &Senses) {
        if self.state != State::Held {
            return;
        }
        self.vy = 0.0;
        if self.random() < 0.2 {
            let (left, top, right, bottom) = senses.area;
            for _ in 0..20 {
                let x = left + self.random() * (right - left - PET_W);
                let y = top + self.random() * (bottom - PET_H + GROUND_PAD - top);
                self.rocket = (x, y);
                if (x - self.x).hypot(y - self.y) >= ROCKET_MIN_DIST {
                    break;
                }
            }
            self.rocket_warm = ROCKET_WARMUP;
            self.enter(State::Rocket);
            return;
        }
        self.fall_chute = self.random() < 0.35;
        self.fall_scared = self.random() < 0.5;
        self.fall_soft = self.fall_chute;
        self.enter(State::Fall);
    }

    fn enter(&mut self, state: State) {
        if self.state != state {
            self.state = state;
            self.age = 0;
            self.talking = false;
        }
    }

    fn idle(&mut self) {
        self.frames = 60.0 + self.random() * 180.0;
        self.fleeing = false;
        self.enter(State::Idle);
    }

    fn pick_target(&mut self, area: (f64, f64, f64, f64), min_dist: f64) -> f64 {
        let (left, width) = (area.0, (area.2 - area.0 - PET_W).max(0.0));
        let mut target = self.x;
        for _ in 0..20 {
            target = left + self.random() * width;
            if (target - self.x).abs() >= min_dist {
                break;
            }
        }
        target
    }

    /// Tricks are dealt like a deck of cards: nothing comes back until the rest has had its turn.
    fn draw_trick(&mut self, holiday: Option<&'static str>) -> &'static str {
        if self.deck.is_empty() {
            let with_rare = self.decks_dealt % 2 == 1;
            self.decks_dealt += 1;
            self.deck = BASIC.into_iter().chain(EMOTES.iter().map(|e| e.0)).filter(|t| with_rare || !RARE.contains(t)).collect();
            if let Some(holiday) = holiday {
                self.deck.extend([holiday; 3]);
            }
            for i in (1..self.deck.len()).rev() {
                let j = (self.random() * (i + 1) as f64) as usize;
                self.deck.swap(i, j);
            }
            // Cards are taken from the end, so the ones just shown go to the front of the new deck.
            let recent = self.recent.clone();
            self.deck.sort_by_key(|t| !recent.contains(t));
        }
        let trick = self.deck.pop().unwrap_or("wave");
        self.recent.push(trick);
        if self.recent.len() > 5 {
            self.recent.remove(0);
        }
        trick
    }

    fn start_trick(&mut self, trick: &'static str, area: (f64, f64, f64, f64)) {
        match trick {
            "code" => {
                self.frames = CODE[0].1;
                self.enter(State::Code(0));
            }
            "jump" => {
                self.frames = 45.0;
                self.enter(State::Jump);
            }
            "soccer" => {
                self.frames = 260.0 + self.random() * 150.0;
                self.enter(State::Soccer);
            }
            "climb" => self.enter(State::Climb(Climb::Up)),
            "surf" => {
                self.target_x = self.pick_target(area, 300.0);
                self.enter(State::Surf);
            }
            "think" => {
                self.frames = 180.0 + self.random() * 200.0;
                self.enter(State::Think);
            }
            "stretch" => {
                self.frames = 200.0;
                self.enter(State::Stretch);
            }
            name => {
                let seconds = EMOTES.iter().chain(&SPECIAL).find(|e| e.0 == name).map_or(2.0, |e| e.1);
                self.frames = seconds * 1000.0 / TICK_MS;
                if name == "skate" {
                    // set off towards the side with more room
                    self.facing = if self.x + PET_W / 2.0 < (area.0 + area.2) / 2.0 { 1.0 } else { -1.0 };
                }
                self.enter(State::Emote(name));
            }
        }
    }

    /// Stops to say a message of `length` characters. False when it is in no position to.
    pub fn say(&mut self, length: usize) -> bool {
        if matches!(self.state, State::Held | State::Fall | State::Rocket | State::Land | State::Climb(_)) {
            return false;
        }
        self.fleeing = false;
        self.napping = false;
        self.frames = (length as f64 * 9.0).clamp(200.0, 360.0);
        self.enter(State::Think);
        self.age = 0;
        self.talking = true;
        true
    }

    pub fn suggest(&mut self, state: &'static str) {
        self.thought = Some((state, self.ticks + THOUGHT_TICKS));
    }

    fn mirror_trick(&self) -> Option<&'static str> {
        match self.activity {
            Category::Coding => Some("code"),
            Category::Music => Some(MUSIC_TRICKS[self.music_turn % MUSIC_TRICKS.len()]),
            _ => None,
        }
    }

    /// Switches over as soon as the user's activity changes, unless the pet is in the middle of something that must end.
    pub fn observe(&mut self, activity: Category, area: (f64, f64, f64, f64)) {
        if self.activity == activity {
            return;
        }
        self.activity = activity;
        let free = matches!(
            self.state,
            State::Idle | State::Walk | State::Jump | State::Soccer | State::Surf | State::Code(_) | State::Stretch | State::Emote(_)
        );
        let Some(trick) = self.mirror_trick().filter(|_| free) else { return };
        if !(trick == "code" && matches!(self.state, State::Code(_))) {
            self.fleeing = false;
            self.start_trick(trick, area);
        }
    }

    /// A trick picked from the tray. Ignored while the pet is in the air or in the hand.
    pub fn play(&mut self, trick: &'static str, area: (f64, f64, f64, f64)) {
        if matches!(self.state, State::Held | State::Fall | State::Rocket) {
            return;
        }
        self.fleeing = false;
        self.napping = false;
        if trick == "sleep" {
            // A replay gets up by itself; only a real nap waits for the user.
            self.frames = 400.0;
            self.facing = 1.0;
            self.enter(State::Sleep);
        } else {
            self.start_trick(trick, area);
        }
    }

    fn next_action(&mut self, senses: &Senses, library: &Library) {
        // Music keeps the pet awake.
        if senses.idle_seconds >= SLEEP_AFTER_S && !matches!(self.activity, Category::Coding | Category::Music) {
            self.napping = true;
            self.facing = 1.0; // the Z's only read the right way round unflipped
            self.enter(State::Sleep);
            return;
        }
        // Nobody is there to watch: stay put.
        if self.activity == Category::Away {
            self.idle();
            self.frames = 300.0;
            return;
        }
        self.deciding = true;
        if let Some((state, until)) = self.thought.take()
            && self.ticks <= until
        {
            match state {
                "idle" => self.idle(),
                "walk" => {
                    self.target_x = self.pick_target(senses.area, 40.0);
                    self.enter(State::Walk);
                }
                trick => self.start_trick(trick, senses.area),
            }
            return;
        }
        // Mirror the user most of the time, but keep some wandering so it does not look frozen.
        if let Some(trick) = self.mirror_trick()
            && self.random() < MIRROR_CHANCE
        {
            if self.activity == Category::Music {
                self.music_turn += 1;
            }
            self.start_trick(trick, senses.area);
            return;
        }
        if self.just_performed {
            // A breather between two tricks: stand a moment, or take a stroll.
            self.just_performed = false;
            if self.random() < 0.5 {
                self.target_x = self.pick_target(senses.area, 80.0);
                self.enter(State::Walk);
            } else {
                self.idle();
            }
            return;
        }
        // The cursor has been resting nearby: point it out, once per rest.
        let (cx, cy) = senses.cursor;
        let near = (cx - self.x - PET_W / 2.0).abs() < POINT_REACH && (cy - self.y - PET_H / 2.0).abs() < POINT_REACH;
        if near && self.ticks - self.cursor_moved > 400 && self.pointed_at != self.cursor_moved + 1 {
            self.pointed_at = self.cursor_moved + 1;
            self.facing = if cx >= self.x + PET_W / 2.0 { 1.0 } else { -1.0 };
            self.just_performed = true;
            self.start_trick("point", senses.area);
            return;
        }
        let roll = self.random();
        if roll < 0.35 {
            self.target_x = self.pick_target(senses.area, 80.0);
            self.enter(State::Walk);
        } else if roll < 0.45 {
            self.idle();
        } else {
            self.just_performed = true;
            let trick = self.draw_trick(library.occasion(senses.date));
            self.start_trick(trick, senses.area);
        }
    }

    fn hovered(&self, cursor: (f64, f64)) -> bool {
        // The top of the head, where a pat lands.
        let (cx, cy) = (cursor.0 - self.x, cursor.1 - self.y);
        (21.0..=45.0).contains(&cx) && (38.0..=50.0).contains(&cy)
    }

    pub fn tick(&mut self, senses: &Senses, library: &Library) {
        self.ticks += 1;
        self.age += 1;
        let (left, top, right, bottom) = senses.area;
        let floor = bottom - PET_H + GROUND_PAD;
        let clamp_x = |x: f64| x.clamp(left, right - PET_W);
        let cursor = senses.cursor;
        if (cursor.0 - self.cursor_at.0).abs() > 2.0 || (cursor.1 - self.cursor_at.1).abs() > 2.0 {
            self.cursor_at = cursor;
            self.cursor_moved = self.ticks;
        }

        // Blink every 3.5 to 7.5 seconds, for a quarter of a second.
        if self.blink_left > 0 {
            self.blink_left -= 1;
            self.blinking = self.blink_left > 0;
        } else if self.blink_in > 0 {
            self.blink_in -= 1;
        } else {
            self.blink_in = 117 + (self.random() * 133.0) as u32;
            self.blink_left = 8;
            self.blinking = true;
        }

        if self.state == State::Sleep && self.napping && senses.idle_seconds < 2.0 {
            self.napping = false;
            self.start_trick("stretch", senses.area);
        }

        let patting = self.hovered(cursor);
        let dodgeable = match self.state {
            State::Idle | State::Code(_) | State::Jump | State::Soccer | State::Think | State::Walk => true,
            State::Emote(name) => name != "skate",
            _ => false,
        };
        let inside = cursor.0 > self.x - DODGE_MARGIN
            && cursor.0 < self.x + PET_W + DODGE_MARGIN
            && cursor.1 > self.y + PET_H - PET_BODY_H - DODGE_MARGIN
            && cursor.1 < self.y + PET_H + DODGE_MARGIN;
        if !patting && !self.fleeing && dodgeable && inside {
            let away = if cursor.0 < self.x + PET_W / 2.0 { 1.0 } else { -1.0 };
            self.target_x = clamp_x(self.x + away * DODGE_DIST);
            self.fleeing = true;
            self.enter(State::Walk);
        }

        match self.state {
            State::Held => {
                (self.x, self.y) = (cursor.0 - self.grab.0, cursor.1 - self.grab.1);
                self.pose.update(cursor, self.facing, TICK_MS / 1000.0);
            }
            State::Fall => {
                self.vy = if self.fall_chute { (self.vy + 0.25).min(2.6) } else { self.vy + 0.9 };
                self.y += self.vy;
                self.x = clamp_x(self.x);
                if self.y >= floor {
                    self.y = floor;
                    if self.vy > 5.0 {
                        self.vy *= -0.35;
                    } else if self.fall_soft {
                        self.land_chute = self.fall_chute;
                        self.frames = if self.land_chute { 11.0 } else { 6.0 };
                        self.enter(State::Land);
                    } else {
                        self.idle();
                    }
                }
            }
            State::Rocket => {
                if self.rocket_warm > 0 {
                    self.rocket_warm -= 1;
                } else {
                    let (dx, dy) = (self.rocket.0 - self.x, self.rocket.1 - self.y);
                    let dist = dx.hypot(dy);
                    if dist <= ROCKET_SPEED {
                        (self.x, self.y) = self.rocket;
                        self.vy = 0.0;
                        self.fall_chute = self.random() < 0.5;
                        self.fall_scared = false;
                        self.fall_soft = true;
                        self.enter(State::Fall);
                    } else {
                        self.facing = if dx >= 0.0 { 1.0 } else { -1.0 };
                        self.x += dx / dist * ROCKET_SPEED;
                        self.y += dy / dist * ROCKET_SPEED;
                    }
                }
            }
            state if patting && matches!(state, State::Idle | State::Walk | State::Code(_) | State::Jump | State::Soccer | State::Pat | State::Sleep | State::Stretch | State::Emote(_)) => {
                self.y = floor;
                self.enter(State::Pat);
            }
            State::Pat => self.idle(),
            State::Walk | State::Surf => {
                let dx = self.target_x - self.x;
                let walking = self.state == State::Walk;
                if dx.abs() < if walking { 4.0 } else { SURF_SPEED + 1.0 } {
                    self.idle();
                } else if !walking || self.ticks % 2 == 0 {
                    self.facing = if dx > 0.0 { 1.0 } else { -1.0 };
                    self.x += self.facing * if walking { WALK_SPEED } else { SURF_SPEED };
                }
                self.y = floor;
            }
            State::Climb(phase) => {
                let peak = (floor - CLIMB_H).max(top);
                match phase {
                    Climb::Up => {
                        self.y -= CLIMB_SPEED;
                        if self.y <= peak {
                            self.y = peak;
                            self.frames = 80.0 + self.random() * 120.0;
                            self.enter(State::Climb(Climb::Pause));
                        }
                    }
                    Climb::Pause => {
                        self.frames -= 1.0;
                        if self.frames <= 0.0 {
                            self.enter(State::Climb(Climb::Down));
                        }
                    }
                    Climb::Down => {
                        self.y += CLIMB_SPEED * 1.6;
                        if self.y >= floor {
                            self.y = floor;
                            self.idle();
                        }
                    }
                }
            }
            state => {
                self.y = floor;
                if state == State::Emote("skate") && self.frames > SKATE_STOP_TICKS {
                    let next = self.x + self.facing * SKATE_SPEED;
                    self.x = clamp_x(next);
                    if self.x != next {
                        self.facing = -self.facing; // turn back at the edge of the screen
                    }
                }
                if state == State::Sleep && self.napping {
                    return;
                }
                self.frames -= 1.0;
                if self.frames <= 0.0 {
                    match state {
                        State::Idle => self.next_action(senses, library),
                        State::Code(phase) if phase + 1 < CODE.len() => {
                            let next = phase + 1;
                            self.frames = if CODE[next].0 == "code-typing" { 250.0 + self.random() * 250.0 } else { CODE[next].1 };
                            self.enter(State::Code(next));
                        }
                        State::Land => {
                            self.frames = 14.0;
                            self.enter(State::Relax);
                        }
                        _ => self.idle(),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const AREA: (f64, f64, f64, f64) = (0.0, 0.0, 1536.0, 816.0);

    #[test]
    fn every_menu_entry_plays_its_own_clip() {
        let library = Library::load();
        for (trick, ..) in TRICK_MENU {
            let mut pet = Pet::new(3, AREA);
            pet.play(trick, AREA);
            let name = pet.clip_name();
            assert!(library.has(&name) && name != "idle", "{trick} shows {name}");
        }
    }

    #[test]
    fn a_message_stops_the_pet_until_it_is_read() {
        let mut pet = Pet::new(5, AREA);
        assert!(pet.say(20) && pet.clip_name() == "talk");
        pet.play("jump", AREA);
        assert!(!pet.talking);
        pet.grab((0.0, 0.0));
        assert!(!pet.say(20));
    }

    #[test]
    fn music_sets_the_pet_dancing_and_code_sits_it_down() {
        let mut pet = Pet::new(9, AREA);
        pet.observe(Category::Coding, AREA);
        assert!(matches!(pet.state, State::Code(_)));
        pet.observe(Category::Music, AREA);
        assert!(pet.state == State::Emote("dance"));
    }

    /// Hours of behaviour with drops and naps: every state must have its own animation and stay on screen.
    #[test]
    fn every_state_has_a_clip_and_stays_on_screen() {
        let library = Library::load();
        let mut pet = Pet::new(7, AREA);
        let mut seen = BTreeSet::new();
        for tick in 0..600_000u64 {
            let away = tick % 50_000 > 40_000;
            let senses = Senses {
                cursor: (-500.0, -500.0),
                area: AREA,
                idle_seconds: if away { 600.0 } else { 0.0 },
                date: (2026, 12, 31),
                hour: 12,
            };
            if tick % 4_000 == 3_000 {
                pet.grab((pet.x + 10.0, pet.y + 10.0));
                pet.y = 200.0;
                pet.release(&senses);
            }
            pet.tick(&senses, &library);
            let name = pet.clip_name();
            assert!(library.has(&name), "no clip for {name}");
            assert!(pet.x >= AREA.0 - 1.0 && pet.x <= AREA.2 - PET_W + 1.0, "{name} left the screen at x {}", pet.x);
            assert!(pet.y >= AREA.1 - 1.0 && pet.y <= AREA.3, "{name} left the screen at y {}", pet.y);
            seen.insert(name);
        }
        let all: Vec<_> = EMOTES.iter().map(|e| e.0).chain(["noel", "sleep", "rocket", "fall-chute", "relax", "code-typing", "climb-down", "surf"]).collect();
        let missing: Vec<_> = all.into_iter().filter(|name| !seen.contains(*name)).collect();
        assert!(missing.is_empty(), "never played: {missing:?}");
    }
}
