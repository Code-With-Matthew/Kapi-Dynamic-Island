//! Kapi as a small assistant: a speech bubble on the island, short comments on what happens,
//! reminders from jadwal.txt, quick notes in catatan.txt, and the "Tanya Kapi" box for typed commands.
//! It all runs on this laptop with fixed rules (brain.rs); nothing is sent anywhere.

use super::*;
use crate::ask;
use crate::brain::{self, Cmd, Entry, MediaAct, Mood, Repeat, Stamp, VolAct};
use crate::listen::{self, Heard};
use windows::Win32::System::Shutdown::LockWorkStation;
use crate::mascot::{Face, Outfit};
use crate::voice;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, LASTINPUTINFO};
use windows::Win32::System::SystemInformation::GetTickCount;

pub const HOTKEY_KAPI: i32 = 2;
pub const HOTKEY_LISTEN: i32 = 3;
/// Tallest the speech bubble gets, at 100% scale.
pub const SAY_MAX_H: i32 = 190;

const MONTH_NAMES: [&str; 12] = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
const CODING_APPS: &[&str] = &[
    "code.exe", "devenv.exe", "idea64.exe", "pycharm64.exe", "clion64.exe", "rider64.exe", "studio64.exe", "sublime_text.exe", "notepad++.exe", "cursor.exe",
    "webstorm64.exe", "goland64.exe", "zed.exe", "windowsterminal.exe",
];

const SCHEDULE_HEAD: &str = "# Jadwal dan pengingat Kapi. Satu baris satu jadwal. Baris yang diawali # tidak dibaca.\r\n\
# Bisa diisi lewat kotak Tanya Kapi (Alt+K), contoh: ingatkan besok jam 8 pagi kuliah\r\n\
# atau ditulis langsung di sini:\r\n\
#   2026-12-24 08:00 Ke gereja\r\n\
#   harian 21:00 Siapkan tas besok\r\n\
#   hari-kerja 06:30 Bangun\r\n\
#   senin 07:00 Upacara\r\n";
const NOTES_HEAD: &str = "# Catatan cepat dari Kapi. Ketik \"catat ...\" di kotak Tanya Kapi, atau tulis langsung di sini.\r\n";
const SHORTCUTS_HEAD: &str = "# Nama singkat untuk folder, file atau aplikasi, dipakai dengan \"buka <nama>\" di kotak Tanya Kapi.\r\n\
# Contoh:\r\n\
#   kuliah = D:\\Kuliah\\Semester 5\r\n\
#   laporan = C:\\Users\\Nama\\Documents\\Laporan Akhir.docx\r\n";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SayAct {
    Close,
    Mood(Mood),
    Snooze,
}

pub struct Say {
    pub text: String,
    pub face: Face,
    pub buttons: Vec<(String, SayAct)>,
    pub secs: f32,
    /// reminders and warnings: shown even when Kapi's comments are off
    pub essential: bool,
    pub snooze: Option<String>,
    pub until: Option<Instant>,
    /// height of the bubble in pixels, worked out when it is shown
    pub h: f32,
    /// which kind of line this is (pagi, lama, jadwal_sekarang...), to find a recording for it
    pub key: String,
    /// words after the line itself (today's plan after a greeting); kept when a recording's own words replace the line
    pub tail: String,
}

impl Say {
    fn plain(text: String, face: Face, secs: f32) -> Say {
        Say { text, face, buttons: Vec::new(), secs, essential: false, snooze: None, until: None, h: 0.0, key: String::new(), tail: String::new() }
    }
}

/// What a background file search found, waiting for the main thread.
struct Found {
    id: u32,
    open: bool,
    query: String,
    hits: Vec<PathBuf>,
}

static FOUND: Mutex<Option<Found>> = Mutex::new(None);

pub struct KapiState {
    pub say: Option<Say>,
    queue: VecDeque<Say>,
    lines: brain::Lines,
    lines_mtime: Option<SystemTime>,
    sched: Vec<Entry>,
    sched_mtime: Option<SystemTime>,
    /// entries shown last time with numbers, so "hapus jadwal 2" knows which one is meant
    listed: Vec<Entry>,
    snoozed: Vec<(Stamp, String)>,
    /// reminders added just now: no "10 minutes left" heads-up for them
    fresh: Vec<(Stamp, String)>,
    last_check: Stamp,
    greeted_day: i64,
    greeted_at: Option<Instant>,
    checkin_day: i64,
    night_day: i64,
    coding_day: i64,
    state_dirty: bool,
    said: Vec<Instant>,
    last_chatter: Option<Instant>,
    last_line: String,
    active_since: Option<Instant>,
    long_told: u32,
    away_since: Option<Instant>,
    batt_told: u8,
    charging: Option<bool>,
    full_told: bool,
    music_at: Option<Instant>,
    idle_chat_at: Instant,
    picks: Vec<PathBuf>,
    started: Instant,
    hotkey: Option<(u32, u32)>,
    hotkey_ok: bool,
    search_id: u32,
    ticks: u32,
    loaded: bool,
    /// the kind of line picked last, for the bubble that is about to show it
    line_key: String,
    /// what Kapi said last, for "ulangi"
    last_spoken: String,
    /// a command already spoke its answer
    spoke: bool,
    /// Kapi asked when (or what) to remind about; the next line answers it. Holds the words said so far.
    pending_remind: Option<(Instant, String)>,
    /// the next bubble is shown without being read out
    mute_next: bool,
    /// the microphone sign is on the island (microphone open, or Whisper writing)
    pub mic_shown: bool,
    /// the listen key, as registered
    listen_key: Option<(u32, u32)>,
    listen_key_ok: bool,
}

impl KapiState {
    pub fn new() -> KapiState {
        let now = Instant::now();
        KapiState {
            say: None,
            queue: VecDeque::new(),
            lines: brain::Lines::default(),
            lines_mtime: None,
            sched: Vec::new(),
            sched_mtime: None,
            listed: Vec::new(),
            snoozed: Vec::new(),
            fresh: Vec::new(),
            last_check: 0,
            greeted_day: -1,
            greeted_at: None,
            checkin_day: -1,
            night_day: -1,
            coding_day: -1,
            state_dirty: false,
            said: Vec::new(),
            last_chatter: None,
            last_line: String::new(),
            active_since: None,
            long_told: 0,
            away_since: None,
            batt_told: 0,
            charging: None,
            full_told: false,
            music_at: None,
            idle_chat_at: now,
            picks: Vec::new(),
            started: now,
            hotkey: None,
            hotkey_ok: false,
            search_id: 0,
            ticks: 0,
            loaded: false,
            line_key: String::new(),
            last_spoken: String::new(),
            spoke: false,
            pending_remind: None,
            mute_next: false,
            mic_shown: false,
            listen_key: None,
            listen_key_ok: false,
        }
    }
}

// ---------------------------------------------------------------- small helpers

/// Makes words safe to put after "?q=" in a web address.
fn url_query(q: &str) -> String {
    let mut out = String::new();
    for b in q.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn file_beside(name: &str) -> PathBuf {
    exe_path().with_file_name(name)
}

/// The day a greeting belongs to: a new day starts at 04:00, so staying up past midnight is still "tonight".
fn wake_day(now: Stamp) -> i64 {
    brain::day_of(now - 4 * 60)
}

fn now_parts() -> (Stamp, i64, u32) {
    let t = unsafe { GetLocalTime() };
    let day = brain::days_from_civil(t.wYear as i64, t.wMonth as u32, t.wDay as u32);
    (brain::stamp(day, t.wHour as u32 * 60 + t.wMinute as u32), t.wYear as i64, t.wHour as u32)
}

pub fn now_stamp() -> Stamp {
    now_parts().0
}

fn idle_secs() -> u32 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut li).as_bool() {
            GetTickCount().wrapping_sub(li.dwTime) / 1000
        } else {
            0
        }
    }
}

fn read(path: &Path) -> String {
    config::read_text(&path.to_path_buf()).unwrap_or_default()
}

fn ensure_file(path: &Path, head: &str) {
    if !path.exists() {
        let _ = std::fs::write(path, head);
    }
}

fn append_line(path: &Path, head: &str, line: &str) -> bool {
    let mut text = if path.exists() { read(path) } else { head.replace("\r\n", "\n") };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(line);
    text.push('\n');
    std::fs::write(path, text.replace("\r\n", "\n").replace('\n', "\r\n")).is_ok()
}

fn open_in_notepad(path: &Path) {
    let arg = gfx::wide(&format!("\"{}\"", path.display()));
    unsafe {
        ShellExecuteW(None, w!("open"), w!("notepad.exe"), PCWSTR(arg.as_ptr()), None, SW_SHOWNORMAL);
    }
}

/// Opens a file, folder, app name or link the way a double-click would. False if Windows could not.
fn shell_open(target: &str) -> bool {
    let t = gfx::wide(target);
    let r = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), None, None, SW_SHOWNORMAL) };
    r.0 as isize > 32
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn folder_word(w: &str) -> Option<PathBuf> {
    let id = match w {
        "dokumen" | "documents" | "document" | "docs" => &FOLDERID_Documents,
        "unduhan" | "download" | "downloads" | "undangan" => &FOLDERID_Downloads,
        "gambar" | "foto" | "pictures" | "picture" => &FOLDERID_Pictures,
        "desktop" | "layar utama" => &FOLDERID_Desktop,
        "musik" | "lagu" | "music" => &FOLDERID_Music,
        "video" | "videos" => &FOLDERID_Videos,
        _ => return None,
    };
    known_folder(id)
}

