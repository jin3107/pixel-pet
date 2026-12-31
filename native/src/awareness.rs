//! Opt-in: watches which program is in front (never its contents) so the pet mirrors what the user is doing and speaks
//! up about it. Ported from the awareness/ folder of the Electron pet.
//!
//! The timeline lives in memory only: no window title ever touches the disk.

use std::collections::VecDeque;

use crate::lang::english;

use windows_sys::Win32::Foundation::{CloseHandle, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
};

const MIN: u64 = 60 * 1000;
pub const POLL_MS: u64 = 30 * 1000;
const AWAY_S: f64 = 5.0 * 60.0;
const KEEP_MS: u64 = 120 * MIN;
const SESSION_BREAK_MS: u64 = 5 * MIN;
const SWITCH_WINDOW_MS: u64 = 10 * MIN;
const GLOBAL_COOLDOWN_MS: u64 = 25 * MIN;
const REASON_COOLDOWN_MS: u64 = 120 * MIN;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Category {
    Coding,
    Chat,
    Music,
    Video,
    Docs,
    Game,
    Social,
    Browsing,
    Private,
    Away,
    #[default]
    Other,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Coding => "coding",
            Category::Chat => "chat",
            Category::Music => "music",
            Category::Video => "video",
            Category::Docs => "docs",
            Category::Game => "game",
            Category::Social => "social",
            Category::Browsing => "browsing",
            Category::Private => "private",
            Category::Away => "away",
            Category::Other => "other",
        }
    }
}

/// Banking, password managers and private windows are only ever reported as "private".
const PRIVATE: [&str; 17] = [
    "bank", "momo", "zalopay", "paypal", "password", "bitwarden", "1password", "keepass", "lastpass", "incognito",
    "inprivate", "private browsing", "ẩn danh", "vietcombank", "techcombank", "vpbank", "mbbank",
];
const BROWSERS: [&str; 7] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc"];
const PROGRAMS: [(Category, &[&str]); 6] = [
    (Category::Coding, &["code", "cursor", "devenv", "idea64", "rider64", "webstorm64", "pycharm64", "clion64", "sublime_text",
        "notepad++", "windowsterminal", "wt", "powershell", "pwsh", "cmd", "githubdesktop", "gitkraken", "postman", "claude"]),
    (Category::Chat, &["discord", "telegram", "zalo", "slack", "teams", "ms-teams", "messenger", "whatsapp"]),
    (Category::Music, &["spotify", "applemusic", "zingmp3"]),
    (Category::Video, &["vlc", "potplayermini64", "potplayer", "mpv", "wmplayer", "netflix"]),
    (Category::Docs, &["winword", "powerpnt", "excel", "acrobat", "acrord32", "sumatrapdf", "obsidian", "notion", "onenote"]),
    (Category::Game, &["javaw", "valorant", "valorant-win64-shipping", "leagueclient", "league of legends", "genshinimpact",
        "steam", "steamwebhelper", "epicgameslauncher"]),
];

fn classify(program: &str, title: &str, fullscreen: bool) -> Category {
    let (program, title) = (program.to_lowercase(), title.to_lowercase());
    if PRIVATE.iter().any(|word| program.contains(word) || title.contains(word)) {
        return Category::Private;
    }
    if let Some((category, _)) = PROGRAMS.iter().find(|p| p.1.contains(&program.as_str())) {
        return *category;
    }
    if BROWSERS.contains(&program.as_str()) {
        let has = |words: &[&str]| words.iter().any(|w| title.contains(w));
        return if has(&["youtube", "netflix", "twitch", "bilibili", "phimmoi", "fptplay", "vieon"]) {
            Category::Video
        } else if has(&["facebook", "tiktok", "reddit", "instagram", "threads", "twitter"]) || title.ends_with(" x") {
            Category::Social
        } else if has(&["github", "stack overflow", "localhost", "127.0.0.1", "mdn", "docs", "api reference"]) {
            Category::Coding
        } else {
            Category::Browsing
        };
    }
    if fullscreen { Category::Game } else { Category::Other }
}

#[derive(Clone, PartialEq, Default)]
pub struct Sample {
    pub app: String,
    pub category: Category,
    pub fullscreen: bool,
}

