//! Updates from GitHub Releases. The native build has its own channel, releases tagged `native-vX.Y.Z` that are never
//! marked "latest", so the Electron updater does not see them and this one does not see Electron's.
//!
//! Everything, dialogs included, runs on a worker thread; the pet keeps moving while it works.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use sha2::{Digest, Sha256};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO};

use crate::http::{self, Url};
use crate::lang::{english, tr};
use crate::window::message;

const RELEASES: &str = "https://api.github.com/repos/jin3107/pixel-pet/releases?per_page=30";
const TAG: &str = "native-v";
pub const ASSET: &str = "pixel-pet-native-setup.exe";
const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

type Version = (u32, u32, u32);

pub struct Release {
    pub version: Version,
    url: String,
    sha256: String,
}

pub enum Event {
    /// A newer version turned up.
    Found(Version),
    /// The installer is running; the pet has to leave.
    Quit,
}

pub struct Updater {
    ask: Sender<()>,
    pub events: Receiver<Event>,
}

pub fn text((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.split('.').map(|p| p.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

fn current() -> Version {
    parse_version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

/// Only an installed copy can be replaced; a build run from the source tree has no uninstaller beside it.
pub fn installed() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").exists())
}

/// The highest native release in the API's answer that carries an installer with a checksum.
fn newest(json: &[u8]) -> Option<Release> {
    let releases: serde_json::Value = serde_json::from_slice(json).ok()?;
    releases.as_array()?.iter().filter_map(|release| {
        if release["draft"].as_bool()? || release["prerelease"].as_bool()? {
            return None;
        }
        let version = parse_version(release["tag_name"].as_str()?.strip_prefix(TAG)?)?;
        let asset = release["assets"].as_array()?.iter().find(|a| a["name"] == ASSET)?;
        Some(Release {
            version,
            url: asset["browser_download_url"].as_str()?.into(),
            sha256: asset["digest"].as_str()?.strip_prefix("sha256:")?.into(),
        })
    })
    .max_by_key(|release| release.version)
}

fn matches(data: &[u8], sha256: &str) -> bool {
    let actual: String = Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect();
    actual.eq_ignore_ascii_case(sha256)
}

/// An HTTPS GET; redirects are followed (GitHub serves assets from another host). Only a 200 answer counts.
fn fetch(url: &str) -> Option<Vec<u8>> {
    let url = Url::parse(url).filter(|url| url.secure)?;
    let (status, body) = http::send(&url, "", None, true, 60_000)?;
    (status == 200).then_some(body)
}

/// Downloads the installer, checks it against the release's checksum and starts it.
fn install(release: &Release) -> bool {
    let Some(data) = fetch(&release.url).filter(|data| matches(data, &release.sha256)) else { return false };
    let path = std::env::temp_dir().join(ASSET);
    std::fs::write(&path, data).is_ok() && std::process::Command::new(path).args(["/S", "/RUN"]).spawn().is_ok()
}

/// The tray item was picked: report what there is, and install if the answer is yes.
fn from_menu(events: &Sender<Event>) {
    let Some(answer) = fetch(RELEASES) else {
        message(tr("Không kiểm tra được cập nhật. Kiểm tra mạng rồi thử lại nha.", "Could not check for updates. Check the network and try again."), MB_ICONINFORMATION);
        return;
    };
    let Some(release) = newest(&answer).filter(|r| r.version > current()) else {
        let version = text(current());
        let newest = if english() { format!("You have the newest version ({version}).") } else { format!("Bạn đang dùng bản mới nhất ({version}).") };
        message(&newest, MB_ICONINFORMATION);
        return;
    };
    let _ = events.send(Event::Found(release.version));
    let version = text(release.version);
    let question = if english() {
        format!("Version {version} is out. Download and install it?\n\nThe pet closes to install and opens again.")
    } else {
        format!("Có bản {version}. Tải về và cài đặt?\n\nPet sẽ tự đóng để cài rồi mở lại.")
    };
    if message(&question, MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    if install(&release) {
        let _ = events.send(Event::Quit);
    } else {
        message(tr("Không tải được bản cập nhật.", "The update could not be downloaded."), MB_ICONINFORMATION);
    }
}

impl Updater {
    pub fn start() -> Self {
        let (ask, asked) = channel();
        let (send, events) = channel();
        std::thread::spawn(move || {
            let mut wait = FIRST_CHECK;
            let mut announced = current();
            loop {
                match asked.recv_timeout(wait) {
                    Ok(()) => from_menu(&send),
                    Err(RecvTimeoutError::Timeout) => {
                        wait = CHECK_EVERY;
                        let found = installed().then(|| fetch(RELEASES)).flatten().and_then(|json| newest(&json));
                        if let Some(release) = found.filter(|r| r.version > announced) {
                            announced = release.version;
                            let _ = send.send(Event::Found(release.version));
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Updater { ask, events }
    }

    pub fn check_now(&self) {
        let _ = self.ask.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_newest_native_release() {
        let release = |tag: &str, draft: bool| {
            format!(r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":false,"assets":[{{"name":"{ASSET}","browser_download_url":"https://example/{tag}","digest":"sha256:ab"}}]}}"#)
        };
        let list = [release("v9.0.0", false), release("native-v0.2.0", false), release("native-v0.10.0", false), release("native-v0.11.0", true)];
        let found = newest(format!("[{}]", list.join(",")).as_bytes()).unwrap();
        assert_eq!(found.version, (0, 10, 0));
        assert!(newest(b"[]").is_none() && newest(b"{\"message\":\"rate limited\"}").is_none());
    }

    #[test]
    fn a_download_must_match_its_checksum() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches(b"abc", sum) && !matches(b"abd", sum));
    }

    /// Needs the network: reads the public releases and downloads a small asset the way an update would.
    #[test]
    #[ignore]
    fn downloads_from_github_and_verifies() {
        let releases: serde_json::Value = serde_json::from_slice(&fetch(RELEASES).expect("release list")).unwrap();
        let asset = releases.as_array().unwrap().iter().flat_map(|r| r["assets"].as_array().unwrap()).find(|a| a["name"] == "latest.yml").unwrap();
        let data = fetch(asset["browser_download_url"].as_str().unwrap()).expect("download");
        assert!(matches(&data, asset["digest"].as_str().unwrap().strip_prefix("sha256:").unwrap()));
        assert!(fetch("https://api.github.com/repos/jin3107/pixel-pet/releases/tags/no-such-tag").is_none());
    }
}
