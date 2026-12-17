//! The control centre ("pusat kontrol") that stands in for the taskbar, the game and focus modes,
//! the focus timer, the app time count, and the optional taskbar auto-hide.

use std::collections::HashMap;
use std::path::Path;

use super::*;
use crate::config::Profile;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetCurrentProcessId;

/// The mouse hook that is on while the control centre is open (0 when off).
static OUTSIDE_HOOK: AtomicIsize = AtomicIsize::new(0);

/// Sees every mouse button press on the screen while the control centre is open, and only passes the place on
/// to the island; the click itself always goes on to wherever it was meant to go.
unsafe extern "system" fn outside_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp.0 != 0 {
        let m = wp.0 as u32;
        if m == WM_LBUTTONDOWN || m == WM_RBUTTONDOWN || m == WM_MBUTTONDOWN {
            let info = &*(lp.0 as *const MSLLHOOKSTRUCT);
            let raw = ISLAND.load(Ordering::Relaxed);
            if raw != 0 {
                let _ = PostMessageW(HWND(raw as *mut _), WM_APP_OUTSIDE, WPARAM(info.pt.x as isize as usize), LPARAM(info.pt.y as isize));
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wp, lp)
}
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, RegisterHotKey, SendInput, UnregisterHotKey, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, LASTINPUTINFO, VIRTUAL_KEY,
};

pub const TIMER_DASH: usize = 6;
pub const HOTKEY_DASH: i32 = 1;
const VK_LWIN: u16 = 0x5B;
const VK_MENU: u16 = 0x12;
const GAME_COLOR: u32 = 0xFFFF9F0A;

/// Programs that often run full screen but are not games.
const NOT_GAMES: &[&str] = &[
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "opera_gx.exe", "vivaldi.exe", "arc.exe", "vlc.exe",
    "mpc-hc64.exe", "mpc-hc.exe", "mpc-be64.exe", "mpv.exe", "potplayermini64.exe", "potplayermini.exe", "wmplayer.exe",
    "microsoft.media.player.exe", "video.ui.exe", "powerpnt.exe", "explorer.exe", "zoom.exe", "teams.exe", "ms-teams.exe",
    "obs64.exe", "spotify.exe", "photos.exe", "microsoft.photos.exe", "acrord32.exe", "acrobat.exe",
];

#[derive(Clone, Copy, PartialEq)]
pub enum DHit {
    Start,
    Search,
    Status,
    Bell,
    Clock,
    Profile(Profile),
    App(usize),
    Page,
    System,
    Calendar,
    PomoGo,
    PomoStop,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Work,
    Break,
}

pub struct Pomo {
    pub phase: Phase,
    pub total: Duration,
    pub ends: Instant,
    /// time left, while paused
    pub paused: Option<Duration>,
}

impl Pomo {
    fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
    fn done_part(&self) -> f32 {
        1.0 - (self.left().as_secs_f32() / self.total.as_secs_f32().max(1.0)).clamp(0.0, 1.0)
    }
}

pub struct DashState {
    pub open: bool,
    by_key: bool,
    /// the row of apps is read again once the opening move has finished
    pub(crate) dock_due: bool,
    pub dock: dock::Dock,
    page: usize,
    pub hover_hit: Option<Hit>,
    sampler: sysinfo::Sampler,
    stats: sysinfo::Stats,
    /// the mode in effect now (chosen by hand, or picked from the app in front)
    pub profile: Profile,
    pub fullscreen: bool,
    front_hwnd: isize,
    pub front_exe: String,
    front_name: String,
    names: HashMap<String, String>,
    pub pomo: Option<Pomo>,
    times: Vec<(String, u32)>,
    times_day: String,
    times_dirty: u32,
    pub info_custom: bool,
    hotkey: Option<(u32, u32)>,
    hotkey_ok: bool,
    win11: bool,
    menu_open: bool,
    own_exe: String,
}

impl DashState {
    pub fn new() -> DashState {
        DashState {
            open: false,
            by_key: false,
            dock_due: false,
            dock: dock::Dock::new(),
            page: 0,
            hover_hit: None,
            sampler: sysinfo::Sampler::start(),
            stats: sysinfo::Stats::default(),
            profile: Profile::Normal,
            fullscreen: false,
            front_hwnd: 0,
            front_exe: String::new(),
            front_name: String::new(),
            names: HashMap::new(),
            pomo: None,
            times: Vec::new(),
            times_day: String::new(),
            times_dirty: 0,
            info_custom: false,
            hotkey: None,
            hotkey_ok: false,
            win11: windows_build() >= 22000,
            menu_open: false,
            own_exe: exe_path().to_string_lossy().to_ascii_lowercase(),
        }
    }
}

fn windows_build() -> u32 {
    unsafe {
        let mut buf = [0u16; 32];
        let mut size = (buf.len() * 2) as u32;
        if RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .is_err()
        {
            return 0;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..n]).trim().parse().unwrap_or(0)
    }
}

/// Presses a key combination (all keys down in order, then up in reverse), as if typed.
fn send_keys(keys: &[u16]) {
    let mut v: Vec<INPUT> = Vec::with_capacity(keys.len() * 2);
    let make = |vk: u16, up: bool| {
        let mut flags = KEYBD_EVENT_FLAGS(0);
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        if vk == VK_LWIN {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    };
    for &k in keys {
        v.push(make(k, false));
    }
    for &k in keys.iter().rev() {
        v.push(make(k, true));
    }
    unsafe {
        SendInput(&v, std::mem::size_of::<INPUT>() as i32);
    }
}

// ---------- taskbar auto-hide ----------

const TASKBAR_BACKUP: PCWSTR = w!("TaskbarAsli");

fn tray_state() -> u32 {
    unsafe {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        SHAppBarMessage(ABM_GETSTATE, &mut abd) as u32
    }
}

fn set_tray_state(st: u32) {
    unsafe {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        abd.hWnd = FindWindowW(w!("Shell_TrayWnd"), None).unwrap_or_default();
        abd.lParam = LPARAM(st as isize);
        SHAppBarMessage(ABM_SETSTATE, &mut abd);
    }
}

fn read_backup() -> Option<u32> {
    unsafe {
        let mut v = 0u32;
        let mut size = 4u32;
        RegGetValueW(HKEY_CURRENT_USER, STATE_KEY, TASKBAR_BACKUP, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut size))
            .ok().ok()?;
        Some(v)
    }
}

fn write_backup(v: Option<u32>) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, STATE_KEY, 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            return;
        }
        match v {
            Some(v) => {
                let _ = RegSetValueExW(key, TASKBAR_BACKUP, 0, REG_DWORD, Some(&v.to_le_bytes()));
            }
            None => {
                let _ = RegDeleteValueW(key, TASKBAR_BACKUP);
            }
        }
        let _ = RegCloseKey(key);
    }
}

/// Turns Windows' own "automatically hide the taskbar" on, keeping the earlier setting to put back,
/// or puts the earlier setting back. Safe to call again and again.
pub fn taskbar_autohide(on: bool) {
    if on {
        let now = tray_state();
        if read_backup().is_none() {
            write_backup(Some(now));
        }
        if now & ABS_AUTOHIDE == 0 {
            set_tray_state(now | ABS_AUTOHIDE);
        }
    } else if let Some(orig) = read_backup() {
        set_tray_state(orig);
        write_backup(None);
    }
}

// ---------- small helpers ----------