/// Program names people say, and the name Windows knows them by.
fn app_word(w: &str) -> Option<&'static str> {
    Some(match w {
        "chrome" | "google chrome" => "chrome",
        "edge" | "microsoft edge" => "msedge",
        "firefox" => "firefox",
        "word" | "ms word" | "microsoft word" => "winword",
        "excel" | "ms excel" => "excel",
        "powerpoint" | "ppt" | "power point" => "powerpnt",
        "vscode" | "vs code" | "visual studio code" | "code" => "code",
        "notepad" => "notepad",
        "kalkulator" | "calculator" | "calc" => "calc",
        "paint" => "mspaint",
        "explorer" | "file explorer" | "penjelajah file" => "explorer",
        "cmd" | "command prompt" => "cmd",
        "terminal" => "wt",
        "pengaturan windows" | "setelan" | "settings" | "setting" => "ms-settings:",
        "spotify" => "spotify:",
        "whatsapp" | "wa" => "whatsapp:",
        "task manager" | "taskmgr" => "taskmgr",
        _ => return None,
    })
}

fn shortcuts() -> Vec<(String, String)> {
    read(&file_beside("pintasan.txt"))
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_matches('"').to_string()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

fn short_place(p: &Path) -> String {
    let parent = p.parent().map(|q| q.display().to_string()).unwrap_or_default();
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    if !home.is_empty() && parent.to_lowercase().starts_with(&home.to_lowercase()) {
        let rest = parent[home.len()..].trim_start_matches('\\');
        if rest.is_empty() {
            return "folder pengguna".into();
        }
        return rest.to_string();
    }
    parent
}

fn display_name(p: &Path) -> String {
    let n = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    n.strip_suffix(".lnk").map(|s| s.to_string()).unwrap_or(n)
}

const SKIP_DIRS: &[&str] = &["node_modules", "appdata", "$recycle.bin", "venv", ".venv", "__pycache__", "target", ".git", "build", "dist", "obj", "packages"];

/// Looks through the usual folders for names that fit; runs on its own thread.
fn search(roots: Vec<PathBuf>, recent: Option<PathBuf>, query: String) -> Vec<PathBuf> {
    let mut found: Vec<(u32, u32, usize, PathBuf)> = Vec::new();
    let mut seen = 0usize;
    // recently opened files first: their shortcuts in the Recent folder carry the file's name
    if let Some(r) = recent {
        if let Ok(rd) = std::fs::read_dir(&r) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Some(stem) = name.strip_suffix(".lnk") else { continue };
                if let Some(sc) = brain::match_score(stem, &query) {
                    found.push((sc, 0, found.len(), e.path()));
                }
            }
        }
    }
    let mut stack: Vec<(PathBuf, u32)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 40000 {
                break;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with('~') || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if let Some(sc) = brain::match_score(&name, &query) {
                found.push((sc, depth + 1, found.len(), e.path()));
            }
            if is_dir && depth < 5 && !SKIP_DIRS.contains(&name.to_lowercase().as_str()) {
                stack.push((e.path(), depth + 1));
            }
        }
    }
    found.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    let mut out: Vec<PathBuf> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (_, _, _, p) in found {
        let n = display_name(&p).to_lowercase();
        // the same file through its Recent shortcut and through its folder counts once
        if names.contains(&n) && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            continue;
        }
        names.push(n);
        out.push(p);
        if out.len() >= 8 {
            break;
        }
    }
    out
}

