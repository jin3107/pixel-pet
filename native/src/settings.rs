//! The settings window: standard Windows controls on a thread of its own, so the pet keeps moving while it is open.
//! It only reads the settings; pressing save hands them to the pet, which is the one that writes.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, FW_NORMAL, FillRect, HBRUSH, HDC, InvalidateRect, SetBkColor, SetBkMode, SetTextColor,
    TRANSPARENT, UpdateWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::UI::Controls::{BST_CHECKED, DRAWITEMSTRUCT, EM_SETCUEBANNER, SetWindowTheme};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::brain::{self, Model, PROVIDERS};
use crate::config::{self, Config, default_messages};
use crate::http::{Url, wide};
use crate::lang::{self, tr};
use crate::secret;
use crate::theme::{self, Theme};
use crate::window::message;

/// What the window holds when save is pressed.
pub struct Form {
    pub name: String,
    pub care: bool,
    pub interval: (u32, u32),
    /// bit n set: built-in message n is switched off
    pub off: u32,
    pub own: Vec<String>,
    pub brain: bool,
    pub model: Model,
    /// a newly typed API key
    pub key: Option<String>,
    pub forget_key: bool,
    pub english: bool,
    pub theme: Theme,
}

const SAVE: i32 = IDOK;
const CANCEL: i32 = IDCANCEL;
const NAME: i32 = 100;
const MIN: i32 = 101;
const MAX: i32 = 102;
const OWN: i32 = 103;
const BRAIN: i32 = 104;
const PROVIDER: i32 = 105;
const ENDPOINT: i32 = 106;
const MODEL: i32 = 107;
const EFFORT: i32 = 108;
const KEY: i32 = 109;
const KEY_STATE: i32 = 110;
const FORGET: i32 = 111;
const TEST: i32 = 112;
const MESSAGE: i32 = 200;
const LANGUAGE: i32 = 114;
const THEME: i32 = 115;
const CARE: i32 = 116;
/// The two tabs are buttons drawn by hand: the standard tab control has no dark look.
const TAB: i32 = 120;
/// A tick box's text is a label of its own, so its colour can follow the theme.
const CAPTION: i32 = 1000;
const PAGES: usize = 2;

fn page_title(page: usize) -> &'static str {
    [tr("Chung", "General"), "Mini brain"][page]
}
const ACCENT: u32 = 0x00D4_7800; // blue, as 0x00BBGGRR
/// A static control that reports clicks.
const SS_NOTIFY: u32 = 0x100;
/// Room the tab strip takes above the pages.
const TOP: i32 = 36;

/// Resource id of the icon in app.rc.
const ICON: usize = 1;
const WIDTH: i32 = 368;
const HEIGHT: i32 = 584;

/// The window that is open, 0 for none, -1 while one is being made.
static OPEN: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static SAVED: RefCell<Option<Sender<Form>>> = const { RefCell::new(None) };
    /// the controls of each page
    static SHEETS: RefCell<[Vec<isize>; PAGES]> = const { RefCell::new([Vec::new(), Vec::new()]) };
    static PAGE: Cell<usize> = const { Cell::new(0) };
    static LOOK: Cell<Option<Look>> = const { Cell::new(None) };
}

/// The colours of the theme in use, as 0x00BBGGRR, and brushes for them.
#[derive(Clone, Copy)]
struct Look {
    dark: bool,
    back: u32,
    field: u32,
    text: u32,
    back_brush: HBRUSH,
    field_brush: HBRUSH,
}

impl Look {
    fn new(dark: bool) -> Look {
        let (back, field, text) = if dark { (0x0020_2020, 0x002D_2D2D, 0x00F0_F0F0) } else { (0x00F3_F3F3, 0x00FF_FFFF, 0x0010_1010) };
        unsafe { Look { dark, back, field, text, back_brush: CreateSolidBrush(back), field_brush: CreateSolidBrush(field) } }
    }
}

