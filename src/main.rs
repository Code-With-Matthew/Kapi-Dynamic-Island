#![windows_subsystem = "windows"]

mod ask;
mod audio;
mod brain;
mod config;
mod dash;
mod dock;
mod frame;
mod gfx;
mod kapi;
mod listen;
mod mascot;
mod media;
mod shell;
mod sysinfo;
mod voice;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use config::{Adapt, Anchor, CompactClick, Config, Hover, Player, Profile};
use shell::Ctx;
use media::{MediaCmd, MediaHandle, MediaInfo};

const WM_APP_MEDIA: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
/// Posted by the frame clock once per screen refresh while something moves.
const WM_APP_FRAME: u32 = WM_APP + 3;
/// Messages from the shell about the reserved top strip (adapt = sisihkan).
const WM_APP_BAR: u32 = WM_APP + 4;
/// the microphone heard something
const WM_APP_HEARD: u32 = WM_APP + 5;
/// A mouse button went down somewhere on the screen while the control centre was open (wparam x, lparam y).
const WM_APP_OUTSIDE: u32 = WM_APP + 6;
const TIMER_SLOW: usize = 1;
const TIMER_FAST: usize = 2;
/// One-shot timer: looks again at the window under the island a moment after windows moved.
const TIMER_CTX: usize = 3;
/// One-shot timer: lets the island step aside again a moment after the cursor left it.
const TIMER_LOOK: usize = 4;
/// One-shot timer: opens the music panel after the cursor rests on the music pill, or closes it after the cursor leaves.
const TIMER_PANEL: usize = 5;
const WM_MOUSELEAVE: u32 = 0x02A3;
const ID_TOGGLE: usize = 101;
const ID_OPEN: usize = 102;
const ID_RELOAD: usize = 103;
const ID_QUIT: usize = 104;
const ID_RESET_POS: usize = 105;
const RUN_VALUE: PCWSTR = w!("DynamicIslandRingan");
const MARGIN: i32 = 2;
/// Extra room at the sides and below the pill for its soft shadow, in pixels at 100% scale.
const SHADOW: f32 = 10.0;
/// After this long with nothing happening, Kapi dozes off.
const GAME_WIDTH: i32 = 230;
const ID_TASKBAR: usize = 106;
const ID_DASH_MENU: usize = 107;
const ID_MODE: usize = 110;
const ID_ASK: usize = 120;
const ID_KAPI_TALK: usize = 121;
const ID_SCHEDULE: usize = 122;
const ID_NOTES: usize = 123;
const ID_KAPI_VOICE: usize = 124;
const ID_VOICE_DIR: usize = 125;
const ID_OUTFIT: usize = 130;
const ID_LISTEN: usize = 140;
const ID_LISTEN_NOW: usize = 145;
const ID_LISTEN_LOG: usize = 146;
/// How long the old content takes to fade out and the new one to fade in when the island changes, in milliseconds.
const MORPH_MS: u64 = 240;
const SLEEP_AFTER: Duration = Duration::from_secs(120);

static TASKBAR_MSG: AtomicU32 = AtomicU32::new(0);
static ISLAND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Compact,
    Media,
    Volume,
    Info,
    /// The large music panel: album art, title, progress and big buttons.
    Player,
    /// The control centre that stands in for the taskbar.
    Dash,
    /// A tiny pill over a full-screen game; clicks pass through it.
    Game,
    /// Kapi says something: a speech bubble with her face, the words and sometimes buttons.
    Say,
}

/// How the island presents itself, given what is under it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    /// A floating pill with a soft shadow (over the desktop, or opened on purpose).
    Float,
    /// Tucked into the title bar or tab strip of a maximized window, in that strip's colour.
    Strip,
    /// Stepped aside: only a thin line at the top edge, while a normal window sits under it.
    Lip,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Play,
    Prev,
    Next,
    Mascot,
    Speaker,
    /// left and right edge of the volume bar
    Bar(f32, f32),
    /// song title on the small music pill: opens the panel
    Expand,
    /// album art and title on the panel: closes it
    Collapse,
    /// left and right edge of the progress bar
    Seek(f32, f32),
    /// something inside the control centre
    Dash(dash::DHit),
    /// a button in Kapi's speech bubble
    Say(usize),
}

type HitRect = (Hit, f32, f32, f32, f32);

struct App {
    cfg: Config,
    cfg_path: PathBuf,
    cfg_mtime: Option<SystemTime>,
    hwnd: HWND,
    owner: HWND,
    scale: f32,
    surface: Option<gfx::Surface>,
    fonts: Option<gfx::Fonts>,
    win_x: i32,
    win_y: i32,
    win_w: i32,
    win_h: i32,
    cur_w: f32,
    cur_h: f32,
    mode: Mode,
    animating: bool,
    fast_on: bool,
    media: Option<MediaHandle>,
    media_info: MediaInfo,
    paused_until: Option<Instant>,
    volume: Option<audio::Volume>,
    vol_last: Option<(f32, bool)>,
    volume_until: Option<Instant>,
    clock: String,
    battery: Option<(u8, bool)>,
    user_hidden: bool,
    shown: bool,
    faded: bool,
    transparent: bool,
    tray_icon: HICON,
    tray_added: bool,
    ticks: u32,
    hits: Vec<HitRect>,
    hover: bool,
    hover_x: f32,
    tracking: bool,
    info_until: Option<Instant>,
    info_text: (String, String),
    wheel_acc: i32,
    mascot_ms: u32,
    born: Instant,
    next_blink: Instant,
    blink_until: Option<Instant>,
    hop_start: Option<Instant>,
    beak_until: Option<Instant>,
    rng: u32,
    art: Option<gfx::Image>,
    art_id: u32,
    media_art: bool,
    /// panel stays open until then (new song, or a click on the title)
    player_until: Option<Instant>,
    /// panel is open because the cursor is on it
    player_hover: bool,
    /// the panel was closed by a click; do not open it again until the cursor leaves
    player_block: bool,
    panel_timer: bool,
    sprites: Option<mascot::Sprites>,
    shadow_room: i32,
    /// last time something happened (mouse, sound, a new song); Kapi sleeps after a quiet while
    active_at: Instant,
    asleep: bool,
    /// speed of the size change, for the springy morph
    vel_w: f32,
    vel_h: f32,
    /// when the content appeared after a morph; it fades in from there
    /// when the island last changed what it shows; the old content fades out and the new fades in from then
    morph_at: Option<Instant>,
    /// a picture of the old content, taken just before the change, with where it was drawn (x, y, w, h)
    old_surf: Option<gfx::Surface>,
    old_geom: (f32, f32, f32, f32),
    /// a picture taken early on purpose (before Kapi's bubble is emptied), for the mode it was taken in
    old_fresh: Option<(Mode, Instant)>,
    /// soft colour taken from the album art, washed over the top of the panel
    art_tint: Option<u32>,
    frame: Option<frame::FrameClock>,
    last_frame: Instant,
    /// the panel's content drawn once at its final size, shown while the panel is still moving
    cache_surf: Option<gfx::Surface>,
    cache_key: Option<(u8, i32, i32, i32, i32, u32, u32)>,
    cache_hits: Vec<HitRect>,
    /// part of the window that changed since the last frame, so Windows only copies that much
    prev_bounds: Option<RECT>,
    dirty: Option<RECT>,
    last_dst: (i32, i32),
    last_render: Instant,
    /// pill's top edge inside the window, and its speed (it moves when the island tucks into a title bar)
    cur_y: f32,
    vel_y: f32,
    /// hover ring strength, eased between 0 and 1
    ring_a: f32,
    /// what sits under the island, and how the island shows itself because of it
    ctx: Ctx,
    look: Look,
    /// 0 = floating colours, 1 = the colours of the title strip; eased
    skin: f32,
    strip_color: u32,
    /// colours used to draw the content this frame (text and surface), following `skin`
    ink: u32,
    paper: u32,
    area_top: i32,
    monitor: RECT,
    appbar: Option<shell::AppBar>,
    /// keep the full pill a moment after the cursor leaves, before stepping aside again
    lip_hold: Option<Instant>,
    /// when the last new song started; songs that change quickly (scrolling Shorts) do not open the panel
    song_at: Option<Instant>,
    /// where the user dragged the island (centre of the small pill, screen pixels); None = the usual place
    custom_pos: Option<(i32, i32)>,
    /// pill centre inside the window when dragged off-centre
    pill_cx: Option<f32>,
    /// in the lower half of the screen, panels open upward
    grow_up: bool,
    /// the island touches the top of the screen, so it can tuck into title bars
    at_top: bool,
    work: RECT,
    /// button held down: where (screen) and where the window was
    press_at: Option<(i32, i32, i32, i32)>,
    dragging: bool,
    /// the window glides to its place after a drag
    pos_x: f32,
    pos_y: f32,
    vel_px: f32,
    vel_py: f32,
    moving: bool,
    /// the control centre, the modes, the focus timer and the app time count
    d: dash::DashState,
    k: kapi::KapiState,
}

const HOP: Duration = Duration::from_millis(650);
const BLINK: Duration = Duration::from_millis(150);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
}

fn exe_path() -> PathBuf {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

fn file_mtime(p: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

fn set_autostart(enable: bool) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            0,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            &mut key,
        )
        .is_err()
        {
            return;
        }
        if enable {
            let value = format!("\"{}\"", exe_path().display());
            let wide = gfx::wide(&value);
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            let _ = RegSetValueExW(key, RUN_VALUE, 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(key, RUN_VALUE);
        }
        let _ = RegCloseKey(key);
    }
}

const STATE_KEY: PCWSTR = w!("Software\\DynamicIslandRingan");

/// Remembers where the island was dragged (HKEY_CURRENT_USER\\Software\\DynamicIslandRingan, value Posisi).
fn save_position(pos: Option<(i32, i32)>) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, STATE_KEY, 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            return;
        }
        match pos {
            Some((x, y)) => {
                let wide = gfx::wide(&format!("{x},{y}"));
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(key, w!("Posisi"), 0, REG_SZ, Some(bytes));
            }
            None => {
                let _ = RegDeleteValueW(key, w!("Posisi"));
            }
        }
        let _ = RegCloseKey(key);
    }
}

fn load_position() -> Option<(i32, i32)> {
    unsafe {
        let mut buf = [0u16; 64];
        let mut size = (buf.len() * 2) as u32;
        RegGetValueW(HKEY_CURRENT_USER, STATE_KEY, w!("Posisi"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size))
            .ok()
            .ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..n]);
        let (a, b) = text.split_once(',')?;
        let (x, y) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        // a screen that is no longer connected: forget the place
        if MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_invalid() {
            return None;
        }
        Some((x, y))
    }
}

fn clock_text(cfg: &Config) -> String {
    let t = unsafe { GetLocalTime() };
    let (h, m, s) = (t.wHour as u32, t.wMinute as u32, t.wSecond as u32);
    let mut out = if cfg.clock_24h {
        format!("{:02}.{:02}", h, m)
    } else {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{}.{:02}", h12, m)
    };
    if cfg.show_seconds {
        out.push_str(&format!(".{:02}", s));
    }
    if !cfg.clock_24h {
        out.push_str(if h < 12 { " AM" } else { " PM" });
    }
    out
}

fn battery_state() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    if s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

fn info_text(cfg: &Config, clock: &str) -> (String, String) {
    const DAYS: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
    let t = unsafe { GetLocalTime() };
    let date = format!(
        "{}, {} {}",
        DAYS[(t.wDayOfWeek as usize).min(6)],
        t.wDay,
        MONTHS[(t.wMonth as usize).clamp(1, 12) - 1]
    );
    let mut sps = SYSTEM_POWER_STATUS::default();
    let has = unsafe { GetSystemPowerStatus(&mut sps).is_ok() } && sps.BatteryFlag & 128 == 0 && sps.BatteryLifePercent <= 100;
    let detail = if !has || !cfg.show_battery {
        clock.to_string()
    } else if sps.ACLineStatus == 1 {
        if sps.BatteryFlag & 8 != 0 {
            format!("{}% \u{00B7} mengisi", sps.BatteryLifePercent)
        } else {
            format!("{}% \u{00B7} pakai listrik", sps.BatteryLifePercent)
        }
    } else if sps.BatteryLifeTime != u32::MAX {
        let m = sps.BatteryLifeTime / 60;
        format!("{}% \u{00B7} sisa {} j {} m", sps.BatteryLifePercent, m / 60, m % 60)
    } else {
        format!("{}%", sps.BatteryLifePercent)
    };
    (date, detail)
}

