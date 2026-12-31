//! Carries the Electron pet's choices over, once. The installer runs `--migrate` before it removes the old app.
//!
//! The old API key is in Chromium's format (components/os_crypt/sync/os_crypt_win.cc): "v10", a 12-byte nonce, the
//! AES-256-GCM ciphertext and its tag. The AES key is in "Local State", sealed with DPAPI behind a "DPAPI" prefix.

use std::path::Path;

use serde_json::Value;
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_AES_ALGORITHM, BCRYPT_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_CHAIN_MODE_GCM,
    BCRYPT_CHAINING_MODE, BCRYPT_KEY_HANDLE, BCryptCloseAlgorithmProvider, BCryptDecrypt, BCryptDestroyKey,
    BCryptGenerateSymmetricKey, BCryptOpenAlgorithmProvider, BCryptSetProperty, CRYPT_STRING_BASE64,
    CryptStringToBinaryW,
};

use crate::accessories::Hat;
use crate::autostart;
use crate::brain::Model;
use crate::config::{self, Config, DEFAULT_MESSAGES};
use crate::http::wide;
use crate::secret;
use crate::settings_file;

/// The Electron app's program file, as its "start with Windows" entry names it.
const OLD_EXE: &str = r"\pixel pet.exe";

fn convert(old: &Value) -> (Config, Vec<String>, Model) {
    let text = |name: &str| old[name].as_str().map(str::trim);
    let flag = |name: &str| old[name].as_bool().unwrap_or(false);
    let list = |name: &str| -> Option<Vec<String>> {
        Some(old[name].as_array()?.iter().filter_map(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect())
    };
    let mut config = Config::default();
    config.outfit.hat = match text("hat") {
        Some("witch") => Hat::Witch,
        Some("helmet") => Hat::Helmet,
        Some("beanie") => Hat::Beanie,
        _ => Hat::None,
    };
    config.outfit.cape = flag("cape");
    config.watch = flag("awareness");
    config.brain = flag("brain");
    if let Some(name) = text("petName").filter(|n| !n.is_empty()) {
        config.name = name.into();
    }
    let minutes = |name: &str| old[name].as_u64().filter(|m| (1..=1440).contains(m)).map(|m| m as u32);
    if let Some(from) = minutes("intervalMinMin") {
        config.interval = (from, minutes("intervalMaxMin").unwrap_or(from).max(from));
    }
    if let Some(enabled) = list("enabledGreetings") {
        for (i, message) in DEFAULT_MESSAGES.iter().enumerate() {
            config.off |= u32::from(!enabled.iter().any(|e| e == message)) << i;
        }
    }
    let mut model = Model::default_provider();
    if let Some(endpoint) = text("brainEndpoint").filter(|e| !e.is_empty()) {
        model.endpoint = endpoint.into();
    }
    if let Some(name) = text("brainModel").filter(|m| !m.is_empty()) {
        model.model = name.into();
    }
    if let Some(effort) = text("brainReasoningEffort") {
        model.effort = effort.into();
    }
    (config, list("customGreetings").unwrap_or_default(), model)
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let text = wide(text);
    let mut size = 0;
    let decode = |out: *mut u8, size: &mut u32| unsafe {
        CryptStringToBinaryW(text.as_ptr(), 0, CRYPT_STRING_BASE64, out, size, std::ptr::null_mut(), std::ptr::null_mut())
    };
    if decode(std::ptr::null_mut(), &mut size) == 0 {
        return None;
    }
    let mut data = vec![0; size as usize];
    (decode(data.as_mut_ptr(), &mut size) != 0).then_some(data)
}

fn aes_gcm(key: &[u8], nonce: &[u8], sealed: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let mut algorithm: BCRYPT_ALG_HANDLE = std::ptr::null_mut();
        if BCryptOpenAlgorithmProvider(&mut algorithm, BCRYPT_AES_ALGORITHM, std::ptr::null(), 0) != 0 {
            return None;
        }
        let mut handle: BCRYPT_KEY_HANDLE = std::ptr::null_mut();
        let mut plain = vec![0; sealed.len()];
        let mut written = 0;
        let mut info: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = std::mem::zeroed();
        info.cbSize = size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32;
        info.dwInfoVersion = 1;
        info.pbNonce = nonce.as_ptr().cast_mut();
        info.cbNonce = nonce.len() as u32;
        info.pbTag = tag.as_ptr().cast_mut();
        info.cbTag = tag.len() as u32;
        let mode = BCRYPT_CHAIN_MODE_GCM;
        let mode_bytes = (std::slice::from_raw_parts(mode, 32).iter().position(|&c| c == 0).unwrap_or(0) + 1) * 2;
        let done = BCryptSetProperty(algorithm, BCRYPT_CHAINING_MODE, mode.cast(), mode_bytes as u32, 0) == 0
            && BCryptGenerateSymmetricKey(algorithm, &mut handle, std::ptr::null_mut(), 0, key.as_ptr(), key.len() as u32, 0) == 0
            && BCryptDecrypt(
                handle, sealed.as_ptr(), sealed.len() as u32, (&raw const info).cast(), std::ptr::null_mut(), 0,
                plain.as_mut_ptr(), plain.len() as u32, &mut written, 0,
            ) == 0;
        if !handle.is_null() {
            BCryptDestroyKey(handle);
        }
        BCryptCloseAlgorithmProvider(algorithm, 0);
        done.then(|| {
            plain.truncate(written as usize);
            plain
        })
    }
}

