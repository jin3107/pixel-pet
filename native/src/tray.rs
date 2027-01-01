//! Tray icon and its menu: settings, dress up, app watching, start with Windows, updates, quit.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::accessories::{Hat, Outfit};
use crate::autostart;
use crate::clips::{COLS, Library, ROWS};
use crate::config::Config;
use crate::lang::{english, tr};
use crate::pet::TRICK_MENU;
use crate::update;

pub enum Command {
    Play(&'static str),
    Wear(Outfit),
    Settings,
    SayNow,
    Watch(bool),
    CheckUpdate,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    autostart: CheckMenuItem,
    hats: Vec<(Hat, CheckMenuItem)>,
    cape: CheckMenuItem,
    update: MenuItem,
    watch: CheckMenuItem,
}

const HATS: [(Hat, &str, &str, &str); 4] = [
    (Hat::None, "hat-none", "Không đội", "No hat"),
    (Hat::Witch, "hat-witch", "Mũ phù thủy", "Witch hat"),
    (Hat::Helmet, "hat-helmet", "Nón bảo hiểm", "Helmet"),
    (Hat::Beanie, "hat-beanie", "Nón len", "Beanie"),
];

/// The standing Clawd cut out of the idle frame, centred in a 32x32 icon.
fn icon_pixels(library: &Library) -> Vec<u8> {
    const EMPTY: u32 = u32::MAX;
    let mut grid = vec![EMPTY; (COLS * ROWS) as usize];
    library.unpack(library.clip("idle").image_at(0), &mut grid, false);
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            // Clawd spans columns 12..36 and rows 28..44.
            let (col, row) = (x + 8, y + 20);
            // The square reaches below the grid; those rows are empty.
            let colour = grid.get((row * COLS + col) as usize).copied().unwrap_or(EMPTY);
            let [_, r, g, b] = colour.to_be_bytes();
            rgba.extend(if colour == EMPTY { [0, 0, 0, 0] } else { [r, g, b, 255] });
        }
    }
    rgba
}

impl Tray {
    /// Must be called on the thread that runs the event loop, once it is running.
    pub fn new(library: &Library, config: &Config) -> Option<Self> {
        let outfit = config.outfit;
        let tricks = Submenu::new(tr("Chọn trick", "Play a trick"), true);
        for (id, vi, en) in TRICK_MENU {
            tricks.append(&MenuItem::with_id(id, tr(vi, en), true, None)).ok()?;
        }
        let wardrobe = Submenu::new(tr("Phụ kiện", "Accessories"), true);
        let mut hats = Vec::new();
        for (hat, id, vi, en) in HATS {
            let item = CheckMenuItem::with_id(id, tr(vi, en), true, outfit.hat == hat, None);
            wardrobe.append(&item).ok()?;
            hats.push((hat, item));
        }
        let cape = CheckMenuItem::with_id("cape", tr("Đồ đi kèm (áo choàng, khăn)", "Extras (cape, scarf)"), true, outfit.cape, None);
        wardrobe.append(&PredefinedMenuItem::separator()).ok()?;
        wardrobe.append(&cape).ok()?;
        let watch = CheckMenuItem::with_id("watch", tr("Pet quan sát app đang dùng", "Pet watches the app in use"), true, config.watch, None);
        let start = CheckMenuItem::with_id("autostart", tr("Chạy cùng Windows", "Start with Windows"), true, autostart::is_on(autostart::NAME), None);
        let menu = Menu::new();
        menu.append(&MenuItem::with_id("settings", tr("Cài đặt...", "Settings..."), true, None)).ok()?;
        // Playing a trick or speaking on demand is for development; an installed pet chooses its own moment.
        if !update::installed() {
            menu.append(&tricks).ok()?;
            menu.append(&MenuItem::with_id("say-now", tr("Nói ngay", "Say something now"), true, None)).ok()?;
        }
        menu.append(&wardrobe).ok()?;
        menu.append(&watch).ok()?;
        menu.append(&start).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&MenuItem::new(format!("{} {}", tr("Phiên bản", "Version"), env!("CARGO_PKG_VERSION")), false, None)).ok()?;
        // A run from the source tree has nothing to replace.
        let check = MenuItem::with_id("update", tr("Kiểm tra cập nhật", "Check for updates"), update::installed(), None);
        menu.append(&check).ok()?;
        menu.append(&MenuItem::with_id("quit", tr("Thoát", "Quit"), true, None)).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(&config.name)
            .with_icon(Icon::from_rgba(icon_pixels(library), 32, 32).ok()?)
            .build()
            .ok()?;
        Some(Tray { _icon: tray, autostart: start, hats, cape, update: check, watch })
    }

    pub fn offer_update(&self, version: &str) {
        self.update.set_text(if english() { format!("Update to {version}...") } else { format!("Cập nhật lên {version}...") });
    }

    fn outfit(&self) -> Outfit {
        let hat = self.hats.iter().find(|h| h.1.is_checked()).map_or(Hat::None, |h| h.0);
        Outfit { hat, cape: self.cape.is_checked() }
    }

    /// The next thing picked in the menu, if any.
    pub fn poll(&self) -> Option<Command> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            match event.id.as_ref() {
                "quit" => return Some(Command::Quit),
                // The menu has already flipped the tick; write it and show what was really stored.
                "autostart" => {
                    autostart::set(autostart::NAME, self.autostart.is_checked());
                    self.autostart.set_checked(autostart::is_on(autostart::NAME));
                }
                "cape" => return Some(Command::Wear(self.outfit())),
                "settings" => return Some(Command::Settings),
                "say-now" => return Some(Command::SayNow),
                "watch" => return Some(Command::Watch(self.watch.is_checked())),
                "update" => return Some(Command::CheckUpdate),
                id => {
                    if let Some(&(hat, ..)) = HATS.iter().find(|h| h.1 == id) {
                        // The ticks behave as radio buttons.
                        for (other, item) in &self.hats {
                            item.set_checked(*other == hat);
                        }
                        return Some(Command::Wear(self.outfit()));
                    }
                    if let Some(&(trick, ..)) = TRICK_MENU.iter().find(|t| t.0 == id) {
                        return Some(Command::Play(trick));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_a_full_square_with_clawd_in_it() {
        let rgba = icon_pixels(&Library::load());
        assert_eq!(rgba.len(), 32 * 32 * 4);
        assert!(rgba.chunks_exact(4).filter(|p| p[3] == 255).count() > 200);
    }
}
