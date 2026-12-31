//! Tray icon and its menu: play a trick, start with Windows, quit.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::autostart;
use crate::clips::{COLS, Library, ROWS};
use crate::pet::TRICK_MENU;

pub enum Command {
    Play(&'static str),
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    autostart: CheckMenuItem,
}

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
    pub fn new(library: &Library) -> Option<Self> {
        let tricks = Submenu::new("Chọn trick", true);
        for (id, label) in TRICK_MENU {
            tricks.append(&MenuItem::with_id(id, label, true, None)).ok()?;
        }
        let start = CheckMenuItem::with_id("autostart", "Chạy cùng Windows", true, autostart::is_on(autostart::NAME), None);
        let menu = Menu::new();
        menu.append(&tricks).ok()?;
        menu.append(&start).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&MenuItem::with_id("quit", "Thoát", true, None)).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Pixel Pet (native)")
            .with_icon(Icon::from_rgba(icon_pixels(library), 32, 32).ok()?)
            .build()
            .ok()?;
        Some(Tray { _icon: tray, autostart: start })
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
                id => {
                    if let Some(&(trick, _)) = TRICK_MENU.iter().find(|t| t.0 == id) {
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