fn paint_tab(item: &DRAWITEMSTRUCT) {
    let Some(look) = LOOK.get() else { return };
    let page = item.CtlID as usize - TAB as usize;
    unsafe {
        FillRect(item.hDC, &item.rcItem, look.back_brush);
        SetBkMode(item.hDC, TRANSPARENT as i32);
        SetTextColor(item.hDC, look.text);
        let mut area = item.rcItem;
        let title = wide(page_title(page));
        DrawTextW(item.hDC, title.as_ptr(), -1, &mut area, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        if PAGE.get() == page {
            let mut line = item.rcItem;
            line.top = line.bottom - (item.rcItem.bottom - item.rcItem.top) / 9;
            let brush = CreateSolidBrush(ACCENT);
            FillRect(item.hDC, &line, brush);
            DeleteObject(brush);
        }
    }
}

fn text_of(window: HWND, id: i32) -> String {
    unsafe {
        let control = GetDlgItem(window, id);
        let mut buffer = vec![0u16; GetWindowTextLengthW(control) as usize + 1];
        let length = GetWindowTextW(control, buffer.as_mut_ptr(), buffer.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buffer[..length])
    }
}

fn set_text(window: HWND, id: i32, text: &str) {
    unsafe { SetDlgItemTextW(window, id, wide(text).as_ptr()) };
}

fn ticked(window: HWND, id: i32) -> bool {
    unsafe { SendDlgItemMessageW(window, id, BM_GETCHECK, 0, 0) == BST_CHECKED as isize }
}

fn model_of(window: HWND) -> Model {
    Model {
        endpoint: text_of(window, ENDPOINT).trim().into(),
        model: text_of(window, MODEL).trim().into(),
        effort: text_of(window, EFFORT).trim().into(),
    }
}

fn typed_key(window: HWND) -> Option<String> {
    Some(text_of(window, KEY).trim().to_string()).filter(|key| !key.is_empty())
}

/// Says whether the provider now in the window already has a key.
fn show_key_state(window: HWND) {
    let host = Url::parse(&model_of(window).endpoint).map(|url| url.host);
    let text = if secret::from_environment() {
        tr("Đang dùng biến môi trường BRAIN_API_KEY (ưu tiên hơn key lưu ở đây).", "Using the BRAIN_API_KEY variable, which wins over a key saved here.")
    } else if host.as_deref().is_some_and(|host| secret::key_for(host).is_some()) {
        tr("Đã lưu key cho nhà cung cấp này. Để trống để giữ nguyên.", "A key is saved for this provider. Leave empty to keep it.")
    } else {
        tr("Chưa có key cho nhà cung cấp này. Key được mã hóa trước khi lưu.", "No key for this provider yet. Keys are encrypted before saving.")
    };
    set_text(window, KEY_STATE, text);
}

fn show_page(window: HWND, page: usize) {
    PAGE.set(page);
    for tab in 0..PAGES {
        unsafe { InvalidateRect(GetDlgItem(window, TAB + tab as i32), std::ptr::null(), 1) };
    }
    SHEETS.with_borrow(|sheets| {
        for (index, controls) in sheets.iter().enumerate() {
            for &control in controls {
                unsafe { ShowWindow(control as HWND, if index == page { SW_SHOW } else { SW_HIDE }) };
            }
        }
    });
}

/// The form, or what is wrong with it.
fn read(window: HWND) -> Result<Form, &'static str> {
    let chosen = |id| unsafe { SendDlgItemMessageW(window, id, CB_GETCURSEL, 0, 0) }.max(0) as usize;
    let minutes = |id| text_of(window, id).trim().parse::<u32>().ok().filter(|m| (1..=1440).contains(m));
    let (Some(min), Some(max)) = (minutes(MIN), minutes(MAX)) else { return Err(tr("Khoảng nhắc phải từ 1 đến 1440 phút.", "The interval must be 1 to 1440 minutes.")) };
    if max < min {
        return Err(tr("Số phút sau phải lớn hơn hoặc bằng số phút trước.", "The second number cannot be smaller than the first."));
    }
    let off = (0..default_messages().len()).filter(|&i| !ticked(window, MESSAGE + i as i32)).fold(0, |bits, i| bits | 1 << i);
    let name = text_of(window, NAME).trim().to_string();
    Ok(Form {
        name: if name.is_empty() { config::DEFAULT_NAME.into() } else { name },
        interval: (min, max),
        off,
        own: config::lines(&text_of(window, OWN)),
        care: ticked(window, CARE),
        brain: ticked(window, BRAIN),
        model: model_of(window),
        key: typed_key(window),
        forget_key: ticked(window, FORGET),
        english: chosen(LANGUAGE) == 1,
        theme: theme::ALL.get(chosen(THEME)).map_or(Theme::System, |t| t.0),
    })
}

