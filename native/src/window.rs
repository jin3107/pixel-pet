//! The two overlay windows share this: no frame, always on top, never focused, one colour invisible.

use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, LWA_COLORKEY, SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED,
    MB_SETFOREGROUND, MessageBoxW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes, WindowLevel};

pub const KEY: u32 = 0x00FF00FF;

/// A message box. Call it from a worker thread: it blocks until answered.
pub fn message(text: &str, style: u32) -> i32 {
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Pixel Pet").as_ptr(), style | MB_SETFOREGROUND) }
}

pub fn overlay_attributes() -> WindowAttributes {
    Window::default_attributes()
        .with_title("Pixel Pet")
        .with_decorations(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
        .with_active(false)
}

/// Makes every KEY pixel invisible and click-through. `extra` adds further extended styles.
pub fn key_window(window: &Window, extra: u32) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
    // COLORREF is 0x00BBGGRR; magenta reads the same either way.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let added = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | extra;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | added as isize);
        SetLayeredWindowAttributes(hwnd, KEY, 0, LWA_COLORKEY);
    }
}