/// True when the desktop itself (wallpaper and icons) or the taskbar is in front.
fn desktop_in_front() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == GetDesktopWindow() || fg == GetShellWindow() {
            return true;
        }
        matches!(shell::class_of(fg).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

fn is_fullscreen(own: HWND) -> bool {
    unsafe {
        // the desktop covers the whole screen too, and Windows sometimes reports it as a "busy" full-screen app;
        // check it first, so the island stays on the plain desktop
        if desktop_in_front() {
            return false;
        }
        let fg = GetForegroundWindow();
        if fg == own {
            return false;
        }
        if let Ok(state) = SHQueryUserNotificationState() {
            // a Direct3D game or presentation mode is clear enough; "busy" alone is checked against the window below
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                return true;
            }
        }
        if IsZoomed(fg).as_bool() {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if mon != MonitorFromWindow(own, MONITOR_DEFAULTTOPRIMARY) {
            return false;
        }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

impl App {
    fn s(&self, v: i32) -> f32 {
        v as f32 * self.scale
    }

    /// Size of the pill for a mode when it floats.
    fn float_size(&self, mode: Mode) -> (f32, f32) {
        let c = &self.cfg;
        match mode {
            Mode::Compact => (self.s(c.compact_width), self.s(c.compact_height)),
            Mode::Media => (self.s(c.media_width), self.s(c.media_height)),
            Mode::Volume => (self.s(c.volume_width), self.s(c.compact_height)),
            Mode::Info => (self.s(c.info_width), self.s(c.compact_height)),
            Mode::Player => (self.s(c.player_width), self.s(c.player_height)),
            Mode::Dash => (self.s(c.dash_width), self.s(c.dash_height)),
            Mode::Game => (self.s(GAME_WIDTH), self.s(c.compact_height)),
            Mode::Say => self.say_size(),
        }
    }

    fn band(&self) -> f32 {
        match self.ctx {
            Ctx::Strip { band, .. } => band as f32,
            _ => 0.0,
        }
    }

    fn target_size(&self) -> (f32, f32) {
        let (w, h) = self.float_size(self.mode);
        match self.look {
            Look::Float => (w, h),
            Look::Strip => {
                // fit inside the title strip, with a little air above and below
                let sh = (self.band() - 7.0 * self.scale).clamp(20.0 * self.scale, h.max(self.s(self.cfg.compact_height)));
                let sw = if self.mode == Mode::Media { w * 0.88 } else { w };
                (sw, sh)
            }
            Look::Lip => (self.s(self.cfg.compact_width) * 0.4, (4.0 * self.scale).max(3.0)),
        }
    }

    /// Where the pill's top edge sits inside the window for a pill of height h.
    fn target_y(&self, h: f32) -> f32 {
        match self.look {
            Look::Float if self.grow_up => self.win_h as f32 - (self.shadow_room + MARGIN) as f32 - h,
            Look::Float => (self.cfg.offset_y as f32 * self.scale).max(MARGIN as f32),
            Look::Strip => ((self.band() - h) / 2.0).max(1.0),
            Look::Lip => (2.0 * self.scale).max(1.0),
        }
    }

    fn wanted_look(&self) -> Look {
        if self.cfg.adapt == Adapt::Off || !self.at_top || self.dragging {
            return Look::Float;
        }
        let small = matches!(self.mode, Mode::Compact | Mode::Media | Mode::Volume | Mode::Info);
        match self.ctx {
            Ctx::Strip { .. } if small && self.cfg.adapt == Adapt::Smart => Look::Strip,
            Ctx::Overlap
                if matches!(self.mode, Mode::Compact | Mode::Media)
                    && !self.hover
                    && self.lip_hold.is_none_or(|t| Instant::now() >= t) =>
            {
                Look::Lip
            }
            _ => Look::Float,
        }
    }

    /// Re-decides how the island shows itself and starts the move if it changed.
    fn refresh_look(&mut self) {
        let l = self.wanted_look();
        if l != self.look {
            self.look = l;
            self.start_anim();
        }
    }

    fn start_anim(&mut self) {
        if self.cfg.animation && self.shown {
            // count the first step from now, not from the last frame (which may be seconds ago,
            // or before slow work like reading app icons), so the move never starts with a jump
            if !self.animating {
                self.last_frame = Instant::now() - Duration::from_micros(16_667);
            }
            self.animating = true;
            self.kick();
        } else {
            self.snap();
        }
        self.render();
    }

    /// Jumps straight to the target size and place.
    fn snap(&mut self) {
        let (tw, th) = self.target_size();
        self.cur_w = tw;
        self.cur_h = th;
        self.cur_y = self.target_y(th);
        self.vel_w = 0.0;
        self.vel_h = 0.0;
        self.vel_y = 0.0;
        self.skin = if self.look == Look::Strip { 1.0 } else { 0.0 };
    }

    /// Wakes the frame clock: the next screen refreshes will draw the island until everything is still.
    fn kick(&mut self) {
        if self.shown {
            if let Some(f) = self.frame.as_mut() {
                if !f.running() {
                    self.last_frame = Instant::now() - Duration::from_micros(16_667);
                }
                f.set(true);
            }
        }
    }

    fn ring_wanted(&self) -> bool {
        self.hover
            && self.cfg.hover == Hover::Interactive
            && !self.cfg.click_through
            && !matches!(self.mode, Mode::Player | Mode::Dash | Mode::Game | Mode::Say)
            && self.look != Look::Lip
    }

    /// Runs once per screen refresh while something moves.
    fn on_frame(&mut self) {
        if let Some(f) = self.frame.as_ref() {
            f.done();
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        if !self.shown {
            if let Some(f) = self.frame.as_mut() {
                f.set(false);
            }
            return;
        }
        let mut busy = false;
        if self.animating {
            self.step_spring(dt);
            busy = true;
        }
        if self.moving {
            self.step_glide(dt);
            busy = true;
        }
        let ring_t = if self.ring_wanted() { 1.0 } else { 0.0 };
        busy |= ease(&mut self.ring_a, ring_t, 0.06, dt);
        let skin_t = if self.look == Look::Strip { 1.0 } else { 0.0 };
        busy |= ease(&mut self.skin, skin_t, 0.10, dt);
        if self.morph_at.is_some_and(|t| now.duration_since(t) < Duration::from_millis(MORPH_MS + 20)) {
            busy = true;
        }
        if !self.animating && self.d.dock_due && self.mode == Mode::Dash {
            // the opening move is over: read the row of apps again now, when a short wait cannot show
            self.d.dock_due = false;
            self.refresh_dock();
            busy = true;
        }
        self.mascot_sync();
        if self.hop_start.is_some() || self.blink_until.is_some() || self.beak_until.is_some() {
            busy = true;
        }
        let motion = self.mascot_ms != 0;
        let fps = self.cfg.mascot_fps.max(1) as f32;
        let due = motion && now.duration_since(self.last_render).as_secs_f32() >= 1.0 / fps - 0.004;
        if busy || due {
            self.render();
        }
        if !busy && !motion {
            if let Some(f) = self.frame.as_mut() {
                f.set(false);
            }
        }
    }

    /// A springy move toward the target size and place, measured in real time so it looks the same at any refresh rate.
    fn step_spring(&mut self, dt: f32) {
        let (tw, th) = self.target_size();
        let ty = self.target_y(th);
        const K: f32 = 340.0;
        const C: f32 = 28.0;
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(0.004);
            left -= h;
            for (x, v, t) in [
                (&mut self.cur_w, &mut self.vel_w, tw),
                (&mut self.cur_h, &mut self.vel_h, th),
                (&mut self.cur_y, &mut self.vel_y, ty),
            ] {
                let a = K * (t - *x) - C * *v;
                *v += a * h;
                *x += *v * h;
            }
        }
        self.cur_w = self.cur_w.max(1.0);
        self.cur_h = self.cur_h.max(1.0);
        let near = |x: f32, v: f32, t: f32| (x - t).abs() < 0.3 && v.abs() < 6.0;
        if near(self.cur_w, self.vel_w, tw) && near(self.cur_h, self.vel_h, th) && near(self.cur_y, self.vel_y, ty) {
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_y = ty;
            self.vel_w = 0.0;
            self.vel_h = 0.0;
            self.vel_y = 0.0;
            self.animating = false;
        }
    }

    /// Glides the window to its place after a drag (a soft spring without overshoot).
    fn step_glide(&mut self, dt: f32) {
        const K: f32 = 260.0;
        const C: f32 = 32.0;
        let (tx, ty) = (self.win_x as f32, self.win_y as f32);
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(0.004);
            left -= h;
            for (x, v, t) in [(&mut self.pos_x, &mut self.vel_px, tx), (&mut self.pos_y, &mut self.vel_py, ty)] {
                let a = K * (t - *x) - C * *v;
                *v += a * h;
                *x += *v * h;
            }
        }
        if (self.pos_x - tx).abs() < 0.5 && (self.pos_y - ty).abs() < 0.5 && self.vel_px.abs() < 8.0 && self.vel_py.abs() < 8.0 {
            self.pos_x = tx;
            self.pos_y = ty;
            self.moving = false;
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, self.win_x, self.win_y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// The screen rectangle where the small pill rests when it floats; windows reaching into it make the island adapt.
    fn spot(&self) -> RECT {
        let mode = if self.media_showing() { Mode::Media } else { Mode::Compact };
        let (w, h) = self.float_size(mode);
        let x = self.win_x as f32 + self.pill_x(w);
        let top = self.area_top;
        let bottom = top + (self.cfg.offset_y as f32 * self.scale + h).ceil() as i32;
        RECT { left: x as i32, top, right: (x + w).ceil() as i32, bottom }
    }

    /// Looks at the window under the island and adapts to it.
    fn update_ctx(&mut self) {
        let ctx = if self.cfg.adapt == Adapt::Off || !self.shown || !self.at_top || self.dragging {
            Ctx::Free
        } else {
            let spot = self.spot();
            let mut ctx = shell::scan(&[self.hwnd, self.owner], spot, self.area_top, self.scale);
            if let Ctx::Strip { band, ref mut color } = ctx {
                // read the strip just outside the island on both sides
                let cx = (spot.left + spot.right) / 2;
                let half = ((spot.right - spot.left) as f32).max(self.cur_w) / 2.0 + 24.0 * self.scale;
                let y = self.area_top + band / 2;
                *color = if self.cfg.strip_color {
                    shell::strip_color(cx - half as i32, cx + half as i32, y).unwrap_or(self.cfg.background)
                } else {
                    self.cfg.background
                };
            }
            ctx
        };
        if ctx != self.ctx {
            if let Ctx::Strip { color, .. } = ctx {
                self.strip_color = color;
            }
            self.ctx = ctx;
            self.refresh_look();
            self.render();
        }
    }

    fn pill_x(&self, w: f32) -> f32 {
        let lo = (MARGIN + self.shadow_room) as f32;
        let hi = (self.win_w as f32 - w - lo).max(lo);
        let x = match (self.pill_cx, self.cfg.anchor) {
            (Some(cx), _) => cx - w / 2.0,
            (None, Anchor::Center) => (self.win_w as f32 - w) / 2.0,
            (None, Anchor::Left) => lo,
            (None, Anchor::Right) => hi,
        };
        x.clamp(lo, hi)
    }

    /// Corner radius for a pill of height h: a full pill while small, easing to player_radius as it grows into the panel.
    fn radius(&self, h: f32) -> f32 {
        let c = &self.cfg;
        let small = self.s(c.media_height.max(c.compact_height));
        let big = self.s(c.player_height).max(small + 1.0);
        if h <= small {
            return h / 2.0;
        }
        let k = ((h - small) / (big - small)).clamp(0.0, 1.0);
        let r = small / 2.0 + (self.s(c.player_radius) - small / 2.0) * k;
        r.min(h / 2.0).max(0.0)
    }

    fn pill_origin(&self) -> (f32, f32) {
        (self.pill_x(self.cur_w), self.cur_y)
    }

    fn apply_config(&mut self) {
        set_autostart(self.cfg.start_with_windows);
        self.layout();
        self.look = self.wanted_look();
        self.snap();

        unsafe {
            let need_fast = self.cfg.show_volume || self.cfg.hover == Hover::Fade;
            if need_fast && !self.fast_on {
                SetTimer(self.hwnd, TIMER_FAST, 150, None);
            } else if !need_fast && self.fast_on {
                let _ = KillTimer(self.hwnd, TIMER_FAST);
            }
            self.fast_on = need_fast;
        }

        if self.media.is_some() && self.media_art != self.cfg.show_album_art {
            self.media = None;
        }
        if self.cfg.show_media && self.media.is_none() {
            self.media_art = self.cfg.show_album_art;
            self.media = Some(media::start(self.hwnd, WM_APP_MEDIA, self.media_art));
        } else if !self.cfg.show_media {
            self.media = None;
            self.media_info = MediaInfo::default();
        }
        if !self.cfg.show_album_art {
            self.art = None;
            self.art_id = 0;
        }
        if self.cfg.show_volume && self.volume.is_none() {
            self.volume = Some(audio::Volume::new());
            self.vol_last = None;
        } else if !self.cfg.show_volume {
            self.volume = None;
        }

        self.faded = false;
        self.hover = false;
        self.set_transparent(self.cfg.click_through);
        self.clock = clock_text(&self.cfg);
        self.battery = battery_state();
        self.update_mode();
        self.check_visibility();
        self.update_ctx();
        self.render();
        self.mascot_sync();
        self.dash_apply_config();
        self.kapi_apply_config();
    }

    fn layout(&mut self) {
        self.layout_with(true);
    }

    /// `jump`: move the window to its new place at once. After a drop it is not moved here: the window would
    /// show the old picture at the new place for a frame and then glide from the old place (a blink).
    fn layout_with(&mut self, jump: bool) {
        unsafe {
            // the island lives on the screen it was dragged to, or on the main screen
            let mon = match self.custom_pos {
                Some((x, y)) => MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST),
                None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
            };
            let (mut dx, mut dy) = (96u32, 96u32);
            if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
                dx = 96;
            }
            self.scale = dx as f32 / 96.0;
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            self.monitor = mi.rcMonitor;
            // adapt = sisihkan: keep a strip at the top of the screen for the island, so maximized windows start below it
            if self.cfg.adapt == Adapt::Reserve && self.custom_pos.is_none() {
                let height = ((self.cfg.compact_height + self.cfg.offset_y) as f32 * self.scale).ceil() as i32 + (6.0 * self.scale) as i32;
                if self.appbar.is_none() {
                    self.appbar = shell::AppBar::new(self.owner, WM_APP_BAR);
                }
                if let Some(b) = self.appbar.as_mut() {
                    let width = mi.rcMonitor.right - mi.rcMonitor.left;
                    if b.height() != height || b.rc.right - b.rc.left != width {
                        b.place(mi.rcMonitor, height);
                    }
                }
            } else {
                self.appbar = None;
            }
            let mut work = mi.rcWork;
            if let Some(b) = self.appbar.as_ref() {
                work.top = b.rc.top;
            }
            self.work = work;
            self.area_top = work.top;
            let c = &self.cfg;
            let mut maxw = c.compact_width.max(c.media_width).max(c.volume_width).max(c.info_width);
            let mut maxh = c.compact_height.max(c.media_height);
            if c.show_media && c.player != Player::Off {
                maxw = maxw.max(c.player_width);
                maxh = maxh.max(c.player_height);
            }
            maxw = maxw.max(c.dash_width).max(GAME_WIDTH);
            maxh = maxh.max(c.dash_height);
            maxw = maxw.max(c.say_width);
            maxh = maxh.max(kapi::SAY_MAX_H);
            let room = if c.shadow { (SHADOW * self.scale).ceil() as i32 } else { 0 };
            self.shadow_room = room;
            let off = (c.offset_y.max(0) as f32 * self.scale).ceil() as i32;
            // how far below the window's top the floating pill sits (same rule as target_y)
            let float_top = (c.offset_y as f32 * self.scale).max(MARGIN as f32) as i32;
            self.win_w = (maxw as f32 * self.scale).ceil() as i32 + (MARGIN + room) * 2;
            self.win_h = (maxh as f32 * self.scale).ceil() as i32 + off + MARGIN * 2 + room;
            let half_h = (c.compact_height as f32 * self.scale / 2.0) as i32;
            match self.custom_pos {
                None => {
                    let ox = (c.offset_x as f32 * self.scale) as i32;
                    self.win_x = match c.anchor {
                        Anchor::Center => work.left + (work.right - work.left - self.win_w) / 2 + ox,
                        Anchor::Left => work.left + ox - room,
                        Anchor::Right => work.right - self.win_w - ox + room,
                    };
                    self.win_y = self.area_top;
                    self.pill_cx = None;
                    self.grow_up = false;
                    self.at_top = true;
                }
                Some((cx, cy)) => {
                    // keep the whole window on the screen; the pill may then sit off-centre inside it
                    let lo = mi.rcMonitor.left - room - MARGIN;
                    let hi = mi.rcMonitor.right - self.win_w + room + MARGIN;
                    self.win_x = (cx - self.win_w / 2).clamp(lo, hi.max(lo));
                    self.pill_cx = Some((cx - self.win_x) as f32);
                    // in the lower half of the screen, panels open upward
                    self.grow_up = cy > work.top + (work.bottom - work.top) * 11 / 20;
                    let top = cy - half_h;
                    self.at_top = top - work.top <= float_top + (6.0 * self.scale) as i32;
                    self.win_y = if self.grow_up {
                        cy + half_h + room + MARGIN - self.win_h
                    } else {
                        top - float_top
                    };
                }
            }
            self.pos_x = self.win_x as f32;
            self.pos_y = self.win_y as f32;
            self.fonts = Some(gfx::Fonts::new(&c.font, c.font_size * self.scale));
            // a new, empty surface only when the size changed; the old one is simply drawn over
            if self.surface.as_ref().map(|s| (s.w, s.h)) != Some((self.win_w, self.win_h)) {
                self.surface = gfx::Surface::new(self.win_w, self.win_h);
                self.cache_surf = None;
                self.cache_key = None;
            }
            self.prev_bounds = None;
            self.last_dst = (i32::MIN, i32::MIN);
            if jump {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    self.win_x,
                    self.win_y,
                    self.win_w,
                    self.win_h,
                    SWP_NOACTIVATE,
                );
            }
        }
    }

    /// Where the small pill's centre sits when the island is at its usual place (screen pixels).
    fn default_center(&self) -> (i32, i32) {
        let c = &self.cfg;
        let w = self.work;
        let ox = (c.offset_x as f32 * self.scale) as i32;
        let half_w = (c.compact_width as f32 * self.scale / 2.0) as i32;
        let x = match c.anchor {
            Anchor::Center => (w.left + w.right) / 2 + ox,
            Anchor::Left => w.left + ox + MARGIN + half_w,
            Anchor::Right => w.right - ox - MARGIN - half_w,
        };
        let y = w.top + (c.offset_y as f32 * self.scale).max(MARGIN as f32) as i32 + (c.compact_height as f32 * self.scale / 2.0) as i32;
        (x, y)
    }

    fn press(&mut self, x: i32, y: i32) {
        // the island never takes focus, so a press on it does not close the "Tanya Kapi" box by itself;
        // close it here (except on Kapi, whose click opens and closes the box), so it is never left behind
        if ask::is_open() && self.hit_at((x - self.win_x) as f32, (y - self.win_y) as f32) != Some(Hit::Mascot) {
            ask::close();
        }
        self.press_at = Some((x, y, self.win_x, self.win_y));
        self.dragging = false;
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    /// Cursor moved with the button held: after a few pixels this becomes a drag and the island follows the cursor.
    fn drag_move(&mut self, x: i32, y: i32) -> bool {
        let Some((sx, sy, wx, wy)) = self.press_at else { return false };
        if self.mode == Mode::Game {
            return false;
        }
        if !self.dragging {
            let thr = (6.0 * self.scale) as i32;
            if (x - sx).abs() < thr && (y - sy).abs() < thr {
                return true;
            }
            self.dragging = true;
            // the "Tanya Kapi" box hangs under the island; it would stay behind where the island was
            ask::close();
            // the open control centre moves as it is, the same way the pill does; nothing in it is highlighted meanwhile
            self.d.hover_hit = None;
            // while it moves it is a plain floating pill: close panels, forget the window under it
            self.player_hover = false;
            self.player_until = None;
            self.info_until = None;
            self.ctx = Ctx::Free;
            self.look = Look::Float;
            self.update_mode();
            self.start_anim();
        }
        self.win_x = wx + (x - sx);
        self.win_y = wy + (y - sy);
        self.pos_x = self.win_x as f32;
        self.pos_y = self.win_y as f32;
        self.moving = false;
        self.present();
        true
    }

    /// Button released: a click, or the end of a drag (then the island settles into place, with soft snapping).
    fn release(&mut self, x: f32, y: f32) {
        unsafe {
            let _ = ReleaseCapture();
        }
        let was_drag = self.dragging;
        self.press_at = None;
        self.dragging = false;
        if !was_drag {
            self.on_click(x, y);
            return;
        }
        // centre of the small pill on screen right now
        let (px, py) = self.pill_origin();
        let (fw, fh) = self.float_size(Mode::Compact);
        let mut cx = (self.win_x as f32 + px + self.cur_w / 2.0) as i32;
        let mut cy = (self.win_y as f32 + py + self.cur_h / 2.0) as i32;
        let old_screen = (self.win_x as f32 + px, self.win_y as f32 + py);
        let mon = unsafe { MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let w = mi.rcWork;
        let snap = (32.0 * self.scale) as i32;
        let gap = (8.0 * self.scale) as i32;
        let (hw, hh) = ((fw / 2.0) as i32, (fh / 2.0) as i32);
        if self.mode == Mode::Dash {
            // the control centre was dropped: put the pill where the panel stays put when it opens from it,
            // at its top edge (panel opens downward) or, low on the screen, at its bottom edge (panel opens upward)
            let (dw, dh) = self.float_size(Mode::Dash);
            let top = (self.win_y as f32 + py) as i32;
            let bottom = top + self.cur_h.max(fh) as i32;
            let half = w.top + (w.bottom - w.top) * 11 / 20;
            let down = top + hh;
            cy = if down <= half && top + dh as i32 <= w.bottom { down } else { bottom.min(w.bottom) - hh };
            // keep the whole panel on the screen
            let dhw = (dw / 2.0) as i32;
            if w.right - w.left > dw as i32 + gap * 2 {
                cx = cx.clamp(w.left + gap + dhw, w.right - gap - dhw);
            }
        }
        // soft snapping: to the centre line, to the top, and to the edges of the screen
        let mid = (w.left + w.right) / 2;
        if (cx - mid).abs() < snap {
            cx = mid;
        }
        let top = w.top + (self.cfg.offset_y as f32 * self.scale).max(MARGIN as f32) as i32 + hh;
        if cy - top < snap {
            cy = top;
        }
        if cx - hw - w.left < snap {
            cx = w.left + gap + hw;
        }
        if w.right - (cx + hw) < snap {
            cx = w.right - gap - hw;
        }
        if w.bottom - (cy + hh) < snap {
            cy = w.bottom - gap - hh;
        }
        cy = cy.clamp(w.top + hh, w.bottom - hh);
        // close to the usual place: go back to it
        let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let (dx, dy) = self.default_center();
        if mon == primary && (cx - dx).abs() < snap * 2 && (cy - dy).abs() < snap {
            self.custom_pos = None;
        } else {
            self.custom_pos = Some((cx, cy));
        }
        save_position(self.custom_pos);
        self.settle_after_move(old_screen);
    }

    /// Lays the window out for the new place and glides the pill there from where it is now.
    fn settle_after_move(&mut self, old_screen: (f32, f32)) {
        self.layout_with(false);
        self.look = self.wanted_look();
        self.snap();
        let (px, py) = self.pill_origin();
        let (tx, ty) = (self.win_x, self.win_y);
        self.pos_x = old_screen.0 - px;
        self.pos_y = old_screen.1 - py;
        self.vel_px = 0.0;
        self.vel_py = 0.0;
        self.win_x = tx;
        self.win_y = ty;
        self.moving = self.cfg.animation;
        if !self.moving {
            self.pos_x = tx as f32;
            self.pos_y = ty as f32;
        }
        self.kick();
        self.render();
        self.update_ctx();
    }

    /// Back to the usual place at the top of the screen (menu item).
    fn reset_position(&mut self) {
        let (px, py) = self.pill_origin();
        let old = (self.pos_x + px, self.pos_y + py);
        self.custom_pos = None;
        save_position(None);
        self.settle_after_move(old);
    }

    fn reload_config(&mut self) {
        self.cfg_mtime = file_mtime(&self.cfg_path);
        if let Some(c) = Config::load(&self.cfg_path) {
            self.cfg = c;
            self.apply_config();
        }
    }

    fn set_transparent(&mut self, on: bool) {
        if on == self.transparent {
            return;
        }
        self.transparent = on;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex | t } else { ex & !t });
        }
    }

    fn media_showing(&self) -> bool {
        self.cfg.show_media
            && self.media_info.active
            && (self.media_info.playing || self.paused_until.is_some_and(|t| Instant::now() < t))
    }

    fn player_wanted(&self) -> bool {
        let c = &self.cfg;
        c.player != Player::Off
            && self.media_showing()
            && (c.player == Player::Always || self.player_hover || self.player_until.is_some_and(|t| Instant::now() < t))
    }

    fn desired_mode(&self) -> Mode {
        let now = Instant::now();
        if self.game_pill_wanted() {
            return Mode::Game;
        }
        if self.d.open {
            return Mode::Dash;
        }
        let player = self.player_wanted();
        // while the panel is open, a volume change is shown inside it instead of replacing it
        if !player && self.cfg.show_volume && self.volume_until.is_some_and(|t| now < t) {
            return Mode::Volume;
        }
        if self.say_wanted() {
            return Mode::Say;
        }
        if self.info_until.is_some_and(|t| now < t) {
            return Mode::Info;
        }
        if player {
            return Mode::Player;
        }
        if self.media_showing() {
            return Mode::Media;
        }
        Mode::Compact
    }

    fn update_mode(&mut self) {
        let m = self.desired_mode();
        if m == self.mode {
            return;
        }
        self.snapshot_old();
        self.mode = m;
        if self.faded && m != Mode::Compact {
            self.faded = false;
            self.set_transparent(self.cfg.click_through);
        }
        self.after_mode_change();
        self.look = self.wanted_look();
        self.start_anim();
        self.mascot_sync();
    }

    /// Keeps a picture of what the island shows now, at its resting size, to fade out while the new content comes in.
    fn snapshot_old(&mut self) {
        if let Some((m, at)) = self.old_fresh.take() {
            if m == self.mode && at.elapsed() < Duration::from_millis(100) && self.old_surf.is_some() {
                self.morph_at = Some(Instant::now());
                self.kick();
                return;
            }
        }
        if !self.shown || !self.cfg.animation || self.surface.is_none() {
            self.morph_at = None;
            self.old_surf = None;
            return;
        }
        let (sw, sh) = match self.surface.as_ref() {
            Some(s) => (s.w, s.h),
            None => return,
        };
        let (tw, th) = self.target_size();
        let tpx = self.pill_x(tw);
        let tpy = self.target_y(th);
        let mut os = self.old_surf.take().filter(|c| c.w == sw && c.h == sh);
        if os.is_none() {
            os = gfx::Surface::new(sw, sh);
        }
        let mut ok = false;
        if let (Some(o), Some(fonts)) = (os.as_ref(), self.fonts.as_ref()) {
            if let Some(op) = o.painter() {
                op.clear();
                let tr = self.radius(th).min(th / 2.0);
                op.clip_round(tpx, tpy, tw, th, tr);
                let mut ch = Vec::with_capacity(8);
                self.draw_content(&op, fonts, &mut ch, tpx, tpy, tw, th);
                ok = true;
            }
        }
        self.old_surf = if ok { os } else { None };
        self.old_geom = (tpx, tpy, tw, th);
        self.morph_at = Some(Instant::now());
        self.kick();
    }

    /// Takes the picture of the old content now, while what it shows still exists (used before Kapi's bubble is emptied).
    pub(crate) fn keep_old(&mut self) {
        self.snapshot_old();
        self.morph_at = None;
        self.old_fresh = Some((self.mode, Instant::now()));
    }

    fn check_visibility(&mut self) {
        let fs = is_fullscreen(self.hwnd);
        self.d.fullscreen = fs;
        // over a full-screen game the island stays, as a tiny pill, when game mode asks for it
        let fullscreen = self.cfg.hide_in_fullscreen && fs && !self.game_pill_wanted();
        let want = !self.user_hidden && !fullscreen;
        if want == self.shown {
            return;
        }
        self.shown = want;
        unsafe {
            if want {
                self.mode = self.desired_mode();
                self.after_mode_change();
                self.look = self.wanted_look();
                self.snap();
                self.animating = false;
                self.render();
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.mascot_sync();
        self.outside_hook_sync();
    }

    fn slow_tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        let mut dirty = false;
        let clock = clock_text(&self.cfg);
        if clock != self.clock {
            self.clock = clock;
            dirty = true;
        }
        if self.ticks % 5 == 0 {
            let b = battery_state();
            if b != self.battery {
                self.battery = b;
                dirty = true;
            }
        }
        if self.ticks % 2 == 0 {
            let mt = file_mtime(&self.cfg_path);
            if mt.is_some() && mt != self.cfg_mtime {
                self.reload_config();
                return;
            }
        }
        if self.ticks % 3 == 0 {
            if let Some(v) = self.volume.as_mut() {
                if v.refresh_device() {
                    self.vol_last = None;
                }
            }
        }
        if self.dash_tick() {
            dirty = true;
        }
        self.kapi_tick();
        if self.mode == Mode::Info && !self.d.info_custom {
            let t = info_text(&self.cfg, &self.clock);
            if t != self.info_text {
                self.info_text = t;
                dirty = true;
            }
        }
        if self.info_until.is_some_and(|t| Instant::now() >= t) {
            self.info_until = None;
            self.d.info_custom = false;
        }
        if self.player_until.is_some_and(|t| Instant::now() >= t) {
            self.player_until = None;
        }
        // the panel's clock and progress bar move once a second
        if self.mode == Mode::Player && self.media_info.playing && self.mascot_ms == 0 && !self.animating {
            dirty = true;
        }
        if self.cfg.show_mascot && !self.asleep && self.mode == Mode::Compact && !self.hover {
            if Instant::now().duration_since(self.active_at) >= SLEEP_AFTER {
                self.asleep = true;
                dirty = true;
            }
        }
        if self.cfg.show_mascot && self.shown && !self.asleep && Instant::now() >= self.next_blink {
            let now = Instant::now();
            self.blink_until = Some(now + BLINK);
            let gap = 3000 + self.rand() % 4000;
            self.next_blink = now + Duration::from_millis(gap as u64);
            self.mascot_sync();
        }
        if !self.tray_added && self.ticks % 5 == 0 {
            self.add_tray();
        }
        self.check_visibility();
        // colours and windows can change without an event (a new tab, a theme switch); look again now and then
        if self.ticks % 2 == 0 {
            self.update_ctx();
        }
        if self.shown && self.ticks % 5 == 0 {
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        let before = self.mode;
        self.update_mode();
        if dirty && before == self.mode {
            self.render();
        }
    }

    fn fast_tick(&mut self) {
        if let Some(v) = self.volume.as_mut() {
            if let Some(cur) = v.read() {
                let changed = match self.vol_last {
                    Some(last) => (cur.0 - last.0).abs() > 0.004 || cur.1 != last.1,
                    None => false,
                };
                self.vol_last = Some(cur);
                if changed {
                    self.volume_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.volume_seconds));
                    self.beak_until = Some(Instant::now() + Duration::from_millis(500));
                    self.touch();
                    self.mascot_sync();
                    if self.mode == Mode::Volume || self.mode == Mode::Player {
                        self.render();
                    } else {
                        self.update_mode();
                    }
                }
            }
        }
        if self.volume_until.is_some_and(|t| Instant::now() >= t) {
            self.volume_until = None;
            let before = self.mode;
            self.update_mode();
            if before == Mode::Player && self.mode == Mode::Player {
                self.render();
            }
        }
        if self.cfg.hover == Hover::Fade && !self.cfg.click_through && self.shown && self.mode == Mode::Compact && !self.animating {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let (px, py) = self.pill_origin();
            let l = self.win_x as f32 + px;
            let t = self.win_y as f32 + py;
            let inside = (pt.x as f32) >= l
                && (pt.x as f32) <= l + self.cur_w
                && (pt.y as f32) >= t
                && (pt.y as f32) <= t + self.cur_h;
            if inside != self.faded {
                self.faded = inside;
                self.set_transparent(inside);
                self.render();
            }
        } else if self.faded {
            self.faded = false;
            self.set_transparent(self.cfg.click_through);
            self.render();
        }
    }

    fn on_media(&mut self) {
        let Some(h) = &self.media else { return };
        let info = h.info.lock().map(|g| g.clone()).unwrap_or_default();
        if info.art_id != self.art_id {
            self.art_id = info.art_id;
            self.art = None;
            self.art_tint = None;
            if info.art_id != 0 {
                let taken = h.art.lock().ok().and_then(|mut g| g.take());
                if let Some(a) = taken.filter(|a| a.id == info.art_id) {
                    self.art_tint = average_color(&a.pixels);
                    self.art = gfx::Image::from_pixels(a.side, a.pixels);
                }
            }
        }
        if info.playing {
            self.active_at = Instant::now();
            self.asleep = false;
        }
        if !info.active || info.playing {
            self.paused_until = None;
        } else if self.media_info.playing {
            self.paused_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.media_paused_seconds));
        }
        let new_song = info.active
            && info.playing
            && (!self.media_info.active || info.title != self.media_info.title || info.artist != self.media_info.artist);
        // the panel only opens by itself for a real music player, over the desktop, and not when songs change
        // every few seconds (scrolling Shorts or TikTok in a browser counts as a new song each time)
        let rapid = self.song_at.is_some_and(|t| t.elapsed() < Duration::from_secs(12));
        if new_song {
            self.song_at = Some(Instant::now());
        }
        let music = new_song && !rapid && !info.from_browser();
        if new_song
            && !rapid
            && !info.from_browser()
            && self.ctx == Ctx::Free
            && self.cfg.player_seconds > 0.0
            && self.cfg.player != Player::Off
            && self.d.profile == Profile::Normal
        {
            self.player_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.player_seconds));
        }
        self.media_info = info;
        if music {
            self.kapi_music();
        }
        let before = self.mode;
        self.update_mode();
        if before == self.mode && (self.mode == Mode::Media || self.mode == Mode::Player) {
            self.render();
        }
        self.mascot_sync();
    }

    fn toggle_play(&mut self) {
        if self.mode != Mode::Media && self.mode != Mode::Player {
            return;
        }
        if !self.media_info.playing {
            self.hop();
        }
        if let Some(h) = &self.media {
            h.send(MediaCmd::TogglePlayPause);
        }
        self.media_info.playing = !self.media_info.playing;
        // keep the progress bar where it is when pausing, and move it on again when playing
        self.media_info.pos = self.media_info.position();
        self.media_info.sampled = Some(Instant::now());
        if !self.media_info.playing {
            self.paused_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.media_paused_seconds.max(3.0)));
        }
        self.render();
        self.mascot_sync();
    }

    fn panel_timer(&mut self, ms: u32) {
        unsafe {
            SetTimer(self.hwnd, TIMER_PANEL, ms, None);
        }
        self.panel_timer = true;
    }

    fn panel_tick(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_PANEL);
        }
        self.panel_timer = false;
        if self.hover && self.mode == Mode::Media && self.cfg.player == Player::Hover && !self.player_block {
            self.player_hover = true;
        }
        if self.player_until.is_some_and(|t| Instant::now() >= t) {
            self.player_until = None;
        }
        self.update_mode();
    }

    fn open_player(&mut self) {
        self.player_block = false;
        if self.hover && self.cfg.hover == Hover::Interactive {
            self.player_hover = true;
        }
        self.player_until = Some(Instant::now() + Duration::from_secs(8));
        self.update_mode();
    }

    fn close_player(&mut self) {
        self.player_hover = false;
        self.player_until = None;
        self.player_block = true;
        self.update_mode();
    }

    fn add_tray(&mut self) {
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.owner,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_APP_TRAY,
                hIcon: self.tray_icon,
                ..Default::default()
            };
            let tip = gfx::wide("Dynamic Island (klik untuk menu)");
            let n = tip.len().min(nid.szTip.len());
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            self.tray_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        }
    }

    fn remove_tray(&mut self) {
        if !self.tray_added {
            return;
        }
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.owner,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_added = false;
    }

    fn render(&mut self) {
        if !self.shown {
            return;
        }
        let (Some(surf), Some(fonts)) = (self.surface.as_ref(), self.fonts.as_ref()) else { return };
        let Some(p) = surf.painter() else { return };
        p.clear();
        p.fast(self.animating || self.moving);
        self.last_render = Instant::now();
        let (px, py) = self.pill_origin();
        let (w, h) = (self.cur_w, self.cur_h);
        // the part of the window this frame touches (pill, shadow, cursor margin), joined with the last frame's
        let infl = (SHADOW * self.scale * 1.6).ceil() + 34.0 * self.scale;
        let bounds = RECT {
            left: ((px - infl).floor() as i32).max(0),
            top: ((py - infl).floor() as i32).max(0),
            right: ((px + w + infl).ceil() as i32).min(surf.w),
            bottom: ((py + h + infl).ceil() as i32).min(surf.h),
        };
        self.dirty = self.prev_bounds.map(|b| RECT {
            left: b.left.min(bounds.left),
            top: b.top.min(bounds.top),
            right: b.right.max(bounds.right),
            bottom: b.bottom.max(bounds.bottom),
        });
        self.prev_bounds = Some(bounds);
        let c = &self.cfg;
        let r = self.radius(h).min(h / 2.0);
        // colours: the usual black pill, or the colours of the title strip it is tucked into
        let k = self.skin.clamp(0.0, 1.0);
        let dark = shell::luminance(self.strip_color) < 0.5;
        let strip_paper = if dark { gfx::lighten(self.strip_color, 0.09) } else { gfx::darken(self.strip_color, 0.06) };
        let strip_ink = if dark { 0xFFFFFFFF } else { 0xFF1C1C1E };
        self.paper = gfx::mix(c.background, strip_paper, k);
        self.ink = gfx::mix(c.text_color, strip_ink, k);
        let (ink, paper) = (self.ink, self.paper);

        if h < 10.0 * self.scale {
            // stepped aside: a thin line at the top edge, plus an invisible margin that catches the cursor
            p.fill_round(px - 30.0 * self.scale, 0.0, w + 60.0 * self.scale, 18.0 * self.scale, 9.0 * self.scale, 0x0100_0000);
            let col = if self.media_showing() && self.media_info.playing {
                c.accent_color
            } else {
                gfx::with_alpha(0xFF8E8E93, 0.9)
            };
            p.fill_round(px, py, w, h, h / 2.0, col);
            self.hits.clear();
            drop(p);
            self.present();
            return;
        }

        if c.shadow && k < 1.0 {
            let big = (h / self.s(c.compact_height)).clamp(1.0, 2.5);
            p.soft_shadow(px, py, w, h, r, SHADOW * self.scale * 0.9, (0.16 + 0.05 * (big - 1.0)) * (1.0 - k));
        }
        // a gentle top-to-bottom light on the surface, and a hairline of light along the top edge
        p.fill_round_gradient(px, py, w, h, r, gfx::lighten(paper, 0.07 * (1.0 - k) + 0.02 * k), paper);
        if self.mode == Mode::Player {
            if let Some(tint) = self.art_tint.filter(|_| c.show_album_art) {
                p.fill_round_gradient(px, py, w, h, r, gfx::with_alpha(tint, 0.30), gfx::with_alpha(tint, 0.0));
            }
        }
        // the hover ring fades in and out instead of switching
        let ring = self.ring_a;
        if c.border && ring < 1.0 {
            let bw = self.scale.max(1.0);
            p.stroke_round(px + bw / 2.0, py + bw / 2.0, w - bw, h - bw, r - bw / 2.0, gfx::with_alpha(ink, (0.10 + 0.04 * k) * (1.0 - ring)), bw);
        }
        if ring > 0.0 {
            let bw = (self.scale * 1.5).max(1.0);
            p.stroke_round(px + bw / 2.0, py + bw / 2.0, w - bw, h - bw, r - bw / 2.0, gfx::with_alpha(c.accent_color, 0.85 * ring), bw);
        }
        if ring < 1.0 && k < 1.0 {
            let hl = self.scale.max(1.0);
            let st = p.save_clip_round(px, py, w, h * 0.5, r.min(h * 0.5));
            p.stroke_round(
                px + hl / 2.0,
                py + hl / 2.0,
                w - hl,
                h - hl,
                (r - hl / 2.0).max(0.0),
                gfx::with_alpha(0xFFFFFFFF, 0.07 * (1.0 - ring) * (1.0 - k)),
                hl,
            );
            p.restore(st);
        }
        p.clip_round(px, py, w, h, r);
        let mut hits = Vec::with_capacity(8);
        // when the island changes what it shows, the old content fades out at once and the new content fades in
        // while the shape is still moving, clipped by it, so the shape is never shown empty
        let since = self.morph_at.map(|t| Instant::now().duration_since(t).as_secs_f32()).unwrap_or(10.0);
        let smooth = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let ms = MORPH_MS as f32 / 1000.0;
        // the new content comes in first and the old one goes out over it, so together they always cover
        // the shape; fading both at once left a moment where the island looked empty (a blink)
        let a_in = smooth(since / (ms * 0.55));
        let a_out = 1.0 - smooth((since - ms * 0.25) / (ms * 0.75));
        if a_out <= 0.0 {
            self.old_surf = None;
        }
        if self.animating || self.moving || a_in < 1.0 {
            // still moving: show the content drawn once at its final size instead of drawing it every frame
            let (tw, th) = self.target_size();
            let tpx = self.pill_x(tw);
            let tpy = self.target_y(th);
            let key = (self.mode as u8, tw.round() as i32, th.round() as i32, tpx.round() as i32, tpy.round() as i32, ink, paper);
            let mut cs = self.cache_surf.take().filter(|c| c.w == surf.w && c.h == surf.h);
            if cs.is_none() {
                cs = gfx::Surface::new(surf.w, surf.h);
                self.cache_key = None;
            }
            if let Some(cache) = cs.as_ref() {
                if self.cache_key != Some(key) {
                    if let Some(cp) = cache.painter() {
                        cp.clear();
                        let tr = self.radius(th).min(th / 2.0);
                        cp.clip_round(tpx, tpy, tw, th, tr);
                        let mut ch = Vec::with_capacity(8);
                        self.draw_content(&cp, fonts, &mut ch, tpx, tpy, tw, th);
                        self.cache_hits = ch;
                        self.cache_key = Some(key);
                    }
                }
                let dx = (px + (w - tw) / 2.0 - tpx).round();
                let dy = if self.grow_up && self.look == Look::Float { (py + h - th - tpy).round() } else { (py - tpy).round() };
                let sx = tpx.floor() as i32 - 1;
                let sy = tpy.floor() as i32 - 1;
                let sw = (tw.ceil() as i32 + 3).min(surf.w - sx.max(0));
                let sh = (th.ceil() as i32 + 3).min(surf.h - sy.max(0));
                p.copy_from_alpha(cache, sx.max(0), sy.max(0), sw, sh, sx.max(0) as f32 + dx, sy.max(0) as f32 + dy, a_in);
                if a_in > 0.5 {
                    hits.extend(self.cache_hits.iter().map(|&(k, x, y, hw, hh)| (k, x + dx, y + dy, hw, hh)));
                }
            } else {
                self.draw_content(&p, fonts, &mut hits, px, py, w, h);
            }
            self.cache_surf = cs;
        } else {
            self.cache_key = None;
            self.draw_content(&p, fonts, &mut hits, px, py, w, h);
        }
        if a_out > 0.0 {
            if let Some(old) = self.old_surf.as_ref() {
                let (opx, opy, ow, oh) = self.old_geom;
                let dx = (px + (w - ow) / 2.0 - opx).round();
                let dy = if self.grow_up && self.look == Look::Float { (py + h - oh - opy).round() } else { (py - opy).round() };
                let sx = (opx.floor() as i32 - 1).max(0);
                let sy = (opy.floor() as i32 - 1).max(0);
                let sw = (ow.ceil() as i32 + 3).min(surf.w - sx);
                let sh = (oh.ceil() as i32 + 3).min(surf.h - sy);
                p.copy_from_alpha(old, sx, sy, sw, sh, sx as f32 + dx, sy as f32 + dy, a_out);
            }
        }
        // a small orange dot while the microphone is open, as phones show it
        if self.k.mic_shown {
            let d = (5.0 * self.scale).max(4.0);
            let col = if listen::busy() { self.cfg.accent_color } else { 0xFFFF9F0A };
            p.fill_ellipse(px + w / 2.0 - d / 2.0, py + (3.0 * self.scale).max(2.0), d, d, col);
        }
        drop(p);
        self.hits = hits;
        self.present();
    }

    fn draw_content(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, px: f32, py: f32, w: f32, h: f32) {
        match self.mode {
            Mode::Compact => self.draw_compact(p, fonts, hits, px, py, w, h),
            Mode::Media => self.draw_media(p, fonts, hits, px, py, w, h),
            Mode::Volume => self.draw_volume(p, fonts, hits, px, py, w, h),
            Mode::Info => self.draw_info(p, fonts, hits, px, py, w, h),
            Mode::Player => self.draw_player(p, fonts, hits, px, py, w, h),
            Mode::Dash => self.draw_dash(p, fonts, hits, px, py, w, h),
            Mode::Game => self.draw_game(p, fonts, px, py, w, h),
            Mode::Say => self.draw_say(p, fonts, hits, px, py, w, h),
        }
    }

    /// Hands the drawn picture to Windows.
    fn present(&mut self) {
        let Some(surf) = self.surface.as_ref() else { return };
        let c = &self.cfg;

        let fade = if self.faded { 0.25 } else { 1.0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (c.opacity as f32 * fade).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dst = POINT { x: self.pos_x.round() as i32, y: self.pos_y.round() as i32 };
        let size = SIZE { cx: surf.w, cy: surf.h };
        let src = POINT { x: 0, y: 0 };
        // when the window stays put, Windows only needs to copy the part that changed
        let dirty = self.dirty.take().filter(|_| (dst.x, dst.y) == self.last_dst);
        self.last_dst = (dst.x, dst.y);
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: HDC::default(),
            pptDst: &dst,
            psize: &size,
            hdcSrc: surf.hdc,
            pptSrc: &src,
            crKey: COLORREF(0),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: dirty.as_ref().map_or(std::ptr::null(), |r| r as *const RECT),
        };
        unsafe {
            if !UpdateLayeredWindowIndirect(self.hwnd, &info).as_bool() {
                let _ = UpdateLayeredWindow(self.hwnd, None, Some(&dst), Some(&size), surf.hdc, Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            }
        }
    }

    fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn dancing(&self) -> bool {
        self.cfg.show_mascot
            && self.cfg.mascot_dance
            && self.media_info.active
            && self.media_info.playing
            && self.mode != Mode::Game
    }

    fn hop(&mut self) {
        if self.cfg.show_mascot {
            self.hop_start = Some(Instant::now());
            self.mascot_sync();
        }
    }

    /// Starts, speeds up, slows down or stops the mascot timer so it only runs while something moves.
    fn mascot_sync(&mut self) {
        let now = Instant::now();
        if self.blink_until.is_some_and(|t| now >= t) {
            self.blink_until = None;
        }
        if self.hop_start.is_some_and(|t| now >= t + HOP) {
            self.hop_start = None;
        }
        if self.beak_until.is_some_and(|t| now >= t) {
            self.beak_until = None;
        }
        let bars = self.mode == Mode::Player && self.media_info.playing;
        let quick = self.cfg.show_mascot && (self.hop_start.is_some() || self.blink_until.is_some() || self.beak_until.is_some());
        let want = if self.shown && self.look != Look::Lip && (quick || self.dancing() || bars) { 1 } else { 0 };
        let was = self.mascot_ms;
        self.mascot_ms = want;
        if want != 0 {
            self.kick();
        } else if was != 0 {
            // draw the resting pose once
            self.render();
        }
    }

    /// Which face Kapi shows right now, and how she moves.
    fn pose(&self, s: f32) -> mascot::Pose {
        use mascot::Face;
        let now = Instant::now();
        let mut pose = mascot::Pose::default();
        let muted = self.vol_last.is_some_and(|v| v.1);
        let low = self.battery.is_some_and(|(pct, ch)| pct <= 20 && !ch);
        let t = now.duration_since(self.born).as_secs_f32();
        let hovered = self.hover && self.cfg.hover == Hover::Interactive;
        pose.face = if let Some(f) = self.say_face() {
            // the mouth opens and closes while she speaks
            if crate::voice::talking() && (t * 7.0) as i32 % 2 == 1 { Face::Sing } else { f }
        } else if self.beak_until.is_some() {
            // the volume just changed
            if muted { Face::Muted } else { Face::Surprised }
        } else if muted && self.mode == Mode::Volume {
            Face::Muted
        } else if self.hop_start.is_some() || self.mode == Mode::Info {
            Face::Happy
        } else if low {
            Face::Cry
        } else if self.dancing() {
            if (t * 1.6) as i32 % 2 == 0 { Face::Happy } else { Face::Sing }
        } else if hovered && self.mode == Mode::Compact {
            Face::Confused
        } else if self.asleep {
            Face::Sleep
        } else if self.blink_until.is_some() {
            Face::Blink
        } else {
            Face::Content
        };
        if self.dancing() {
            let ph = t * std::f32::consts::TAU * 0.8;
            pose.tilt = ph.sin() * 7.0;
            pose.dy = -(ph * 2.0).sin().abs() * s * 0.05;
        }
        if let Some(t0) = self.hop_start {
            let k = (now.duration_since(t0).as_secs_f32() / HOP.as_secs_f32()).clamp(0.0, 1.0);
            pose.dy = -(k * std::f32::consts::PI).sin() * s * 0.16;
            pose.tilt = (k * std::f32::consts::TAU).sin() * 5.0;
        }
        pose
    }

    /// Something happened: wake Kapi up if she was dozing.
    fn touch(&mut self) {
        self.active_at = Instant::now();
        if self.asleep {
            self.asleep = false;
            if !self.animating {
                self.render();
            }
        }
    }

    fn on_mouse_move(&mut self, x: f32, y: f32) {
        if self.mode == Mode::Dash || (self.mode == Mode::Say && !self.cfg.click_through) {
            self.dash_mouse_move(x, y);
            return;
        }
        if self.cfg.hover != Hover::Interactive || self.cfg.click_through {
            return;
        }
        self.touch();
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
        let moved = (x - self.hover_x).abs() > 3.0 * self.scale;
        if self.mode == Mode::Player && self.cfg.player != Player::Off && !self.player_hover {
            // keep the panel open while the cursor is on it
            self.player_hover = true;
        } else if self.mode == Mode::Media
            && self.cfg.player == Player::Hover
            && self.ctx == Ctx::Free
            && !self.player_block
            && !self.player_hover
            && !self.panel_timer
        {
            self.panel_timer(350);
        }
        if !self.hover || moved {
            let first = !self.hover;
            self.hover = true;
            self.hover_x = x;
            if first {
                self.lip_hold = None;
                self.refresh_look();
                self.kick();
            }
        }
    }

    fn on_mouse_leave(&mut self) {
        self.tracking = false;
        if self.dragging {
            // the window follows the cursor; a leave reported mid-drag is not the cursor going away
            return;
        }
        if self.mode == Mode::Dash || self.mode == Mode::Say {
            self.dash_mouse_leave();
            return;
        }
        self.player_block = false;
        if self.player_hover {
            // close a moment later, so a cursor that slips off the edge does not snap it shut
            self.player_hover = false;
            let t = Instant::now() + Duration::from_millis(600);
            if self.player_until.is_none_or(|u| u < t) {
                self.player_until = Some(t);
            }
            self.panel_timer(650);
        } else if self.panel_timer {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_PANEL);
            }
            self.panel_timer = false;
        }
        if self.hover {
            self.hover = false;
            if self.ctx == Ctx::Overlap {
                // step aside again a moment later, not the instant the cursor slips off
                self.lip_hold = Some(Instant::now() + Duration::from_millis(500));
                unsafe {
                    SetTimer(self.hwnd, TIMER_LOOK, 520, None);
                }
            }
            self.kick();
            self.render();
        }
    }

    fn on_click(&mut self, x: f32, y: f32) {
        let hit = self
            .hits
            .iter()
            .find(|(_, l, t, w, h)| x >= *l && x <= l + w && y >= *t && y <= t + h)
            .map(|h| h.0);
        match self.mode {
            Mode::Compact if hit == Some(Hit::Mascot) => self.open_ask(),
            Mode::Compact if self.cfg.compact_click == CompactClick::Dash => self.open_dash(false),
            Mode::Compact => {
                self.info_text = info_text(&self.cfg, &self.clock);
                self.d.info_custom = false;
                self.info_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.info_seconds));
                self.hop();
                self.update_mode();
            }
            Mode::Dash => self.dash_click(hit),
            Mode::Game => {}
            Mode::Say => self.say_click(hit),
            Mode::Info => {
                self.info_until = None;
                self.update_mode();
            }
            Mode::Media | Mode::Player => match hit {
                Some(Hit::Expand) => self.open_player(),
                Some(Hit::Collapse) => {
                    if self.cfg.player != Player::Always {
                        self.close_player();
                    }
                }
                Some(Hit::Seek(l, r)) if r > l && self.media_info.dur > 0.0 => {
                    let secs = ((x - l) / (r - l)).clamp(0.0, 1.0) as f64 * self.media_info.dur;
                    if let Some(h) = &self.media {
                        h.send(MediaCmd::Seek(secs));
                    }
                    self.media_info.pos = secs;
                    self.media_info.sampled = Some(Instant::now());
                    self.render();
                }
                Some(Hit::Prev) => {
                    if let Some(h) = &self.media {
                        h.send(MediaCmd::Previous);
                    }
                    self.hop();
                }
                Some(Hit::Next) => {
                    if let Some(h) = &self.media {
                        h.send(MediaCmd::Next);
                    }
                    self.hop();
                }
                Some(Hit::Mascot) => self.open_dash(false),
                Some(Hit::Play) => self.toggle_play(),
                _ if self.mode == Mode::Media => self.toggle_play(),
                _ => {}
            },
            Mode::Volume => match hit {
                Some(Hit::Bar(l, r)) if r > l => {
                    let level = ((x - l) / (r - l)).clamp(0.0, 1.0);
                    self.set_volume(level, Some(false));
                }
                Some(Hit::Speaker) | Some(Hit::Mascot) => {
                    let muted = self.vol_last.is_some_and(|v| v.1);
                    let level = self.vol_last.map(|v| v.0).unwrap_or(0.5);
                    self.set_volume(level, Some(!muted));
                }
                _ => {}
            },
        }
    }

    fn on_wheel(&mut self, delta: i32) {
        if !self.cfg.scroll_volume {
            return;
        }
        self.wheel_acc += delta;
        let steps = self.wheel_acc / 120;
        self.wheel_acc %= 120;
        if steps == 0 {
            return;
        }
        if self.volume.is_none() {
            self.volume = Some(audio::Volume::new());
        }
        let Some(cur) = self.volume.as_mut().and_then(|v| v.read()) else { return };
        let level = ((cur.0 * 50.0).round() + steps as f32) / 50.0;
        let unmute = if cur.1 && steps > 0 { Some(false) } else { None };
        self.set_volume(level, unmute);
    }

    fn set_volume(&mut self, level: f32, mute: Option<bool>) {
        let level = level.clamp(0.0, 1.0);
        let Some(v) = self.volume.as_mut() else { return };
        v.set_level(level);
        if let Some(m) = mute {
            v.set_mute(m);
        }
        let muted = mute.unwrap_or_else(|| self.vol_last.is_some_and(|x| x.1));
        self.vol_last = Some((level, muted));
        self.volume_until = Some(Instant::now() + Duration::from_secs_f32(self.cfg.volume_seconds));
        self.beak_until = Some(Instant::now() + Duration::from_millis(400));
        let before = self.mode;
        self.update_mode();
        if before == self.mode {
            self.render();
        }
        self.mascot_sync();
    }

    fn draw_battery(&self, p: &gfx::Painter, fonts: &gfx::Fonts, right: f32, cy: f32, h: f32) -> f32 {
        let Some((pct, charging)) = self.battery else { return 0.0 };
        let c = &self.cfg;
        let bh = h * 0.34;
        let bw = bh * 2.0;
        let nub_w = bh * 0.16;
        let stroke = (self.scale * 1.1).max(1.0);
        let x = right - bw - nub_w;
        let y = cy - bh / 2.0;
        let color = if charging {
            c.charging_color
        } else if pct <= 20 {
            c.battery_low_color
        } else {
            self.ink
        };
        p.stroke_round(x, y, bw, bh, bh * 0.3, gfx::with_alpha(self.ink, 0.55), stroke);
        p.fill_round(x + bw + stroke * 0.5, cy - bh * 0.22, nub_w, bh * 0.44, nub_w * 0.5, gfx::with_alpha(self.ink, 0.55));
        let inset = stroke * 1.6;
        let fw = (bw - inset * 2.0) * (pct as f32 / 100.0);
        p.fill_round(x + inset, y + inset, fw.max(bh * 0.12), bh - inset * 2.0, bh * 0.18, color);
        if charging {
            let (bx, by, s) = (x + bw / 2.0, cy, bh * 0.9);
            p.fill_polygon(
                &[
                    (bx + s * 0.08, by - s * 0.5),
                    (bx - s * 0.28, by + s * 0.06),
                    (bx - s * 0.02, by + s * 0.06),
                    (bx - s * 0.1, by + s * 0.5),
                    (bx + s * 0.28, by - s * 0.08),
                    (bx + s * 0.02, by - s * 0.08),
                ],
                self.paper,
            );
        }
        let mut width = bw + nub_w;
        if c.show_battery_percent {
            let txt = format!("{}%", pct);
            let tw = p.measure(&txt, fonts.small, fonts.far) + 1.0;
            let gap = h * 0.14;
            p.text(&txt, fonts.small, fonts.far, x - gap - tw, cy - h / 2.0, tw, h, self.ink);
            width += gap + tw;
        }
        width
    }

    fn battery_width(&self, p: &gfx::Painter, fonts: &gfx::Fonts, h: f32) -> f32 {
        let Some((pct, _)) = self.battery else { return 0.0 };
        let bh = h * 0.34;
        let mut w = bh * 2.0 + bh * 0.16;
        if self.cfg.show_battery_percent {
            w += h * 0.14 + p.measure(&format!("{}%", pct), fonts.small, fonts.far) + 1.0;
        }
        w
    }

    fn mascot_size(&self, h: f32) -> f32 {
        if self.mode == Mode::Media {
            h * 0.92
        } else {
            h * 1.14
        }
    }

    /// Kapi sits on the bottom edge of the pill and peeks up over it, so her shoulders are cut by the edge.
    /// Draws her at x for a pill of height h and returns the width she takes.
    fn draw_mascot(&self, p: &gfx::Painter, hits: &mut Vec<HitRect>, x: f32, y: f32, h: f32) -> f32 {
        if !self.cfg.show_mascot {
            return 0.0;
        }
        let s = self.mascot_size(h);
        self.draw_kapi(p, x - s * 0.08, y + h - s * 0.88, s);
        let w = s * 0.84;
        hits.push((Hit::Mascot, x, y, w, h));
        w
    }

    fn draw_kapi(&self, p: &gfx::Painter, x: f32, y: f32, s: f32) {
        if let Some(sp) = self.sprites.as_ref() {
            let pose = self.pose(s);
            sp.draw(p, x, y, s, &pose);
        }
    }

    fn draw_compact(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let c = &self.cfg;
        let pad = h * 0.45;
        let cy = y + h / 2.0;
        let mw = self.draw_mascot(p, hits, x + h * 0.28, y, h);
        let left = if mw > 0.0 { x + h * 0.28 + mw + h * 0.12 } else { x + pad };
        let show_batt = c.show_battery && self.battery.is_some();
        // the focus timer takes the clock's place while it runs; a dot marks game and focus mode
        let timer = self.d.pomo.is_some();
        let (clock, clock_col) = self.compact_clock();
        let left = if c.show_clock || timer { left + self.compact_lead(p, left, y, h) } else { left };
        match (c.show_clock || timer, show_batt) {
            (true, true) => {
                p.text(&clock, fonts.clock, fonts.near, left, y, x + w - pad - left, h, clock_col);
                self.draw_battery(p, fonts, x + w - pad, cy, h);
            }
            (true, false) => {
                p.text(&clock, fonts.clock, fonts.center, left, y, x + w - pad - left, h, clock_col);
            }
            (false, true) => {
                let bw = self.battery_width(p, fonts, h);
                self.draw_battery(p, fonts, (left + x + w - pad + bw) / 2.0, cy, h);
            }
            (false, false) => {}
        }
    }

    fn draw_info(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let pad = h * 0.45;
        let mw = self.draw_mascot(p, hits, x + h * 0.28, y, h);
        let left = if mw > 0.0 { x + h * 0.28 + mw + h * 0.12 } else { x + pad };
        let (date, detail) = &self.info_text;
        let dw = p.measure(detail, fonts.small, fonts.far) + 1.0;
        let right = x + w - pad;
        p.text(detail, fonts.small, fonts.far, right - dw, y, dw, h, gfx::with_alpha(self.ink, 0.75));
        p.text(date, fonts.title, fonts.near, left, y, right - dw - h * 0.3 - left, h, self.ink);
    }

    fn draw_media(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let c = &self.cfg;
        let inset = h * 0.16;
        let d = h - inset * 2.0;
        let (bx, by) = (x + inset, y + inset);
        let play_col = if self.hover && c.hover == Hover::Interactive {
            gfx::lighten(c.accent_color, 0.15)
        } else {
            c.accent_color
        };
        p.fill_ellipse(bx, by, d, d, play_col);
        hits.push((Hit::Play, x, y, inset + d + h * 0.1, h));
        let (cx, cy) = (bx + d / 2.0, by + d / 2.0);
        let s = d * 0.36;
        if self.media_info.playing {
            let bw = s * 0.34;
            p.fill_round(cx - s * 0.42, cy - s * 0.5, bw, s, bw * 0.3, self.ink);
            p.fill_round(cx + s * 0.42 - bw, cy - s * 0.5, bw, s, bw * 0.3, self.ink);
        } else {
            p.fill_polygon(
                &[(cx - s * 0.36, cy - s * 0.52), (cx + s * 0.5, cy), (cx - s * 0.36, cy + s * 0.52)],
                self.ink,
            );
        }

        let tx = bx + d + h * 0.2;
        let mut right = x + w - h * 0.3;
        if c.show_mascot {
            let s = self.mascot_size(h);
            let mw = s * 0.84;
            right -= mw;
            self.draw_mascot(p, hits, right, y, h);
            right -= h * 0.12;
        } else if c.show_clock {
            let cw = p.measure(&self.clock, fonts.small, fonts.far) + 1.0;
            p.text(&self.clock, fonts.small, fonts.far, right - cw, y, cw, h, gfx::with_alpha(self.ink, 0.6));
            right -= cw + h * 0.25;
        }

        // previous and next buttons
        let zone = h * 0.5;
        let icon = h * 0.17;
        let col = gfx::with_alpha(self.ink, 0.85);
        let cy = y + h / 2.0;
        let nx = right - zone / 2.0;
        let px = nx - zone;
        let tri = |p: &gfx::Painter, cx: f32, dir: f32| {
            // two small triangles plus a bar, like the usual skip icons
            let a = icon * 0.55;
            let t1 = cx - dir * a * 0.55;
            let t2 = cx + dir * a * 0.45;
            p.fill_polygon(&[(t1 - dir * a * 0.5, cy - a), (t1 + dir * a * 0.5, cy), (t1 - dir * a * 0.5, cy + a)], col);
            p.fill_polygon(&[(t2 - dir * a * 0.5, cy - a), (t2 + dir * a * 0.5, cy), (t2 - dir * a * 0.5, cy + a)], col);
            let bw = (a * 0.28).max(1.0);
            let bxp = cx + dir * a * 0.95;
            p.fill_round(bxp - bw / 2.0, cy - a, bw, a * 2.0, bw * 0.4, col);
        };
        tri(p, px, -1.0);
        tri(p, nx, 1.0);
        hits.push((Hit::Prev, px - zone / 2.0, y, zone, h));
        hits.push((Hit::Next, nx - zone / 2.0, y, zone, h));
        right = px - zone / 2.0 - h * 0.05;

        let tw = right - tx;
        if c.player != Player::Off {
            hits.push((Hit::Expand, tx, y, tw.max(0.0), h));
        }
        if self.media_info.artist.is_empty() {
            p.text(&self.media_info.title, fonts.title, fonts.near, tx, y, tw, h, self.ink);
        } else if h < 40.0 * self.scale {
            // a slim pill in a title bar: title and artist on one line
            let t1 = (p.measure(&self.media_info.title, fonts.title, fonts.near) + 2.0).min(tw * 0.68);
            p.text(&self.media_info.title, fonts.title, fonts.near, tx, y, t1, h, self.ink);
            let ax = tx + t1 + h * 0.2;
            if x + w > ax {
                p.text(&self.media_info.artist, fonts.body, fonts.near, ax, y, (tx + tw - ax).max(0.0), h, gfx::with_alpha(self.ink, 0.62));
            }
        } else {
            let line = h * 0.34;
            let mid = y + h / 2.0;
            p.text(&self.media_info.title, fonts.title, fonts.near, tx, mid - line - h * 0.02, tw, line, self.ink);
            p.text(
                &self.media_info.artist,
                fonts.body,
                fonts.near,
                tx,
                mid + h * 0.02,
                tw,
                line,
                gfx::with_alpha(self.ink, 0.65),
            );
        }
    }

    /// The large music panel. Laid out on a 150-unit-tall grid so it scales with player_height.
    /// The music panel, laid out on a 160-unit grid: 20 units of padding all round, 16 between blocks.
    ///   art 56 | title and artist, live bars on the right
    ///   progress bar across the full width, times under it
    ///   prev, play, next centred at the bottom; Kapi peeks up from the lower left corner
    fn draw_player(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let c = &self.cfg;
        let m = &self.media_info;
        let u = h / 160.0;
        let pad = 20.0 * u;
        let side = 56.0 * u;
        let (ax, ay) = (x + pad, y + pad);
        let ar = 12.0 * u;
        let dim = |a: f32| gfx::with_alpha(self.ink, a);

        // album art with a small shadow of its own, or an accent tile with a note when the player gives none
        p.soft_shadow(ax, ay, side, side, ar, 6.0 * u, 0.28);
        match self.art.as_ref().filter(|_| c.show_album_art) {
            Some(img) => {
                let st = p.save_clip_round(ax, ay, side, side, ar);
                p.image(img, ax, ay, side, side);
                p.restore(st);
                p.stroke_round(ax, ay, side, side, ar, dim(0.10), u.max(1.0));
            }
            None => {
                p.fill_round_gradient(ax, ay, side, side, ar, gfx::lighten(c.accent_color, 0.35), gfx::darken(c.accent_color, 0.45));
                let (nx, ny) = (ax + side * 0.5, ay + side * 0.5);
                let hd = side * 0.2;
                let col = dim(0.92);
                p.fill_ellipse(nx - side * 0.2 - hd / 2.0, ny + side * 0.12 - hd * 0.4, hd, hd * 0.8, col);
                let sx = nx - side * 0.2 + hd * 0.42;
                p.line(sx, ny + side * 0.14, sx, ny - side * 0.22, col, (side * 0.055).max(1.0));
                p.fill_polygon(
                    &[
                        (sx, ny - side * 0.25),
                        (sx + side * 0.24, ny - side * 0.15),
                        (sx + side * 0.24, ny - side * 0.04),
                        (sx, ny - side * 0.13),
                    ],
                    col,
                );
            }
        }

        // live bars at the top right, level with the title
        let bar_w = 3.0 * u;
        let gap = 2.5 * u;
        let bars = 4;
        let bars_w = bar_w * bars as f32 + gap * (bars - 1) as f32;
        let bx = x + w - pad - bars_w;
        let title_cy = ay + 17.0 * u;
        let t = Instant::now().duration_since(self.born).as_secs_f32();
        for i in 0..bars {
            let f = i as f32;
            let amp = if m.playing {
                0.3 + 0.7 * ((t * (5.1 + f * 1.7) + f * 1.3).sin() * 0.5 + 0.5)
            } else {
                0.18
            };
            let bh = (14.0 * u * amp).max(bar_w);
            p.fill_round(bx + f * (bar_w + gap), title_cy - bh / 2.0, bar_w, bh, bar_w / 2.0, gfx::lighten(c.accent_color, 0.25));
        }

        // title and artist: two lines, set against the top of the art
        let tx = ax + side + 14.0 * u;
        let tw = (bx - 12.0 * u - tx).max(0.0);
        if m.artist.is_empty() {
            p.text(&m.title, fonts.big, fonts.near, tx, ay, tw, side, self.ink);
        } else {
            p.text(&m.title, fonts.big, fonts.near, tx, ay + 6.0 * u, tw, 22.0 * u, self.ink);
            p.text(&m.artist, fonts.body, fonts.near, tx, ay + 29.0 * u, tw, 20.0 * u, dim(0.58));
        }
        hits.push((Hit::Collapse, ax, ay, bx - ax, side));

        // progress across the full width, times under it; or the volume while it is being changed
        let ry = ay + side + 16.0 * u;
        let bar_h = (4.0 * u).max(2.0);
        let row_h = 14.0 * u;
        let (l, r) = (x + pad, x + w - pad);
        let volume_now = c.show_volume && self.volume_until.is_some_and(|t| Instant::now() < t);
        if volume_now {
            let (level, muted) = self.vol_last.unwrap_or((0.0, false));
            p.fill_round(l, ry - bar_h / 2.0, r - l, bar_h, bar_h / 2.0, dim(0.18));
            let fill = (r - l) * level.clamp(0.0, 1.0);
            if fill > 0.5 {
                let col = if muted { dim(0.45) } else { c.accent_color };
                p.fill_round(l, ry - bar_h / 2.0, fill.max(bar_h), bar_h, bar_h / 2.0, col);
            }
            let txt = if muted { "Bisu".to_string() } else { format!("Volume {}", (level * 100.0).round() as i32) };
            p.text(&txt, fonts.small, fonts.near, l, ry + 5.0 * u, r - l, row_h, dim(0.6));
            hits.push((Hit::Bar(l, r), l - bar_h, ry - 9.0 * u, r - l + bar_h * 2.0, 18.0 * u));
        } else if m.dur > 0.0 {
            let pos = m.position();
            p.fill_round(l, ry - bar_h / 2.0, r - l, bar_h, bar_h / 2.0, dim(0.18));
            let fill = (r - l) * (pos / m.dur) as f32;
            if fill > 0.5 {
                p.fill_round(l, ry - bar_h / 2.0, fill.max(bar_h), bar_h, bar_h / 2.0, dim(0.88));
            }
            let rem = format!("\u{2212}{}", fmt_time((m.dur - pos).max(0.0)));
            p.text(&fmt_time(pos), fonts.small, fonts.near, l, ry + 5.0 * u, (r - l) / 2.0, row_h, dim(0.55));
            p.text(&rem, fonts.small, fonts.far, l + (r - l) / 2.0, ry + 5.0 * u, (r - l) / 2.0, row_h, dim(0.55));
            hits.push((Hit::Seek(l, r), l - bar_h, ry - 9.0 * u, r - l + bar_h * 2.0, 18.0 * u));
        } else {
            // the player gives no song length (common in browsers): a quiet line instead of a wrong bar
            p.fill_round(l, ry - bar_h / 2.0, r - l, bar_h, bar_h / 2.0, dim(0.10));
        }

        // big buttons, centred on the bottom row
        let cx = x + w / 2.0;
        let cy = y + h - 26.0 * u;
        let col = self.ink;
        let ps = 24.0 * u;
        if m.playing {
            let bw = ps * 0.3;
            p.fill_round(cx - ps * 0.36, cy - ps / 2.0, bw, ps, bw * 0.35, col);
            p.fill_round(cx + ps * 0.36 - bw, cy - ps / 2.0, bw, ps, bw * 0.35, col);
        } else {
            p.fill_polygon(&[(cx - ps * 0.34, cy - ps * 0.52), (cx + ps * 0.52, cy), (cx - ps * 0.34, cy + ps * 0.52)], col);
        }
        let step = 68.0 * u;
        let a = 8.0 * u;
        let skip = |cx: f32, dir: f32| {
            let col = dim(0.85);
            for k in [-1.0f32, 1.0] {
                let tx = cx + k * a * 0.95;
                p.fill_polygon(&[(tx - dir * a, cy - a), (tx + dir * a, cy), (tx - dir * a, cy + a)], col);
            }
        };
        skip(cx - step, -1.0);
        skip(cx + step, 1.0);
        let (zw, zh) = (52.0 * u, 36.0 * u);
        hits.push((Hit::Prev, cx - step - zw / 2.0, cy - zh / 2.0, zw, zh));
        hits.push((Hit::Play, cx - zw / 2.0, cy - zh / 2.0, zw, zh));
        hits.push((Hit::Next, cx + step - zw / 2.0, cy - zh / 2.0, zw, zh));

        // Kapi peeks up from the lower left corner and sways to the music
        if c.show_mascot {
            let s = 50.0 * u;
            let (mx, my) = (x + pad - 8.0 * u, y + h - s * 0.84);
            self.draw_kapi(p, mx, my, s);
            hits.push((Hit::Mascot, mx, my, s, h - (my - y)));
        }
    }

    fn draw_volume(&self, p: &gfx::Painter, fonts: &gfx::Fonts, hits: &mut Vec<HitRect>, x: f32, y: f32, w: f32, h: f32) {
        let c = &self.cfg;
        let (level, muted) = self.vol_last.unwrap_or((0.0, false));
        let pad = h * 0.45;
        let cy = y + h / 2.0;
        let s = h * 0.42;
        let mw = self.draw_mascot(p, hits, x + h * 0.28, y, h);
        let ix = if mw > 0.0 { x + h * 0.28 + mw + h * 0.15 } else { x + pad };
        p.fill_polygon(
            &[
                (ix, cy - s * 0.18),
                (ix + s * 0.28, cy - s * 0.18),
                (ix + s * 0.6, cy - s * 0.5),
                (ix + s * 0.6, cy + s * 0.5),
                (ix + s * 0.28, cy + s * 0.18),
                (ix, cy + s * 0.18),
            ],
            self.ink,
        );
        hits.push((Hit::Speaker, ix - h * 0.1, y, s * 1.3, h));
        let stroke = (self.scale * 1.4).max(1.0);
        if muted || level < 0.005 {
            let (ax, r) = (ix + s * 0.95, s * 0.22);
            p.line(ax - r, cy - r, ax + r, cy + r, self.ink, stroke);
            p.line(ax - r, cy + r, ax + r, cy - r, self.ink, stroke);
        } else {
            let r = s * 0.5;
            p.arc(ix + s * 0.55 - r, cy - r, r * 2.0, r * 2.0, -50.0, 100.0, self.ink, stroke);
        }

        let txt = if muted { "Bisu".to_string() } else { format!("{}", (level * 100.0).round() as i32) };
        let tw = p.measure("Bisu", fonts.small, fonts.far).max(p.measure(&txt, fonts.small, fonts.far)) + 1.0;
        let tx = x + w - pad - tw;
        p.text(&txt, fonts.small, fonts.far, tx, y, tw, h, self.ink);

        let bar_l = ix + s * 1.35;
        let bar_r = tx - h * 0.3;
        let bh = (h * 0.16).max(3.0);
        if bar_r > bar_l {
            p.fill_round(bar_l, cy - bh / 2.0, bar_r - bar_l, bh, bh / 2.0, gfx::with_alpha(self.ink, 0.22));
            let fill = (bar_r - bar_l) * level.clamp(0.0, 1.0);
            let col = if muted { gfx::with_alpha(self.ink, 0.45) } else { c.accent_color };
            if fill > 0.5 {
                p.fill_round(bar_l, cy - bh / 2.0, fill.max(bh), bh, bh / 2.0, col);
            }
            hits.push((Hit::Bar(bar_l, bar_r), bar_l - bh, y, bar_r - bar_l + bh * 2.0, h));
        }
    }
}

