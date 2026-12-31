//! Hats, cape, scarf, the broom and plane, and the hat-coloured parachutes (port of renderer/hats.js and the chute
//! colours in states.css). Painted over a finished frame, so they follow every animation.

use crate::clips::{COLS, ROWS};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Hat {
    #[default]
    None,
    Witch,
    Helmet,
    Beanie,
}

#[derive(Clone, Copy, Default)]
pub struct Outfit {
    pub hat: Hat,
    /// the matching extra: a cape with the witch hat or alone, a scarf with the beanie
    pub cape: bool,
}

/// What the pet is doing, as far as its clothes care.
#[derive(Clone, Copy, Default)]
pub struct Moment {
    pub walking: bool,
    /// under an open parachute
    pub chute: bool,
    /// the parachute is settling on the ground
    pub collapse: bool,
    pub rocket: bool,
    /// facing left
    pub flip: bool,
    /// time since the program started
    pub ms: u64,
}

// [x, y, width, height, colour] in cells, measured from the top-left corner of the torso (16 cells wide).
type Art = &'static [(i32, i32, i32, i32, u32)];

const WITCH: Art = &[
    (-3, -2, 22, 2, 0x3A245C), (2, -5, 12, 3, 0x6E44A8), (2, -4, 12, 1, 0xFFCB2E), (3, -7, 9, 2, 0x6E44A8),
    (3, -9, 6, 2, 0x6E44A8), (1, -10, 5, 2, 0x6E44A8), (0, -9, 2, 2, 0x3A245C),
];
const HELMET: Art = &[
    (2, -6, 12, 1, 0x22B39B), (0, -5, 16, 2, 0x22B39B), (-1, -3, 18, 3, 0x22B39B), (-1, -3, 3, 3, 0x15806F),
    (7, -6, 3, 6, 0xFFFFFF), (-2, 0, 20, 1, 0x3B4A63), (-1, 1, 1, 6, 0x3B4A63), (16, 1, 1, 6, 0x3B4A63),
];
const BEANIE: Art = &[
    (6, -8, 4, 3, 0xFFF0D6), (2, -5, 12, 2, 0xDE3E4E), (0, -3, 16, 2, 0xDE3E4E), (0, -1, 16, 2, 0xFFF0D6),
    (1, -1, 1, 2, 0xAA283E), (4, -1, 1, 2, 0xAA283E), (7, -1, 1, 2, 0xAA283E), (10, -1, 1, 2, 0xAA283E),
    (13, -1, 1, 2, 0xAA283E),
];
const BROOM: Art = &[
    (-3, 12, 24, 2, 0x8A5A2B), (21, 11, 3, 2, 0x8A5A2B), (-4, 11, 2, 4, 0xDE3E4E), (-7, 10, 3, 6, 0xE8B84B),
    (-9, 9, 2, 3, 0xE8B84B), (-9, 13, 2, 4, 0xE8B84B), (-8, 12, 1, 1, 0xB98526), (-7, 11, 3, 1, 0xB98526),
    (-7, 14, 3, 1, 0xB98526),
];
const PLANE: Art = &[
    (-6, 4, 3, 6, 0x22B39B), (-8, 4, 2, 3, 0x15806F), (-6, 9, 26, 5, 0x22B39B), (-3, 14, 21, 1, 0x15806F),
    (20, 9, 2, 5, 0xFFFFFF), (-6, 11, 26, 1, 0xFFFFFF), (3, 12, 10, 3, 0xFFCB2E), (5, 15, 9, 1, 0xB98526),
    (22, 11, 1, 1, 0x3B4A63), (1, 15, 1, 2, 0x3B4A63), (15, 15, 1, 2, 0x3B4A63), (0, 17, 3, 1, 0x3B4A63),
    (14, 17, 3, 1, 0x3B4A63),
];
const GLITTER: [u32; 4] = [0xFFCB2E, 0xFFF6C2, 0xFF7AC6, 0x6FD8FF];

const TORSO: i32 = 16;
const MIN_RUN: i32 = 12; // shorter runs of body colour are arms, legs or small props
const CANOPY_ROWS: i32 = 20; // an open canopy stays above this row, and its own orange is not the torso
const DOME: u32 = 0xC4603E;
const DOME_LIGHT: u32 = 0xEAD9BD;
const STRING: u32 = 0x77777C;

