//! "Start with Windows": a value under the user's Run key. Off until ticked in the tray menu.

use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_ANY, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
// Task Manager's "Disable" leaves the Run value in place and records the choice here.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Not the Electron pet's entry, so the two never switch each other off.
pub const NAME: &str = "PixelPetNative";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn read(key: &str, name: &str) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(name));
    let mut data = vec![0u8; 2048];
    let mut size = data.len() as u32;
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut size)
    };
    data.truncate(size as usize);
    (status == 0).then_some(data)
}

fn delete(key: &str, name: &str) {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
}

pub fn is_on(name: &str) -> bool {
    // An odd first byte in the approval record means disabled.
    read(RUN, name).is_some() && read(APPROVED, name).is_none_or(|record| record.first().is_none_or(|b| b % 2 == 0))
}

pub fn set(name: &str, on: bool) {
    delete(APPROVED, name);
    if !on {
        delete(RUN, name);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let command = wide(&format!("\"{}\"", exe.display()));
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(name).as_ptr(), REG_SZ, command.as_ptr().cast(), (command.len() * 2) as u32)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticking_and_unticking_round_trips() {
        let name = "PixelPetNativeTest";
        set(name, true);
        assert!(is_on(name));
        set(name, false);
        assert!(!is_on(name));
    }
}