/// Looks at the window in front. None when there is none to look at.
pub fn sample(idle_seconds: f64) -> Option<Sample> {
    if idle_seconds >= AWAY_S {
        return Some(Sample { category: Category::Away, ..Sample::default() });
    }
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }
        let mut title = [0u16; 512];
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32).max(0) as usize;
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if named == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&path[..size as usize]);
        let program = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();

        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        GetWindowRect(window, &mut rect);
        let known = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor) != 0;
        let screen = monitor.rcMonitor;
        // The desktop itself covers the screen too.
        let fullscreen = known
            && !program.eq_ignore_ascii_case("explorer")
            && rect.right - rect.left >= (screen.right - screen.left) * 98 / 100
            && rect.bottom - rect.top >= (screen.bottom - screen.top) * 98 / 100;

        let category = classify(&program, &String::from_utf16_lossy(&title[..length]), fullscreen);
        let app = if category == Category::Private { String::new() } else { program };
        Some(Sample { app, category, fullscreen })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reason {
    Returned,
    Thrash,
    LongSocial,
    LongFocus,
    LateNight,
    LongSession,
}

#[derive(Default)]
struct Snapshot {
    category: Category,
    since: u64,
    session: u64,
    switches: usize,
    returned_after: u64,
}

/// What the user has been doing, and what the pet has already said about it. Times are milliseconds since any fixed
/// moment.
#[derive(Default)]
pub struct Memory {
    events: VecDeque<u64>,
    current: Option<(Sample, u64)>,
    session_start: Option<u64>,
    away_start: Option<u64>,
    returned_after: u64,
    spoke_at: Option<u64>,
    by_reason: Vec<(Reason, u64)>,
    last_line: String,
}

impl Memory {
    pub fn push(&mut self, sample: Sample, now: u64) {
        if sample.category == Category::Away {
            self.away_start.get_or_insert(now);
            let since = self.current.as_ref().filter(|c| c.0.category == Category::Away).map_or(now, |c| c.1);
            self.current = Some((sample, since));
            return;
        }
        self.returned_after = match self.away_start.take() {
            Some(start) => {
                if now - start >= SESSION_BREAK_MS {
                    self.session_start = Some(now);
                }
                now - start
            }
            None => 0,
        };
        self.session_start.get_or_insert(now);
        let same = self.current.as_ref().is_some_and(|c| c.0.app == sample.app && c.0.category == sample.category);
        if !same {
            self.events.push_back(now);
            self.current = Some((sample, now));
        }
        while self.events.front().is_some_and(|&at| now - at > KEEP_MS) {
            self.events.pop_front();
        }
    }

    fn snapshot(&self, now: u64) -> Snapshot {
        let Some((sample, since)) = &self.current else { return Snapshot::default() };
        Snapshot {
            category: sample.category,
            since: now - since,
            session: self.session_start.map_or(0, |start| now - start),
            switches: self.events.iter().filter(|&&at| now - at <= SWITCH_WINDOW_MS).count(),
            returned_after: self.returned_after,
        }
    }

    /// Something worth saying now, if anything. Call `said` only when the pet actually showed it.
    pub fn remark(&self, now: u64, hour: u8, random: u64) -> Option<(Reason, String)> {
        let (sample, _) = self.current.as_ref()?;
        let quiet = matches!(sample.category, Category::Game | Category::Private | Category::Away | Category::Video | Category::Music);
        if sample.fullscreen || quiet || self.spoke_at.is_some_and(|at| now - at < GLOBAL_COOLDOWN_MS) {
            return None;
        }
        let state = self.snapshot(now);
        let reason = reason_for(&state, hour)?;
        if self.by_reason.iter().any(|&(r, at)| r == reason && now - at < REASON_COOLDOWN_MS) {
            return None;
        }
        let pool: Vec<String> = lines(reason, &state).into_iter().filter(|line| *line != self.last_line).collect();
        let line = pool.get((random % pool.len().max(1) as u64) as usize)?.clone();
        Some((reason, line))
    }

