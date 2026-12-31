//! The speech bubble: its picture (the box of renderer/bubble.html, text set by GDI) and the window that shows it.

use std::num::NonZeroU32;
use std::rc::Rc;

use softbuffer::{Context, Surface};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_NOPREFIX, DT_WORDBREAK, DeleteDC, DeleteObject,
    DrawTextW, FW_NORMAL, GdiFlush, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{WS_EX_TRANSPARENT};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::window::{KEY, key_window, overlay_attributes};

const DARK: u32 = 0x2B2B2B;
const LIGHT: u32 = 0xF2F2F2;
const MAX_WIDTH: f64 = 220.0;

pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

/// A box with stepped corners; `step` is one corner "pixel".
fn stepped(pixels: &mut [u32], width: i32, (left, top, w, h): (i32, i32, i32, i32), step: i32, colour: u32) {
    for y in 0..h {
        let edge = y.min(h - 1 - y);
        let inset = if edge < step { 2 * step } else if edge < 2 * step { step } else { 0 };
        for x in inset..w - inset {
            pixels[((top + y) * width + left + x) as usize] = colour;
        }
    }
}

/// Draws the bubble for `text` at the display's scale.
pub fn picture(text: &str, scale: f64, dark: bool) -> Option<Picture> {
    let (ink, paper) = if dark { (LIGHT, DARK) } else { (DARK, LIGHT) };
    let px = |v: f64| (v * scale).round() as i32;
    let (step, border, pad_x, pad_y) = (px(2.0).max(1), px(2.0).max(1), px(10.0), px(7.0));
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let length = wide.len() as i32;
    let font_name: Vec<u16> = "Segoe UI".encode_utf16().chain([0]).collect();
    let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;

    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let font = CreateFontW(
            -px(12.0), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, u32::from(DEFAULT_CHARSET), 0, 0,
            u32::from(CLEARTYPE_QUALITY), 0, font_name.as_ptr(),
        );
        let old_font = SelectObject(dc, font);
        let mut area = RECT { left: 0, top: 0, right: px(MAX_WIDTH) - 2 * (border + pad_x), bottom: 0 };
        DrawTextW(dc, wide.as_mut_ptr(), length, &mut area, flags | DT_CALCRECT);

        let tail = (px(14.0), px(8.0));
        let width = (area.right + 2 * (border + pad_x)).max(tail.0 * 2);
        let box_height = area.bottom + 2 * (border + pad_y);
        let height = box_height + tail.1 - border;

        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let picture = if bitmap.is_null() {
            None
        } else {
            let old_bitmap = SelectObject(dc, bitmap);
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize);
            pixels.fill(KEY);
            stepped(pixels, width, (0, 0, width, box_height), step, ink);
            stepped(pixels, width, (border, border, width - 2 * border, box_height - 2 * border), step, paper);
            // The tail: a dark triangle of stripes with a light one inside, opening the bottom edge of the box.
            for row in 0..tail.1 {
                let half = tail.0 / 2 - (row / step) * step;
                let y = box_height - border + row;
                for x in width / 2 - half..width / 2 + half {
                    let inner = (x - width / 2).abs() < half - border && row < tail.1 - border;
                    pixels[(y * width + x) as usize] = if inner { paper } else { ink };
                }
            }
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, ink); // grey, so the same as COLORREF
            let left = (width - area.right) / 2;
            let mut target = RECT { left, top: border + pad_y, right: left + area.right, bottom: border + pad_y + area.bottom };
            DrawTextW(dc, wide.as_mut_ptr(), length, &mut target, flags);
            GdiFlush();
            // GDI leaves the unused byte as it pleases.
            let copy = pixels.iter().map(|p| p & 0x00FF_FFFF).collect();
            SelectObject(dc, old_bitmap);
            DeleteObject(bitmap);
            Some(Picture { width, height, pixels: copy })
        };
        SelectObject(dc, old_font);
        DeleteObject(font);
        DeleteDC(dc);
        picture
    }
}

/// Created for one message and dropped with it: it only shows about once an hour.
pub struct Bubble {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    picture: Picture,
}

impl Bubble {
    /// `anchor` is where the tip of the tail points; the box stays between `left` and `right`. All in device pixels.
    pub fn new(event_loop: &ActiveEventLoop, text: &str, anchor: (i32, i32), (left, right): (i32, i32), scale: f64, dark: bool) -> Option<Self> {
        let picture = picture(text, scale, dark)?;
        let x = (anchor.0 - picture.width / 2).clamp(left, (right - picture.width).max(left));
        let attributes = overlay_attributes()
            .with_visible(false)
            .with_position(PhysicalPosition::new(x, anchor.1 - picture.height))
            .with_inner_size(PhysicalSize::new(picture.width as u32, picture.height as u32));
        let window = Rc::new(event_loop.create_window(attributes).ok()?);
        let context = Context::new(window.clone()).ok()?;
        let surface = Surface::new(&context, window.clone()).ok()?;
        window.set_visible(true);
        key_window(&window, WS_EX_TRANSPARENT); // clicks go to whatever is underneath
        window.request_redraw();
        Some(Bubble { window, surface, picture })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn draw(&mut self) {
        let (Some(w), Some(h)) = (NonZeroU32::new(self.picture.width as u32), NonZeroU32::new(self.picture.height as u32)) else {
            return;
        };
        if self.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = self.surface.buffer_mut() else { return };
        if buffer.len() == self.picture.pixels.len() {
            buffer.copy_from_slice(&self.picture.pixels);
            let _ = buffer.present();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_wrap_inside_the_width_limit() {
        let short = picture("Nay ổn không?", 1.25, false).unwrap();
        let long = picture("Làm việc mệt thì nghỉ chút đã, không vội đâu.", 1.25, true).unwrap();
        assert!(long.pixels.contains(&DARK) && long.pixels.contains(&LIGHT));
        assert!(long.width <= 275 && long.height > short.height);
        assert!(short.pixels.contains(&DARK) && short.pixels.contains(&KEY));
    }
}
