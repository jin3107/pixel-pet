//! What the tray remembers between runs, in %APPDATA%\pixel-pet-native: config.txt (one `key=value` per line) and
//! messages.txt (one care message per line, free to edit).

use std::path::PathBuf;

use crate::accessories::{Hat, Outfit};

const HATS: [(Hat, &str); 4] = [(Hat::None, "none"), (Hat::Witch, "witch"), (Hat::Helmet, "helmet"), (Hat::Beanie, "beanie")];
/// Minutes between care messages the tray offers.
pub const INTERVALS: [u32; 3] = [30, 60, 120];

const DEFAULT_MESSAGES: [&str; 7] = [
    "Uống nước chưa đó?",
    "Ngồi lâu rồi, đứng dậy vươn vai xíu đi.",
    "Nay ổn không?",
    "Nhớ ăn uống đúng giờ nha.",
    "Mỏi mắt chưa? Nhìn ra xa xíu đi.",
    "Làm việc mệt thì nghỉ chút đã, không vội đâu.",
    "Vẫn đang ở đây với bạn nè.",
];

#[derive(Clone, Copy)]
pub struct Config {
    pub outfit: Outfit,
    pub care: bool,
    pub interval: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { outfit: Outfit::default(), care: true, interval: 60 }
    }
}

fn file(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("pixel-pet-native").join(name))
}

fn parse(text: &str) -> Config {
    let mut config = Config::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        match key {
            "hat" => config.outfit.hat = HATS.iter().find(|h| h.1 == value).map_or(Hat::None, |h| h.0),
            "cape" => config.outfit.cape = value == "1",
            "care" => config.care = value == "1",
            "interval" => config.interval = value.parse().ok().filter(|v| INTERVALS.contains(v)).unwrap_or(60),
            _ => {}
        }
    }
    config
}

fn format(config: Config) -> String {
    let hat = HATS.iter().find(|h| h.0 == config.outfit.hat).map_or("none", |h| h.1);
    let (cape, care) = (u8::from(config.outfit.cape), u8::from(config.care));
    format!("hat={hat}\ncape={cape}\ncare={care}\ninterval={}\n", config.interval)
}

fn write(name: &str, text: &str) -> Option<PathBuf> {
    let path = file(name)?;
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::write(&path, text).ok()?;
    Some(path)
}

pub fn load() -> Config {
    file("config.txt").and_then(|p| std::fs::read_to_string(p).ok()).map_or_else(Config::default, |text| parse(&text))
}

/// A choice that cannot be saved still applies until the program ends.
pub fn save(config: Config) {
    write("config.txt", &format(config));
}

fn lines(text: &str) -> Vec<String> {
    // Notepad may save with a byte order mark.
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// Read every time, so an edit counts without a restart. An empty or missing file means the built-in ones.
pub fn messages() -> Vec<String> {
    let own = file("messages.txt").and_then(|p| std::fs::read_to_string(p).ok()).map(|text| lines(&text));
    own.filter(|list| !list.is_empty()).unwrap_or_else(|| DEFAULT_MESSAGES.map(String::from).to_vec())
}

/// Opens messages.txt in Notepad, creating it with the built-in messages first.
pub fn edit_messages() {
    let existing = file("messages.txt").filter(|p| p.exists());
    if let Some(path) = existing.or_else(|| write("messages.txt", &(DEFAULT_MESSAGES.join("\r\n") + "\r\n"))) {
        let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_read_back() {
        let config = parse(&format(Config { outfit: Outfit { hat: Hat::Beanie, cape: true }, care: false, interval: 120 }));
        assert!(config.outfit.hat == Hat::Beanie && config.outfit.cape && !config.care && config.interval == 120);
        assert!(parse("interval=1").interval == 60);
    }

    #[test]
    fn messages_skip_blank_lines() {
        assert_eq!(lines("\u{feff}Một\r\n\r\n  Hai  \r\n"), ["Một", "Hai"]);
    }
}