    pub fn said(&mut self, reason: Reason, line: &str, now: u64) {
        self.spoke_at = Some(now);
        self.by_reason.retain(|r| r.0 != reason);
        self.by_reason.push((reason, now));
        self.last_line = line.into();
        self.returned_after = 0; // "just came back" fires once, not on every sample
    }
}

fn reason_for(s: &Snapshot, hour: u8) -> Option<Reason> {
    let working = matches!(s.category, Category::Coding | Category::Docs);
    if s.returned_after >= 15 * MIN {
        Some(Reason::Returned)
    } else if s.switches >= 12 {
        Some(Reason::Thrash)
    } else if s.category == Category::Social && s.since >= 40 * MIN {
        Some(Reason::LongSocial)
    } else if working && s.session >= 90 * MIN {
        Some(Reason::LongFocus)
    } else if (1..5).contains(&hour) && s.session >= 20 * MIN {
        Some(Reason::LateNight)
    } else if s.session >= 150 * MIN {
        Some(Reason::LongSession)
    } else {
        None
    }
}

fn hours(ms: u64) -> String {
    let minutes = (ms + MIN / 2) / MIN;
    if english() {
        match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} minutes"),
            (h, m) => format!("{h}{} hours", if m >= 30 { ".5" } else { "" }),
        }
    } else if minutes < 60 {
        format!("{minutes} phút")
    } else {
        format!("{} tiếng{}", minutes / 60, if minutes % 60 >= 30 { " rưỡi" } else { "" })
    }
}

fn lines(reason: Reason, s: &Snapshot) -> Vec<String> {
    let (away, since, session) = (hours(s.returned_after), hours(s.since), hours(s.session));
    if english() {
        return lines_en(reason, &away, &since, &session);
    }
    match reason {
        Reason::Returned => vec![
            format!("Về rồi hả? Đi {away} đó."),
            "Quay lại rồi nè. Nạp lại năng lượng chưa?".into(),
            format!("Mình canh máy giúp bạn {away} rồi, không có gì xảy ra hết."),
            "Có người về kìa. Mình đỡ buồn rồi.".into(),
            "Đi đâu về đó? Kể mình nghe với.".into(),
        ],
        Reason::Thrash => vec![
            "Nhảy qua nhảy lại nhiều ghê, đang tìm gì hả?".into(),
            "Alt-tab dữ vậy, có chỗ nào bí không?".into(),
            "Cửa sổ nào cũng ghé một chút, chưa cái nào xong luôn hả?".into(),
            "Mình chóng mặt theo bạn rồi đó. Chốt một việc làm cho xong đi.".into(),
            "Bạn đang tìm thứ gì mà lục tung lên vậy?".into(),
        ],
        Reason::LongSocial => vec![
            format!("Lướt {since} rồi đó. Còn gì mới không mà dán mắt vậy?"),
            "Cuộn hoài mà chưa thấy đáy hả? Mình nghĩ là không có đáy đâu.".into(),
            format!("{since} trên mạng xã hội rồi. Việc chính còn đợi kìa."),
            "Thôi đặt điện thoại hay tab đó xuống, cho mắt nghỉ chút.".into(),
        ],
        Reason::LongFocus => vec![
            format!("Cắm đầu làm {session} rồi đó. Bí hay đang cuốn?"),
            format!("{session} liền rồi, đứng dậy đi vài bước đã."),
            format!("Bạn làm {session} không nghỉ. Mình lo cho cái lưng bạn đó."),
            "Đang cuốn thì cứ làm, nhưng uống ngụm nước rồi làm tiếp nha.".into(),
            format!("Mình đếm rồi, {session} chưa rời ghế. Duỗi người xíu đi."),
        ],
        Reason::LateNight => vec![
            "Khuya rồi mà vẫn còn làm. Mai dậy nổi không đó?".into(),
            "Gần sáng rồi... chuyện này không gấp tới mức đó đâu.".into(),
            "Giờ này người ta ngủ hết rồi. Bạn với mình thôi à?".into(),
            "Cái bug đó sáng mai nhìn lại sẽ thấy dễ hơn, tin mình đi.".into(),
            "Đi ngủ đi, mình canh máy cho.".into(),
        ],
        Reason::LongSession => vec![
            format!("Ngồi máy {session} rồi. Uống miếng nước đi."),
            "Mắt chắc mỏi rồi, nhìn ra xa 20 giây thử.".into(),
            format!("{session} trước màn hình rồi đó, đứng dậy đi lại chút đi."),
            "Vai bạn đang gồng đó, thả lỏng xuống thử xem.".into(),
        ],
    }
}