fn greeting(hour: u16) -> &'static str {
    match hour {
        4..=10 => "Selamat pagi",
        11..=14 => "Selamat siang",
        15..=17 => "Selamat sore",
        _ => "Selamat malam",
    }
}

const DAYS: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];
const MONTHS: [&str; 12] = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];

/// Day of the week (0 = Sunday) for a date.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    ((y + y / 4 - y / 100 + y / 400 + T[(m as usize).clamp(1, 12) - 1] + d as i32).rem_euclid(7)) as u32
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

pub fn fmt_span(secs: u32) -> String {
    let (h, m) = (secs / 3600, (secs / 60) % 60);
    if h > 0 {
        format!("{h}j {m:02}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        "<1m".to_string()
    }
}

fn mmss(d: Duration) -> String {
    let t = d.as_secs_f32().ceil() as u32;
    format!("{}:{:02}", t / 60, t % 60)
}

fn today() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

fn times_path() -> PathBuf {
    exe_path().with_file_name("waktu-aplikasi.txt")
}

fn profile_label(p: Profile) -> &'static str {
    match p {
        Profile::Auto => "Otomatis",
        Profile::Normal => "Biasa",
        Profile::Game => "Game",
        Profile::Focus => "Fokus",
    }
}

impl App {
    // ---------- settings ----------

    /// Called whenever the settings are (re)loaded.
    pub(crate) fn dash_apply_config(&mut self) {
        if self.d.hotkey != self.cfg.dash_hotkey || !self.d.hotkey_ok {
            let before = self.d.hotkey;
            self.register_hotkey();
            if self.cfg.dash_hotkey.is_some() && !self.d.hotkey_ok && before != self.cfg.dash_hotkey {
                self.show_note("Tombol pintas pusat kontrol bentrok", "Sudah dipakai program lain; ganti tombol_pusat");
            }
        }
        taskbar_autohide(self.cfg.hide_taskbar);
        if self.d.times_day.is_empty() {
            self.load_times();
        }
        self.d.front_hwnd = 0;
        self.update_profile();
        if self.d.open {
            self.refresh_dock();
        }
    }

