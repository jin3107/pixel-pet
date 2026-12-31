//! The language of everything the pet shows. Texts stay where they are used, as a Vietnamese and an English half.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn tr<'a>(vi: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { vi }
}