fn test_connection(window: HWND) {
    let (model, key) = (model_of(window), typed_key(window));
    std::thread::spawn(move || match brain::test(&model, key) {
        Ok(()) => message(tr("Kết nối thành công.", "Connected."), MB_ICONINFORMATION),
        Err(reason) => message(&reason, MB_ICONWARNING),
    });
}

unsafe extern "system" fn procedure(window: HWND, event: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match event {
        WM_ERASEBKGND => {
            let Some(look) = LOOK.get() else { return unsafe { DefWindowProcW(window, event, wparam, lparam) } };
            let mut area = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe {
                GetClientRect(window, &mut area);
                FillRect(wparam as HDC, &area, look.back_brush);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let Some(look) = LOOK.get() else { return unsafe { DefWindowProcW(window, event, wparam, lparam) } };
            let field = event == WM_CTLCOLOREDIT || event == WM_CTLCOLORLISTBOX;
            let (colour, brush) = if field { (look.field, look.field_brush) } else { (look.back, look.back_brush) };
            unsafe {
                SetTextColor(wparam as HDC, look.text);
                SetBkColor(wparam as HDC, colour);
            }
            brush as LRESULT
        }
        WM_DRAWITEM => {
            paint_tab(unsafe { &*(lparam as *const DRAWITEMSTRUCT) });
            1
        }
        WM_COMMAND => {
            let (id, notice) = ((wparam & 0xFFFF) as i32, (wparam >> 16) as u32);
            match id {
                SAVE => match read(window) {
                    Ok(form) => {
                        SAVED.with_borrow(|saved| saved.as_ref().map(|s| s.send(form).ok()));
                        unsafe { DestroyWindow(window) };
                    }
                    Err(reason) => {
                        show_page(window, 0); // the only fields that can be wrong are there
                        unsafe { MessageBoxW(window, wide(reason).as_ptr(), wide("Pixel Pet").as_ptr(), MB_ICONWARNING) };
                    }
                },
                CANCEL => {
                    unsafe { DestroyWindow(window) };
                }
                TEST => test_connection(window),
                _ if (TAB..TAB + PAGES as i32).contains(&id) => show_page(window, (id - TAB) as usize),
                // Clicking a tick box's text ticks it, as it would if they were one control.
                _ if id >= CAPTION => unsafe {
                    SendDlgItemMessageW(window, id - CAPTION, BM_CLICK, 0, 0);
                },
                PROVIDER if notice == CBN_SELCHANGE => {
                    let chosen = unsafe { SendDlgItemMessageW(window, PROVIDER, CB_GETCURSEL, 0, 0) };
                    if let Some(&(_, _, endpoint, model, effort)) = PROVIDERS.get(chosen as usize) {
                        set_text(window, ENDPOINT, endpoint);
                        set_text(window, MODEL, model);
                        set_text(window, EFFORT, effort);
                    }
                }
                ENDPOINT if notice == EN_CHANGE => show_key_state(window),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(window) };
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, event, wparam, lparam) },
    }
}

struct Builder {
    window: HWND,
    font: isize,
    dpi: u32,
    /// the page new controls go on; none for those outside the pages
    page: Cell<Option<usize>>,
}

impl Builder {
    fn px(&self, value: i32) -> i32 {
        (value as i64 * i64::from(self.dpi) / 96) as i32
    }

