//! Light or dark, for the settings window and the speech bubble.

use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Theme {
    /// whatever Windows is set to for apps
    #[default]
    System,
    Light,
    Dark,
}

pub const ALL: [(Theme, &str); 3] = [(Theme::System, "system"), (Theme::Light, "light"), (Theme::Dark, "dark")];

impl Theme {
    pub fn dark(self) -> bool {
        match self {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => windows_is_dark(),
        }
    }
}

fn windows_is_dark() -> bool {
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (mut light, mut size) = (1u32, size_of::<u32>() as u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut light).cast(),
            &mut size,
        );
    }
    light == 0
}