fn is_body(colour: u32) -> bool {
    let [_, r, g, b] = colour.to_be_bytes();
    r > 170 && g > 90 && g < 140 && b > 60 && b < 115
}

struct Canvas<'a> {
    grid: &'a mut [u32],
    /// The frame before anything was added, to tell the pet and empty cells from props.
    base: Vec<u32>,
    empty: u32,
    head: (i32, i32),
    flip: bool,
}

impl Canvas<'_> {
    /// Art is written for facing right. With `on_pet` false only empty cells are filled; `over` covers anything.
    fn rect(&mut self, (x, y, w, h, colour): (i32, i32, i32, i32, u32), on_pet: bool, over: bool) {
        let left = self.head.0 + if self.flip { TORSO - x - w } else { x };
        for cy in self.head.1 + y..self.head.1 + y + h {
            for cx in left..left + w {
                if !(0..COLS).contains(&cx) || !(0..ROWS).contains(&cy) {
                    continue;
                }
                let at = (cy * COLS + cx) as usize;
                let under = self.base[at];
                let free = under == self.empty
                    || (on_pet && (is_body(under) || under.to_be_bytes()[1..].iter().all(|&c| c < 40) || under == STRING));
                if over || free {
                    self.grid[at] = colour;
                }
            }
        }
    }
}

/// The first row holding a long enough run of body colour is the top of the torso.
fn find_head(grid: &[u32], empty: u32, from: i32) -> Option<(i32, i32)> {
    for y in from..ROWS {
        let mut run = 0;
        for x in 0..=COLS {
            let body = x < COLS && {
                let colour = grid[(y * COLS + x) as usize];
                colour != empty && is_body(colour)
            };
            if body {
                run += 1;
                continue;
            }
            if run >= MIN_RUN {
                // the run may be wider than the torso (arms), centred on it
                return Some(((f64::from(x) - f64::from(run) / 2.0 - f64::from(TORSO) / 2.0).round() as i32, y));
            }
            run = 0;
        }
    }
    None
}

/// The parachute takes the hat's two colours; the knitted one also gets rows of stitches.
fn dye_parachute(grid: &mut [u32], hat: Hat) {
    let (dark, light) = match hat {
        Hat::None => return,
        Hat::Witch => (0x6E44A8, 0xFFCB2E),
        Hat::Helmet => (0x22B39B, 0xFFFFFF),
        Hat::Beanie => (0xDE3E4E, 0xFFF0D6),
    };
    for (at, cell) in grid.iter_mut().enumerate() {
        let (x, y) = (at as i32 % COLS, at as i32 / COLS);
        let (dyed, stitch) = match *cell {
            DOME => (dark, 0xAA283E),
            DOME_LIGHT => (light, 0xE2C79C),
            _ => continue,
        };
        *cell = if hat == Hat::Beanie && (x + (y % 2) * 2) % 4 == 0 { stitch } else { dyed };
    }
}

/// Sparks shed by the bristles drift back and sink, so the trail reads the same flying level or falling.
fn glitter(canvas: &mut Canvas, ms: u64) {
    let now = ms as f64 / 70.0;
    for i in 0..14 {
        let age = (now + f64::from(i) * 5.3) % 14.0;
        let x = -10 - (age * 0.4).round() as i32 - i32::from(i % 3 == 2);
        let y = 9 + (i * 5) % 7 + (age * 0.55).round() as i32;
        let colour = GLITTER[i as usize % GLITTER.len()];
        canvas.rect((x, y, 1, 1, colour), false, false);
        if age < 5.0 && i % 3 == 0 {
            canvas.rect((x - 1, y, 3, 1, colour), false, false);
            canvas.rect((x, y - 1, 1, 3, colour), false, false);
        }
    }
}