fn lines_en(reason: Reason, away: &str, since: &str, session: &str) -> Vec<String> {
    match reason {
        Reason::Returned => vec![
            format!("You're back? Gone {away}."),
            "Back again. Batteries recharged?".into(),
            format!("I watched the machine for {away}. Nothing happened."),
            "Look who's back. I feel less lonely.".into(),
            "Where did you go? Tell me.".into(),
        ],
        Reason::Thrash => vec![
            "So much hopping around. Looking for something?".into(),
            "That's a lot of alt-tab. Stuck somewhere?".into(),
            "Every window visited, none finished?".into(),
            "You're making me dizzy. Pick one and finish it.".into(),
            "What are you digging for?".into(),
        ],
        Reason::LongSocial => vec![
            format!("{since} of scrolling. Anything new in there?"),
            "Still no bottom? I don't think there is one.".into(),
            format!("{since} on social media. The real work is waiting."),
            "Close that tab and rest your eyes.".into(),
        ],
        Reason::LongFocus => vec![
            format!("Head down for {session}. Stuck or on a roll?"),
            format!("{session} straight, go walk a few steps."),
            format!("{session} without a break. I worry about your back."),
            "On a roll? Keep going, but drink some water first.".into(),
            format!("I counted: {session} in that chair. Stretch a bit."),
        ],
        Reason::LateNight => vec![
            "It's late and you're still at it. Will you get up tomorrow?".into(),
            "Almost morning... this isn't that urgent.".into(),
            "Everyone's asleep. Just you and me?".into(),
            "That bug will look easier in the morning, trust me.".into(),
            "Go to bed, I'll watch the machine.".into(),
        ],
        Reason::LongSession => vec![
            format!("{session} at the desk. Have some water."),
            "Eyes must be tired, look far away for 20 seconds.".into(),
            format!("{session} of screen time, get up and move."),
            "Your shoulders are tense, let them drop.".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(app: &str, category: Category) -> Sample {
        Sample { app: app.into(), category, fullscreen: false }
    }

    #[test]
    fn programs_and_tabs_are_sorted_into_categories() {
        assert_eq!(classify("Code", "main.rs", false), Category::Coding);
        assert_eq!(classify("chrome", "Cat video - YouTube", false), Category::Video);
        assert_eq!(classify("msedge", "Home / X", false), Category::Social);
        assert_eq!(classify("chrome", "Vietcombank Digibank", false), Category::Private);
        assert_eq!(classify("something", "x", true), Category::Game);
    }

    #[test]
    fn a_long_stretch_of_work_is_remarked_on_once() {
        let mut memory = Memory::default();
        for minute in 0..=91 {
            memory.push(at("code", Category::Coding), minute * MIN);
        }
        let now = 91 * MIN;
        let (reason, line) = memory.remark(now, 14, 1).unwrap();
        assert_eq!(reason, Reason::LongFocus);
        memory.said(reason, &line, now);
        assert!(memory.remark(now + 30 * MIN, 14, 1).is_none(), "the same reason rests for two hours");
    }

    #[test]
    fn coming_back_is_noticed_and_games_are_left_alone() {
        let mut memory = Memory::default();
        memory.push(at("code", Category::Coding), 0);
        memory.push(at("", Category::Away), MIN);
        memory.push(at("code", Category::Coding), 30 * MIN);
        assert_eq!(memory.remark(30 * MIN, 14, 0).unwrap().0, Reason::Returned);
        memory.push(at("steam", Category::Game), 31 * MIN);
        assert!(memory.remark(31 * MIN, 14, 0).is_none());
    }

    /// Needs a desktop session with a window in front.
    #[test]
    #[ignore]
    fn reads_the_window_in_front() {
        let sample = sample(0.0).expect("a foreground window");
        println!("{} -> {}", sample.app, sample.category.name());
    }
}