    fn add(&self, class: &str, text: &str, style: u32, (x, y, w, h): (i32, i32, i32, i32), id: i32) {
        let edge = if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 };
        unsafe {
            let control = CreateWindowExW(
                edge,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                self.px(x),
                self.px(y),
                self.px(w),
                self.px(h),
                self.window,
                id as isize as HMENU,
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            );
            SendMessageW(control, WM_SETFONT, self.font as usize, 1);
            if LOOK.get().is_some_and(|look| look.dark) {
                // The multiline box wants the Explorer set for a dark scroll bar.
                let theme = if id != OWN && (class == "EDIT" || class == "COMBOBOX") { "DarkMode_CFD" } else { "DarkMode_Explorer" };
                SetWindowTheme(control, wide(theme).as_ptr(), std::ptr::null());
            }
            if let Some(page) = self.page.get() {
                SHEETS.with_borrow_mut(|sheets| sheets[page].push(control as isize));
            }
        }
    }

    fn label(&self, text: &str, (x, y, w): (i32, i32, i32)) {
        self.add("STATIC", text, 0, (x, y, w, 18), -1);
    }

    fn edit(&self, style: u32, rect: (i32, i32, i32, i32), id: i32) {
        self.add("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32 | style, rect, id);
    }

    fn check(&self, text: &str, (x, y, w): (i32, i32, i32), id: i32, on: bool) {
        self.add("BUTTON", "", WS_TABSTOP | BS_AUTOCHECKBOX as u32, (x, y, 18, 20), id);
        self.add("STATIC", text, SS_NOTIFY, (x + 22, y + 2, w - 22, 18), CAPTION + id);
        unsafe { SendDlgItemMessageW(self.window, id, BM_SETCHECK, usize::from(on), 0) };
    }

    fn button(&self, text: &str, style: u32, rect: (i32, i32, i32, i32), id: i32) {
        self.add("BUTTON", text, WS_TABSTOP | style, rect, id);
    }
}

fn add_tabs(builder: &Builder) {
    SHEETS.set(Default::default());
    for index in 0..PAGES {
        builder.add("BUTTON", page_title(index), WS_TABSTOP | BS_OWNERDRAW as u32, (16 + 104 * index as i32, 8, 100, 28), TAB + index as i32);
    }
}