    fn register_hotkey(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_DASH);
        }
        self.d.hotkey = self.cfg.dash_hotkey;
        self.d.hotkey_ok = false;
        if let Some((m, vk)) = self.cfg.dash_hotkey {
            // MOD_NOREPEAT: holding the keys down does not open and close it over and over
            self.d.hotkey_ok = unsafe { RegisterHotKey(self.hwnd, HOTKEY_DASH, HOT_KEY_MODIFIERS(m | 0x4000), vk).is_ok() };
        }
    }

    pub(crate) fn unregister_hotkey(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_DASH);
        }
    }

    /// Changes one line of the settings file and keeps the running copy in step, without a reload.
    fn set_ini(&mut self, keys: &[&str], key: &str, value: &str) {
        let text = config::read_text(&self.cfg_path).unwrap_or_default();
        let new = config::set_key(&text, keys, key, value);
        if std::fs::write(&self.cfg_path, new).is_ok() {
            self.cfg_mtime = file_mtime(&self.cfg_path);
        }
    }

    pub(crate) fn set_profile(&mut self, p: Profile) {
        self.cfg.profile = p;
        self.set_ini(&["mode", "profil"], "mode", p.word());
        self.update_profile();
        self.render();
    }

    pub(crate) fn set_hide_taskbar(&mut self, on: bool) {
        self.cfg.hide_taskbar = on;
        self.set_ini(&["sembunyikan_taskbar", "hide_taskbar"], "sembunyikan_taskbar", if on { "ya" } else { "tidak" });
        taskbar_autohide(on);
    }

    // ---------- open and close ----------

    pub(crate) fn open_dash(&mut self, by_key: bool) {
        if self.mode == Mode::Game || self.d.open || !self.shown {
            return;
        }
        crate::ask::close();
        self.d.open = true;
        self.d.by_key = by_key;
        self.d.page = 0;
        self.d.hover_hit = None;
        // reading the open windows and their icons can take a moment; doing it in the middle of the opening
        // move made the panel stutter, so the row from last time is shown and read again right after the move
        if self.d.dock.items.is_empty() || !self.cfg.animation {
            self.refresh_dock();
        } else {
            self.d.dock_due = true;
        }
        self.d.sampler.want(true);
        self.d.stats = self.d.sampler.get();
        self.player_hover = false;
        self.player_until = None;
        self.info_until = None;
        self.d.info_custom = false;
        self.touch();
        self.update_mode();
        self.outside_hook_sync();
        self.hop();
        if !self.hover {
            // opened from the keyboard: close again if the cursor never comes
            unsafe {
                SetTimer(self.hwnd, TIMER_DASH, if by_key { 6000 } else { 1500 }, None);
            }
        }
    }

    pub(crate) fn close_dash(&mut self) {
        if !self.d.open {
            return;
        }
        self.d.open = false;
        self.d.hover_hit = None;
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_DASH);
        }
        self.update_mode();
        self.outside_hook_sync();
    }

    pub(crate) fn toggle_dash(&mut self) {
        if self.d.open {
            self.close_dash();
        } else {
            self.open_dash(true);
        }
    }

    pub(crate) fn dash_timer(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_DASH);
        }
        if self.d.open && !self.hover && !self.d.menu_open {
            self.close_dash();
        }
    }

    pub(crate) fn refresh_dock(&mut self) {
        let px = (30.0 * self.scale).round() as i32;
        let own = [self.hwnd, self.owner];
        let pins = self.cfg.pinned.clone();
        self.d.dock.refresh(&own, &pins, px);
    }

    /// The mode in effect changed, or the window became the control centre: start or stop what it needs.
    pub(crate) fn after_mode_change(&mut self) {
        let game = self.mode == Mode::Game;
        if game {
            self.set_transparent(true);
        } else if !self.faded {
            self.set_transparent(self.cfg.click_through);
        }
        self.d.sampler.want(game || self.d.open);
        if self.d.open && self.mode != Mode::Dash {
            self.d.open = false;
        }
        self.outside_hook_sync();
    }

    // ---------- a click outside closes it ----------

    /// While the control centre is open, watch mouse clicks anywhere on the screen, so one outside it can close it.
    /// The island never takes the focus, so it is not told on its own when the user clicks somewhere else.
    pub(crate) fn outside_hook_sync(&mut self) {
        let want = self.d.open && self.mode == Mode::Dash && self.shown;
        let have = OUTSIDE_HOOK.load(Ordering::Relaxed);
        unsafe {
            if want && have == 0 {
                let module = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
                if let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(outside_mouse), module, 0) {
                    OUTSIDE_HOOK.store(h.0 as isize, Ordering::Relaxed);
                }
            } else if !want && have != 0 {
                OUTSIDE_HOOK.store(0, Ordering::Relaxed);
                let _ = UnhookWindowsHookEx(HHOOK(have as *mut _));
            }
        }
    }

    /// A button went down at (x, y) on the screen: close the control centre unless that was on it,
    /// on one of the island's own windows (Kapi, a menu, the ask box), or in the middle of a drag.
    pub(crate) fn click_outside(&mut self, x: i32, y: i32) {
        if !self.d.open || self.mode != Mode::Dash || self.d.menu_open || self.dragging || self.press_at.is_some() {
            return;
        }
        let (px, py) = (self.win_x as f32 + self.pill_x(self.cur_w), self.win_y as f32 + self.cur_y);
        let (xf, yf) = (x as f32, y as f32);
        if xf >= px && xf <= px + self.cur_w && yf >= py && yf <= py + self.cur_h {
            return;
        }
        unsafe {
            let under = WindowFromPoint(POINT { x, y });
            if !under.is_invalid() {
                let root = GetAncestor(under, GA_ROOT);
                let mut pid = 0u32;
                GetWindowThreadProcessId(if root.is_invalid() { under } else { root }, Some(&mut pid));
                if pid == GetCurrentProcessId() {
                    return;
                }
            }
        }
        self.close_dash();
    }

    // ---------- the cursor ----------

    pub(crate) fn dash_mouse_move(&mut self, x: f32, y: f32) {
        if !self.tracking {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                self.tracking = TrackMouseEvent(&mut tme).is_ok();
            }
        }
        if !self.hover {
            self.hover = true;
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_DASH);
            }
        }
        self.touch();
        let hit = self.hit_at(x, y);
        if hit != self.d.hover_hit {
            self.d.hover_hit = hit;
            self.render();
        }
    }

    pub(crate) fn dash_mouse_leave(&mut self) {
        self.hover = false;
        if self.d.hover_hit.take().is_some() {
            self.render();
        }
        unsafe {
            SetTimer(self.hwnd, TIMER_DASH, 900, None);
        }
    }

    pub(crate) fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(_, l, t, w, h)| x >= *l && x <= l + w && y >= *t && y <= t + h)
            .map(|h| h.0)
    }

    pub(crate) fn dash_app_at(&self, x: f32, y: f32) -> Option<usize> {
        if self.mode != Mode::Dash {
            return None;
        }
        match self.hit_at(x, y) {
            Some(Hit::Dash(DHit::App(i))) => Some(i),
            _ => None,
        }
    }

    pub(crate) fn dash_click(&mut self, hit: Option<Hit>) {
        let Some(hit) = hit else { return };
        match hit {
            Hit::Mascot => self.open_ask(),
            Hit::Dash(d) => match d {
                DHit::Start => {
                    self.close_dash();
                    send_keys(&[VK_LWIN]);
                }
                DHit::Search => {
                    self.close_dash();
                    send_keys(&[VK_LWIN, b'S' as u16]);
                }
                DHit::Status => {
                    self.close_dash();
                    send_keys(&[VK_LWIN, b'A' as u16]);
                }
                DHit::Bell => {
                    self.close_dash();
                    send_keys(&[VK_LWIN, if self.d.win11 { b'N' } else { b'A' } as u16]);
                }
                DHit::Clock | DHit::Calendar => {
                    self.close_dash();
                    send_keys(&[VK_LWIN, VK_MENU, b'D' as u16]);
                }
                DHit::System => {
                    self.close_dash();
                    dock::launch("taskmgr.exe");
                }
                DHit::Profile(p) => self.set_profile(p),
                DHit::App(i) => {
                    // switch first, while this click still lets the island bring a window forward
                    if let Some(item) = self.d.dock.items.get(i) {
                        dock::activate(item);
                    }
                    self.close_dash();
                }
                DHit::Page => {
                    self.d.page += 1;
                    self.render();
                }
                DHit::PomoGo => self.pomo_toggle(),
                DHit::PomoStop => {
                    self.d.pomo = None;
                    self.render();
                }
            },
            _ => {}
        }
    }

    // ---------- the mode in effect ----------

    pub(crate) fn game_pill_wanted(&self) -> bool {
        self.d.profile == Profile::Game && self.cfg.game_pill && self.d.fullscreen
    }

    /// Looks at the app in front and decides between the usual, game and focus modes.
    pub(crate) fn update_profile(&mut self) {
        if let Some((h, path)) = dock::front_exe() {
            if h.0 as isize != self.d.front_hwnd {
                self.d.front_hwnd = h.0 as isize;
                let lower = path.to_ascii_lowercase();
                if lower == self.d.own_exe {
                    // our own menu: keep what was in front before
                } else {
                    self.d.front_exe = Path::new(&lower).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let name = match self.d.names.get(&lower) {
                        Some(n) => n.clone(),
                        None => {
                            let n = dock::friendly_name(&path);
                            if self.d.names.len() > 200 {
                                self.d.names.clear();
                            }
                            self.d.names.insert(lower, n.clone());
                            n
                        }
                    };
                    self.d.front_name = name;
                }
            }
        }
        self.d.fullscreen = is_fullscreen(self.hwnd);
        let p = if self.cfg.profile != Profile::Auto { self.cfg.profile } else { self.auto_profile() };
        if p != self.d.profile {
            self.d.profile = p;
            if p == Profile::Game {
                self.close_dash();
            }
            self.update_mode();
            self.outfit_sync();
            self.mascot_sync();
            self.render();
        }
    }

    fn auto_profile(&self) -> Profile {
        let exe = self.d.front_exe.as_str();
        if exe.is_empty() {
            return Profile::Normal;
        }
        let listed = |list: &[String]| list.iter().any(|a| a.eq_ignore_ascii_case(exe));
        if listed(&self.cfg.game_apps) {
            return Profile::Game;
        }
        if self.d.fullscreen && !NOT_GAMES.contains(&exe) && !listed(&self.cfg.focus_apps) {
            return Profile::Game;
        }
        if listed(&self.cfg.focus_apps) {
            return Profile::Focus;
        }
        Profile::Normal
    }

    // ---------- once a second ----------

    /// Returns true when the pill should be drawn again.
    pub(crate) fn dash_tick(&mut self) -> bool {
        let mut dirty = false;
        self.update_profile();
        dirty |= self.pomo_tick();
        self.count_time();
        if self.d.open {
            self.refresh_dock();
            self.d.stats = self.d.sampler.get();
            dirty = true;
        } else if self.mode == Mode::Game && self.ticks % 2 == 0 {
            self.d.stats = self.d.sampler.get();
            dirty = true;
        }
        dirty
    }

    // ---------- focus timer ----------

    /// Starts a focus session of `minutes` (used by the "Tanya Kapi" box too).
    pub(crate) fn start_focus(&mut self, minutes: f32) {
        let total = Duration::from_secs_f32(minutes.max(1.0) * 60.0);
        self.d.pomo = Some(Pomo { phase: Phase::Work, total, ends: Instant::now() + total, paused: None });
        self.hop();
        self.render();
    }

    /// True while a focus session runs (not during its break, not while paused).
    pub(crate) fn focusing(&self) -> bool {
        self.d.pomo.as_ref().is_some_and(|p| p.phase == Phase::Work && p.paused.is_none())
    }

    fn pomo_toggle(&mut self) {
        match self.d.pomo.as_mut() {
            None => {
                let total = Duration::from_secs_f32(self.cfg.focus_minutes * 60.0);
                self.d.pomo = Some(Pomo { phase: Phase::Work, total, ends: Instant::now() + total, paused: None });
                self.hop();
            }
            Some(p) => match p.paused {
                Some(left) => {
                    p.ends = Instant::now() + left;
                    p.paused = None;
                }
                None => p.paused = Some(p.left()),
            },
        }
        self.render();
    }

    fn pomo_tick(&mut self) -> bool {
        let Some(p) = self.d.pomo.as_ref() else { return false };
        if p.paused.is_none() && Instant::now() >= p.ends {
            match p.phase {
                Phase::Work => {
                    let focus = (p.total.as_secs_f32() / 60.0).round() as u32;
                    let total = Duration::from_secs_f32(self.cfg.break_minutes * 60.0);
                    self.d.pomo = Some(Pomo { phase: Phase::Break, total, ends: Instant::now() + total, paused: None });
                    let menit = self.cfg.break_minutes.round() as u32;
                    self.kapi_notice_key("fokus_selesai", &[("menit", &menit.to_string()), ("fokus", &focus.to_string())]);
                }
                Phase::Break => {
                    self.d.pomo = None;
                    self.kapi_notice_key("istirahat_selesai", &[]);
                }
            }
        }
        self.mode == Mode::Compact
    }

    /// Shows a short message on the pill for a few seconds (Kapi hops to get attention).
    pub(crate) fn show_note(&mut self, title: &str, detail: &str) {
        self.info_text = (title.to_string(), detail.to_string());
        self.d.info_custom = true;
        self.info_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.info_seconds.max(8.0)));
        self.touch();
        self.hop();
        self.update_mode();
        if self.mode == Mode::Info {
            self.render();
        }
    }

    // ---------- time per app ----------

    fn count_time(&mut self) {
        if !self.cfg.track_app_time || self.d.front_name.is_empty() {
            return;
        }
        // time while nobody touches the laptop does not count
        let idle_ms = unsafe {
            let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            if GetLastInputInfo(&mut li).as_bool() {
                GetTickCount().wrapping_sub(li.dwTime)
            } else {
                0
            }
        };
        let playing_video = self.media_info.active && self.media_info.playing;
        if idle_ms > 60_000 && !playing_video {
            return;
        }
        let day = today();
        if day != self.d.times_day {
            self.d.times.clear();
            self.d.times_day = day;
        }
        let name = self.d.front_name.clone();
        match self.d.times.iter_mut().find(|(n, _)| *n == name) {
            Some((_, s)) => *s += 1,
            None => self.d.times.push((name, 1)),
        }
        self.d.times_dirty += 1;
        if self.d.times_dirty >= 30 {
            self.save_times();
        }
    }

    pub(crate) fn save_times(&mut self) {
        if self.d.times_dirty == 0 || self.d.times_day.is_empty() {
            return;
        }
        self.d.times_dirty = 0;
        let mut list = self.d.times.clone();
        list.sort_by(|a, b| b.1.cmp(&a.1));
        let mut out = format!(
            "# Waktu pemakaian aplikasi hari ini, dicatat oleh Dynamic Island. Hanya disimpan di laptop ini.\r\n# Matikan dengan catat_waktu_aplikasi = tidak. File ini boleh dihapus kapan saja.\r\ntanggal = {}\r\n",
            self.d.times_day
        );
        for (n, s) in list {
            out.push_str(&format!("{}\t{}\r\n", s, n.replace(['\t', '\r', '\n'], " ")));
        }
        let _ = std::fs::write(times_path(), out);
    }

    fn load_times(&mut self) {
        let day = today();
        self.d.times_day = day.clone();
        let Ok(text) = std::fs::read_to_string(times_path()) else { return };
        let mut same_day = false;
        for line in text.lines() {
            let l = line.trim();
            if let Some(d) = l.strip_prefix("tanggal") {
                same_day = d.trim_start_matches([' ', '=']).trim() == day;
                continue;
            }
            if !same_day || l.starts_with('#') {
                continue;
            }
            if let Some((s, n)) = l.split_once('\t') {
                if let Ok(secs) = s.trim().parse::<u32>() {
                    self.d.times.push((n.trim().to_string(), secs));
                }
            }
        }
    }

    fn top_apps(&self, n: usize) -> Vec<(String, u32)> {
        let mut v = self.d.times.clone();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v.truncate(n);
        v
    }

    // ---------- pinning ----------

    pub(crate) fn toggle_pin(&mut self, key: &str) {
        let Some(item) = self.d.dock.items.iter().find(|i| i.key == key) else { return };
        if !item.can_pin() {
            return;
        }
        let path = item.path.clone();
        let mut pins = self.cfg.pinned.clone();
        if item.pinned {
            let k = key.to_ascii_lowercase();
            pins.retain(|p| !p.eq_ignore_ascii_case(&path) && p.to_ascii_lowercase() != k);
        } else {
            pins.push(path);
        }
        self.cfg.pinned = pins.clone();
        self.set_ini(&["sematkan", "pinned"], "sematkan", &pins.join("; "));
        self.refresh_dock();
        self.render();
    }

    // ---------- drawing ----------

    /// What the small pill shows in place of the clock: the focus timer while it runs.
    pub(crate) fn compact_clock(&self) -> (String, u32) {
        match self.d.pomo.as_ref() {
            Some(p) => {
                let col = if p.paused.is_some() {
                    gfx::with_alpha(self.ink, 0.6)
                } else if p.phase == Phase::Work {
                    self.cfg.accent_color
                } else {
                    self.cfg.charging_color
                };
                (mmss(p.left()), col)
            }
            None => (self.clock.clone(), self.ink),
        }
    }

    /// A small mark before the clock: the focus timer's ring, or a dot for game and focus mode. Returns its width.
    pub(crate) fn compact_lead(&self, p: &gfx::Painter, x: f32, y: f32, h: f32) -> f32 {
        let s = self.scale;
        let cy = y + h / 2.0;
        if let Some(po) = self.d.pomo.as_ref() {
            let d = h * 0.46;
            let col = if po.phase == Phase::Work { self.cfg.accent_color } else { self.cfg.charging_color };
            let lw = (1.8 * s).max(1.5);
            p.arc(x, cy - d / 2.0, d, d, 0.0, 360.0, gfx::with_alpha(self.ink, 0.18), lw);
            let sweep = 360.0 * po.done_part();
            if sweep > 0.5 {
                p.arc(x, cy - d / 2.0, d, d, -90.0, sweep, col, lw);
            }
            return d + 6.0 * s;
        }
        let col = match self.d.profile {
            Profile::Game => GAME_COLOR,
            Profile::Focus => self.cfg.accent_color,
            _ => return 0.0,
        };
        let d = 6.0 * s;
        p.fill_ellipse(x, cy - d / 2.0, d, d, col);
        d + 5.0 * s
    }

    /// The tiny pill shown over a full-screen game: clock, CPU and graphics load. Clicks pass through it.
    pub(crate) fn draw_game(&self, p: &gfx::Painter, fonts: &gfx::Fonts, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let cy = y + h / 2.0;
        let pad = h * 0.45;
        let d = 6.0 * s;
        p.fill_ellipse(x + pad, cy - d / 2.0, d, d, GAME_COLOR);
        let left = x + pad + d + 6.0 * s;
        if let Some(t) = self.game_say() {
            // a reminder while gaming: the words replace the numbers for a moment
            p.text(t, fonts.small, fonts.near, left, y, x + w - pad - left, h, self.ink);
            return;
        }
        let st = &self.d.stats;
        let pct = |v: Option<f32>| v.map(|v| format!("{:.0}%", v)).unwrap_or_else(|| "–".into());
        let right = format!("CPU {}   GPU {}", pct(st.cpu), pct(st.gpu));
        let rw = p.measure(&right, fonts.small, fonts.far) + 1.0;
        p.text(&right, fonts.small, fonts.far, x + w - pad - rw, y, rw, h, gfx::with_alpha(self.ink, 0.8));
        p.text(&self.clock, fonts.clock, fonts.near, left, y, x + w - pad - rw - left, h, self.ink);
    }

    pub(crate) fn hovered(&self, h: Hit) -> bool {
        self.d.hover_hit == Some(h)
    }

    fn sub_line(&self, date: &str) -> String {
        let Some(h) = self.d.hover_hit else { return date.to_string() };
        match h {
            Hit::Dash(DHit::App(i)) => match self.d.dock.items.get(i) {
                Some(it) => match it.windows.first() {
                    Some((_, t)) if !t.is_empty() && *t != it.name => {
                        let more = if it.windows.len() > 1 { format!("  ({} jendela)", it.windows.len()) } else { String::new() };
                        format!("{} \u{00B7} {}{}", it.name, t, more)
                    }
                    _ if it.running() => it.name.clone(),
                    _ => format!("{} \u{00B7} klik untuk membuka", it.name),
                },
                None => date.to_string(),
            },
            Hit::Dash(DHit::Start) => "Menu Start".into(),
            Hit::Dash(DHit::Search) => "Cari aplikasi, file, pengaturan dan web".into(),
            Hit::Dash(DHit::Status) => "Wi-Fi, suara, baterai dan pengaturan cepat".into(),
            Hit::Dash(DHit::Bell) => "Notifikasi".into(),
            Hit::Dash(DHit::Clock) | Hit::Dash(DHit::Calendar) => "Buka kalender Windows".into(),
            Hit::Dash(DHit::System) => "Buka Task Manager".into(),
            Hit::Dash(DHit::Page) => "Aplikasi lainnya".into(),
            Hit::Dash(DHit::Profile(p)) => match p {
                Profile::Auto => format!("Otomatis: sekarang mode {}", profile_label(self.d.profile).to_lowercase()),
                Profile::Normal => "Mode biasa: semua fitur seperti biasa".into(),
                Profile::Game => "Mode game: tanpa gangguan, pil mini di atas game".into(),
                Profile::Focus => "Mode fokus: tanpa gangguan, timer fokus di pil".into(),
            },
            Hit::Mascot => "Tanya Kapi: jadwal, catatan, buka file".into(),
            _ => date.to_string(),
        }
    }

    pub(crate) fn draw_dash(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let ink = self.ink;
        let acc = self.cfg.accent_color;
        let muted = gfx::with_alpha(ink, 0.58);
        let panel = gfx::with_alpha(ink, 0.065);
        let panel_hi = gfx::with_alpha(ink, 0.13);
        let pad = 16.0 * s;
        let x0 = x + pad;
        let x1 = x + w - pad;
        let iw = x1 - x0;
        let t = unsafe { GetLocalTime() };

        // ---- row 1: Kapi, greeting and date, status, notifications, clock
        let r1y = y + 14.0 * s;
        let r1h = 36.0 * s;
        let ks = 42.0 * s;
        self.draw_kapi(p, x0 - 4.0 * s, r1y - 4.0 * s, ks);
        hits.push((Hit::Mascot, x0 - 4.0 * s, r1y - 4.0 * s, ks * 0.9, ks));
        let gx = x0 + 44.0 * s;
        let date = format!(
            "{}, {} {} {}",
            DAYS[(t.wDayOfWeek as usize).min(6)],
            t.wDay,
            MONTHS[(t.wMonth as usize).clamp(1, 12) - 1],
            t.wYear
        );
        // the next item of today's schedule, if any
        let date = match self.kapi_next_label() {
            Some(next) => format!("{date}  \u{00B7}  Berikutnya {next}"),
            None => date,
        };
        let cw = p.measure(&self.clock, fonts.huge, fonts.far) + 2.0 * s;
        let clock_x = x1 - cw;
        p.text(&self.clock, fonts.huge, fonts.far, clock_x, r1y - 2.0 * s, cw, r1h + 4.0 * s, ink);
        hits.push((Hit::Dash(DHit::Clock), clock_x, r1y, cw, r1h));

        let bd = 30.0 * s;
        let bx = clock_x - 12.0 * s - bd;
        let by = r1y + (r1h - bd) / 2.0;
        let bell_hover = self.hovered(Hit::Dash(DHit::Bell));
        p.fill_round(bx, by, bd, bd, bd / 2.0, if bell_hover { panel_hi } else { panel });
        self.icon_bell(p, bx + bd / 2.0, by + bd / 2.0, bd * 0.5, ink);
        hits.push((Hit::Dash(DHit::Bell), bx, by, bd, bd));

        // status capsule: Wi-Fi, sound, battery
        let ch = 30.0 * s;
        let batt_w = if self.battery.is_some() { self.battery_width(p, fonts, ch) } else { 0.0 };
        let icon = 16.0 * s;
        let cap_w = 14.0 * s + icon + 10.0 * s + icon + if batt_w > 0.0 { 10.0 * s + batt_w } else { 0.0 } + 14.0 * s;
        let cap_x = bx - 8.0 * s - cap_w;
        let st_hover = self.hovered(Hit::Dash(DHit::Status));
        p.fill_round(cap_x, by, cap_w, ch, ch / 2.0, if st_hover { panel_hi } else { panel });
        let mut ix = cap_x + 14.0 * s;
        let cy = by + ch / 2.0;
        self.icon_wifi(p, ix, cy, icon, ink);
        ix += icon + 10.0 * s;
        self.icon_speaker(p, ix, cy, icon, ink);
        if batt_w > 0.0 {
            self.draw_battery(p, fonts, cap_x + cap_w - 14.0 * s, cy, ch);
        }
        hits.push((Hit::Dash(DHit::Status), cap_x, by, cap_w, ch));

        let text_w = (cap_x - 10.0 * s - gx).max(40.0 * s);
        p.text(greeting(t.wHour), fonts.title, fonts.near, gx, r1y, text_w, 19.0 * s, ink);
        p.text(&self.sub_line(&date), fonts.small, fonts.near, gx, r1y + 19.0 * s, text_w, 16.0 * s, muted);

        // ---- row 2: Start, search, modes
        let r2y = r1y + r1h + 10.0 * s;
        let r2h = 32.0 * s;
        let start_hover = self.hovered(Hit::Dash(DHit::Start));
        p.fill_round(x0, r2y, r2h, r2h, 10.0 * s, if start_hover { panel_hi } else { panel });
        let q = r2h * 0.17;
        let gap = r2h * 0.07;
        let gx0 = x0 + (r2h - q * 2.0 - gap) / 2.0;
        let gy0 = r2y + (r2h - q * 2.0 - gap) / 2.0;
        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            p.fill_round(gx0 + i * (q + gap), gy0 + j * (q + gap), q, q, q * 0.3, acc);
        }
        hits.push((Hit::Dash(DHit::Start), x0, r2y, r2h, r2h));

        let profiles = [Profile::Auto, Profile::Normal, Profile::Game, Profile::Focus];
        let seg_pad = 14.0 * s;
        let seg_ws: Vec<f32> = profiles.iter().map(|pr| p.measure(profile_label(*pr), fonts.small, fonts.center) + seg_pad * 2.0).collect();
        let seg_total: f32 = seg_ws.iter().sum::<f32>() + 6.0 * s;
        let seg_x = x1 - seg_total;
        p.fill_round(seg_x, r2y, seg_total, r2h, r2h / 2.0, panel);
        let mut sx = seg_x + 3.0 * s;
        for (i, pr) in profiles.iter().enumerate() {
            let sw = seg_ws[i];
            let chosen = self.cfg.profile == *pr;
            let detected = self.cfg.profile == Profile::Auto && *pr != Profile::Auto && self.d.profile == *pr;
            let hov = self.hovered(Hit::Dash(DHit::Profile(*pr)));
            let (sy, sh) = (r2y + 3.0 * s, r2h - 6.0 * s);
            if chosen {
                p.fill_round(sx, sy, sw, sh, sh / 2.0, acc);
            } else if hov {
                p.fill_round(sx, sy, sw, sh, sh / 2.0, panel_hi);
            }
            if detected {
                let col = if *pr == Profile::Game { GAME_COLOR } else { acc };
                p.stroke_round(sx + 0.5, sy + 0.5, sw - 1.0, sh - 1.0, sh / 2.0, gfx::with_alpha(col, 0.85), (1.2 * s).max(1.0));
            }
            let col = if chosen { 0xFFFFFFFF } else { gfx::with_alpha(ink, 0.82) };
            p.text(profile_label(*pr), fonts.small, fonts.center, sx, r2y, sw, r2h, col);
            hits.push((Hit::Dash(DHit::Profile(*pr)), sx, r2y, sw, r2h));
            sx += sw;
        }

        let srch_x = x0 + r2h + 8.0 * s;
        let srch_w = (seg_x - 10.0 * s - srch_x).max(60.0 * s);
        let sr_hover = self.hovered(Hit::Dash(DHit::Search));
        p.fill_round(srch_x, r2y, srch_w, r2h, r2h / 2.0, if sr_hover { panel_hi } else { panel });
        let mg = 12.0 * s;
        let mx = srch_x + 12.0 * s;
        let my = r2y + (r2h - mg) / 2.0;
        let lw = (1.6 * s).max(1.2);
        p.arc(mx, my, mg * 0.78, mg * 0.78, 0.0, 360.0, muted, lw);
        p.line(mx + mg * 0.66, my + mg * 0.66, mx + mg, my + mg, muted, lw);
        p.text("Cari aplikasi, file, atau web", fonts.small, fonts.near, mx + mg + 8.0 * s, r2y, srch_w - mg - 28.0 * s, r2h, muted);
        hits.push((Hit::Dash(DHit::Search), srch_x, r2y, srch_w, r2h));

        // ---- row 3: apps
        let r3y = r2y + r2h + 12.0 * s;
        let r3h = 56.0 * s;
        p.fill_round(x0, r3y, iw, r3h, 18.0 * s, panel);
        self.draw_apps(p, fonts, hits, x0, r3y, iw, r3h);

        // ---- row 4: system, calendar, focus
        let r4y = r3y + r3h + 12.0 * s;
        let r4h = (y + h - pad - r4y).max(60.0 * s);
        let tg = 10.0 * s;
        let tw = (iw - tg * 2.0) / 3.0;
        for (k, which) in [DHit::System, DHit::Calendar, DHit::PomoGo].into_iter().enumerate() {
            let tx = x0 + k as f32 * (tw + tg);
            let hov = which != DHit::PomoGo && self.hovered(Hit::Dash(which));
            p.fill_round(tx, r4y, tw, r4h, 16.0 * s, if hov { panel_hi } else { panel });
            match which {
                DHit::System => {
                    hits.push((Hit::Dash(DHit::System), tx, r4y, tw, r4h));
                    self.draw_system(p, fonts, tx, r4y, tw, r4h);
                }
                DHit::Calendar => {
                    hits.push((Hit::Dash(DHit::Calendar), tx, r4y, tw, r4h));
                    self.draw_calendar(p, fonts, tx, r4y, tw, r4h);
                }
                _ => self.draw_focus(p, fonts, hits, tx, r4y, tw, r4h),
            }
        }
    }

    fn draw_apps(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let ink = self.ink;
        let items = &self.d.dock.items;
        if items.is_empty() {
            p.text(
                "Belum ada aplikasi yang terbuka. Klik kanan ikon untuk menyematkan.",
                fonts.small,
                fonts.center,
                x,
                y,
                w,
                h,
                gfx::with_alpha(ink, 0.55),
            );
            return;
        }
        let slot = 50.0 * s;
        let fit = (((w - 12.0 * s) / slot).floor() as usize).max(2);
        let (per_page, pages) = if items.len() > fit {
            let per = fit - 1;
            (per, items.len().div_ceil(per))
        } else {
            (items.len(), 1)
        };
        let page = self.d.page % pages;
        let first = page * per_page;
        let shown: Vec<usize> = (first..(first + per_page).min(items.len())).collect();
        let slots = shown.len() + if pages > 1 { 1 } else { 0 };
        let total = slots as f32 * slot;
        let mut sx = x + (w - total) / 2.0;
        let icon = (30.0 * s).round();
        let mut last_pinned: Option<bool> = None;
        for i in shown {
            let it = &items[i];
            if last_pinned == Some(true) && !it.pinned {
                p.fill_round(sx - 0.5 * s, y + h * 0.28, (1.0 * s).max(1.0), h * 0.44, 0.5 * s, gfx::with_alpha(ink, 0.18));
            }
            last_pinned = Some(it.pinned);
            let front = self.d.dock.front.as_deref() == Some(it.key.as_str());
            let hov = self.hovered(Hit::Dash(DHit::App(i)));
            if hov || front {
                p.fill_round(sx + 3.0 * s, y + 4.0 * s, slot - 6.0 * s, h - 8.0 * s, 12.0 * s, gfx::with_alpha(ink, if hov { 0.13 } else { 0.07 }));
            }
            let ix = sx + (slot - icon) / 2.0;
            let iy = y + 8.0 * s;
            match self.d.dock.icon(&it.key) {
                Some(img) => p.image(img, ix, iy, icon, icon),
                None => {
                    p.fill_round(ix, iy, icon, icon, icon * 0.28, gfx::with_alpha(self.cfg.accent_color, 0.85));
                    let letter: String = it.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                    p.text(&letter, fonts.title, fonts.center, ix, iy, icon, icon, 0xFFFFFFFF);
                }
            }
            if it.running() {
                let dw = if front { 14.0 * s } else if it.windows.len() > 1 { 9.0 * s } else { 5.0 * s };
                let dh = (3.0 * s).max(2.0);
                let col = if front { self.cfg.accent_color } else { gfx::with_alpha(ink, 0.5) };
                p.fill_round(sx + (slot - dw) / 2.0, y + h - 9.0 * s, dw, dh, dh / 2.0, col);
            }
            hits.push((Hit::Dash(DHit::App(i)), sx, y, slot, h));
            sx += slot;
        }
        if pages > 1 {
            let hov = self.hovered(Hit::Dash(DHit::Page));
            let d = 30.0 * s;
            let (bx, by) = (sx + (slot - d) / 2.0, y + (h - d) / 2.0 - 3.0 * s);
            p.fill_round(bx, by, d, d, d / 2.0, gfx::with_alpha(ink, if hov { 0.16 } else { 0.09 }));
            p.text("\u{203A}", fonts.big, fonts.center, bx, by - 1.0 * s, d, d, ink);
            p.text(&format!("{}/{}", page + 1, pages), fonts.tiny, fonts.center, sx, y + h - 15.0 * s, slot, 12.0 * s, gfx::with_alpha(ink, 0.55));
            hits.push((Hit::Dash(DHit::Page), sx, y, slot, h));
        }
    }

    fn tile_title(&self, p: &gfx::Painter, fonts: &gfx::Fonts, text: &str, x: f32, y: f32, w: f32) {
        let s = self.scale;
        p.text(text, fonts.tiny, fonts.near, x + 12.0 * s, y + 7.0 * s, w - 24.0 * s, 14.0 * s, gfx::with_alpha(self.ink, 0.55));
    }

    fn draw_system(&self, p: &gfx::Painter, fonts: &gfx::Fonts, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let ink = self.ink;
        self.tile_title(p, fonts, "Sistem", x, y, w);
        let st = &self.d.stats;
        let rows = [("CPU", st.cpu), ("RAM", st.ram), ("GPU", st.gpu)];
        let rh = 19.0 * s;
        let top = y + 25.0 * s;
        let lx = x + 12.0 * s;
        let bar_x = x + 46.0 * s;
        let val_w = 36.0 * s;
        let bar_w = (x + w - 12.0 * s - val_w - 6.0 * s - bar_x).max(20.0 * s);
        let bh = (5.0 * s).max(3.0);
        for (k, (label, v)) in rows.iter().enumerate() {
            let ry = top + k as f32 * rh;
            p.text(label, fonts.tiny, fonts.near, lx, ry, 34.0 * s, rh, gfx::with_alpha(ink, 0.7));
            let by = ry + (rh - bh) / 2.0;
            p.fill_round(bar_x, by, bar_w, bh, bh / 2.0, gfx::with_alpha(ink, 0.12));
            let val = match v {
                Some(v) => {
                    let col = if *v >= 85.0 { self.cfg.battery_low_color } else { self.cfg.accent_color };
                    p.fill_round(bar_x, by, (bar_w * v / 100.0).max(bh), bh, bh / 2.0, col);
                    format!("{:.0}%", v)
                }
                None => if st.ready || k == 2 { "–".to_string() } else { "…".to_string() },
            };
            p.text(&val, fonts.small, fonts.far, x + w - 12.0 * s - val_w, ry, val_w, rh, ink);
        }
        // Wi-Fi at the bottom
        let wy = y + h - 26.0 * s;
        let ic = 13.0 * s;
        self.icon_wifi(p, lx, wy + 9.0 * s, ic, gfx::with_alpha(ink, 0.8));
        let line = match &st.wifi {
            Some((name, q)) => format!("{}  \u{00B7}  {}%", if name.is_empty() { "Wi-Fi" } else { name }, q),
            None if st.ready => "Wi-Fi tidak tersambung".to_string(),
            None => "Wi-Fi …".to_string(),
        };
        p.text(&line, fonts.tiny, fonts.near, lx + ic + 7.0 * s, wy, w - 31.0 * s - ic, 18.0 * s, gfx::with_alpha(ink, 0.75));
        if let Some((used, total)) = st.ram_gb {
            let t = format!("{:.1}/{:.0} GB", used, total).replace('.', ",");
            p.text(&t, fonts.tiny, fonts.far, x + 12.0 * s, top + 3.0 * rh - 2.0 * s, w - 24.0 * s, 14.0 * s, gfx::with_alpha(ink, 0.45));
        }
    }

    fn draw_calendar(&self, p: &gfx::Painter, fonts: &gfx::Fonts, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let ink = self.ink;
        let t = unsafe { GetLocalTime() };
        let (yr, mo, today) = (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
        self.tile_title(p, fonts, &format!("{} {}", MONTHS[(mo as usize).clamp(1, 12) - 1], yr), x, y, w);
        let first = (weekday(yr, mo, 1) + 6) % 7; // Monday first
        let days = days_in_month(yr, mo);
        let rows = (first + days).div_ceil(7);
        let gx = x + 8.0 * s;
        let gw = w - 16.0 * s;
        let cw = gw / 7.0;
        let hy = y + 23.0 * s;
        let hh = 13.0 * s;
        let sunday = gfx::with_alpha(self.cfg.battery_low_color, 0.9);
        for (i, l) in ["S", "S", "R", "K", "J", "S", "M"].iter().enumerate() {
            let col = if i == 6 { sunday } else { gfx::with_alpha(ink, 0.5) };
            p.text(l, fonts.tiny, fonts.center, gx + i as f32 * cw, hy, cw, hh, col);
        }
        let gy = hy + hh + 2.0 * s;
        let rh = ((y + h - 8.0 * s - gy) / rows as f32).max(8.0 * s);
        for d in 1..=days {
            let idx = first + d - 1;
            let (c, r) = ((idx % 7) as f32, (idx / 7) as f32);
            let cx = gx + c * cw;
            let cy = gy + r * rh;
            let txt = d.to_string();
            let mut col = if idx % 7 == 6 { sunday } else { gfx::with_alpha(ink, 0.88) };
            if d == today {
                let dd = cw.min(rh) * 0.98;
                p.fill_ellipse(cx + (cw - dd) / 2.0, cy + (rh - dd) / 2.0, dd, dd, self.cfg.accent_color);
                col = 0xFFFFFFFF;
            }
            p.text(&txt, fonts.tiny, fonts.center, cx, cy, cw, rh, col);
        }
    }

    fn draw_focus(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let ink = self.ink;
        let acc = self.cfg.accent_color;
        let title = match self.d.profile {
            Profile::Focus => "Fokus  \u{00B7}  mode fokus aktif",
            Profile::Game => "Fokus  \u{00B7}  mode game aktif",
            _ => "Fokus",
        };
        self.tile_title(p, fonts, title, x, y, w);
        let d = (h - 26.0 * s - 40.0 * s).clamp(36.0 * s, 58.0 * s);
        let rx = x + 12.0 * s;
        let ry = y + 25.0 * s;
        let lw = (4.0 * s).max(2.5);
        let ring = lw / 2.0;
        p.arc(rx + ring, ry + ring, d - lw, d - lw, 0.0, 360.0, gfx::with_alpha(ink, 0.12), lw);
        let (time, phase, col, running, paused) = match self.d.pomo.as_ref() {
            Some(po) => {
                let col = if po.phase == Phase::Work { acc } else { self.cfg.charging_color };
                let sweep = 360.0 * po.done_part();
                if sweep > 0.5 {
                    p.arc(rx + ring, ry + ring, d - lw, d - lw, -90.0, sweep, col, lw);
                }
                let label = match (po.phase, po.paused.is_some()) {
                    (_, true) => "Dijeda",
                    (Phase::Work, false) => "Sedang fokus",
                    (Phase::Break, false) => "Istirahat",
                };
                (mmss(po.left()), label, col, true, po.paused.is_some())
            }
            None => (format!("{}:00", self.cfg.focus_minutes.round() as u32), "Siap fokus", acc, false, false),
        };
        p.text(&time, fonts.small, fonts.center, rx, ry, d, d, ink);
        let bx = rx + d + 10.0 * s;
        let bw_all = x + w - 12.0 * s - bx;
        p.text(phase, fonts.small, fonts.near, bx, ry, bw_all, 16.0 * s, gfx::with_alpha(ink, 0.85));
        let bh = 22.0 * s;
        let by = ry + d - bh;
        let go_label = if !running { "Mulai" } else if paused { "Lanjut" } else { "Jeda" };
        let go_w = if running { (bw_all - 6.0 * s) * 0.55 } else { bw_all.min(80.0 * s) };
        let hov = self.hovered(Hit::Dash(DHit::PomoGo));
        p.fill_round(bx, by, go_w, bh, bh / 2.0, if hov { gfx::lighten(col, 0.12) } else { col });
        p.text(go_label, fonts.tiny, fonts.center, bx, by, go_w, bh, 0xFFFFFFFF);
        hits.push((Hit::Dash(DHit::PomoGo), bx, by, go_w, bh));
        if running {
            let sx = bx + go_w + 6.0 * s;
            let sw = bw_all - go_w - 6.0 * s;
            let hov = self.hovered(Hit::Dash(DHit::PomoStop));
            p.fill_round(sx, by, sw, bh, bh / 2.0, gfx::with_alpha(ink, if hov { 0.18 } else { 0.11 }));
            p.text("Stop", fonts.tiny, fonts.center, sx, by, sw, bh, ink);
            hits.push((Hit::Dash(DHit::PomoStop), sx, by, sw, bh));
        }
        // time per app today
        let ly = ry + d + 6.0 * s;
        let lh = 14.0 * s;
        let room = ((y + h - 6.0 * s - ly) / lh).floor().max(0.0) as usize;
        if room == 0 {
            return;
        }
        if !self.cfg.track_app_time {
            p.text("Catat waktu aplikasi: mati", fonts.tiny, fonts.near, rx, ly, w - 24.0 * s, lh, gfx::with_alpha(ink, 0.5));
            return;
        }
        let top = self.top_apps(room.min(2));
        if top.is_empty() {
            p.text("Waktu aplikasi hari ini muncul di sini", fonts.tiny, fonts.near, rx, ly, w - 24.0 * s, lh, gfx::with_alpha(ink, 0.5));
        }
        for (k, (name, secs)) in top.iter().enumerate() {
            let yy = ly + k as f32 * lh;
            let span = fmt_span(*secs);
            let sw = p.measure(&span, fonts.tiny, fonts.far) + 1.0;
            p.text(&span, fonts.tiny, fonts.far, x + w - 12.0 * s - sw, yy, sw, lh, gfx::with_alpha(ink, 0.7));
            p.text(name, fonts.tiny, fonts.near, rx, yy, w - 30.0 * s - sw, lh, gfx::with_alpha(ink, 0.85));
        }
    }

    // ---------- little drawn icons ----------

    fn icon_wifi(&self, p: &gfx::Painter, x: f32, cy: f32, size: f32, col: u32) {
        let lw = (size * 0.11).max(1.2);
        let cx = x + size / 2.0;
        let base = cy + size * 0.32;
        let st = &self.d.stats;
        let (on, q) = match &st.wifi {
            Some((_, q)) => (true, *q),
            None => (false, 0),
        };
        let bars = if on { 1 + (q >= 34) as u32 + (q >= 67) as u32 } else { 0 };
        for k in 0..3u32 {
            let r = size * (0.28 + 0.24 * k as f32);
            let a = if k < bars { 1.0 } else { 0.28 };
            p.arc(cx - r, base - r, r * 2.0, r * 2.0, 225.0, 90.0, gfx::with_alpha(col, a), lw);
        }
        let d = size * 0.16;
        p.fill_ellipse(cx - d / 2.0, base - d / 2.0, d, d, gfx::with_alpha(col, if on { 1.0 } else { 0.3 }));
        if !on && st.ready {
            p.line(x + size * 0.15, cy + size * 0.38, x + size * 0.85, cy - size * 0.32, col, lw);
        }
    }

    fn icon_speaker(&self, p: &gfx::Painter, x: f32, cy: f32, size: f32, col: u32) {
        let u = size / 16.0;
        p.fill_polygon(
            &[
                (x + 1.0 * u, cy - 3.0 * u),
                (x + 4.5 * u, cy - 3.0 * u),
                (x + 8.5 * u, cy - 6.5 * u),
                (x + 8.5 * u, cy + 6.5 * u),
                (x + 4.5 * u, cy + 3.0 * u),
                (x + 1.0 * u, cy + 3.0 * u),
            ],
            col,
        );
        let lw = (1.5 * u).max(1.1);
        let (level, muted) = self.vol_last.unwrap_or((0.5, false));
        if muted {
            p.line(x + 11.0 * u, cy - 3.0 * u, x + 15.0 * u, cy + 3.0 * u, col, lw);
            p.line(x + 15.0 * u, cy - 3.0 * u, x + 11.0 * u, cy + 3.0 * u, col, lw);
            return;
        }
        let waves = if level <= 0.01 { 0 } else if level < 0.34 { 1 } else if level < 0.67 { 2 } else { 3 };
        for k in 0..3 {
            let r = (3.0 + 2.6 * k as f32) * u;
            let a = if k < waves { 1.0 } else { 0.25 };
            p.arc(x + 8.5 * u - r, cy - r, r * 2.0, r * 2.0, -45.0, 90.0, gfx::with_alpha(col, a), lw);
        }
    }

    fn icon_bell(&self, p: &gfx::Painter, cx: f32, cy: f32, size: f32, col: u32) {
        let u = size / 16.0;
        p.fill_polygon(
            &[
                (cx - 5.0 * u, cy + 4.0 * u),
                (cx - 5.0 * u, cy - 1.0 * u),
                (cx - 3.8 * u, cy - 4.8 * u),
                (cx - 1.5 * u, cy - 6.6 * u),
                (cx + 1.5 * u, cy - 6.6 * u),
                (cx + 3.8 * u, cy - 4.8 * u),
                (cx + 5.0 * u, cy - 1.0 * u),
                (cx + 5.0 * u, cy + 4.0 * u),
                (cx + 6.5 * u, cy + 5.5 * u),
                (cx - 6.5 * u, cy + 5.5 * u),
            ],
            col,
        );
        p.fill_ellipse(cx - 1.8 * u, cy + 6.2 * u, 3.6 * u, 2.6 * u, col);
    }
}

