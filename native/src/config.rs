//! What the tray remembers between runs: %APPDATA%\pixel-pet-native\config.txt, one `key=value` per line.

use std::path::PathBuf;

use crate::accessories::{Hat, Outfit};

const HATS: [(Hat, &str); 4] = [(Hat::None, "none"), (Hat::Witch, "witch"), (Hat::Helmet, "helmet"), (Hat::Beanie, "beanie")];

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("pixel-pet-native").join("config.txt"))
}

fn parse(text: &str) -> Outfit {
    let mut outfit = Outfit::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        match key {
            "hat" => outfit.hat = HATS.iter().find(|h| h.1 == value).map_or(Hat::None, |h| h.0),
            "cape" => outfit.cape = value == "1",
            _ => {}
        }
    }
    outfit
}

fn format(outfit: Outfit) -> String {
    let hat = HATS.iter().find(|h| h.0 == outfit.hat).map_or("none", |h| h.1);
    format!("hat={hat}\ncape={}\n", u8::from(outfit.cape))
}

pub fn load() -> Outfit {
    path().and_then(|p| std::fs::read_to_string(p).ok()).map_or_else(Outfit::default, |text| parse(&text))
}

/// A choice that cannot be saved still applies until the program ends.
pub fn save(outfit: Outfit) {
    let Some(path) = path() else { return };
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::write(path, format(outfit));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_outfit_reads_back() {
        let outfit = parse(&format(Outfit { hat: Hat::Beanie, cape: true }));
        assert!(outfit.hat == Hat::Beanie && outfit.cape);
    }
}