/// What Electron's safeStorage put in the config, given the folder's "Local State".
fn old_key(stored: &str, local_state: &str) -> Option<String> {
    let state: Value = serde_json::from_str(local_state).ok()?;
    let wrapped = base64(state["os_crypt"]["encrypted_key"].as_str()?)?;
    let key = secret::unprotect(wrapped.strip_prefix(b"DPAPI")?)?;
    let data = base64(stored)?;
    let (nonce, rest) = data.strip_prefix(b"v10")?.split_at_checked(12)?;
    let (sealed, tag) = rest.split_at_checked(rest.len().checked_sub(16)?)?;
    String::from_utf8(aes_gcm(&key, nonce, sealed, tag)?).ok()
}

fn settings(folder: &Path) {
    // Choices already made in this build win.
    if settings_file::read("config.txt").is_some() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(folder.join("pet-config.json")) else { return };
    let Ok(old) = serde_json::from_str::<Value>(&text) else { return };
    let (config, own, model) = convert(&old);
    config::save(&config);
    config::save_messages(&own);
    model.save();
    let stored = old["brainKeyEnc"].as_str().filter(|k| !k.is_empty());
    let key = stored
        .and_then(|k| old_key(k, &std::fs::read_to_string(folder.join("Local State")).ok()?))
        // Version 1.7.0 kept the key as plain text.
        .or_else(|| old["xaiApiKey"].as_str().filter(|k| !k.is_empty()).map(String::from));
    if let (Some(key), Some(host)) = (key, model.target_host()) {
        let _ = secret::save(&host, &key);
    }
}

fn start_with_windows() {
    let old = autostart::entries_running(OLD_EXE);
    if old.is_empty() {
        return;
    }
    let on = old.iter().any(|name| autostart::is_on(name));
    for name in &old {
        autostart::set(name, false);
    }
    if on {
        autostart::set(autostart::NAME, true);
    }
}

pub fn run() {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        settings(&Path::new(&appdata).join("pixel-pet"));
    }
    start_with_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_choices_carry_over() {
        let old = serde_json::json!({
            "hat": "beanie", "cape": true, "petName": " Cua ", "awareness": true, "brain": true,
            "enabledGreetings": [DEFAULT_MESSAGES[0], DEFAULT_MESSAGES[2]], "customGreetings": ["Riêng", " "],
            "intervalMinMin": 30, "intervalMaxMin": 10, "brainModel": "m", "brainEndpoint": "http://localhost:1/v1", "brainReasoningEffort": ""
        });
        let (config, own, model) = convert(&old);
        assert!(config.outfit.hat == Hat::Beanie && config.outfit.cape && config.watch && config.brain && config.name == "Cua");
        assert_eq!((config.interval, config.off), ((30, 30), 0b111_1010));
        assert_eq!(own, ["Riêng"]);
        assert!(model.model == "m" && model.endpoint == "http://localhost:1/v1" && model.effort.is_empty());
        let (config, own, model) = convert(&serde_json::json!({}));
        assert!(config.off == 0 && config.interval == (60, 75) && !config.watch && own.is_empty() && model == Model::default_provider());
    }

    /// Reads a key that Electron itself encrypted: OLD_STORED is its output, OLD_STATE the path of its "Local State".
    #[test]
    #[ignore]
    fn reads_a_key_electron_encrypted() {
        let state = std::fs::read_to_string(std::env::var("OLD_STATE").unwrap()).unwrap();
        assert_eq!(old_key(&std::env::var("OLD_STORED").unwrap(), &state).as_deref(), Some("test-key-1234567890"));
    }
}