/// Right-click menu on an app button in the control centre.
pub fn app_menu(index: usize) {
    let info = with_app(|a| {
        a.d.menu_open = true;
        a.d.dock.items.get(index).map(|it| (a.owner, it.key.clone(), it.path.clone(), it.pinned, it.can_pin(), it.windows.len()))
    })
    .flatten();
    let Some((owner, key, path, pinned, can_pin, open)) = info else {
        with_app(|a| a.d.menu_open = false);
        return;
    };
    const PIN: usize = 201;
    const NEW: usize = 202;
    const CLOSE: usize = 203;
    let cmd = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            with_app(|a| a.d.menu_open = false);
            return;
        };
        let pin_text = if pinned { w!("Lepas dari pusat kontrol") } else { w!("Sematkan ke pusat kontrol") };
        let _ = AppendMenuW(menu, MF_STRING | if can_pin { MF_ENABLED } else { MF_GRAYED }, PIN, pin_text);
        if can_pin {
            let _ = AppendMenuW(menu, MF_STRING, NEW, w!("Buka jendela baru"));
        }
        if open > 0 {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let close_text = gfx::wide(&if open > 1 { format!("Tutup semua jendela ({open})") } else { "Tutup jendela".to_string() });
            let _ = AppendMenuW(menu, MF_STRING, CLOSE, PCWSTR(close_text.as_ptr()));
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, owner, None);
        let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        cmd.0 as usize
    };
    with_app(|a| {
        a.d.menu_open = false;
        match cmd {
            PIN => a.toggle_pin(&key),
            NEW => dock::launch(&path),
            CLOSE => {
                if let Some(it) = a.d.dock.items.iter().find(|i| i.key == key) {
                    dock::close_all(it);
                }
                a.close_dash();
            }
            _ => {}
        }
        if !a.hover && a.d.open {
            unsafe {
                SetTimer(a.hwnd, TIMER_DASH, 900, None);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_math() {
        assert_eq!(weekday(2026, 12, 16), 3); // Wednesday
        assert_eq!(weekday(2024, 2, 29), 4); // Thursday
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(fmt_span(3725), "1j 02m");
        assert_eq!(fmt_span(59), "<1m");
    }
}
