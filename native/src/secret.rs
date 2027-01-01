//! The Mini brain's API key. Stored encrypted for this Windows account (DPAPI) together with the host it belongs to,
//! and only ever handed out for that host.

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

use crate::lang::tr;
use crate::settings_file;

const FILE: &str = "brain.key";

fn crypt(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let none = std::ptr::null();
    unsafe {
        let done = if protect {
            CryptProtectData(&input, std::ptr::null(), none, none.cast(), none.cast(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), none, none.cast(), none.cast(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        if done == 0 {
            return None;
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(result)
    }
}

/// Opens something another program sealed for this account.
pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, false)
}

fn seal(host: &str, key: &str) -> Option<Vec<u8>> {
    crypt(format!("{host}\n{key}").as_bytes(), true)
}

fn open(sealed: &[u8], host: &str) -> Option<String> {
    let text = String::from_utf8(crypt(sealed, false)?).ok()?;
    let (owner, key) = text.split_once('\n')?;
    (owner == host).then(|| key.into())
}

fn environment() -> Option<String> {
    ["BRAIN_API_KEY", "XAI_API_KEY"].iter().find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
}

pub fn from_environment() -> bool {
    environment().is_some()
}

/// An environment variable wins over the stored key.
pub fn key_for(host: &str) -> Option<String> {
    environment().or_else(|| open(&std::fs::read(settings_file::path(FILE)?).ok()?, host))
}

pub fn save(host: &str, key: &str) -> Result<(), &'static str> {
    let sealed = seal(host, key).ok_or(tr("Windows không mã hóa được key.", "Windows could not encrypt the key."))?;
    let path = settings_file::path(FILE).ok_or(tr("Không tìm thấy thư mục cấu hình.", "The settings folder was not found."))?;
    settings_file::prepare(&path);
    std::fs::write(path, sealed).map_err(|_| tr("Không ghi được file key.", "The key file could not be written."))
}

pub fn forget() {
    if let Some(path) = settings_file::path(FILE) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_key_is_unreadable_and_tied_to_its_host() {
        let sealed = seal("api.groq.com", "test-key-1234567890").unwrap();
        assert!(!sealed.windows(8).any(|w| w == b"test-key"));
        assert_eq!(open(&sealed, "api.groq.com").as_deref(), Some("test-key-1234567890"));
        assert!(open(&sealed, "evil.example").is_none());
    }
}