fn list_text(hits: &[PathBuf]) -> String {
    hits.iter()
        .enumerate()
        .map(|(i, p)| {
            let place = if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { "baru dibuka".to_string() } else { short_place(p) };
            format!("{}. {}  ({})", i + 1, display_name(p), place)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------- the assistant

impl App {
    fn kapi_state_path() -> PathBuf {
        file_beside("kapi-status.txt")
    }

    fn kapi_load_state(&mut self) {
        let text = read(&Self::kapi_state_path());
        for l in text.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let n: i64 = v.trim().parse().unwrap_or(-1);
            match k.trim() {
                "sapa" => self.k.greeted_day = n,
                "kabar" => self.k.checkin_day = n,
                "malam" => self.k.night_day = n,
                "ngoding" => self.k.coding_day = n,
                "cek" => self.k.last_check = n,
                _ => {}
            }
        }
        let now = now_stamp();
        // reminders missed while the laptop was off: only those of the last hour are worth telling
        if self.k.last_check <= 0 || self.k.last_check > now {
            self.k.last_check = now;
        }
    }

    pub(crate) fn kapi_save(&mut self) {
        let k = &self.k;
        let text = format!(
            "# Catatan kecil Kapi supaya tidak menyapa dua kali sehari. Boleh dihapus.\r\nsapa={}\r\nkabar={}\r\nmalam={}\r\nngoding={}\r\ncek={}\r\n",
            k.greeted_day, k.checkin_day, k.night_day, k.coding_day, k.last_check
        );
        let _ = std::fs::write(Self::kapi_state_path(), text);
        self.k.state_dirty = false;
    }

    fn kapi_reload_files(&mut self, force: bool) {
        let year = now_parts().1;
        let sp = file_beside("jadwal.txt");
        let mt = file_mtime(&sp);
        if force || mt != self.k.sched_mtime {
            self.k.sched_mtime = mt;
            self.k.sched = brain::parse_schedule(&read(&sp), year);
        }
        let lp = file_beside("kapi-kata.txt");
        let mt = file_mtime(&lp);
        if force || mt != self.k.lines_mtime {
            self.k.lines_mtime = mt;
            self.k.lines = brain::Lines::parse(&read(&lp));
        }
    }

    /// Called whenever the settings are (re)loaded.
    pub(crate) fn kapi_apply_config(&mut self) {
        if !self.k.loaded {
            self.k.loaded = true;
            self.kapi_load_state();
        }
        self.kapi_reload_files(true);
        if self.k.hotkey != self.cfg.kapi_hotkey || !self.k.hotkey_ok {
            let before = self.k.hotkey;
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, HOTKEY_KAPI);
            }
            self.k.hotkey = self.cfg.kapi_hotkey;
            self.k.hotkey_ok = false;
            if let Some((m, vk)) = self.cfg.kapi_hotkey {
                self.k.hotkey_ok = unsafe { RegisterHotKey(self.hwnd, HOTKEY_KAPI, HOT_KEY_MODIFIERS(m | 0x4000), vk).is_ok() };
                if !self.k.hotkey_ok && before != self.cfg.kapi_hotkey {
                    self.show_note("Tombol Tanya Kapi bentrok", "Sudah dipakai program lain; ganti tombol_kapi");
                }
            }
        }
        // the listen key is only taken while voice commands are on
        let want_key = if self.cfg.listen == config::Listen::Off { None } else { self.cfg.listen_hotkey };
        if self.k.listen_key != want_key || (want_key.is_some() && !self.k.listen_key_ok) {
            let before = self.k.listen_key;
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, HOTKEY_LISTEN);
            }
            self.k.listen_key = want_key;
            self.k.listen_key_ok = false;
            if let Some((m, vk)) = want_key {
                self.k.listen_key_ok = unsafe { RegisterHotKey(self.hwnd, HOTKEY_LISTEN, HOT_KEY_MODIFIERS(m | 0x4000), vk).is_ok() };
                if !self.k.listen_key_ok && before != want_key {
                    self.show_note("Tombol dengar bentrok", "Sudah dipakai program lain; ganti tombol_dengar");
                }
            }
        }
        listen::start(self.hwnd, WM_APP_HEARD);
        listen::configure(self.cfg.listen == config::Listen::Always, &self.cfg.listen_language);
        self.listen_pause_sync();
    }

    /// No waiting for "hai Kapi" in game mode or over a full-screen app, unless the settings allow it.
    /// Shows or hides the small microphone dot when the microphone opens or closes.
    pub(crate) fn mic_sync(&mut self) {
        let mic = listen::mic_open() || listen::busy();
        if mic != self.k.mic_shown {
            self.k.mic_shown = mic;
            self.render();
        }
    }

    pub(crate) fn listen_pause_sync(&mut self) {
        let gaming = self.mode == Mode::Game || self.d.profile == Profile::Game || self.d.fullscreen;
        listen::pause(gaming && !self.cfg.listen_in_game);
    }

    pub(crate) fn kapi_unregister(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_LISTEN);
            let _ = UnregisterHotKey(self.hwnd, HOTKEY_KAPI);
        }
    }

    fn line(&mut self, key: &str, vals: &[(&str, &str)]) -> String {
        let r = self.rand();
        let l = self.k.lines.pick(key, r, &self.k.last_line);
        self.k.last_line = l.clone();
        self.k.line_key = key.to_string();
        brain::fill(&l, &self.cfg.kapi_name, vals)
    }

    // ---------- the bubble ----------

    /// Works out how tall the bubble must be for its text.
    fn say_height(&self, say: &Say) -> f32 {
        let s = self.scale;
        let w = self.s(self.cfg.say_width);
        let ks = self.s(self.cfg.compact_height) * 1.25;
        let tw = w - 12.0 * s - ks - 10.0 * s - 14.0 * s;
        let mut th = 0.0;
        if let (Some(surf), Some(fonts)) = (self.surface.as_ref(), self.fonts.as_ref()) {
            if let Some(p) = surf.painter() {
                th = p.measure_height(&say.text, fonts.body, fonts.wrap, tw);
            }
        }
        if th <= 0.0 {
            // a rough guess when nothing can measure yet
            let per_line = (tw / (self.cfg.font_size * 0.52 * s)).max(10.0);
            th = (say.text.chars().count() as f32 / per_line).ceil().max(1.0) * self.cfg.font_size * 1.35 * s;
        }
        let mut h = (th + 22.0 * s).max(ks + 10.0 * s).max(self.s(self.cfg.compact_height));
        if !say.buttons.is_empty() {
            h += 34.0 * s;
        }
        h.min(self.s(SAY_MAX_H))
    }

    fn show_say(&mut self, mut say: Say) {
        self.speak_say(&mut say);
        say.until = Some(Instant::now() + Duration::from_secs_f32(say.secs));
        self.d.hover_hit = None;
        say.h = self.say_height(&say);
        let was_say = self.mode == Mode::Say;
        self.k.say = Some(say);
        self.touch();
        self.hop();
        self.update_mode();
        if was_say && self.mode == Mode::Say {
            self.start_anim();
        }
        if self.mode == Mode::Game {
            self.render();
        }
    }

    /// Puts something in Kapi's bubble, or in line behind what she is saying now.
    pub(crate) fn kapi_say(&mut self, mut say: Say) {
        if say.key.is_empty() {
            say.key = std::mem::take(&mut self.k.line_key);
        }
        if self.k.say.is_some() {
            if say.essential {
                let at = self.k.queue.iter().position(|q| !q.essential).unwrap_or(self.k.queue.len());
                self.k.queue.insert(at, say);
            } else if self.k.queue.len() < 3 {
                self.k.queue.push_back(say);
            }
            return;
        }
        self.show_say(say);
    }

    fn say_next(&mut self) {
        if self.k.say.is_some() {
            voice::stop();
            if self.k.queue.is_empty() && self.mode == Mode::Say {
                // the bubble closes: keep a picture of it to fade out while the small pill comes back
                self.keep_old();
            }
        }
        self.k.say = None;
        if let Some(n) = self.k.queue.pop_front() {
            self.show_say(n);
        } else {
            self.update_mode();
            if self.mode == Mode::Game {
                self.render();
            }
        }
    }

    pub(crate) fn say_wanted(&self) -> bool {
        self.k.say.is_some()
    }

    /// The face Kapi makes while she talks.
    pub(crate) fn say_face(&self) -> Option<Face> {
        if self.mode == Mode::Say {
            self.k.say.as_ref().map(|s| s.face)
        } else {
            None
        }
    }

    pub(crate) fn say_size(&self) -> (f32, f32) {
        let h = self.k.say.as_ref().map(|s| s.h).unwrap_or(0.0).max(self.s(self.cfg.compact_height));
        (self.s(self.cfg.say_width), h)
    }

    pub(crate) fn say_click(&mut self, hit: Option<Hit>) {
        match hit {
            Some(Hit::Say(i)) => {
                let act = self.k.say.as_ref().and_then(|s| s.buttons.get(i).map(|b| b.1));
                let snooze = self.k.say.as_ref().and_then(|s| s.snooze.clone());
                match act {
                    Some(SayAct::Mood(m)) => {
                        self.k.checkin_day = wake_day(now_stamp());
                        self.k.state_dirty = true;
                        let key = match m {
                            Mood::Good => "kabar_baik",
                            Mood::Okay => "kabar_biasa",
                            Mood::Tired => "kabar_capek",
                        };
                        let text = self.line(key, &[]);
                        let face = if m == Mood::Tired { Face::Content } else { Face::Happy };
                        voice::stop();
                        self.k.say = None;
                        let mut say = Say::plain(text, face, 7.0);
                        say.key = key.to_string();
                        self.show_say(say);
                        return;
                    }
                    Some(SayAct::Snooze) => {
                        if let Some(t) = snooze {
                            self.k.snoozed.push((now_stamp() + 10, t));
                        }
                    }
                    _ => {}
                }
                self.say_next();
            }
            Some(Hit::Mascot) => {
                self.say_next();
                self.open_ask();
            }
            _ => self.say_next(),
        }
    }

    pub(crate) fn draw_say(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let Some(say) = self.k.say.as_ref() else { return };
        let s = self.scale;
        let ink = self.ink;
        let acc = self.cfg.accent_color;
        let row = if say.buttons.is_empty() { 0.0 } else { 34.0 * s };
        let ks = (self.s(self.cfg.compact_height) * 1.25).min(h - row);
        let body_h = h - row;
        let kx = x + 8.0 * s;
        let ky = y + ((body_h - ks) / 2.0).min(8.0 * s).max(2.0 * s);
        if self.cfg.show_mascot {
            self.draw_kapi(p, kx, ky, ks);
            hits.push((Hit::Mascot, kx, ky, ks, ks));
        }
        let tx = kx + ks + 6.0 * s;
        let tw = x + w - 14.0 * s - tx;
        let th = p.measure_height(&say.text, fonts.body, fonts.wrap, tw);
        let ty = y + ((body_h - th) / 2.0).max(10.0 * s);
        p.text(&say.text, fonts.body, fonts.wrap, tx, ty, tw, (body_h - (ty - y) - 6.0 * s).max(th.min(body_h)), ink);
        if !say.buttons.is_empty() {
            let bh = 26.0 * s;
            let by = y + h - bh - 9.0 * s;
            let mut bx = x + w - 12.0 * s;
            for (i, (label, _)) in say.buttons.iter().enumerate().rev() {
                let bw = p.measure(label, fonts.small, fonts.center) + 24.0 * s;
                bx -= bw;
                let first = i == 0;
                let hovered = self.hovered(Hit::Say(i));
                let fill = if first {
                    if hovered { gfx::lighten(acc, 0.12) } else { acc }
                } else if hovered {
                    gfx::with_alpha(ink, 0.18)
                } else {
                    gfx::with_alpha(ink, 0.10)
                };
                p.fill_round(bx, by, bw, bh, bh / 2.0, fill);
                p.text(label, fonts.small, fonts.center, bx, by, bw, bh, if first { 0xFFFFFFFF } else { ink });
                hits.push((Hit::Say(i), bx, by, bw, bh));
                bx -= 8.0 * s;
            }
        }
    }

    /// Reminder text on the tiny game pill (it lets clicks through, so it only shows for a while).
    pub(crate) fn game_say(&self) -> Option<&str> {
        self.k.say.as_ref().filter(|s| s.essential).map(|s| s.text.as_str())
    }

    // ---------- comments ----------

    fn quiet_now(&self) -> bool {
        !self.shown
            || self.user_hidden
            || self.mode == Mode::Game
            || self.d.fullscreen
            || self.d.open
            || self.d.profile == Profile::Game
            || self.focusing()
    }

    fn may_chatter(&mut self) -> bool {
        if !self.cfg.kapi_comments || self.cfg.kapi_per_hour == 0 || self.quiet_now() {
            return false;
        }
        let now = Instant::now();
        self.k.said.retain(|t| now.duration_since(*t) < Duration::from_secs(3600));
        if self.k.said.len() as u32 >= self.cfg.kapi_per_hour {
            return false;
        }
        if self.k.last_chatter.is_some_and(|t| now.duration_since(t) < Duration::from_secs(8 * 60)) {
            return false;
        }
        true
    }

    fn chatter(&mut self, key: &str, vals: &[(&str, &str)], face: Face, buttons: Vec<(String, SayAct)>, secs: f32) -> bool {
        if !self.may_chatter() {
            return false;
        }
        let text = self.line(key, vals);
        if text.is_empty() {
            return false;
        }
        let now = Instant::now();
        self.k.said.push(now);
        self.k.last_chatter = Some(now);
        self.k.idle_chat_at = now;
        let mut say = Say::plain(text, face, secs);
        say.buttons = buttons;
        self.kapi_say(say);
        true
    }

    /// Something that has to be seen (a reminder, a dying battery): no limits, comments on or off.
    pub(crate) fn notice(&mut self, text: String, face: Face, secs: f32, snooze: Option<String>) {
        let mut say = Say::plain(text, face, secs);
        say.essential = true;
        if let Some(t) = snooze {
            say.buttons = vec![("Oke".into(), SayAct::Close), ("Tunda 10 menit".into(), SayAct::Snooze)];
            say.snooze = Some(t);
        }
        self.kapi_say(say);
    }

    pub(crate) fn kapi_notice_key(&mut self, key: &str, vals: &[(&str, &str)]) {
        let text = self.line(key, vals);
        self.notice(text, Face::Happy, 9.0, None);
    }

    fn greet(&mut self, now: Stamp, hour: u32) {
        let day = brain::day_of(now);
        self.k.greeted_day = wake_day(now);
        self.k.greeted_at = Some(Instant::now());
        self.k.state_dirty = true;
        if !self.cfg.kapi_comments || self.quiet_now() {
            return;
        }
        let key = match hour {
            4..=10 => "pagi",
            11..=14 => "siang",
            15..=17 => "sore",
            _ => "malam",
        };
        let mut text = self.line(key, &[]);
        let mut tail = String::new();
        let rest: Vec<(Stamp, usize)> = brain::day_list(&self.k.sched, day).into_iter().filter(|(s, _)| *s > now).collect();
        if let Some((s, k)) = rest.first() {
            let n = rest.len().to_string();
            let waktu = brain::hm(brain::min_of(*s));
            let teks = self.k.sched[*k].text.clone();
            let more = self.line("jadwal_pagi", &[("n", &n), ("waktu", &waktu), ("teks", &teks)]);
            text = format!("{text} {more}");
            tail = more;
        }
        let now_i = Instant::now();
        self.k.said.push(now_i);
        self.k.last_chatter = Some(now_i);
        let mut say = Say::plain(text, Face::Happy, 10.0);
        say.key = key.to_string();
        say.tail = tail;
        self.kapi_say(say);
    }

    fn checkin(&mut self, now: Stamp) {
        let buttons = vec![
            ("Baik".to_string(), SayAct::Mood(Mood::Good)),
            ("Biasa aja".to_string(), SayAct::Mood(Mood::Okay)),
            ("Lagi capek".to_string(), SayAct::Mood(Mood::Tired)),
        ];
        // asked once a day, even if the answer never comes
        self.k.checkin_day = wake_day(now);
        self.k.state_dirty = true;
        // the question does not count against the hourly limit's gap, but it does need comments on
        if !self.cfg.kapi_comments || self.quiet_now() {
            return;
        }
        let text = self.line("tanya_kabar", &[]);
        let mut say = Say::plain(text, Face::Content, 30.0);
        say.buttons = buttons;
        self.k.said.push(Instant::now());
        self.kapi_say(say);
    }

    /// Runs once a second from the slow timer.
    pub(crate) fn kapi_tick(&mut self) {
        self.k.ticks = self.k.ticks.wrapping_add(1);
        self.listen_pause_sync();
        self.mic_sync();
        if let Some(s) = &self.k.say {
            // the bubble waits while the cursor is on it
            if s.until.is_some_and(|t| Instant::now() >= t) && !(self.hover && self.mode == Mode::Say) && !voice::talking() {
                self.say_next();
            }
        }
        if let Some(n) = voice::take_note() {
            self.notice(n, Face::Confused, 14.0, None);
        }
        if self.k.ticks % 2 != 0 {
            return;
        }
        if self.k.ticks % 10 == 0 {
            self.kapi_reload_files(false);
        }
        self.outfit_sync();
        let (now, _, hour) = now_parts();
        self.check_schedule(now);
        self.watch_battery();
        self.watch_use(now, hour);
        if self.k.state_dirty && self.k.ticks % 60 == 0 {
            self.kapi_save();
        }
    }

    fn check_schedule(&mut self, now: Stamp) {
        if now == self.k.last_check {
            return;
        }
        let from = self.k.last_check.max(now - 60);
        let before = self.cfg.remind_before as i64;
        let mut out: Vec<(String, Option<String>, Face)> = Vec::new();
        if before > 0 {
            let hf = from.max(now - 2);
            for (s, k) in brain::due_between(&self.k.sched, hf + before, now + before) {
                if s <= now {
                    continue;
                }
                let e = &self.k.sched[k];
                if self.k.fresh.iter().any(|(fs, ft)| *fs == s && *ft == e.text) {
                    continue;
                }
                let (menit, waktu, teks) = (before.to_string(), brain::hm(e.min), e.text.clone());
                let t = self.line("jadwal_dekat", &[("menit", &menit), ("waktu", &waktu), ("teks", &teks)]);
                out.push((t, None, Face::Surprised));
            }
        }
        for (s, k) in brain::due_between(&self.k.sched, from, now) {
            let e = self.k.sched[k].clone();
            let waktu = brain::hm(e.min);
            let key = if now - s > 2 { "jadwal_terlewat" } else { "jadwal_sekarang" };
            let t = self.line(key, &[("waktu", &waktu), ("teks", &e.text)]);
            out.push((t, Some(e.text), Face::Surprised));
        }
        let mut keep = Vec::new();
        for (s, t) in std::mem::take(&mut self.k.snoozed) {
            if s <= now {
                let line = self.line("jadwal_sekarang", &[("waktu", &brain::hm(brain::min_of(s))), ("teks", &t)]);
                out.push((line, Some(t), Face::Surprised));
            } else {
                keep.push((s, t));
            }
        }
        self.k.snoozed = keep;
        self.k.fresh.retain(|(s, _)| *s >= now);
        self.k.last_check = now;
        self.k.state_dirty = true;
        for (t, snooze, face) in out {
            self.notice(t, face, 60.0, snooze);
        }
    }

    fn watch_battery(&mut self) {
        let Some((pct, ch)) = self.battery else { return };
        let was = self.k.charging;
        self.k.charging = Some(ch);
        if ch {
            if was == Some(false) && self.k.batt_told > 0 {
                self.chatter("dicas", &[], Face::Happy, Vec::new(), 6.0);
            }
            self.k.batt_told = 0;
            if pct >= 100 && !self.k.full_told {
                self.k.full_told = true;
                self.chatter("penuh", &[], Face::Happy, Vec::new(), 7.0);
            }
            return;
        }
        self.k.full_told = false;
        let n = pct.to_string();
        if pct <= 10 && self.k.batt_told < 2 {
            self.k.batt_told = 2;
            let t = self.line("baterai_kritis", &[("n", &n)]);
            self.notice(t, Face::Cry, 15.0, None);
        } else if pct <= 20 && self.k.batt_told < 1 {
            self.k.batt_told = 1;
            self.chatter("baterai_lemah", &[("n", &n)], Face::Cry, Vec::new(), 9.0);
        }
    }

    fn watch_use(&mut self, now: Stamp, hour: u32) {
        let idle = idle_secs();
        let busy = idle < 60 || (self.media_info.active && self.media_info.playing);
        let t = Instant::now();
        let today = brain::day_of(now);
        let wday = wake_day(now);
        if !busy {
            if idle >= 300 {
                self.k.active_since = None;
                self.k.long_told = 0;
                if self.k.away_since.is_none() {
                    self.k.away_since = Some(t - Duration::from_secs(idle as u64));
                }
            }
            return;
        }
        if let Some(a) = self.k.away_since.take() {
            let away = t.duration_since(a);
            if away >= Duration::from_secs(15 * 60) && self.k.greeted_day == wday {
                self.chatter("kembali", &[], Face::Happy, Vec::new(), 6.0);
                return;
            }
        }
        let since = *self.k.active_since.get_or_insert(t);
        if self.k.started.elapsed() < Duration::from_secs(4) {
            return;
        }
        if self.k.greeted_day != wday {
            self.greet(now, hour);
            return;
        }
        if self.cfg.kapi_checkin
            && self.k.checkin_day != wday
            && (6..22).contains(&hour)
            && self.k.greeted_at.map_or(true, |g| g.elapsed() >= Duration::from_secs(90))
            && self.k.say.is_none()
        {
            self.checkin(now);
            return;
        }
        if self.cfg.kapi_break_after > 0 {
            let mins = t.duration_since(since).as_secs() / 60;
            let need = self.cfg.kapi_break_after as u64 + 60 * self.k.long_told as u64;
            if mins >= need {
                let jam = ((mins as f32) / 60.0).round().max(1.0) as u32;
                if self.chatter("lama", &[("jam", &jam.to_string())], Face::Surprised, Vec::new(), 9.0) || !self.cfg.kapi_comments {
                    self.k.long_told += 1;
                }
                return;
            }
        }
        let late = self.cfg.kapi_late_hour;
        if late < 24 {
            let night = if hour >= late { Some(today) } else if hour < 4 { Some(today - 1) } else { None };
            if let Some(nd) = night {
                if self.k.night_day != nd && self.chatter("begadang", &[], Face::Sleep, Vec::new(), 8.0) {
                    self.k.night_day = nd;
                    self.k.state_dirty = true;
                    return;
                }
            }
        }
        if self.k.coding_day != today && CODING_APPS.contains(&self.d.front_exe.as_str()) {
            if self.chatter("ngoding", &[], Face::Happy, Vec::new(), 6.0) || !self.cfg.kapi_comments {
                self.k.coding_day = today;
                self.k.state_dirty = true;
            }
            return;
        }
        // now and then, after a long quiet stretch, a small friendly line
        if t.duration_since(self.k.idle_chat_at) >= Duration::from_secs(100 * 60) {
            self.k.idle_chat_at = t;
            if self.rand() % 3 == 0 {
                self.chatter("iseng", &[], Face::Content, Vec::new(), 7.0);
            }
        }
    }

    /// A new song started in a music app.
    pub(crate) fn kapi_music(&mut self) {
        if self.k.music_at.is_some_and(|t| t.elapsed() < Duration::from_secs(3 * 3600)) {
            return;
        }
        if self.rand() % 4 == 0 && self.chatter("musik", &[], Face::Sing, Vec::new(), 5.0) {
            self.k.music_at = Some(Instant::now());
        }
    }

    /// "09:00 Kuliah PPBO": what comes next today, for the control centre.
    pub(crate) fn kapi_next_label(&self) -> Option<String> {
        let now = now_stamp();
        brain::next_today(&self.k.sched, now).map(|(s, k)| format!("{} {}", brain::hm(brain::min_of(s)), self.k.sched[k].text))
    }

    pub(crate) fn set_kapi_comments(&mut self, on: bool) {
        self.cfg.kapi_comments = on;
        let text = config::read_text(&self.cfg_path).unwrap_or_default();
        let new = config::set_key(&text, &["komentar_kapi", "kapi_comments"], "komentar_kapi", if on { "ya" } else { "tidak" });
        if std::fs::write(&self.cfg_path, new).is_ok() {
            self.cfg_mtime = file_mtime(&self.cfg_path);
        }
        if !on {
            // drop the small talk that was waiting; reminders stay
            self.k.queue.retain(|q| q.essential);
            if self.k.say.as_ref().is_some_and(|s| !s.essential) {
                self.say_next();
            }
        }
    }

    pub(crate) fn set_kapi_voice(&mut self, on: bool) {
        self.cfg.voice = on;
        let text = config::read_text(&self.cfg_path).unwrap_or_default();
        let new = config::set_key(&text, &["suara_kapi", "voice"], "suara_kapi", if on { "ya" } else { "tidak" });
        if std::fs::write(&self.cfg_path, new).is_ok() {
            self.cfg_mtime = file_mtime(&self.cfg_path);
        }
        if !on {
            voice::stop();
        }
    }

    // ---------- the voice ----------

    fn voice_settings(&self) -> voice::Settings {
        voice::Settings {
            engine: self.cfg.voice_engine,
            name: self.cfg.voice_name.clone(),
            gender: self.cfg.voice_gender,
            rate: self.cfg.voice_rate,
            pitch: self.cfg.voice_pitch,
            volume: self.cfg.voice_volume,
        }
    }

    // ---------- clothes ----------

    /// What Kapi should wear now: a fixed outfit from the settings, or one that follows the mode and the hour.
    /// A game wins over the night, the night over coding, and coding over other focus apps.
    fn wanted_outfit(&self) -> Outfit {
        match self.cfg.outfit {
            config::OutfitPick::Casual => return Outfit::Casual,
            config::OutfitPick::Coding => return Outfit::Coding,
            config::OutfitPick::Work => return Outfit::Work,
            config::OutfitPick::Game => return Outfit::Game,
            config::OutfitPick::Sleep => return Outfit::Sleep,
            config::OutfitPick::Auto => {}
        }
        if self.mode == Mode::Game || self.d.profile == Profile::Game {
            return Outfit::Game;
        }
        if in_hours(self.cfg.sleep_outfit_hours, now_parts().2) {
            return Outfit::Sleep;
        }
        if CODING_APPS.contains(&self.d.front_exe.as_str()) {
            return Outfit::Coding;
        }
        if self.d.profile == Profile::Focus {
            return Outfit::Work;
        }
        Outfit::Casual
    }

    /// Changes her clothes when the mode or the hour asks for others, with a small hop.
    pub(crate) fn outfit_sync(&mut self) {
        let want = self.wanted_outfit();
        let Some(sp) = self.sprites.as_mut() else { return };
        if sp.outfit() == want || !sp.set_outfit(want) {
            return;
        }
        if self.cfg.show_mascot && self.shown {
            self.hop();
            self.render();
        }
    }

    // ------------------------------------------------------------ voice commands

    /// The listen key (or the menu): Kapi listens for one command, without "hai Kapi".
    pub(crate) fn listen_now(&mut self) {
        if self.cfg.listen == config::Listen::Off {
            self.notice(
                "Perintah suara masih mati. Nyalakan lewat menu Kapi, Perintah suara, atau tulis dengar = tombol di pengaturan.".into(),
                Face::Confused,
                10.0,
                None,
            );
            return;
        }
        if let Err(e) = listen::whisper() {
            self.notice(format!("{e} Langkahnya ada di panduan, bagian Perintah suara."), Face::Confused, 14.0, None);
            return;
        }
        listen::arm(8);
        if self.k.say.is_some() {
            voice::stop();
        }
        let mut say = Say::plain("Aku dengar… silakan bicara.".into(), Face::Happy, 8.0);
        say.essential = true;
        self.kapi_say_now_quiet(say);
    }

    /// Something came from the microphone.
    pub(crate) fn kapi_heard(&mut self) {
        for h in listen::take() {
            match h {
                Heard::Wake(rest) if rest.trim().is_empty() => {
                    // "hai Kapi" alone: answer, then wait for the command
                    let mut say = Say::plain("Ya? Aku dengar.".into(), Face::Happy, 8.0);
                    say.essential = true;
                    self.kapi_say_now_quiet(say);
                    if self.cfg.voice && !self.quiet_hours() {
                        listen::hush(900);
                        voice::say("Ya?", None, &self.voice_settings());
                    }
                    listen::arm(8);
                }
                Heard::Wake(cmd) | Heard::Line(cmd) => {
                    let ans = self.kapi_answer(&cmd);
                    let ans = if matches!(brain::parse_command(&cmd, now_parts().1), Cmd::Unknown) && self.k.pending_remind.is_none() {
                        format!("Aku dengar: \"{cmd}\". {ans}")
                    } else {
                        ans
                    };
                    if !ans.is_empty() {
                        let mut say = Say::plain(ans.clone(), Face::Happy, 9.0);
                        say.essential = true;
                        // the answer was already read out by kapi_answer
                        say.key = "dengar".into();
                        self.k.spoke = true;
                        self.kapi_say_now_quiet(say);
                    }
                    // she asked something back (what to remind, which file): listen for the answer
                    if ans.trim_end().ends_with('?') || self.k.pending_remind.is_some() {
                        listen::arm(10);
                    }
                }
                Heard::Writing => {
                    if self.k.say.as_ref().is_some_and(|s| s.text.starts_with("Aku dengar") || s.text.starts_with("Ya?")) {
                        let mut say = Say::plain("Sebentar, aku tulis dulu yang kamu bilang…".into(), Face::Content, 30.0);
                        say.essential = true;
                        self.kapi_say_now_quiet(say);
                    }
                }
                Heard::Nothing(why) => {
                    let mut say = Say::plain(format!("Aku tidak menangkap perintahnya. {why} Coba lagi ya."), Face::Confused, 9.0);
                    say.essential = true;
                    self.kapi_say_now_quiet(say);
                }
                Heard::Problem(e) => {
                    self.notice(e, Face::Confused, 14.0, None);
                }
            }
        }
    }

    /// Shows a bubble at once without reading it out (its words were already spoken, or the microphone is waiting).
    fn kapi_say_now_quiet(&mut self, mut say: Say) {
        self.k.say = None;
        say.key = "dengar".into();
        self.k.mute_next = true;
        self.show_say(say);
        self.k.mute_next = false;
    }

    /// Opens dengar.log (what the ears did) in Notepad, for checking or sending when voice commands fail.
    pub(crate) fn open_listen_log(&mut self) {
        let path = listen::log_path();
        if !path.exists() {
            listen::log("catatan dibuka sebelum ada isinya");
        }
        open_in_notepad(&path);
    }

    pub(crate) fn set_listen(&mut self, mode: config::Listen) {
        self.cfg.listen = mode;
        let text = config::read_text(&self.cfg_path).unwrap_or_default();
        let new = config::set_key(&text, &["dengar", "listen", "dengarkan"], "dengar", mode.word());
        if std::fs::write(&self.cfg_path, new).is_ok() {
            self.cfg_mtime = file_mtime(&self.cfg_path);
        }
        if mode == config::Listen::Off {
            listen::disarm();
        }
        self.kapi_apply_config();
    }

    pub(crate) fn listen_menu(&mut self, mode: config::Listen) {
        self.set_listen(mode);
        match mode {
            config::Listen::Off => self.notice("Perintah suara mati. Mikrofon tidak dipakai.".into(), Face::Content, 5.0, None),
            config::Listen::Key => {
                let key = self.cfg.listen_hotkey.map(|_| "tombol dengar (bawaan Alt+L)").unwrap_or("menu Dengarkan sekarang");
                self.notice(format!("Tekan {key}, lalu bicara ke aku."), Face::Happy, 7.0, None)
            }
            config::Listen::Always => {
                if let Err(e) = listen::whisper() {
                    self.notice(format!("{e} Langkahnya ada di panduan, bagian Perintah suara."), Face::Confused, 14.0, None);
                } else {
                    self.notice("Aku menunggu kamu bilang \"hai Kapi\". Titik oranye kecil di atas pulau berarti mikrofon sedang dipakai.".into(), Face::Happy, 8.0, None);
                }
            }
        }
    }

    fn set_outfit_pick(&mut self, pick: config::OutfitPick) {
        self.cfg.outfit = pick;
        let text = config::read_text(&self.cfg_path).unwrap_or_default();
        let new = config::set_key(&text, &["baju_kapi", "outfit", "kapi_outfit"], "baju_kapi", pick.word());
        if std::fs::write(&self.cfg_path, new).is_ok() {
            self.cfg_mtime = file_mtime(&self.cfg_path);
        }
        self.outfit_sync();
    }

    pub(crate) fn outfit_menu(&mut self, pick: config::OutfitPick) {
        self.set_outfit_pick(pick);
    }

    fn outfit_answer(&mut self, word: &str) -> String {
        const CHOICES: &str = "biasa, ngoding, kerja, game, tidur, atau otomatis";
        let now = |o: Option<Outfit>| match o {
            Some(Outfit::Coding) => "hoodie gelap dan kacamata ngoding",
            Some(Outfit::Work) => "jas kerja",
            Some(Outfit::Game) => "jaket dan headset game",
            Some(Outfit::Sleep) => "piyama dan topi tidur",
            _ => "hoodie biasa",
        };
        if word.is_empty() {
            let wearing = now(self.sprites.as_ref().map(|s| s.outfit()));
            let how = if self.cfg.outfit == config::OutfitPick::Auto { "Bajuku ganti sendiri sesuai mode dan jam." } else { "Bajuku sedang aku kunci." };
            return format!("Sekarang aku pakai {wearing}. {how}\nPilihan: {CHOICES}.");
        }
        let Some(pick) = config::OutfitPick::parse(word) else {
            return format!("Bajuku ada: {CHOICES}.");
        };
        self.set_outfit_pick(pick);
        if self.sprites.is_none() {
            return "Gambarku tidak terbaca, jadi bajuku belum bisa diganti.".into();
        }
        if pick == config::OutfitPick::Auto {
            format!("Oke, aku ganti baju sendiri lagi. Sekarang aku pakai {}.", now(self.sprites.as_ref().map(|s| s.outfit())))
        } else {
            format!("Oke, aku pakai {} terus. Ketik baju otomatis supaya aku ganti sendiri sesuai mode.", now(self.sprites.as_ref().map(|s| s.outfit())))
        }
    }

    /// Hours when Kapi only writes (jam_tanpa_suara).
    fn quiet_hours(&self) -> bool {
        let Some((from, to)) = self.cfg.voice_quiet else { return false };
        let h = now_parts().2;
        if from == to {
            false
        } else if from < to {
            h >= from && h < to
        } else {
            h >= from || h < to
        }
    }

    /// Whether a bubble shown now may be read out loud.
    fn may_speak(&self, essential: bool) -> bool {
        self.cfg.voice
            && (essential || !self.cfg.voice_only_notices)
            && !self.quiet_hours()
            && self.shown
            && !self.user_hidden
            && !self.d.fullscreen
            && self.mode != Mode::Game
            && self.d.profile != Profile::Game
    }

    /// Reads a bubble out loud, with the user's own recording for that kind of line when there is one.
    fn speak_say(&mut self, say: &mut Say) {
        if self.k.mute_next || !self.may_speak(say.essential) {
            self.k.last_spoken = say.text.clone();
            return;
        }
        let r = self.rand();
        let mut file = None;
        if let Some((f, words)) = voice::recording(&say.key, r) {
            if let Some(w) = words {
                let w = brain::fill(&w, &self.cfg.kapi_name, &[]);
                say.text = if say.tail.is_empty() { w } else { format!("{w} {}", say.tail) };
            }
            file = Some(f);
        }
        self.k.last_spoken = say.text.clone();
        let words = brain::speech_text(&say.text);
        voice::say(&words, file, &self.voice_settings());
    }

    /// Speaks `text` because the user asked for it (tes suara, ulangi): quiet hours do not apply.
    fn speak_now(&mut self, text: &str) {
        self.k.spoke = true;
        voice::say(&brain::speech_text(text), None, &self.voice_settings());
    }

    /// Answers a line from the box and, when wanted, reads the answer out loud.
    pub(crate) fn kapi_answer(&mut self, input: &str) -> String {
        self.k.spoke = false;
        self.k.line_key.clear();
        let ans = self.kapi_command(input);
        if !self.k.spoke && self.cfg.voice && self.cfg.voice_answers && !self.quiet_hours() && !self.d.fullscreen && !ans.starts_with('…') {
            // lists are long: read the first line only
            let first: String = ans.lines().take(1).collect();
            let r = self.rand();
            let rec = voice::recording(&self.k.line_key, r).map(|x| x.0);
            voice::say(&brain::speech_text(&first), rec, &self.voice_settings());
        }
        if !ans.is_empty() {
            self.k.last_spoken = ans.lines().next().unwrap_or("").to_string();
        }
        ans
    }

    fn voice_list(&mut self) -> String {
        let voices = voice::list();
        let mut out = String::from("Suara yang bisa aku pakai:");
        if voices.is_empty() {
            out.push_str("\n• belum ada suara yang terbaca");
        }
        for v in voices.iter().take(8) {
            out.push_str("\n• ");
            out.push_str(v);
        }
        if !voices.iter().any(|v| v.contains("(id-")) {
            out.push_str("\nBelum ada suara bahasa Indonesia di Windows. Tambahkan lewat Pengaturan, Waktu & bahasa, Ucapan.");
        }
        let dir = voice::voice_dir();
        let recs = std::fs::read_dir(&dir).map(|rd| rd.flatten().filter(|e| e.path().is_dir()).count()).unwrap_or(0);
        if recs > 0 {
            out.push_str(&format!("\nRekamanmu: {recs} jenis kalimat di folder suara."));
        }
        let used = voice::last_used();
        if !used.is_empty() {
            out.push_str(&format!("\nTerakhir aku pakai: {used}."));
        }
        if !self.cfg.voice {
            out.push_str("\nSuaraku sedang mati. Ketik suara nyala untuk menyalakannya.");
        }
        out
    }

    /// Opens the folder for the user's own recordings, making it (with a how-to) first.
    pub(crate) fn open_voice_dir(&mut self) {
        let keys: Vec<&str> = brain::BUILTIN.iter().map(|(k, _)| *k).collect();
        let dir = voice::ensure_voice_dir(&keys);
        shell_open(&dir.to_string_lossy());
    }

    // ---------- the "Tanya Kapi" box ----------

    pub(crate) fn open_ask(&mut self) {
        if ask::is_open() {
            ask::close();
            return;
        }
        let (px, py) = self.pill_origin();
        let cx = self.win_x + (px + self.cur_w / 2.0) as i32;
        let (y, up) = if self.grow_up {
            (self.win_y + py as i32 - (8.0 * self.scale) as i32, true)
        } else {
            let compact_h = self.s(self.cfg.compact_height);
            (self.win_y + (py + compact_h.max(if self.mode == Mode::Compact { self.cur_h } else { compact_h })) as i32 + (10.0 * self.scale) as i32, false)
        };
        if self.d.open {
            self.close_dash();
        }
        ask::open(cx, y, up, self.scale);
        self.hop();
    }

    fn add_entry(&mut self, e: &Entry) -> bool {
        let path = file_beside("jadwal.txt");
        let today = brain::day_of(now_stamp());
        // one-off items more than a week old are tidied away when something new is added
        let year = now_parts().1;
        let old = if path.exists() { read(&path) } else { SCHEDULE_HEAD.replace("\r\n", "\n") };
        let mut keep: Vec<&str> = old
            .lines()
            .filter(|l| !matches!(brain::parse_entry(l, year), Some(Entry { repeat: Repeat::Once(d), .. }) if d < today - 7))
            .collect();
        while keep.last().is_some_and(|l| l.trim().is_empty()) {
            keep.pop();
        }
        let line = e.line();
        keep.push(&line);
        let text = keep.join("\r\n") + "\r\n";
        let ok = std::fs::write(&path, text).is_ok();
        self.kapi_reload_files(true);
        ok
    }

    fn remove_entry(&mut self, e: &Entry) -> bool {
        let path = file_beside("jadwal.txt");
        let year = now_parts().1;
        let old = read(&path);
        let mut gone = false;
        let keep: Vec<&str> = old
            .lines()
            .filter(|l| {
                if !gone && brain::parse_entry(l, year).as_ref() == Some(e) {
                    gone = true;
                    false
                } else {
                    true
                }
            })
            .collect();
        if gone {
            let _ = std::fs::write(&path, keep.join("\r\n") + "\r\n");
            self.kapi_reload_files(true);
        }
        gone
    }

    fn list_day(&mut self, off: i64) -> String {
        let now = now_stamp();
        let today = brain::day_of(now);
        let day = today + off;
        let items = brain::day_list(&self.k.sched, day);
        let label = brain::day_label(day, today);
        if items.is_empty() {
            self.k.listed.clear();
            return format!("Tidak ada jadwal {label}. Tambah dengan: ingatkan {label} jam 9 kerjakan tugas");
        }
        self.k.listed = items.iter().map(|(_, k)| self.k.sched[*k].clone()).collect();
        let mut out = format!("Jadwal {label}:");
        for (i, (s, k)) in items.iter().enumerate() {
            let e = &self.k.sched[*k];
            let done = off == 0 && *s <= now;
            let often = e.how_often();
            out.push_str(&format!(
                "\n{}. {} {}{}{}",
                i + 1,
                brain::hm(e.min),
                e.text,
                if often.is_empty() { String::new() } else { format!("  ({often})") },
                if done { "  ✓" } else { "" }
            ));
        }
        out
    }

    fn list_all(&mut self) -> String {
        let now = now_stamp();
        let today = brain::day_of(now);
        let mut items: Vec<(i64, Entry)> = self
            .k
            .sched
            .iter()
            .filter_map(|e| match e.repeat {
                Repeat::Once(d) if brain::stamp(d, e.min) < now => None,
                Repeat::Once(d) => Some((brain::stamp(d, e.min), e.clone())),
                _ => Some((i64::MIN + e.min as i64, e.clone())),
            })
            .collect();
        items.sort_by_key(|(s, _)| *s);
        if items.is_empty() {
            self.k.listed.clear();
            return "Belum ada jadwal. Contoh: ingatkan besok jam 8 pagi kuliah".into();
        }
        items.truncate(20);
        let mut out = String::from("Semua jadwal:");
        for (i, (_, e)) in items.iter().enumerate() {
            let when = match e.repeat {
                Repeat::Once(d) => brain::day_label(d, today),
                _ => e.how_often(),
            };
            out.push_str(&format!("\n{}. {} {} {}", i + 1, when, brain::hm(e.min), e.text));
        }
        out.push_str("\nHapus dengan: hapus jadwal <nomor>");
        self.k.listed = items.into_iter().map(|(_, e)| e).collect();
        out
    }

    fn notes_text(&self) -> String {
        let notes = brain::notes_of(&read(&file_beside("catatan.txt")));
        if notes.is_empty() {
            return "Belum ada catatan. Contoh: catat beli kertas A4".into();
        }
        let n = notes.len();
        let start = n.saturating_sub(8);
        let mut out = format!("Catatan ({n}):");
        for (i, (_, t)) in notes.iter().enumerate().skip(start).rev() {
            out.push_str(&format!("\n{}. {}", i + 1, t));
        }
        if start > 0 {
            out.push_str("\nYang lama ada di catatan.txt (ketik: buka catatan)");
        }
        out
    }

    fn delete_note(&mut self, n: usize) -> String {
        let path = file_beside("catatan.txt");
        let text = read(&path);
        let mut k = 0;
        let mut gone = String::new();
        let keep: Vec<&str> = text
            .lines()
            .filter(|l| {
                if l.trim().is_empty() || l.trim_start().starts_with('#') {
                    return true;
                }
                k += 1;
                if k == n {
                    gone = brain::notes_of(l).first().map(|x| x.1.clone()).unwrap_or_default();
                    false
                } else {
                    true
                }
            })
            .collect();
        if gone.is_empty() {
            return "Nomor catatan itu tidak ada. Lihat nomornya dengan: catatan".into();
        }
        let _ = std::fs::write(&path, keep.join("\r\n") + "\r\n");
        format!("Catatan dihapus: {gone}")
    }

    fn start_search(&mut self, query: &str, open: bool) -> String {
        self.k.search_id = self.k.search_id.wrapping_add(1);
        let id = self.k.search_id;
        let mut roots: Vec<PathBuf> = [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads]
            .into_iter()
            .filter_map(known_folder)
            .collect();
        for (_, v) in shortcuts() {
            let p = PathBuf::from(&v);
            if p.is_dir() && !roots.contains(&p) {
                roots.push(p);
            }
        }
        let recent = known_folder(&FOLDERID_Recent);
        let q = query.to_string();
        let target = ask::hwnd();
        let raw = target.0 as isize;
        std::thread::spawn(move || {
            let hits = search(roots, recent, q.clone());
            if let Ok(mut g) = FOUND.lock() {
                *g = Some(Found { id, open, query: q, hits });
            }
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), ask::WM_APP_FOUND, WPARAM(0), LPARAM(0));
            }
        });
        format!("Mencari \"{query}\" di Desktop, Dokumen dan Unduhan…")
    }

    /// The background search has finished: open the one clear match, or list what was found.
    pub(crate) fn kapi_found(&mut self) -> String {
        let Some(f) = FOUND.lock().ok().and_then(|mut g| g.take()) else { return String::new() };
        if f.id != self.k.search_id {
            return String::new();
        }
        if f.hits.is_empty() {
            self.k.picks.clear();
            return format!("Aku tidak menemukan \"{}\" di Desktop, Dokumen, Unduhan atau file yang baru dibuka. Kamu bisa tambah nama singkatnya di pintasan.txt.", f.query);
        }
        let clear = f.hits.len() == 1 || brain::match_score(&display_name(&f.hits[0]), &f.query) == Some(0) && f.hits.get(1).map_or(true, |h| brain::match_score(&display_name(h), &f.query) != Some(0));
        if f.open && clear && ask::is_open() {
            let p = f.hits[0].clone();
            self.k.picks = f.hits;
            return self.open_path(&p);
        }
        let out = format!("Ketemu {}. Ketik nomornya untuk membuka:\n{}", f.hits.len(), list_text(&f.hits));
        self.k.picks = f.hits;
        out
    }

    fn open_path(&mut self, p: &Path) -> String {
        if shell_open(&p.display().to_string()) {
            ask::close();
            format!("Membuka {}.", display_name(p))
        } else {
            format!("{} tidak bisa dibuka. Mungkin sudah dipindah atau dihapus.", display_name(p))
        }
    }

    fn open_thing(&mut self, what: &str) -> String {
        let w = what.trim().trim_matches(['"', '\'']).to_string();
        let low = w.to_lowercase();
        if low.is_empty() {
            return "Mau buka apa? Contoh: buka unduhan, buka chrome, buka laporan akhir".into();
        }
        if matches!(low.as_str(), "pengaturan" | "pengaturan pulau" | "pengaturan island" | "pengaturan kapi") {
            open_in_notepad(&self.cfg_path.clone());
            ask::close();
            return "Membuka pengaturan.".into();
        }
        if matches!(low.as_str(), "folder kapi" | "folder program" | "folder island") {
            if let Some(dir) = exe_path().parent() {
                return self.open_path(&dir.to_path_buf());
            }
        }
        if let Some(dir) = folder_word(&low) {
            return self.open_path(&dir);
        }
        if let Some((_, v)) = shortcuts().into_iter().find(|(k, _)| *k == low) {
            let ok = shell_open(&v);
            if ok {
                ask::close();
                return format!("Membuka {w}.");
            }
            return format!("Alamat untuk \"{w}\" di pintasan.txt tidak bisa dibuka. Coba periksa lagi.");
        }
        // apps in the control centre (pinned or running)
        self.refresh_dock();
        let item = self
            .d
            .dock
            .items
            .iter()
            .filter_map(|it| brain::match_score(&it.name, &low).filter(|s| *s <= 1).map(|s| (s, it)))
            .min_by_key(|(s, _)| *s)
            .map(|(_, it)| it);
        if let Some(it) = item {
            if it.running() {
                dock::activate(&it);
            } else {
                dock::launch(&it.path);
            }
            ask::close();
            return format!("Membuka {}.", it.name);
        }
        if let Some(app) = app_word(&low) {
            if shell_open(app) {
                ask::close();
                return format!("Membuka {w}.");
            }
        }
        self.start_search(&w, true)
    }

    /// Answers one typed line. Returns what Kapi says back in the box.
    pub(crate) fn kapi_command(&mut self, input: &str) -> String {
        let (now, year, _) = now_parts();
        let mut cmd = brain::parse_command(input, year);
        self.touch();
        // Kapi just asked "what, and when?" for a reminder: this line is the answer
        if let Some((at, said)) = self.k.pending_remind.take() {
            if at.elapsed() < Duration::from_secs(90) && matches!(cmd, Cmd::Unknown | Cmd::Remind(_) | Cmd::Pick(_)) {
                let words = match &cmd {
                    Cmd::Remind(p) if !p.text.is_empty() || p.clock.is_some() || p.after_min.is_some() || p.part.is_some() => None,
                    _ => Some(format!("{input} {said}")),
                };
                if let Some(w) = words {
                    cmd = Cmd::Remind(brain::parse_plan(w.trim(), year));
                }
            }
        }
        match cmd {
            Cmd::Help => brain::HELP.to_string(),
            Cmd::Hello => self.line("halo", &[]),
            Cmd::Thanks => self.line("terima_kasih", &[]),
            Cmd::HowAreYou => self.line("kabar_kapi", &[]),
            Cmd::Mood(m) => {
                self.k.checkin_day = wake_day(now);
                self.k.state_dirty = true;
                let key = match m {
                    Mood::Good => "kabar_baik",
                    Mood::Okay => "kabar_biasa",
                    Mood::Tired => "kabar_capek",
                };
                self.line(key, &[])
            }
            Cmd::Time => format!("Sekarang jam {}.", brain::hm(brain::min_of(now))),
            Cmd::Date => {
                let day = brain::day_of(now);
                let (y, m, d) = brain::civil_from_days(day);
                format!("Hari ini {}, {} {} {}.", brain::DAY_NAMES[brain::weekday(day) as usize], d, MONTH_NAMES[(m as usize).clamp(1, 12) - 1], y)
            }
            Cmd::Battery => match self.battery {
                Some((p, true)) => format!("Baterai {p}%, sedang dicas."),
                Some((p, false)) => format!("Baterai {p}%, tidak dicas."),
                None => "Aku tidak menemukan baterai di laptop ini.".into(),
            },
            Cmd::Open(what) => self.open_thing(&what),
            Cmd::Find(what) => self.start_search(&what, false),
            Cmd::Pick(n) => match self.k.picks.get(n.wrapping_sub(1)).cloned() {
                Some(p) => self.open_path(&p),
                None if self.k.picks.is_empty() => "Belum ada daftar. Coba: cari nama file".into(),
                None => format!("Pilih nomor 1 sampai {}.", self.k.picks.len()),
            },
            Cmd::Remind(plan) => match brain::resolve(&plan, now) {
                Ok(e) => {
                    if self.add_entry(&e) {
                        let today = brain::day_of(now);
                        if let Repeat::Once(d) = e.repeat {
                            self.k.fresh.push((brain::stamp(d, e.min), e.text.clone()));
                            format!("Siap, aku ingatkan {} jam {}: {}.", brain::day_label(d, today), brain::hm(e.min), e.text)
                        } else {
                            format!("Siap, {} jam {}: {}.", e.how_often(), brain::hm(e.min), e.text)
                        }
                    } else {
                        "Jadwal tidak bisa disimpan. Mungkin folder program tidak boleh ditulisi; coba pindahkan program ke folder lain.".into()
                    }
                }
                Err("jam") => {
                    self.k.pending_remind = Some((Instant::now(), plan.text.clone()));
                    if plan.text.is_empty() {
                        "Oke! Mau diingatkan apa, dan jam berapa? Contoh: jam 8 malam belajar.".into()
                    } else {
                        format!("Oke, aku ingatkan {}. Jam berapa? Contoh: jam 7 pagi, atau 30 menit lagi.", plan.text)
                    }
                }
                Err("lewat") => "Waktu itu sudah lewat. Coba jam atau tanggal lain.".into(),
                Err(_) => "Waktunya belum aku pahami. Contoh: ingatkan 2 jam lagi cek oven.".into(),
            },
            Cmd::List(off) => self.list_day(off),
            Cmd::ListAll => self.list_all(),
            Cmd::Delete(n) => {
                if n == 0 {
                    return "Tulis nomornya, contoh: hapus jadwal 2. Lihat nomornya dengan: semua jadwal".into();
                }
                if self.k.listed.is_empty() {
                    let _ = self.list_all();
                }
                match self.k.listed.get(n - 1).cloned() {
                    Some(e) if self.remove_entry(&e) => {
                        self.k.listed.clear();
                        format!("Jadwal dihapus: {} {}.", brain::hm(e.min), e.text)
                    }
                    Some(_) => "Jadwal itu sudah tidak ada di jadwal.txt.".into(),
                    None => "Nomor itu tidak ada. Lihat nomornya dengan: semua jadwal".into(),
                }
            }
            Cmd::Note(t) => {
                if append_line(&file_beside("catatan.txt"), NOTES_HEAD, &brain::note_line(now, &t)) {
                    format!("Dicatat: {t}")
                } else {
                    "Catatan tidak bisa disimpan di folder program.".into()
                }
            }
            Cmd::Notes => self.notes_text(),
            Cmd::NoteDelete(n) if n == 0 => "Tulis nomornya, contoh: hapus catatan 2".into(),
            Cmd::NoteDelete(n) => self.delete_note(n),
            Cmd::NotesOpen => {
                let p = file_beside("catatan.txt");
                ensure_file(&p, NOTES_HEAD);
                open_in_notepad(&p);
                ask::close();
                "Membuka catatan.txt.".into()
            }
            Cmd::ScheduleOpen => {
                let p = file_beside("jadwal.txt");
                ensure_file(&p, SCHEDULE_HEAD);
                ensure_file(&file_beside("pintasan.txt"), SHORTCUTS_HEAD);
                open_in_notepad(&p);
                ask::close();
                "Membuka jadwal.txt.".into()
            }
            Cmd::Focus(n) => {
                let mins = n.map(|m| m as f32).unwrap_or(self.cfg.focus_minutes);
                self.start_focus(mins);
                format!("Timer fokus {} menit dimulai. Aku diam dulu sampai selesai.", mins.round() as u32)
            }
            Cmd::FocusStop => {
                if self.d.pomo.take().is_some() {
                    self.render();
                    "Timer fokus dihentikan.".into()
                } else {
                    "Timer fokus memang tidak sedang jalan.".into()
                }
            }
            Cmd::Mode(w) => match Profile::parse(&w) {
                Some(p) => {
                    self.set_profile(p);
                    format!("Mode {} dipakai sekarang.", p.word())
                }
                None => "Modenya: otomatis, biasa, game, atau fokus.".into(),
            },
            Cmd::Mute(true) => {
                self.set_kapi_comments(false);
                "Oke, aku diam. Pengingat jadwal tetap muncul. Ketik \"boleh komentar\" kalau mau aku bicara lagi.".into()
            }
            Cmd::Mute(false) => {
                self.set_kapi_comments(true);
                "Asyik, aku boleh komentar lagi.".into()
            }
            Cmd::Dash => {
                ask::close();
                self.open_dash(true);
                "Membuka pusat kontrol.".into()
            }
            Cmd::Media(act) => {
                if self.media.is_none() || self.media_info.title.is_empty() {
                    return "Belum ada lagu atau video yang bisa aku atur.".into();
                }
                let playing = self.media_info.playing;
                match act {
                    MediaAct::Play if playing => "Lagunya sudah diputar.".into(),
                    MediaAct::Pause if !playing => "Lagunya sudah dijeda.".into(),
                    MediaAct::Play | MediaAct::Pause => {
                        if let Some(h) = &self.media {
                            h.send(MediaCmd::TogglePlayPause);
                        }
                        self.media_info.playing = !playing;
                        self.mascot_sync();
                        if playing { "Oke, dijeda.".into() } else { "Oke, diputar lagi.".into() }
                    }
                    MediaAct::Next | MediaAct::Previous => {
                        if let Some(h) = &self.media {
                            h.send(if act == MediaAct::Next { MediaCmd::Next } else { MediaCmd::Previous });
                        }
                        self.hop();
                        if act == MediaAct::Next { "Oke, lagu berikutnya.".into() } else { "Oke, lagu sebelumnya.".into() }
                    }
                }
            }
            Cmd::Volume(act) => {
                let (level, muted) = self.vol_last.unwrap_or((0.5, false));
                match act {
                    VolAct::Up => {
                        let l = (level + 0.1).min(1.0);
                        self.set_volume(l, Some(false));
                        format!("Oke, volume {}%.", (l * 100.0).round())
                    }
                    VolAct::Down => {
                        let l = (level - 0.1).max(0.0);
                        self.set_volume(l, None);
                        format!("Oke, volume {}%.", (l * 100.0).round())
                    }
                    VolAct::Set(n) => {
                        self.set_volume(n as f32 / 100.0, Some(false));
                        format!("Oke, volume {n}%.")
                    }
                    VolAct::Mute => {
                        self.set_volume(level, Some(true));
                        "Oke, laptop disenyapkan.".into()
                    }
                    VolAct::Unmute => {
                        self.set_volume(level, Some(false));
                        if muted { "Oke, suaranya nyala lagi.".into() } else { "Suaranya sudah nyala.".into() }
                    }
                }
            }
            Cmd::Lock => {
                ask::close();
                if unsafe { LockWorkStation() }.is_ok() {
                    "Laptop dikunci.".into()
                } else {
                    "Laptop tidak bisa dikunci dari sini. Tekan Windows+L.".into()
                }
            }
            Cmd::Screenshot => {
                ask::close();
                if shell_open("ms-screenclip:") {
                    "Pilih bagian layar yang mau diambil.".into()
                } else {
                    "Alat tangkap layar tidak terbuka. Tekan Windows+Shift+S.".into()
                }
            }
            Cmd::Web(q) => {
                let (base, q, place) = match q.strip_prefix("youtube:") {
                    Some(y) => ("https://www.youtube.com/results?search_query=", y.to_string(), "YouTube"),
                    None => ("https://www.google.com/search?q=", q, "Google"),
                };
                if q.trim().is_empty() {
                    return "Mau cari apa?".into();
                }
                ask::close();
                let url = format!("{base}{}", url_query(&q));
                if shell_open(&url) {
                    format!("Mencari \"{q}\" di {place}.")
                } else {
                    "Browser tidak bisa dibuka.".into()
                }
            }
            Cmd::Listen(on) => {
                if on {
                    if self.cfg.listen == config::Listen::Off {
                        self.set_listen(config::Listen::Key);
                    }
                    self.listen_now();
                    "Aku dengarkan. Silakan bicara.".into()
                } else {
                    listen::disarm();
                    self.set_listen(config::Listen::Off);
                    "Oke, aku berhenti mendengarkan. Mikrofon mati.".into()
                }
            }
            Cmd::Voice(on) => {
                self.set_kapi_voice(on);
                if on {
                    let t = "Oke, aku bicara pakai suara lagi.".to_string();
                    self.speak_now(&t);
                    t
                } else {
                    self.k.spoke = true;
                    "Oke, aku menulis saja dulu. Ketik suara nyala kalau mau dengar suaraku lagi.".into()
                }
            }
            Cmd::VoiceTest => {
                if !self.cfg.voice {
                    "Suaraku sedang mati. Ketik suara nyala dulu.".into()
                } else {
                    let name = self.cfg.kapi_name.trim().to_string();
                    let t = if name.is_empty() {
                        "Halo, ini suaraku. Kedengaran jelas?".to_string()
                    } else {
                        format!("Halo {name}, ini suaraku. Kedengaran jelas?")
                    };
                    self.speak_now(&t);
                    format!("{t}\nKetik daftar suara untuk melihat suara yang aku pakai.")
                }
            }
            Cmd::VoiceList => {
                self.k.spoke = true;
                self.voice_list()
            }
            Cmd::Outfit(w) => self.outfit_answer(&w),
            Cmd::Repeat => {
                let t = self.k.last_spoken.clone();
                if t.is_empty() {
                    "Belum ada yang aku bilang.".into()
                } else {
                    if self.cfg.voice {
                        self.speak_now(&t);
                    } else {
                        self.k.spoke = true;
                    }
                    t
                }
            }
            Cmd::Unknown => self.line("tidak_paham", &[]),
        }
    }
}

/// True when the hour `h` falls in a (from, to) range that may wrap past midnight.
fn in_hours(range: Option<(u32, u32)>, h: u32) -> bool {
    match range {
        Some((from, to)) if from != to => {
            if from < to {
                h >= from && h < to
            } else {
                h >= from || h < to
            }
        }
        _ => false,
    }
}
