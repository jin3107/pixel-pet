//! The animations exported from the Electron renderer by tools/export-frames.js.

use std::collections::HashMap;

pub const COLS: i32 = 50;
pub const ROWS: i32 = 48;

static DATA: &[u8] = include_bytes!("../assets/clips.bin");

pub struct Clip {
    loop_at: usize,
    /// (milliseconds on screen, image)
    frames: Vec<(u32, u16)>,
}

impl Clip {
    /// The image showing `ms` after the clip started: plays through once, then repeats from `loop_at`.
    pub fn image_at(&self, ms: u32) -> u16 {
        let intro: u32 = self.frames[..self.loop_at].iter().map(|f| f.0).sum();
        let cycle: u32 = self.frames[self.loop_at..].iter().map(|f| f.0).sum();
        let mut left = if ms < intro + cycle { ms } else { intro + (ms - intro) % cycle.max(1) };
        for &(duration, image) in &self.frames {
            if left < duration {
                return image;
            }
            left -= duration;
        }
        self.frames[self.frames.len() - 1].1
    }
}

pub struct Library {
    /// Index 0 is transparent and has no entry here.
    colours: Vec<u32>,
    /// Run-length pairs (count, colour index).
    images: Vec<&'static [u8]>,
    clips: HashMap<&'static str, Clip>,
    occasions: HashMap<(u16, u8, u8), u8>,
}

struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, n: usize) -> &'static [u8] {
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        head
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }
}

impl Library {
    pub fn load() -> Self {
        let mut r = Reader(DATA);
        let colours = (0..r.u8()).map(|_| r.take(3).iter().fold(0, |c, &b| (c << 8) | b as u32)).collect();
        let images = (0..r.u16()).map(|_| {
            let length = r.u16() as usize;
            r.take(length)
        });
        let images = images.collect();
        let clips = (0..r.u16())
            .map(|_| {
                let length = r.u8() as usize;
                let name = std::str::from_utf8(r.take(length)).expect("clip name");
                let loop_at = r.u16() as usize;
                let frames = (0..r.u16()).map(|_| (r.u16() as u32, r.u16())).collect();
                (name, Clip { loop_at, frames })
            })
            .collect();
        let occasions = (0..r.u16()).map(|_| ((r.u16(), r.u8(), r.u8()), r.u8())).collect();
        Library { colours, images, clips, occasions }
    }

    pub fn clip(&self, name: &str) -> &Clip {
        self.clips.get(name).or_else(|| self.clips.get("idle")).expect("idle clip")
    }

    #[cfg(test)]
    pub fn has(&self, name: &str) -> bool {
        self.clips.contains_key(name)
    }

    /// The special trick of the day, if it has one.
    pub fn occasion(&self, date: (u16, u8, u8)) -> Option<&'static str> {
        self.occasions.get(&date).map(|&kind| ["noel", "tet", "trungthu"][kind as usize])
    }

    /// Writes one image into a grid of COLS x ROWS colours; cells the image leaves empty are not touched.
    pub fn unpack(&self, image: u16, grid: &mut [u32], mirrored: bool) {
        let mut at = 0;
        for run in self.images[image as usize].chunks_exact(2) {
            for _ in 0..run[0] {
                if run[1] != 0 {
                    put(grid, (at % COLS as usize) as i32, (at / COLS as usize) as i32, self.colours[run[1] as usize - 1], mirrored);
                }
                at += 1;
            }
        }
    }
}

/// Sets one cell. Art is drawn facing right; mirrored flips it around the pet's centre line.
pub fn put(grid: &mut [u32], x: i32, y: i32, colour: u32, mirrored: bool) {
    let x = if mirrored { 47 - x } else { x };
    if (0..COLS).contains(&x) && (0..ROWS).contains(&y) {
        grid[(y * COLS + x) as usize] = colour;
    }
}