fn fill(builder: &Builder, config: &Config, own: &[String], model: &Model) {
    let window = builder.window;
    builder.page.set(Some(0));
    builder.label(tr("Tên pet", "Pet name"), (16, 14 + TOP, 320));
    builder.edit(0, (16, 34 + TOP, 320, 24), NAME);
    set_text(window, NAME, &config.name);
    builder.check(tr("Bật nhắc nhở", "Reminders on"), (16, 68 + TOP, 320), CARE, config.care);
    builder.label(tr("Nhắc mỗi từ", "Every"), (16, 98 + TOP, 80));
    builder.edit(ES_NUMBER as u32, (100, 94 + TOP, 56, 24), MIN);
    builder.label(tr("đến", "to"), (164, 98 + TOP, 28));
    builder.edit(ES_NUMBER as u32, (196, 94 + TOP, 56, 24), MAX);
    builder.label(tr("phút", "minutes"), (260, 98 + TOP, 60));
    set_text(window, MIN, &config.interval.0.to_string());
    set_text(window, MAX, &config.interval.1.to_string());
    builder.label(tr("Câu nhắc có sẵn", "Built-in messages"), (16, 130 + TOP, 320));
    for (i, text) in default_messages().iter().enumerate() {
        builder.check(text, (16, 150 + TOP + 22 * i as i32, 330), MESSAGE + i as i32, config.off & (1 << i) == 0);
    }
    builder.label(tr("Câu nhắc của bạn (mỗi dòng một câu)", "Your own messages (one per line)"), (16, 312 + TOP, 320));
    builder.add(
        "EDIT",
        "",
        WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
        (16, 332 + TOP, 320, 108),
        OWN,
    );
    set_text(window, OWN, &own.join("\r\n"));
    let pick = |id: i32, rect, items: &[&str], chosen: usize| {
        builder.add("COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32, rect, id);
        for item in items {
            unsafe { SendDlgItemMessageW(window, id, CB_ADDSTRING, 0, wide(item).as_ptr() as isize) };
        }
        unsafe { SendDlgItemMessageW(window, id, CB_SETCURSEL, chosen, 0) };
    };
    builder.label(tr("Ngôn ngữ", "Language"), (16, 448 + TOP, 160));
    pick(LANGUAGE, (16, 468 + TOP, 156, 160), &["Tiếng Việt", "English"], usize::from(config.english));
    builder.label("Theme", (180, 448 + TOP, 156));
    let themes = [tr("Theo Windows", "Follow Windows"), tr("Sáng", "Light"), tr("Tối", "Dark")];
    let current = theme::ALL.iter().position(|t| t.0 == config.theme).unwrap_or(0);
    pick(THEME, (180, 468 + TOP, 156, 160), &themes, current);

    builder.page.set(Some(1));
    builder.check(tr("Bật Mini brain (LLM)", "Mini brain (LLM) on"), (16, 14 + TOP, 320), BRAIN, config.brain);
    builder.label(tr("Nhà cung cấp", "Provider"), (16, 46 + TOP, 320));
    builder.add("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, (16, 66 + TOP, 320, 200), PROVIDER);
    for (id, label, ..) in PROVIDERS {
        let label = if id == "ollama" { tr(label, "Ollama (local, no key needed)") } else { label };
        unsafe { SendDlgItemMessageW(window, PROVIDER, CB_ADDSTRING, 0, wide(label).as_ptr() as isize) };
    }
    builder.label(tr("Endpoint (OpenAI-compatible)", "Endpoint (OpenAI-compatible)"), (16, 100 + TOP, 320));
    builder.edit(0, (16, 120 + TOP, 320, 24), ENDPOINT);
    builder.label("Model", (16, 154 + TOP, 320));
    builder.edit(0, (16, 174 + TOP, 320, 24), MODEL);
    builder.label(tr("Reasoning effort (để trống nếu không dùng)", "Reasoning effort (empty if unused)"), (16, 208 + TOP, 320));
    builder.edit(0, (16, 228 + TOP, 320, 24), EFFORT);
    builder.label(tr("API key mới", "New API key"), (16, 262 + TOP, 320));
    builder.edit(ES_PASSWORD as u32, (16, 282 + TOP, 320, 24), KEY);
    builder.add("STATIC", "", 0, (16, 312 + TOP, 320, 36), KEY_STATE);
    builder.check(tr("Xóa key đã lưu", "Delete the saved key"), (16, 352 + TOP, 320), FORGET, false);
    builder.button(tr("Kiểm tra kết nối", "Test connection"), 0, (16, 384 + TOP, 150, 30), TEST);
    set_text(window, ENDPOINT, &model.endpoint);
    set_text(window, MODEL, &model.model);
    set_text(window, EFFORT, &model.effort);
    let chosen = PROVIDERS.iter().position(|p| p.2 == model.endpoint).map_or(-1, |i| i as isize);
    unsafe {
        SendDlgItemMessageW(window, PROVIDER, CB_SETCURSEL, chosen as usize, 0);
        SendDlgItemMessageW(window, KEY, EM_SETCUEBANNER, 1, wide(tr("Để trống để giữ key cũ", "Leave empty to keep the old key")).as_ptr() as isize);
    }
    show_key_state(window);

    builder.page.set(None);
    builder.button(tr("Lưu", "Save"), BS_DEFPUSHBUTTON as u32, (168, 542, 88, 30), SAVE);
    builder.button(tr("Hủy", "Cancel"), 0, (264, 542, 88, 30), CANCEL);
    show_page(window, 0);
}

/// Makes the window and its controls, not yet shown. The font lives as long as the returned builder's caller keeps it.
fn build(config: &Config, own: &[String], model: &Model) -> Option<Builder> {
    let class = wide("PixelPetNativeSettings");
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let mut info: WNDCLASSW = std::mem::zeroed();
        info.lpfnWndProc = Some(procedure);
        info.hInstance = instance;
        info.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        info.lpszClassName = class.as_ptr();
        info.hIcon = LoadIconW(instance, ICON as *const u16);
        RegisterClassW(&info); // fails harmlessly the second time

        lang::set(config.english);
        let look = Look::new(config.theme.dark());
        LOOK.set(Some(look));
        let dpi = GetDpiForSystem();
        let scaled = |v: i32| (i64::from(v) * i64::from(dpi) / 96) as i32;
        let mut rect = RECT { left: 0, top: 0, right: scaled(WIDTH), bottom: scaled(HEIGHT) };
        AdjustWindowRectExForDpi(&mut rect, style, 0, 0, dpi);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        let mut work = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        let window = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide(tr("Pixel Pet - Cài đặt", "Pixel Pet - Settings")).as_ptr(),
            style,
            (work.left + work.right - width) / 2,
            (work.top + work.bottom - height) / 2,
            width,
            height,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if window.is_null() {
            return None;
        }
        let font = CreateFontW(
            -scaled(12), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, u32::from(DEFAULT_CHARSET), 0, 0,
            u32::from(CLEARTYPE_QUALITY), 0, wide("Segoe UI").as_ptr(),
        );
        let dark = i32::from(look.dark);
        DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), size_of::<i32>() as u32);
        // The title bar takes the small size drawn in the file rather than a shrunken large one.
        let (w, h) = (GetSystemMetricsForDpi(SM_CXSMICON, dpi), GetSystemMetricsForDpi(SM_CYSMICON, dpi));
        let small = LoadImageW(instance, ICON as *const u16, IMAGE_ICON, w, h, LR_SHARED);
        SendMessageW(window, WM_SETICON, ICON_SMALL as usize, small as isize);
        let builder = Builder { window, font: font as isize, dpi, page: Cell::new(None) };
        add_tabs(&builder);
        fill(&builder, config, own, model);
        Some(builder)
    }
}