/// Small exhaust puffs from the tail: each one grows once, rises a little and is gone.
fn smoke(canvas: &mut Canvas, ms: u64) {
    let now = ms as f64 / 90.0;
    for i in 0..5 {
        let age = (now + f64::from(i) * 2.4) % 12.0;
        let size = if !(3.0..=9.0).contains(&age) { 1 } else { 2 };
        let y = 11 - (age / 3.0).round() as i32 + i % 2;
        let colour = if age < 6.0 { 0xB4B4BA } else { 0xD6D6DC };
        canvas.rect((-9 - (age * 0.5).round() as i32, y, size, size, colour), false, false);
    }
}

/// The cape hangs behind the pet; only the tie across the chest goes over the body.
fn cape(canvas: &mut Canvas, moment: Moment) {
    const CAPE: u32 = 0x5A3FA0;
    const FOLD: u32 = 0x3A245C;
    let flutter = if moment.walking { (moment.ms / 160 % 2) as i32 } else { 0 };
    for row in 4..=14 {
        let spread = 2 + ((row - 4) as f64 / 2.5) as i32;
        let back = spread + if row > 9 { flutter } else { 0 };
        // the side away from where it walks swings out; rect() mirrors, so this is written facing right
        let (left, right) = (-back, TORSO + spread);
        canvas.rect((left, row, right - left, 1, if row == 14 { FOLD } else { CAPE }), false, false);
        canvas.rect((left, row, 1, 1, FOLD), false, false);
        canvas.rect((right - 1, row, 1, 1, FOLD), false, false);
    }
    canvas.rect((0, 9, TORSO, 1, FOLD), true, false);
    canvas.rect((7, 9, 2, 2, 0xFFCB2E), true, false);
}

/// The beanie's extra: a band below the face and a short tail.
fn scarf(canvas: &mut Canvas, moment: Moment) {
    let (main, stripe) = (0xFFF0D6, 0xDE3E4E);
    let wave = if moment.walking { (moment.ms / 160 % 2) as i32 } else { 0 };
    canvas.rect((-1, 9, TORSO + 2, 2, main), true, false);
    for x in (1..TORSO).step_by(4) {
        canvas.rect((x, 9, 2, 2, stripe), true, false);
    }
    for art in [(1, 11, 3, 2, main), (1, 11 + wave, 3, 1, stripe), (1, 13, 1, 1, stripe), (3, 13, 1, 1, stripe)] {
        canvas.rect(art, true, false);
    }
}

/// The witch and the helmet ride something of their own instead of the rocket pack.
pub fn rides(hat: Hat) -> bool {
    matches!(hat, Hat::Witch | Hat::Helmet)
}

/// Adds the outfit to a finished frame. `empty` is the colour of a cell with nothing in it.
pub fn dress(grid: &mut [u32], empty: u32, outfit: Outfit, moment: Moment) {
    let Outfit { hat, cape: extra } = outfit;
    if hat == Hat::None && (!extra || moment.collapse) {
        return;
    }
    if moment.chute || moment.collapse {
        dye_parachute(grid, hat);
    }
    let Some(head) = find_head(grid, empty, if moment.chute { CANOPY_ROWS } else { 0 }) else { return };
    let base = grid.to_vec();
    let mut canvas = Canvas { grid, base, empty, head, flip: moment.flip };

    let flying = moment.rocket && rides(hat);
    if flying {
        if hat == Hat::Witch { glitter(&mut canvas, moment.ms) } else { smoke(&mut canvas, moment.ms) }
    }
    if extra {
        match hat {
            Hat::Helmet => {} // the helmet goes alone
            Hat::Beanie => scarf(&mut canvas, moment),
            _ => cape(&mut canvas, moment),
        }
    }
    if flying {
        // A vehicle goes in front of everything, arms and legs included.
        for &art in if hat == Hat::Witch { BROOM } else { PLANE } {
            canvas.rect(art, true, true);
        }
        if hat == Hat::Helmet {
            let y = if moment.ms / 60 % 2 == 1 { 8 } else { 11 };
            canvas.rect((22, y, 1, 4, 0x8C8C8C), false, false); // propeller
        }
    }
    let art = match hat {
        Hat::None => return,
        Hat::Witch => WITCH,
        Hat::Helmet => HELMET,
        Hat::Beanie => BEANIE,
    };
    for &piece in art {
        canvas.rect(piece, true, false);
    }
}
