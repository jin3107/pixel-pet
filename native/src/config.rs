//! What is remembered between runs, in %APPDATA%\pixel-pet-native: config.txt (one `key=value` per line) and
//! messages.txt (the user's own care messages, one per line).

use crate::accessories::{Hat, Outfit};
use crate::lang;
use crate::settings_file::{self, write};
use crate::theme::{self, Theme};

const HATS: [(Hat, &str); 4] = [(Hat::None, "none"), (Hat::Witch, "witch"), (Hat::Helmet, "helmet"), (Hat::Beanie, "beanie")];
/// Minutes between care messages the tray offers.
pub const INTERVALS: [u32; 3] = [30, 60, 120];

pub const DEFAULT_NAME: &str = "Pixel Pet";
pub const DEFAULT_MESSAGES: [&str; 7] = [
    "Uống nước chưa đó?",
    "Ngồi lâu rồi, đứng dậy vươn vai xíu đi.",
    "Nay ổn không?",
    "Nhớ ăn uống đúng giờ nha.",
    "Mỏi mắt chưa? Nhìn ra xa xíu đi.",
    "Làm việc mệt thì nghỉ chút đã, không vội đâu.",
    "Vẫn đang ở đây với bạn nè.",
];
/// The same messages in English, in the same order: the switches go by position.
const DEFAULT_MESSAGES_EN: [&str; 7] = [
    "Had some water yet?",
    "You've been sitting a while, stand up and stretch.",
    "Doing okay today?",
    "Remember to eat on time.",
    "Eyes tired? Look far away for a bit.",
    "Worn out? Take a break, there's no rush.",
    "Still here with you.",
];

pub fn default_messages() -> [&'static str; 7] {
    if lang::english() { DEFAULT_MESSAGES_EN } else { DEFAULT_MESSAGES }
}

#[derive(Clone)]
pub struct Config {
    pub outfit: Outfit,
    pub care: bool,
    /// minutes between care messages: from, to
    pub interval: (u32, u32),
    /// bit n set: built-in message n is switched off
    pub off: u32,
    pub name: String,
    pub watch: bool,
    pub english: bool,
    pub theme: Theme,
    pub brain: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { outfit: Outfit::default(), care: true, interval: (60, 75), off: 0, name: DEFAULT_NAME.into(), watch: false, brain: false, english: false, theme: Theme::System }
    }
}

/// The range a tray preset stands for.
pub fn preset(minutes: u32) -> (u32, u32) {
    (minutes, minutes + minutes / 4)
}

fn parse(text: &str) -> Config {
    let mut config = Config::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        match key {
            "hat" => config.outfit.hat = HATS.iter().find(|h| h.1 == value).map_or(Hat::None, |h| h.0),
            "cape" => config.outfit.cape = value == "1",
            "care" => config.care = value == "1",
            "watch" => config.watch = value == "1",
            "lang" => config.english = value == "en",
            "theme" => config.theme = theme::ALL.iter().find(|t| t.1 == value).map_or(Theme::System, |t| t.0),
            "brain" => config.brain = value == "1",
            "interval" => {
                let (min, max) = value.split_once('-').unwrap_or((value, ""));
                if let Some(min) = min.parse().ok().filter(|m| (1..=1440).contains(m)) {
                    config.interval = (min, max.parse().ok().filter(|m| (min..=1440).contains(m)).unwrap_or(preset(min).1));
                }
            }
            "off" => config.off = value.parse().unwrap_or(0),
            "name" if !value.trim().is_empty() => config.name = value.trim().into(),
            _ => {}
        }
    }
    config
}

fn format(config: &Config) -> String {
    let hat = HATS.iter().find(|h| h.0 == config.outfit.hat).map_or("none", |h| h.1);
    let (cape, care) = (u8::from(config.outfit.cape), u8::from(config.care));
    let (watch, brain) = (u8::from(config.watch), u8::from(config.brain));
    let language = if config.english { "en" } else { "vi" };
    let theme = theme::ALL.iter().find(|t| t.0 == config.theme).map_or("system", |t| t.1);
    let mut text = format!("hat={hat}\ncape={cape}\ncare={care}\ninterval={}-{}\noff={}\nname={}\nwatch={watch}\nbrain={brain}\n", config.interval.0, config.interval.1, config.off, config.name.replace(['\r', '\n'], " "));
    text += &format!("lang={language}\ntheme={theme}\n");
    text
}

pub fn load() -> Config {
    let config = settings_file::read("config.txt").map_or_else(Config::default, |text| parse(&text));
    lang::set(config.english);
    config
}

/// A choice that cannot be saved still applies until the program ends.
pub fn save(config: &Config) {
    write("config.txt", &format(config));
}

pub fn lines(text: &str) -> Vec<String> {
    // Notepad may save with a byte order mark.
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// The built-in messages have their own switches, so a copy of one in the file does not count.
pub fn own_messages() -> Vec<String> {
    let mut own = settings_file::read("messages.txt").map_or_else(Vec::new, |text| lines(&text));
    own.retain(|line| !DEFAULT_MESSAGES.iter().chain(&DEFAULT_MESSAGES_EN).any(|m| m == line));
    own
}

pub fn save_messages(own: &[String]) {
    write("messages.txt", &own.iter().map(|line| format!("{line}\r\n")).collect::<String>());
}

/// The built-in messages left on, then the user's own. With nothing at all, every built-in one.
fn pool(off: u32, own: Vec<String>) -> Vec<String> {
    let built_in = default_messages().into_iter().enumerate().filter(|(i, _)| off & (1 << i) == 0).map(|(_, m)| m.to_string());
    let list: Vec<String> = built_in.chain(own).collect();
    if list.is_empty() { default_messages().map(String::from).to_vec() } else { list }
}

pub fn messages(off: u32) -> Vec<String> {
    pool(off, own_messages())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_read_back() {
        let config = parse(&format(&Config { outfit: Outfit { hat: Hat::Beanie, cape: true }, care: false, interval: (7, 9), off: 5, name: "Cua".into(), english: true, theme: Theme::Dark, watch: true, brain: true }));
        assert!(config.english && config.theme == Theme::Dark);
        assert!(config.brain && !parse("").brain && config.watch && !parse("").watch, "watching is opt-in");
        assert!(config.outfit.hat == Hat::Beanie && config.outfit.cape && !config.care && config.interval == (7, 9) && config.off == 5 && config.name == "Cua");
        assert!(parse("interval=60").interval == (60, 75) && parse("interval=0").interval == (60, 75));
        assert_eq!(pool(0b111_1110, vec!["Riêng".into()]), [DEFAULT_MESSAGES[0], "Riêng"]);
        assert_eq!(pool(0b111_1111, Vec::new()).len(), DEFAULT_MESSAGES.len());
    }

    #[test]
    fn messages_skip_blank_lines() {
        assert_eq!(lines("\u{feff}Một\r\n\r\n  Hai  \r\n"), ["Một", "Hai"]);
    }
}