fn run(saved: Sender<Form>) {
    SAVED.set(Some(saved));
    let Some(builder) = build(&config::load(), &config::own_messages(), &Model::load()) else { return };
    let window = builder.window;
    OPEN.store(window as isize, Ordering::SeqCst);
    unsafe {
        ShowWindow(window, SW_SHOW);
        UpdateWindow(window);
        SetForegroundWindow(window);
        let mut event: MSG = std::mem::zeroed();
        while GetMessageW(&mut event, std::ptr::null_mut(), 0, 0) > 0 {
            // Tab, Enter and Escape work as in a dialog.
            if IsDialogMessageW(window, &event) == 0 {
                TranslateMessage(&event);
                DispatchMessageW(&event);
            }
        }
        DeleteObject(builder.font as _);
        if let Some(look) = LOOK.take() {
            DeleteObject(look.back_brush);
            DeleteObject(look.field_brush);
        }
    }
}

/// Opens the window, or brings the open one forward.
pub fn open(saved: Sender<Form>) {
    match OPEN.compare_exchange(0, -1, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => {
            std::thread::spawn(move || {
                run(saved);
                OPEN.store(0, Ordering::SeqCst);
            });
        }
        Err(window) if window > 0 => unsafe {
            ShowWindow(window as HWND, SW_RESTORE);
            SetForegroundWindow(window as HWND);
        },
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds the real window without showing it and presses save.
    #[test]
    fn saving_hands_back_what_the_window_shows() {
        let (send, receive) = std::sync::mpsc::channel();
        SAVED.set(Some(send));
        let config = Config { name: "Cua".into(), interval: (5, 9), off: 0b101, brain: true, theme: Theme::Dark, ..Config::default() };
        let own = vec!["Một".to_string(), "Hai".to_string()];
        let model = Model { endpoint: PROVIDERS[1].2.into(), model: "m".into(), effort: String::new() };
        let window = build(&config, &own, &model).unwrap().window;
        unsafe { SendMessageW(window, WM_COMMAND, SAVE as usize, 0) };
        let form = receive.try_recv().expect("saved");
        assert!(form.name == "Cua" && form.interval == (5, 9) && form.off == 0b101 && form.brain);
        assert!(form.own == own && form.model == model && form.key.is_none() && !form.forget_key);
        assert!(form.theme == Theme::Dark && !form.english && form.care);
    }

    #[test]
    fn each_page_shows_only_its_own_controls() {
        let window = build(&Config::default(), &[], &Model { endpoint: String::new(), model: String::new(), effort: String::new() }).unwrap().window;
        // The window itself is hidden, so ask for the style rather than what is on screen.
        let shown = |id| unsafe { GetWindowLongPtrW(GetDlgItem(window, id), GWL_STYLE) as u32 & WS_VISIBLE != 0 };
        assert!(shown(NAME) && !shown(ENDPOINT) && shown(SAVE));
        show_page(window, 1);
        assert!(!shown(NAME) && shown(ENDPOINT) && shown(SAVE));
    }

    /// Keeps the window on screen for a few seconds, to look at.
    #[test]
    #[ignore]
    fn show_settings() {
        use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
        // The pet gets this from winit.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let (send, _receive) = std::sync::mpsc::channel();
        open(send);
        std::thread::sleep(std::time::Duration::from_secs(14));
    }
}
