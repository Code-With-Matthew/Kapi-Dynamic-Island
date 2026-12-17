use std::path::Path;

#[derive(Clone, Copy, PartialEq)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hover {
    /// Pill reacts (accent ring, mascot looks at the cursor) and stays clickable.
    Interactive,
    /// Pill fades and lets clicks through while the cursor is over it (compact only).
    Fade,
    Off,
}

/// When the large music panel (album art, progress, controls) opens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Player {
    /// Opens while the cursor rests on the music pill, or after a click on the song title.
    Hover,
    /// Always shown while music is playing, in place of the small music pill.
    Always,
    /// Only opens when the song title is clicked.
    Click,
    Off,
}

/// How the island fits around the windows under it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Adapt {
    /// Tucks into the title bar of a maximized window, steps aside for a window that reaches under it.
    Smart,
    /// Keeps a strip at the top of the screen for itself, so maximized windows start below it.
    Reserve,
    /// Always floats on top, as before.
    Off,
}

/// What a click on the small pill opens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CompactClick {
    /// The control centre (open windows, pinned apps, Start, search, system numbers).
    Dash,
    /// The short date and battery line, as in the first version.
    Info,
}

/// Which way the island behaves: chosen by hand, or picked from the app in front.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Profile {
    Auto,
    Normal,
    Game,
    Focus,
}

impl Profile {
    pub fn parse(v: &str) -> Option<Profile> {
        match v.trim().to_ascii_lowercase().as_str() {
            "otomatis" | "auto" | "pintar" => Some(Profile::Auto),
            "biasa" | "normal" | "kerja" => Some(Profile::Normal),
            "game" | "main" | "gim" => Some(Profile::Game),
            "fokus" | "focus" | "coding" | "ngoding" | "produktif" => Some(Profile::Focus),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Profile::Auto => "otomatis",
            Profile::Normal => "biasa",
            Profile::Game => "game",
            Profile::Focus => "fokus",
        }
    }
}

/// Splits a `;` or `,` separated list, dropping empty items.
pub fn split_list(v: &str) -> Vec<String> {
    v.split([';', ','])
        .map(|s| s.trim().trim_matches('"').trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Reads a key combination like "Alt+`", "Ctrl+Shift+Space" or "Win+F12".
/// Returns the modifier flags (Alt 1, Ctrl 2, Shift 4, Win 8) and the virtual key code.
pub fn parse_hotkey(v: &str) -> Option<(u32, u32)> {
    let v = v.trim();
    if v.is_empty() || parse_bool(v) == Some(false) {
        return None;
    }
    let mut mods = 0u32;
    let mut key = None;
    // a "+" key on its own is written as "Alt++"; split on "+" that has something before it
    let parts: Vec<&str> = if let Some(stripped) = v.strip_suffix("++") {
        let mut p: Vec<&str> = stripped.split('+').collect();
        p.push("+");
        p
    } else {
        v.split('+').collect()
    };
    for part in parts {
        let t = part.trim();
        let l = t.to_ascii_lowercase();
        match l.as_str() {
            "alt" => mods |= 1,
            "ctrl" | "control" | "ctl" => mods |= 2,
            "shift" => mods |= 4,
            "win" | "windows" | "super" => mods |= 8,
            "" => {}
            _ => key = vk_of(&l),
        }
    }
    let key = key?;
    if mods == 0 {
        return None;
    }
    Some((mods, key))
}

fn vk_of(k: &str) -> Option<u32> {
    let b = k.as_bytes();
    if b.len() == 1 {
        let c = b[0];
        return match c {
            b'a'..=b'z' => Some((c - b'a' + 0x41) as u32),
            b'0'..=b'9' => Some(c as u32),
            b'`' | b'~' => Some(0xC0),
            b'-' => Some(0xBD),
            b'=' | b'+' => Some(0xBB),
            b'[' => Some(0xDB),
            b']' => Some(0xDD),
            b'\\' => Some(0xDC),
            b';' => Some(0xBA),
            b'\'' => Some(0xDE),
            b',' => Some(0xBC),
            b'.' => Some(0xBE),
            b'/' => Some(0xBF),
            _ => None,
        };
    }
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x70 + n - 1);
        }
    }
    match k {
        "space" | "spasi" => Some(0x20),
        "tab" => Some(0x09),
        "esc" | "escape" => Some(0x1B),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "insert" | "ins" => Some(0x2D),
        "pause" => Some(0x13),
        "backtick" | "grave" => Some(0xC0),
        _ => None,
    }
}

