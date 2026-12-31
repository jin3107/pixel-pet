//! Clawd carried by the mouse (port of renderer/pose.js): the body and legs trail behind the drag on a damped
//! spring, the arms flap while it moves and the legs take turns kicking.

use crate::clips::put;

const BODY: u32 = 0x00D87656;
const EYE: u32 = 0x00000000;
// Grid cell of the sprite centre line / ground line.
const ORIGIN: (i32, i32) = (24, 44);

#[derive(Default)]
pub struct Pose {
    velocity: (f64, f64), // logical px per second
    lean: f64,
    lean_speed: f64,
    pointer: Option<(f64, f64)>,
}

impl Pose {
    pub fn update(&mut self, pointer: (f64, f64), facing: f64, dt: f64) {
        let moved = self.pointer.map(|p| (pointer.0 - p.0, pointer.1 - p.1)).unwrap_or_default();
        self.pointer = Some(pointer);
        if moved == (0.0, 0.0) {
            let k = (-12.0 * dt).exp();
            self.velocity = (self.velocity.0 * k, self.velocity.1 * k);
        } else {
            self.velocity.0 += (moved.0 / dt - self.velocity.0) * 0.35;
            self.velocity.1 += (moved.1 / dt - self.velocity.1) * 0.35;
        }
        let target = (-self.velocity.0 * facing * 0.009).clamp(-4.0, 4.0);
        self.lean_speed += ((target - self.lean) * 130.0 - self.lean_speed * 9.0) * dt;
        self.lean += self.lean_speed * dt;
    }

    pub fn paint(&self, grid: &mut [u32], seconds: f64, facing: f64) {
        let mirrored = facing < 0.0;
        let beat = (seconds * 12.0) as usize;
        let moving = self.velocity.0.abs() + self.velocity.1.abs() > 120.0;
        let arm_top = if moving { [-12, -19][beat % 2] } else { -12 };
        let arm_height = if arm_top < -16 { 6 } else { 4 };
        let legs = if moving || beat % 14 < 2 { [[5, 3, 5, 3], [3, 5, 3, 5]][beat % 2] } else { [4, 5, 5, 4] };
        let look = ((self.velocity.0 * facing / 350.0).round() as i32).clamp(-1, 1) + (self.lean / 8.0).round() as i32;

        // Drawn row by row so it can lean: nothing moves at the head, everything from the hips down moves fully.
        let mut slab = |x: i32, y: i32, w: i32, h: i32| {
            for row in y..y + h {
                let share = (f64::from((row + 16).div_euclid(4)) / 3.0).clamp(0.0, 1.0);
                let shift = (self.lean * share).round() as i32;
                for col in x + shift..x + shift + w {
                    put(grid, ORIGIN.0 + col, ORIGIN.1 + row, BODY, mirrored);
                }
            }
        };
        slab(-8, -16, 16, 12);
        slab(-12, arm_top, 4, arm_height);
        slab(8, arm_top, 4, arm_height);
        for (x, height) in [-8, -4, 2, 6].into_iter().zip(legs) {
            slab(x, -4, 2, height);
        }
        let (eye_y, eye_h) = if moving { (-15, 3) } else { (-14, 2) };
        for x in [-6, 4] {
            for col in x + look..x + look + 2 {
                for row in eye_y..eye_y + eye_h {
                    put(grid, ORIGIN.0 + col, ORIGIN.1 + row, EYE, mirrored);
                }
            }
        }
    }
}