/// 83 seconds as "1:23", an hour or more as "1:02:03".
/// A soft, slightly lifted average colour of a picture, used to tint the panel behind its album art.
fn average_color(px: &[u32]) -> Option<u32> {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for &c in px.iter().step_by(7) {
        let a = (c >> 24) as u64;
        if a < 128 {
            continue;
        }
        r += ((c >> 16) & 255) as u64;
        g += ((c >> 8) & 255) as u64;
        b += (c & 255) as u64;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let (r, g, b) = ((r / n) as f32, (g / n) as f32, (b / n) as f32);
    // push the colour away from grey a little, so a dull cover still gives a visible tint
    let avg = (r + g + b) / 3.0;
    let k = 1.35;
    let f = |v: f32| ((avg + (v - avg) * k).clamp(0.0, 255.0)) as u32;
    Some(0xFF00_0000 | (f(r) << 16) | (f(g) << 8) | f(b))
}

/// Moves `cur` toward `target` with a time constant of `tau` seconds; true while still moving.
fn ease(cur: &mut f32, target: f32, tau: f32, dt: f32) -> bool {
    let d = target - *cur;
    if d.abs() < 0.004 {
        *cur = target;
        false
    } else {
        *cur += d * (1.0 - (-dt / tau).exp());
        true
    }
}

fn fmt_time(secs: f64) -> String {
    let t = secs.max(0.0) as u64;
    let (h, m, s) = (t / 3600, (t / 60) % 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

const OUTFIT_MENU: [(config::OutfitPick, PCWSTR); 6] = [
    (config::OutfitPick::Auto, w!("Otomatis (ikut mode dan jam)")),
    (config::OutfitPick::Casual, w!("Hoodie biasa")),
    (config::OutfitPick::Coding, w!("Ngoding")),
    (config::OutfitPick::Work, w!("Kerja")),
    (config::OutfitPick::Game, w!("Game")),
    (config::OutfitPick::Sleep, w!("Piyama")),
];

const LISTEN_MENU: [(config::Listen, PCWSTR); 3] = [
    (config::Listen::Off, w!("Mati (mikrofon tidak dipakai)")),
    (config::Listen::Key, w!("Dengar setelah tombol (Alt+L)")),
    (config::Listen::Always, w!("Selalu tunggu \"hai Kapi\"")),
];

fn show_menu() {
    let Some((owner, hidden, moved, bar, prof, talk, speak, outfit, hear)) = with_app(|a| {
        (a.owner, a.user_hidden, a.custom_pos.is_some(), a.cfg.hide_taskbar, a.cfg.profile, a.cfg.kapi_comments, a.cfg.voice, a.cfg.outfit, a.cfg.listen)
    }) else {
        return;
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("Dynamic Island"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING | if hidden { MF_GRAYED } else { MF_ENABLED }, ID_DASH_MENU, w!("Buka pusat kontrol"));
        if let Ok(sub) = CreatePopupMenu() {
            let _ = AppendMenuW(sub, MF_STRING, ID_ASK, w!("Tanya Kapi (Alt+K)"));
            let _ = AppendMenuW(sub, MF_STRING | if talk { MF_CHECKED } else { MF_UNCHECKED }, ID_KAPI_TALK, w!("Kapi boleh berkomentar"));
            let _ = AppendMenuW(sub, MF_STRING | if speak { MF_CHECKED } else { MF_UNCHECKED }, ID_KAPI_VOICE, w!("Kapi bersuara"));
            if let Ok(clothes) = CreatePopupMenu() {
                for (k, (pick, label)) in OUTFIT_MENU.iter().enumerate() {
                    let _ = AppendMenuW(clothes, MF_STRING | if *pick == outfit { MF_CHECKED } else { MF_UNCHECKED }, ID_OUTFIT + k, *label);
                }
                let _ = AppendMenuW(sub, MF_POPUP, clothes.0 as usize, w!("Baju Kapi"));
            }
            if let Ok(ears) = CreatePopupMenu() {
                for (k, (mode, label)) in LISTEN_MENU.iter().enumerate() {
                    let _ = AppendMenuW(ears, MF_STRING | if *mode == hear { MF_CHECKED } else { MF_UNCHECKED }, ID_LISTEN + k, *label);
                }
                let _ = AppendMenuW(ears, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(ears, MF_STRING | if hear == config::Listen::Off { MF_GRAYED } else { MF_ENABLED }, ID_LISTEN_NOW, w!("Dengarkan sekarang"));
                let _ = AppendMenuW(ears, MF_STRING, ID_LISTEN_LOG, w!("Buka catatan pendengaran (dengar.log)"));
                let _ = AppendMenuW(sub, MF_POPUP, ears.0 as usize, w!("Perintah suara"));
            }
            let _ = AppendMenuW(sub, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(sub, MF_STRING, ID_SCHEDULE, w!("Buka jadwal"));
            let _ = AppendMenuW(sub, MF_STRING, ID_NOTES, w!("Buka catatan"));
            let _ = AppendMenuW(sub, MF_STRING, ID_VOICE_DIR, w!("Buka folder rekaman suara"));
            let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Kapi"));
        }
        if let Ok(sub) = CreatePopupMenu() {
            let modes = [
                (Profile::Auto, w!("Otomatis (ikut aplikasi)")),
                (Profile::Normal, w!("Biasa")),
                (Profile::Game, w!("Game")),
                (Profile::Focus, w!("Fokus")),
            ];
            for (k, (pr, label)) in modes.iter().enumerate() {
                let _ = AppendMenuW(sub, MF_STRING | if *pr == prof { MF_CHECKED } else { MF_UNCHECKED }, ID_MODE + k, *label);
            }
            let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("Mode"));
        }
        let _ = AppendMenuW(menu, MF_STRING | if bar { MF_CHECKED } else { MF_UNCHECKED }, ID_TASKBAR, w!("Sembunyikan taskbar Windows"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, ID_TOGGLE, if hidden { w!("Tampilkan") } else { w!("Sembunyikan") });
        let _ = AppendMenuW(menu, MF_STRING | if moved { MF_ENABLED } else { MF_GRAYED }, ID_RESET_POS, w!("Kembalikan ke posisi awal"));
        let _ = AppendMenuW(menu, MF_STRING, ID_OPEN, w!("Buka pengaturan"));
        let _ = AppendMenuW(menu, MF_STRING, ID_RELOAD, w!("Muat ulang pengaturan"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Keluar"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, owner, None);
        let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match cmd.0 as usize {
            ID_TOGGLE => {
                with_app(|a| {
                    a.user_hidden = !a.user_hidden;
                    a.check_visibility();
                });
            }
            ID_OPEN => {
                if let Some(path) = with_app(|a| a.cfg_path.clone()) {
                    let arg = gfx::wide(&format!("\"{}\"", path.display()));
                    ShellExecuteW(None, w!("open"), w!("notepad.exe"), PCWSTR(arg.as_ptr()), None, SW_SHOWNORMAL);
                }
            }
            ID_RELOAD => {
                with_app(|a| a.reload_config());
            }
            ID_RESET_POS => {
                with_app(|a| a.reset_position());
            }
            ID_QUIT => PostQuitMessage(0),
            ID_DASH_MENU => {
                with_app(|a| a.open_dash(true));
            }
            ID_TASKBAR => {
                with_app(|a| a.set_hide_taskbar(!bar));
            }
            ID_ASK => {
                with_app(|a| a.open_ask());
            }
            ID_KAPI_TALK => {
                with_app(|a| a.set_kapi_comments(!talk));
            }
            ID_KAPI_VOICE => {
                with_app(|a| a.set_kapi_voice(!speak));
            }
            ID_VOICE_DIR => {
                with_app(|a| a.open_voice_dir());
            }
            ID_SCHEDULE => {
                with_app(|a| a.kapi_command("buka jadwal"));
            }
            ID_NOTES => {
                with_app(|a| a.kapi_command("buka catatan"));
            }
            id if (ID_LISTEN..ID_LISTEN + LISTEN_MENU.len()).contains(&id) => {
                let mode = LISTEN_MENU[id - ID_LISTEN].0;
                with_app(|a| a.listen_menu(mode));
            }
            ID_LISTEN_LOG => {
                with_app(|a| a.open_listen_log());
            }
            ID_LISTEN_NOW => {
                with_app(|a| a.listen_now());
            }
            id if (ID_OUTFIT..ID_OUTFIT + OUTFIT_MENU.len()).contains(&id) => {
                let pick = OUTFIT_MENU[id - ID_OUTFIT].0;
                with_app(|a| a.outfit_menu(pick));
            }
            id if (ID_MODE..ID_MODE + 4).contains(&id) => {
                let p = [Profile::Auto, Profile::Normal, Profile::Game, Profile::Focus][id - ID_MODE];
                with_app(|a| a.set_profile(p));
            }
            _ => {}
        }
    }
}

/// Looks at the window under the island again in `ms` milliseconds (windows that move send many events; this waits for a pause).
fn schedule_ctx(ms: u32) {
    let raw = ISLAND.load(Ordering::Relaxed);
    if raw != 0 {
        unsafe {
            SetTimer(HWND(raw as *mut _), TIMER_CTX, ms, None);
        }
    }
}

unsafe extern "system" fn on_window_event(_: HWINEVENTHOOK, event: u32, _: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if event == EVENT_SYSTEM_FOREGROUND {
        with_app(|a| {
            a.update_profile();
            a.close_dash();
            a.check_visibility();
            if a.shown && desktop_in_front() {
                // "show desktop" (Win+D) and clicks on the wallpaper can push other windows' layers around;
                // put the island back on top so it stays visible over the desktop
                let _ = SetWindowPos(a.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        });
        schedule_ctx(30);
    } else if event == EVENT_OBJECT_LOCATIONCHANGE {
        if id_object == OBJID_WINDOW.0 && id_child == 0 {
            schedule_ctx(90);
        }
    } else {
        schedule_ctx(60);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            match wp.0 {
                TIMER_SLOW => with_app(|a| a.slow_tick()),
                TIMER_FAST => with_app(|a| a.fast_tick()),
                TIMER_CTX => {
                    let _ = KillTimer(hwnd, TIMER_CTX);
                    with_app(|a| {
                        a.check_visibility();
                        a.update_ctx();
                    })
                }
                TIMER_LOOK => {
                    let _ = KillTimer(hwnd, TIMER_LOOK);
                    with_app(|a| {
                        a.lip_hold = None;
                        a.refresh_look();
                    })
                }
                TIMER_PANEL => with_app(|a| a.panel_tick()),
                dash::TIMER_DASH => with_app(|a| a.dash_timer()),
                _ => None,
            };
            LRESULT(0)
        }
        WM_APP_MEDIA => {
            with_app(|a| a.on_media());
            LRESULT(0)
        }
        WM_APP_HEARD => {
            with_app(|a| a.kapi_heard());
            LRESULT(0)
        }
        WM_APP_OUTSIDE => {
            let (x, y) = (wp.0 as isize as i32, lp.0 as i32);
            with_app(|a| a.click_outside(x, y));
            LRESULT(0)
        }
        WM_APP_FRAME => {
            with_app(|a| a.on_frame());
            LRESULT(0)
        }
        WM_APP_BAR => {
            // the shell moved bars around (another bar, a taskbar at the top); claim our strip again
            if wp.0 == 1 {
                with_app(|a| {
                    if let Some(b) = a.appbar.as_mut() {
                        let hgt = b.height();
                        b.place(a.monitor, hgt);
                    }
                    a.layout();
                    a.snap();
                    a.render();
                });
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let ev = (lp.0 as u32) & 0xFFFF;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                show_menu();
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            with_app(|a| a.press(pt.x, pt.y));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = (lp.0 as i16 as f32, (lp.0 >> 16) as i16 as f32);
            with_app(|a| a.release(x, y));
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            with_app(|a| {
                if a.press_at.is_some() && a.dragging {
                    let (x, y) = (a.hover_x, 0.0);
                    a.release(x, y);
                } else {
                    a.press_at = None;
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = lp.0 as i16 as f32;
            let y = (lp.0 >> 16) as i16 as f32;
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            with_app(|a| {
                if !a.drag_move(pt.x, pt.y) {
                    a.on_mouse_move(x, y);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(|a| a.on_mouse_leave());
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = (wp.0 >> 16) as u16 as i16 as i32;
            with_app(|a| a.on_wheel(delta));
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            with_app(|a| {
                if a.mode == Mode::Media || a.mode == Mode::Player {
                    if let Some(h) = &a.media {
                        h.send(MediaCmd::Next);
                    }
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = (lp.0 as i16 as f32, (lp.0 >> 16) as i16 as f32);
            match with_app(|a| a.dash_app_at(x, y)).flatten() {
                Some(i) => dash::app_menu(i),
                None => show_menu(),
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wp.0 as i32 == dash::HOTKEY_DASH {
                with_app(|a| a.toggle_dash());
            } else if wp.0 as i32 == kapi::HOTKEY_KAPI {
                with_app(|a| a.open_ask());
            } else if wp.0 as i32 == kapi::HOTKEY_LISTEN {
                with_app(|a| a.listen_now());
            }
            LRESULT(0)
        }
        WM_ENDSESSION => {
            if wp.0 != 0 {
                with_app(|a| {
                    a.save_times();
                    a.kapi_save();
                    dash::taskbar_autohide(false);
                });
            }
            LRESULT(0)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            with_app(|a| {
                // while dragging across screens, wait: the drop lays everything out again for the new screen
                if a.dragging {
                    return;
                }
                if msg == WM_DISPLAYCHANGE {
                    // a screen was removed: forget a place that is no longer on any screen
                    if let Some((x, y)) = a.custom_pos {
                        if unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) }.is_invalid() {
                            a.custom_pos = None;
                            save_position(None);
                        }
                    }
                }
                a.layout();
                a.snap();
                a.render();
                a.update_ctx();
            });
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if wp.0 as u32 == SPI_SETWORKAREA.0 {
                with_app(|a| {
                    a.layout();
                    a.snap();
                    a.render();
                });
                schedule_ctx(60);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_CLOSE => LRESULT(0),
        _ => {
            let taskbar = TASKBAR_MSG.load(Ordering::Relaxed);
            if taskbar != 0 && msg == taskbar {
                with_app(|a| {
                    a.tray_added = false;
                    a.add_tray();
                });
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // used by hapus-dynamic-island.bat: put Windows' own taskbar setting back, then stop
        if std::env::args().any(|a| a.eq_ignore_ascii_case("--pulihkan-taskbar")) {
            dash::taskbar_autohide(false);
            return;
        }
        let _mutex = CreateMutexW(None, true, w!("Local\\DynamicIslandRingan"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let gdip = gfx::startup();

        let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
        let class = w!("DynamicIslandRingan");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let Ok(owner) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("Dynamic Island Tray"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Dynamic Island"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };

        let exe = exe_path();
        let cfg_path = exe.with_file_name("dynamic-island.ini");
        if !cfg_path.exists() {
            let _ = std::fs::write(&cfg_path, config::DEFAULT_INI);
        }
        let cfg = Config::load(&cfg_path).unwrap_or_default();
        let icon_size = GetSystemMetrics(SM_CXSMICON).max(16);
        let tray_icon = gfx::make_icon(icon_size, cfg.accent_color)
            .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());

        let app = App {
            cfg,
            cfg_mtime: file_mtime(&cfg_path),
            cfg_path,
            hwnd,
            owner,
            scale: 1.0,
            surface: None,
            fonts: None,
            win_x: 0,
            win_y: 0,
            win_w: 1,
            win_h: 1,
            cur_w: 0.0,
            cur_h: 0.0,
            mode: Mode::Compact,
            animating: false,
            fast_on: false,
            media: None,
            media_info: MediaInfo::default(),
            paused_until: None,
            volume: None,
            vol_last: None,
            volume_until: None,
            clock: String::new(),
            battery: None,
            user_hidden: false,
            shown: false,
            faded: false,
            transparent: false,
            tray_icon,
            tray_added: false,
            ticks: 0,
            hits: Vec::new(),
            hover: false,
            hover_x: 0.0,
            tracking: false,
            info_until: None,
            info_text: (String::new(), String::new()),
            wheel_acc: 0,
            mascot_ms: 0,
            born: Instant::now(),
            next_blink: Instant::now() + Duration::from_secs(3),
            blink_until: None,
            hop_start: None,
            beak_until: None,
            rng: (SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(1)
                | 1),
            art: None,
            art_id: 0,
            sprites: mascot::Sprites::load(),
            shadow_room: 0,
            active_at: Instant::now(),
            asleep: false,
            vel_w: 0.0,
            vel_h: 0.0,
            morph_at: None,
            old_surf: None,
            old_geom: (0.0, 0.0, 0.0, 0.0),
            old_fresh: None,
            art_tint: None,
            media_art: false,
            player_until: None,
            player_hover: false,
            player_block: false,
            panel_timer: false,
            frame: Some(frame::FrameClock::start(hwnd, WM_APP_FRAME)),
            last_frame: Instant::now(),
            cache_surf: None,
            cache_key: None,
            cache_hits: Vec::new(),
            prev_bounds: None,
            dirty: None,
            last_dst: (i32::MIN, i32::MIN),
            last_render: Instant::now(),
            cur_y: 0.0,
            vel_y: 0.0,
            ring_a: 0.0,
            ctx: Ctx::Free,
            look: Look::Float,
            skin: 0.0,
            strip_color: 0xFF000000,
            ink: 0xFFFFFFFF,
            paper: 0xFF000000,
            area_top: 0,
            monitor: RECT::default(),
            appbar: None,
            lip_hold: None,
            song_at: None,
            custom_pos: load_position(),
            pill_cx: None,
            grow_up: false,
            at_top: true,
            work: RECT::default(),
            press_at: None,
            dragging: false,
            pos_x: 0.0,
            pos_y: 0.0,
            vel_px: 0.0,
            vel_py: 0.0,
            moving: false,
            d: dash::DashState::new(),
            k: kapi::KapiState::new(),
        };
        ISLAND.store(hwnd.0 as isize, Ordering::Relaxed);
        TASKBAR_MSG.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        APP.with(|a| *a.borrow_mut() = Some(app));

        with_app(|a| {
            a.add_tray();
            a.apply_config();
        });
        SetTimer(hwnd, TIMER_SLOW, 1000, None);
        with_app(|a| a.update_ctx());
        // foreground changes, windows that move, minimize or restore: the island looks again at what is under it
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZEEND,
            None,
            Some(on_window_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let hook_move = SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            None,
            Some(on_window_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        for h in [hook, hook_move] {
            if !h.0.is_null() {
                let _ = UnhookWinEvent(h);
            }
        }
        let app = APP.with(|a| a.borrow_mut().take());
        if let Some(mut app) = app {
            app.save_times();
            app.kapi_save();
            app.unregister_hotkey();
            app.kapi_unregister();
            ask::close();
            // without the island the taskbar is the way to start apps again, so it always comes back on quit
            dash::taskbar_autohide(false);
            app.remove_tray();
            app.appbar = None;
            app.frame = None;
            app.surface = None;
            app.fonts = None;
            let _ = DestroyIcon(app.tray_icon);
            drop(app);
        }
        let _ = DestroyWindow(hwnd);
        let _ = DestroyWindow(owner);
        gfx::shutdown(gdip);
        CoUninitialize();
    }
}