#[derive(Clone)]
pub struct Config {
    pub anchor: Anchor,
    pub offset_x: i32,
    pub offset_y: i32,
    pub compact_width: i32,
    pub compact_height: i32,
    pub media_width: i32,
    pub media_height: i32,
    pub volume_width: i32,
    pub info_width: i32,
    pub player: Player,
    pub player_width: i32,
    pub player_height: i32,
    pub player_radius: i32,
    pub player_seconds: f32,
    pub show_album_art: bool,
    pub background: u32,
    pub text_color: u32,
    pub accent_color: u32,
    pub battery_low_color: u32,
    pub charging_color: u32,
    pub opacity: u8,
    pub border: bool,
    pub font: String,
    pub font_size: f32,
    pub show_clock: bool,
    pub show_battery: bool,
    pub show_battery_percent: bool,
    pub show_media: bool,
    pub show_volume: bool,
    pub clock_24h: bool,
    pub show_seconds: bool,
    pub volume_seconds: f32,
    pub media_paused_seconds: f32,
    pub hide_in_fullscreen: bool,
    pub click_through: bool,
    pub hover: Hover,
    pub scroll_volume: bool,
    pub show_mascot: bool,
    pub shadow: bool,
    pub mascot_dance: bool,
    pub info_seconds: f32,
    pub animation: bool,
    pub start_with_windows: bool,
    pub adapt: Adapt,
    pub strip_color: bool,
    pub mascot_fps: u32,
    pub compact_click: CompactClick,
    pub dash_hotkey: Option<(u32, u32)>,
    pub dash_width: i32,
    pub dash_height: i32,
    pub pinned: Vec<String>,
    pub hide_taskbar: bool,
    pub profile: Profile,
    pub game_apps: Vec<String>,
    pub focus_apps: Vec<String>,
    pub game_pill: bool,
    pub focus_minutes: f32,
    pub break_minutes: f32,
    pub track_app_time: bool,
    /// Kapi comments on what happens (greetings, long sessions, battery); reminders still show when off
    pub kapi_comments: bool,
    pub kapi_per_hour: u32,
    pub kapi_name: String,
    pub kapi_hotkey: Option<(u32, u32)>,
    /// minutes of use without a real break before Kapi suggests one (0 = never)
    pub kapi_break_after: u32,
    /// minutes before a dated schedule item that Kapi gives a heads-up (0 = only at the time)
    pub remind_before: u32,
    pub kapi_checkin: bool,
    pub kapi_late_hour: u32,
    pub say_width: i32,
    /// Kapi speaks out loud (recordings, a Piper voice or a Windows voice), all offline
    pub voice: bool,
    pub voice_engine: VoiceEngine,
    pub voice_name: String,
    pub voice_gender: VoiceGender,
    /// 1.0 = normal speed
    pub voice_rate: f32,
    /// 1.0 = normal pitch
    pub voice_pitch: f32,
    pub voice_volume: u32,
    /// hours (from, to) when Kapi stays silent and only shows text
    pub voice_quiet: Option<(u32, u32)>,
    /// only reminders and warnings are spoken, not chatter
    pub voice_only_notices: bool,
    pub voice_answers: bool,
    /// Kapi's clothes: chosen by mode and time, or one kept on all the time
    pub outfit: OutfitPick,
    /// hours (from, to) when Kapi wears pyjamas
    pub sleep_outfit_hours: Option<(u32, u32)>,
    /// when the microphone listens for "hai Kapi": never, only after the key, or all the time
    pub listen: Listen,
    /// the key that makes Kapi listen for one command
    pub listen_hotkey: Option<(u32, u32)>,
    /// keep listening for "hai Kapi" in game mode too
    pub listen_in_game: bool,
    /// language the speech is written down in (Whisper's code), "id" for Indonesian
    pub listen_language: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Listen {
    /// the microphone stays off
    Off,
    /// the microphone opens only after the listen key, for one command
    Key,
    /// the microphone listens for "hai Kapi" all the time (and after the key)
    Always,
}

impl Listen {
    pub fn parse(v: &str) -> Option<Listen> {
        match v.trim().to_ascii_lowercase().as_str() {
            "mati" | "tidak" | "off" | "no" | "false" | "0" => Some(Listen::Off),
            "tombol" | "key" | "tekan" | "hotkey" => Some(Listen::Key),
            "selalu" | "always" | "ya" | "on" | "nyala" | "aktif" => Some(Listen::Always),
            _ => None,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            Listen::Off => "mati",
            Listen::Key => "tombol",
            Listen::Always => "selalu",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OutfitPick {
    Auto,
    Casual,
    Coding,
    Work,
    Game,
    Sleep,
}

impl OutfitPick {
    pub fn parse(v: &str) -> Option<OutfitPick> {
        match v.trim().to_ascii_lowercase().as_str() {
            "otomatis" | "auto" | "pintar" => Some(OutfitPick::Auto),
            "biasa" | "santai" | "hoodie" | "casual" => Some(OutfitPick::Casual),
            "ngoding" | "koding" | "coding" | "code" => Some(OutfitPick::Coding),
            "kerja" | "kantor" | "jas" | "work" => Some(OutfitPick::Work),
            "game" | "gaming" | "main" => Some(OutfitPick::Game),
            "tidur" | "piyama" | "malam" | "sleep" | "pajamas" => Some(OutfitPick::Sleep),
            _ => None,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            OutfitPick::Auto => "otomatis",
            OutfitPick::Casual => "biasa",
            OutfitPick::Coding => "ngoding",
            OutfitPick::Work => "kerja",
            OutfitPick::Game => "game",
            OutfitPick::Sleep => "tidur",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceEngine {
    Auto,
    Recordings,
    Piper,
    Windows,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceGender {
    Female,
    Male,
    Any,
}

/// "22-6" -> Some((22, 6)); "tidak" -> None
pub fn parse_hours(v: &str) -> Option<Option<(u32, u32)>> {
    let v = v.trim().to_ascii_lowercase();
    if parse_bool(&v) == Some(false) || v.is_empty() || v == "-" {
        return Some(None);
    }
    let (a, b) = v.split_once('-')?;
    let h = |x: &str| x.trim().split(['.', ':']).next().and_then(|t| t.trim().parse::<u32>().ok()).filter(|h| *h <= 24);
    Some(Some((h(a)? % 24, h(b)? % 24)))
}

pub const DEFAULT_FOCUS_APPS: &str = "code.exe; devenv.exe; idea64.exe; pycharm64.exe; clion64.exe; rider64.exe; studio64.exe; sublime_text.exe; notepad++.exe; WindowsTerminal.exe; winword.exe; excel.exe; powerpnt.exe; obsidian.exe; notion.exe; figma.exe";

impl Default for Config {
    fn default() -> Self {
        Config {
            anchor: Anchor::Center,
            offset_x: 0,
            offset_y: 6,
            compact_width: 180,
            compact_height: 32,
            media_width: 360,
            media_height: 56,
            volume_width: 270,
            info_width: 300,
            player: Player::Hover,
            player_width: 380,
            player_height: 160,
            player_radius: 32,
            player_seconds: 0.0,
            show_album_art: true,
            background: 0xFF000000,
            text_color: 0xFFFFFFFF,
            accent_color: 0xFF0A84FF,
            battery_low_color: 0xFFFF453A,
            charging_color: 0xFF30D158,
            opacity: 255,
            border: true,
            font: "Segoe UI".to_string(),
            font_size: 13.0,
            show_clock: true,
            show_battery: true,
            show_battery_percent: true,
            show_media: true,
            show_volume: true,
            clock_24h: true,
            show_seconds: false,
            volume_seconds: 1.8,
            media_paused_seconds: 10.0,
            hide_in_fullscreen: true,
            click_through: false,
            hover: Hover::Interactive,
            scroll_volume: true,
            show_mascot: true,
            shadow: true,
            mascot_dance: true,
            info_seconds: 4.0,
            animation: true,
            start_with_windows: false,
            adapt: Adapt::Smart,
            strip_color: true,
            mascot_fps: 60,
            compact_click: CompactClick::Dash,
            dash_hotkey: Some((1, 0xC0)),
            dash_width: 620,
            dash_height: 320,
            pinned: Vec::new(),
            hide_taskbar: false,
            profile: Profile::Auto,
            game_apps: Vec::new(),
            focus_apps: split_list(DEFAULT_FOCUS_APPS),
            game_pill: true,
            focus_minutes: 25.0,
            break_minutes: 5.0,
            track_app_time: true,
            kapi_comments: true,
            kapi_per_hour: 4,
            kapi_name: String::new(),
            kapi_hotkey: Some((1, 0x4B)),
            kapi_break_after: 120,
            remind_before: 10,
            kapi_checkin: true,
            kapi_late_hour: 23,
            say_width: 400,
            voice: true,
            voice_engine: VoiceEngine::Auto,
            voice_name: String::new(),
            voice_gender: VoiceGender::Female,
            voice_rate: 1.0,
            voice_pitch: 1.0,
            voice_volume: 80,
            voice_quiet: Some((22, 6)),
            voice_only_notices: false,
            voice_answers: true,
            outfit: OutfitPick::Auto,
            sleep_outfit_hours: Some((22, 5)),
            listen: Listen::Off,
            listen_hotkey: Some((1, 0x4C)),
            listen_in_game: false,
            listen_language: "id".into(),
        }
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "ya" | "yes" | "on" | "1" | "aktif" => Some(true),
        "false" | "tidak" | "no" | "off" | "0" | "mati" => Some(false),
        _ => None,
    }
}

fn parse_color(v: &str) -> Option<u32> {
    let h = v.trim().trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(0xFF00_0000 | n),
        8 => Some(n),
        3 => {
            let r = (n >> 8) & 0xF;
            let g = (n >> 4) & 0xF;
            let b = n & 0xF;
            Some(0xFF00_0000 | (r * 17) << 16 | (g * 17) << 8 | (b * 17))
        }
        _ => None,
    }
}

fn parse_int(v: &str, lo: i32, hi: i32) -> Option<i32> {
    v.parse::<f32>().ok().map(|f| (f.round() as i32).clamp(lo, hi))
}

fn parse_f32(v: &str, lo: f32, hi: f32) -> Option<f32> {
    v.parse::<f32>().ok().map(|f| f.clamp(lo, hi))
}

/// Reads the settings file as text, whether Notepad saved it as UTF-8 or as UTF-16.
pub fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let wide: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&wide)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// Writes `key = value` in place of the first line that sets one of `keys` (other such lines are dropped),
/// or adds it at the end. Notes and every other line stay as they were.
pub fn set_key(text: &str, keys: &[&str], key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut done = false;
    for raw in text.lines() {
        let line = raw.trim_start_matches('\u{feff}').trim();
        let sets = !line.starts_with('#')
            && !line.starts_with(';')
            && line.split_once('=').is_some_and(|(k, _)| keys.iter().any(|x| k.trim().eq_ignore_ascii_case(x)));
        if sets {
            if !done {
                out.push(format!("{key} = {value}"));
                done = true;
            }
            continue;
        }
        out.push(raw.to_string());
    }
    if !done {
        out.push(format!("{key} = {value}"));
    }
    let mut s = out.join(nl);
    s.push_str(nl);
    s
}

impl Config {
    pub fn load(path: &Path) -> Option<Config> {
        Some(Config::parse(&read_text(path)?))
    }

    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        for raw in text.lines() {
            let line = raw.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim().trim_matches('"').trim();
                c.set(&k, v);
            }
        }
        c
    }

    fn set(&mut self, k: &str, v: &str) {
        match k {
            "position" => {
                self.anchor = match v.to_ascii_lowercase().as_str() {
                    "kiri" | "left" | "top-left" | "atas-kiri" => Anchor::Left,
                    "kanan" | "right" | "top-right" | "atas-kanan" => Anchor::Right,
                    _ => Anchor::Center,
                }
            }
            "offset_x" => set_opt(&mut self.offset_x, parse_int(v, -4000, 4000)),
            "offset_y" => set_opt(&mut self.offset_y, parse_int(v, -200, 4000)),
            "compact_width" => set_opt(&mut self.compact_width, parse_int(v, 40, 1200)),
            "compact_height" => set_opt(&mut self.compact_height, parse_int(v, 16, 200)),
            "media_width" => set_opt(&mut self.media_width, parse_int(v, 80, 1600)),
            "media_height" => set_opt(&mut self.media_height, parse_int(v, 16, 300)),
            "volume_width" => set_opt(&mut self.volume_width, parse_int(v, 80, 1600)),
            "info_width" => set_opt(&mut self.info_width, parse_int(v, 80, 1600)),
            "player" | "panel" => {
                self.player = match v.to_ascii_lowercase().as_str() {
                    "selalu" | "always" => Player::Always,
                    "klik" | "click" => Player::Click,
                    "tidak" | "off" | "mati" | "no" | "false" | "0" => Player::Off,
                    _ => Player::Hover,
                }
            }
            "player_width" => set_opt(&mut self.player_width, parse_int(v, 160, 1600)),
            "player_height" => set_opt(&mut self.player_height, parse_int(v, 90, 400)),
            "player_radius" => set_opt(&mut self.player_radius, parse_int(v, 0, 200)),
            "player_seconds" => set_opt(&mut self.player_seconds, parse_f32(v, 0.0, 60.0)),
            "show_album_art" => set_opt(&mut self.show_album_art, parse_bool(v)),
            "background" => set_opt(&mut self.background, parse_color(v)),
            "text_color" => set_opt(&mut self.text_color, parse_color(v)),
            "accent_color" => set_opt(&mut self.accent_color, parse_color(v)),
            "battery_low_color" => set_opt(&mut self.battery_low_color, parse_color(v)),
            "charging_color" => set_opt(&mut self.charging_color, parse_color(v)),
            "opacity" => {
                if let Some(p) = parse_int(v.trim_end_matches('%'), 10, 100) {
                    self.opacity = ((p * 255 + 50) / 100) as u8;
                }
            }
            "border" => set_opt(&mut self.border, parse_bool(v)),
            "font" => {
                if !v.is_empty() {
                    self.font = v.to_string()
                }
            }
            "font_size" => set_opt(&mut self.font_size, parse_f32(v, 6.0, 48.0)),
            "show_clock" => set_opt(&mut self.show_clock, parse_bool(v)),
            "show_battery" => set_opt(&mut self.show_battery, parse_bool(v)),
            "show_battery_percent" => set_opt(&mut self.show_battery_percent, parse_bool(v)),
            "show_media" => set_opt(&mut self.show_media, parse_bool(v)),
            "show_volume" => set_opt(&mut self.show_volume, parse_bool(v)),
            "clock_24h" => set_opt(&mut self.clock_24h, parse_bool(v)),
            "show_seconds" => set_opt(&mut self.show_seconds, parse_bool(v)),
            "volume_seconds" => set_opt(&mut self.volume_seconds, parse_f32(v, 0.3, 30.0)),
            "media_paused_seconds" => set_opt(&mut self.media_paused_seconds, parse_f32(v, 0.0, 3600.0)),
            "hide_in_fullscreen" => set_opt(&mut self.hide_in_fullscreen, parse_bool(v)),
            "click_through" => set_opt(&mut self.click_through, parse_bool(v)),
            "hover" => {
                self.hover = match v.to_ascii_lowercase().as_str() {
                    "pudar" | "fade" | "samar" => Hover::Fade,
                    "tidak" | "off" | "mati" | "no" | "false" | "0" => Hover::Off,
                    _ => Hover::Interactive,
                }
            }
            // older name, kept so an old settings file still works
            "hover_fade" => {
                if let Some(b) = parse_bool(v) {
                    self.hover = if b { Hover::Fade } else { Hover::Off };
                }
            }
            "scroll_volume" => set_opt(&mut self.scroll_volume, parse_bool(v)),
            "show_mascot" => set_opt(&mut self.show_mascot, parse_bool(v)),
            "shadow" | "bayangan" => set_opt(&mut self.shadow, parse_bool(v)),
            "mascot_dance" => set_opt(&mut self.mascot_dance, parse_bool(v)),
            "info_seconds" => set_opt(&mut self.info_seconds, parse_f32(v, 1.0, 60.0)),
            "animation" => set_opt(&mut self.animation, parse_bool(v)),
            "start_with_windows" => set_opt(&mut self.start_with_windows, parse_bool(v)),
            "adapt" | "menyesuaikan" => {
                self.adapt = match v.to_ascii_lowercase().as_str() {
                    "sisihkan" | "reserve" | "appbar" | "ruang" => Adapt::Reserve,
                    "tidak" | "off" | "mati" | "no" | "false" | "0" => Adapt::Off,
                    _ => Adapt::Smart,
                }
            }
            "strip_color" | "warna_ikut_jendela" => set_opt(&mut self.strip_color, parse_bool(v)),
            "mascot_fps" | "fps" => set_opt(&mut self.mascot_fps, parse_int(v, 10, 240).map(|x| x as u32)),
            "compact_click" | "klik_pulau" => {
                self.compact_click = match v.to_ascii_lowercase().as_str() {
                    "info" | "tanggal" => CompactClick::Info,
                    _ => CompactClick::Dash,
                }
            }
            "dash_hotkey" | "tombol_pusat" => self.dash_hotkey = parse_hotkey(v),
            "dash_width" | "pusat_lebar" => set_opt(&mut self.dash_width, parse_int(v, 420, 1400)),
            "dash_height" | "pusat_tinggi" => set_opt(&mut self.dash_height, parse_int(v, 220, 700)),
            "pinned" | "sematkan" => self.pinned = split_list(v),
            "hide_taskbar" | "sembunyikan_taskbar" => set_opt(&mut self.hide_taskbar, parse_bool(v)),
            "mode" | "profil" => set_opt(&mut self.profile, Profile::parse(v)),
            "game_apps" | "aplikasi_game" => self.game_apps = split_list(v),
            "focus_apps" | "aplikasi_fokus" => self.focus_apps = split_list(v),
            "game_pill" | "pil_game" => set_opt(&mut self.game_pill, parse_bool(v)),
            "focus_minutes" | "fokus_menit" => set_opt(&mut self.focus_minutes, parse_f32(v, 1.0, 240.0)),
            "break_minutes" | "istirahat_menit" => set_opt(&mut self.break_minutes, parse_f32(v, 1.0, 120.0)),
            "track_app_time" | "catat_waktu_aplikasi" => set_opt(&mut self.track_app_time, parse_bool(v)),
            "kapi_comments" | "komentar_kapi" => set_opt(&mut self.kapi_comments, parse_bool(v)),
            "kapi_per_hour" | "komentar_per_jam" => set_opt(&mut self.kapi_per_hour, parse_int(v, 0, 30).map(|x| x as u32)),
            "kapi_name" | "nama_panggilan" => self.kapi_name = v.chars().take(24).collect(),
            "kapi_hotkey" | "tombol_kapi" => self.kapi_hotkey = parse_hotkey(v),
            "kapi_break_after" | "ingatkan_istirahat_menit" => set_opt(&mut self.kapi_break_after, parse_int(v, 0, 600).map(|x| x as u32)),
            "remind_before" | "ingatkan_sebelum_menit" => set_opt(&mut self.remind_before, parse_int(v, 0, 240).map(|x| x as u32)),
            "kapi_checkin" | "tanya_kabar" => set_opt(&mut self.kapi_checkin, parse_bool(v)),
            "kapi_late_hour" | "jam_begadang" => set_opt(&mut self.kapi_late_hour, parse_int(v, 0, 24).map(|x| x as u32)),
            "say_width" | "lebar_kapi" => set_opt(&mut self.say_width, parse_int(v, 260, 900)),
            "voice" | "suara_kapi" => set_opt(&mut self.voice, parse_bool(v)),
            "voice_engine" | "mesin_suara" => {
                set_opt(
                    &mut self.voice_engine,
                    match v.to_ascii_lowercase().as_str() {
                        "otomatis" | "auto" => Some(VoiceEngine::Auto),
                        "rekaman" | "recordings" => Some(VoiceEngine::Recordings),
                        "piper" => Some(VoiceEngine::Piper),
                        "windows" | "sapi" => Some(VoiceEngine::Windows),
                        _ => None,
                    },
                )
            }
            "voice_name" | "nama_suara" => self.voice_name = v.chars().take(60).collect(),
            "voice_gender" | "jenis_suara" => {
                set_opt(
                    &mut self.voice_gender,
                    match v.to_ascii_lowercase().as_str() {
                        "perempuan" | "wanita" | "female" | "cewek" => Some(VoiceGender::Female),
                        "laki-laki" | "laki" | "pria" | "male" | "cowok" => Some(VoiceGender::Male),
                        "bebas" | "any" | "apa saja" => Some(VoiceGender::Any),
                        _ => None,
                    },
                )
            }
            "voice_rate" | "kecepatan_suara" => set_opt(&mut self.voice_rate, parse_f32(v, 0.5, 3.0)),
            "voice_pitch" | "nada_suara" => set_opt(&mut self.voice_pitch, parse_f32(v, 0.0, 2.0)),
            "voice_volume" | "volume_suara" => set_opt(&mut self.voice_volume, parse_int(v.trim_end_matches('%'), 0, 100).map(|x| x as u32)),
            "voice_quiet" | "jam_tanpa_suara" => set_opt(&mut self.voice_quiet, parse_hours(v)),
            "voice_only_notices" | "suara_hanya_pengingat" => set_opt(&mut self.voice_only_notices, parse_bool(v)),
            "voice_answers" | "bacakan_jawaban" => set_opt(&mut self.voice_answers, parse_bool(v)),
            "outfit" | "kapi_outfit" | "baju_kapi" => set_opt(&mut self.outfit, OutfitPick::parse(v)),
            "sleep_outfit_hours" | "jam_baju_tidur" => set_opt(&mut self.sleep_outfit_hours, parse_hours(v)),
            "listen" | "dengar" | "dengarkan" => set_opt(&mut self.listen, Listen::parse(v)),
            "listen_hotkey" | "tombol_dengar" => self.listen_hotkey = parse_hotkey(v),
            "listen_in_game" | "dengar_saat_game" => set_opt(&mut self.listen_in_game, parse_bool(v)),
            "listen_language" | "bahasa_dengar" => {
                let l = v.trim().to_ascii_lowercase();
                if (2..=8).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic()) {
                    self.listen_language = l;
                }
            }
            _ => {}
        }
    }
}

fn set_opt<T>(dst: &mut T, v: Option<T>) {
    if let Some(v) = v {
        *dst = v;
    }
}

pub const DEFAULT_INI: &str = include_str!("../dynamic-island.ini");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ini_matches_defaults() {
        let c = Config::parse(DEFAULT_INI);
        let d = Config::default();
        assert!(c.anchor == d.anchor);
        assert_eq!(c.compact_width, d.compact_width);
        assert_eq!(c.media_height, d.media_height);
        assert_eq!(c.background, d.background);
        assert_eq!(c.accent_color, d.accent_color);
        assert_eq!(c.opacity, d.opacity);
        assert_eq!(c.font, d.font);
        assert_eq!(c.hover, d.hover);
        assert_eq!(c.info_width, d.info_width);
        assert_eq!(c.show_mascot, d.show_mascot);
        assert_eq!(c.shadow, d.shadow);
        assert_eq!(c.mascot_dance, d.mascot_dance);
        assert_eq!(c.scroll_volume, d.scroll_volume);
        assert_eq!(c.info_seconds, d.info_seconds);
        assert_eq!(c.volume_width, d.volume_width);
        assert_eq!(c.start_with_windows, d.start_with_windows);
        assert_eq!(c.player, d.player);
        assert_eq!(c.player_width, d.player_width);
        assert_eq!(c.player_height, d.player_height);
        assert_eq!(c.player_radius, d.player_radius);
        assert_eq!(c.player_seconds, d.player_seconds);
        assert_eq!(c.show_album_art, d.show_album_art);
        assert_eq!(c.adapt, d.adapt);
        assert_eq!(c.strip_color, d.strip_color);
        assert_eq!(c.mascot_fps, d.mascot_fps);
        assert_eq!(c.compact_click, d.compact_click);
        assert_eq!(c.dash_hotkey, d.dash_hotkey);
        assert_eq!(c.kapi_hotkey, d.kapi_hotkey);
        assert_eq!(c.kapi_per_hour, d.kapi_per_hour);
        assert_eq!(c.kapi_break_after, d.kapi_break_after);
        assert_eq!(c.remind_before, d.remind_before);
        assert_eq!(c.say_width, d.say_width);
        assert_eq!(c.kapi_name, d.kapi_name);
        assert!(c.kapi_comments && c.kapi_checkin);
        assert_eq!(c.dash_width, d.dash_width);
        assert_eq!(c.dash_height, d.dash_height);
        assert_eq!(c.pinned, d.pinned);
        assert_eq!(c.hide_taskbar, d.hide_taskbar);
        assert_eq!(c.profile, d.profile);
        assert_eq!(c.game_apps, d.game_apps);
        assert_eq!(c.focus_apps, d.focus_apps);
        assert_eq!(c.game_pill, d.game_pill);
        assert_eq!(c.focus_minutes, d.focus_minutes);
        assert_eq!(c.break_minutes, d.break_minutes);
        assert_eq!(c.track_app_time, d.track_app_time);
        assert_eq!(c.voice, d.voice);
        assert_eq!(c.voice_engine, d.voice_engine);
        assert_eq!(c.voice_name, d.voice_name);
        assert_eq!(c.voice_gender, d.voice_gender);
        assert_eq!(c.voice_rate, d.voice_rate);
        assert_eq!(c.voice_pitch, d.voice_pitch);
        assert_eq!(c.voice_volume, d.voice_volume);
        assert_eq!(c.voice_quiet, d.voice_quiet);
        assert_eq!(c.voice_only_notices, d.voice_only_notices);
        assert_eq!(c.voice_answers, d.voice_answers);
        assert_eq!(c.outfit, d.outfit);
        assert_eq!(c.sleep_outfit_hours, d.sleep_outfit_hours);
        assert_eq!(c.listen, d.listen);
        assert_eq!(c.listen_hotkey, d.listen_hotkey);
        assert_eq!(c.listen_in_game, d.listen_in_game);
        assert_eq!(c.listen_language, d.listen_language);
    }

    #[test]
    fn parses_listen() {
        let mut c = Config::default();
        assert_eq!(c.listen, Listen::Off);
        c.set("dengar", "selalu");
        assert_eq!(c.listen, Listen::Always);
        c.set("dengar", "tombol");
        assert_eq!(c.listen, Listen::Key);
        c.set("dengar", "entah");
        assert_eq!(c.listen, Listen::Key);
        c.set("tombol_dengar", "Ctrl+Alt+L");
        assert_eq!(c.listen_hotkey, Some((3, 0x4C)));
        c.set("bahasa_dengar", "en");
        assert_eq!(c.listen_language, "en");
        c.set("bahasa_dengar", "x; rm");
        assert_eq!(c.listen_language, "en");
    }

    #[test]
    fn parses_outfit() {
        assert_eq!(OutfitPick::parse("Ngoding"), Some(OutfitPick::Coding));
        assert_eq!(OutfitPick::parse("piyama"), Some(OutfitPick::Sleep));
        assert_eq!(OutfitPick::parse("topi"), None);
        for o in [OutfitPick::Auto, OutfitPick::Casual, OutfitPick::Coding, OutfitPick::Work, OutfitPick::Game, OutfitPick::Sleep] {
            assert_eq!(OutfitPick::parse(o.word()), Some(o));
        }
    }

    #[test]
    fn parses_hours() {
        assert_eq!(parse_hours("22-6"), Some(Some((22, 6))));
        assert_eq!(parse_hours("21.00 - 05.30"), Some(Some((21, 5))));
        assert_eq!(parse_hours("tidak"), Some(None));
        assert_eq!(parse_hours("abc"), None);
    }

    #[test]
    fn parses_values() {
        let c = Config::parse("position = kanan\nopacity = 50%\nbackground = #112233\nshow_media = tidak\nfont = Consolas\n");
        assert!(c.anchor == Anchor::Right);
        assert_eq!(c.opacity, 128);
        assert_eq!(c.background, 0xFF112233);
        assert!(!c.show_media);
        assert_eq!(c.font, "Consolas");
        assert_eq!(Config::parse("hover = pudar\n").hover, Hover::Fade);
        assert_eq!(Config::parse("hover = tidak\n").hover, Hover::Off);
        assert_eq!(Config::parse("hover_fade = ya\n").hover, Hover::Fade);
        assert!(!Config::parse("show_mascot = tidak\n").show_mascot);
        assert!(!Config::parse("shadow = tidak\n").shadow);
        assert_eq!(Config::parse("player = selalu\n").player, Player::Always);
        assert_eq!(Config::parse("player = klik\n").player, Player::Click);
        assert_eq!(Config::parse("player = tidak\n").player, Player::Off);
        assert_eq!(Config::parse("player = arahkan\n").player, Player::Hover);
        assert_eq!(Config::parse("adapt = sisihkan\n").adapt, Adapt::Reserve);
        assert_eq!(Config::parse("adapt = tidak\n").adapt, Adapt::Off);
        assert_eq!(Config::parse("adapt = pintar\n").adapt, Adapt::Smart);
        assert_eq!(Config::parse("mascot_fps = 30\n").mascot_fps, 30);
        assert_eq!(Config::parse("klik_pulau = info\n").compact_click, CompactClick::Info);
        assert_eq!(Config::parse("mode = fokus\n").profile, Profile::Focus);
        assert_eq!(Config::parse("mode = game\n").profile, Profile::Game);
        assert_eq!(Config::parse("sematkan = C:\\a.exe; D:\\b.lnk ;\n").pinned, vec!["C:\\a.exe".to_string(), "D:\\b.lnk".to_string()]);
        assert_eq!(parse_hotkey("Alt+`"), Some((1, 0xC0)));
        assert_eq!(parse_hotkey("Ctrl+Shift+Space"), Some((6, 0x20)));
        assert_eq!(parse_hotkey("Win+F12"), Some((8, 0x7B)));
        assert_eq!(parse_hotkey("Ctrl++"), Some((2, 0xBB)));
        assert_eq!(parse_hotkey("tidak"), None);
        assert_eq!(parse_hotkey("K"), None);
        assert_eq!(Config::parse("tombol_pusat = tidak\n").dash_hotkey, None);
    }

    #[test]
    fn writes_one_key() {
        let t = "# catatan mode = x\r\nmode = otomatis\r\nfont = Segoe UI\r\nprofil = game\r\n";
        let n = set_key(t, &["mode", "profil"], "mode", "fokus");
        assert_eq!(n, "# catatan mode = x\r\nmode = fokus\r\nfont = Segoe UI\r\n");
        let n = set_key("font = A\n", &["sematkan", "pinned"], "sematkan", "C:\\a.exe");
        assert_eq!(n, "font = A\nsematkan = C:\\a.exe\n");
        assert_eq!(Config::parse(&set_key(DEFAULT_INI, &["mode"], "mode", "game")).profile, Profile::Game);
    }
}
