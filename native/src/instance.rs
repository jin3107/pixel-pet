//! Only one pet at a time. The installer looks for the same mutex to know the pet is still running.

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;

pub const NAME: &str = "PixelPetNative.running";

/// Claims the name until the process ends. False when another process holds it.
pub fn claim(name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // The handle is kept open on purpose: Windows closes it with the process.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    !handle.is_null() && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_be_claimed_once() {
        let name = format!("PixelPetNative.test.{}", std::process::id());
        assert!(claim(&name) && !claim(&name));
    }
}
