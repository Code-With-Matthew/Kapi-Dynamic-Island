use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, IStream, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Default, PartialEq)]
pub struct MediaInfo {
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    /// Song length in seconds, 0 when the player gives no timeline.
    pub dur: f64,
    /// Position in seconds at the moment `sampled`.
    pub pos: f64,
    pub sampled: Option<Instant>,
    /// Changes every time a new album picture is ready in `MediaHandle::art`; 0 means no picture.
    pub art_id: u32,
    /// Start of the timeline in 100 ns ticks, needed to seek.
    pub start_ticks: i64,
    /// The app that plays it, lower case (for example "chrome.exe" or "spotify.exe").
    pub source: String,
}

impl MediaInfo {
    /// True when a web browser plays it (YouTube, Shorts, TikTok in a tab): titles there change with every scroll.
    pub fn from_browser(&self) -> bool {
        const BROWSERS: [&str; 9] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "browser", "zen"];
        BROWSERS.iter().any(|b| self.source.contains(b))
    }
}

impl MediaInfo {
    /// Position now, moved forward by the time since it was read while the song plays.
    pub fn position(&self) -> f64 {
        let mut p = self.pos;
        if self.playing {
            if let Some(t) = self.sampled {
                p += t.elapsed().as_secs_f64();
            }
        }
        if self.dur > 0.0 {
            p.clamp(0.0, self.dur)
        } else {
            p.max(0.0)
        }
    }

    fn same(&self, b: &MediaInfo) -> bool {
        self.active == b.active
            && self.playing == b.playing
            && self.title == b.title
            && self.artist == b.artist
            && self.art_id == b.art_id
            && (self.dur - b.dur).abs() < 0.5
            && (self.position() - b.pos).abs() < 2.0
    }
}

/// A square album picture, ARGB pixels, top row first.
pub struct Art {
    pub id: u32,
    pub side: i32,
    pub pixels: Vec<u32>,
}

pub enum MediaCmd {
    TogglePlayPause,
    Next,
    Previous,
    /// Jump to this many seconds into the song.
    Seek(f64),
    Quit,
}

pub struct MediaHandle {
    pub info: Arc<Mutex<MediaInfo>>,
    pub art: Arc<Mutex<Option<Art>>>,
    tx: Sender<MediaCmd>,
}

impl MediaHandle {
    pub fn send(&self, cmd: MediaCmd) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for MediaHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(MediaCmd::Quit);
    }
}

/// Side of the stored album picture in pixels. Big enough for 250% display scale.
pub const ART_SIDE: i32 = 128;

pub fn start(hwnd: HWND, msg: u32, want_art: bool) -> MediaHandle {
    let info = Arc::new(Mutex::new(MediaInfo::default()));
    let art = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel();
    let shared = info.clone();
    let shared_art = art.clone();
    let raw = hwnd.0 as isize;
    std::thread::spawn(move || run(raw, msg, shared, shared_art, want_art, rx));
    MediaHandle { info, art, tx }
}

/// Which song the current picture belongs to, and how often we tried to get one.
struct ArtState {
    key: String,
    id: u32,
    tries: u32,
    next_id: u32,
}

fn run(raw: isize, msg: u32, shared: Arc<Mutex<MediaInfo>>, shared_art: Arc<Mutex<Option<Art>>>, want_art: bool, rx: Receiver<MediaCmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut manager: Option<Manager> = None;
    let mut retry_at = Instant::now();
    let mut last = MediaInfo::default();
    let mut art = ArtState { key: String::new(), id: 0, tries: 0, next_id: 1 };
    let mut wait = Duration::from_millis(0);
    loop {
        let mut force = false;
        match rx.recv_timeout(wait) {
            Ok(MediaCmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(cmd) => {
                if let Some(m) = &manager {
                    command(m, cmd);
                }
                std::thread::sleep(Duration::from_millis(300));
                force = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        wait = Duration::from_millis(1000);

        if manager.is_none() && Instant::now() >= retry_at {
            manager = Manager::RequestAsync().and_then(|op| op.get()).ok();
            if manager.is_none() {
                retry_at = Instant::now() + Duration::from_secs(15);
            }
        }

        let mut current = manager.as_ref().and_then(read).unwrap_or_default();
        if want_art && current.active {
            let key = format!("{}\u{1}{}", current.title, current.artist);
            if key != art.key {
                art.key = key;
                art.id = 0;
                art.tries = 0;
            }
            // players often send the picture a moment after the title, so try a few times
            if art.id == 0 && art.tries < 4 {
                art.tries += 1;
                if let Some(pixels) = manager.as_ref().and_then(fetch_art) {
                    art.id = art.next_id;
                    art.next_id = art.next_id.wrapping_add(1).max(1);
                    if let Ok(mut g) = shared_art.lock() {
                        *g = Some(Art { id: art.id, side: ART_SIDE, pixels });
                    }
                }
            }
            current.art_id = art.id;
        } else if !current.active {
            art.key.clear();
            art.id = 0;
        }
        if !current.same(&last) || force {
            if let Ok(mut g) = shared.lock() {
                *g = current.clone();
            }
            last = current;
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), msg, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn read(m: &Manager) -> Option<MediaInfo> {
    let session = m.GetCurrentSession().ok()?;
    let status = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?;
    if status == Status::Closed {
        return None;
    }
    let playing = status == Status::Playing;
    let (dur, pos, start_ticks) = timeline(&session, playing).unwrap_or((0.0, 0.0, 0));
    let (mut title, artist) = match session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
        Ok(p) => (
            p.Title().map(|h| h.to_string()).unwrap_or_default(),
            p.Artist().map(|h| h.to_string()).unwrap_or_default(),
        ),
        Err(_) => (String::new(), String::new()),
    };
    if title.trim().is_empty() {
        if !playing && artist.trim().is_empty() {
            return None;
        }
        title = "Sedang diputar".to_string();
    }
    Some(MediaInfo {
        active: true,
        playing,
        title: title.trim().to_string(),
        artist: artist.trim().to_string(),
        dur,
        pos,
        sampled: Some(Instant::now()),
        art_id: 0,
        start_ticks,
        source: session.SourceAppUserModelId().map(|h| h.to_string().to_lowercase()).unwrap_or_default(),
    })
}

/// Song length and position in seconds. Many browsers give no timeline; then this returns None.
fn timeline(session: &windows::Media::Control::GlobalSystemMediaTransportControlsSession, playing: bool) -> Option<(f64, f64, i64)> {
    let t = session.GetTimelineProperties().ok()?;
    let start = t.StartTime().ok()?.Duration;
    let end = t.EndTime().ok()?.Duration;
    let pos = t.Position().ok()?.Duration;
    if end - start < 5_000_000 {
        return None;
    }
    let mut p = (pos - start) as f64 / 1e7;
    if playing {
        // the position is only as fresh as LastUpdatedTime, so move it on to now
        let updated = t.LastUpdatedTime().ok()?.UniversalTime;
        let now = unsafe { GetSystemTimeAsFileTime() };
        let now = ((now.dwHighDateTime as i64) << 32) | now.dwLowDateTime as i64;
        let gap = (now - updated) as f64 / 1e7;
        if updated > 0 && (0.0..6.0 * 3600.0).contains(&gap) {
            p += gap;
        }
    }
    let dur = (end - start) as f64 / 1e7;
    Some((dur, p.clamp(0.0, dur), start))
}

/// Reads the album picture of the current song and scales it to ART_SIDE x ART_SIDE.
fn fetch_art(m: &Manager) -> Option<Vec<u32>> {
    let session = m.GetCurrentSession().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let istream: IStream = unsafe { CreateStreamOverRandomAccessStream(&stream).ok()? };
    crate::gfx::decode_square(&istream, ART_SIDE)
}

fn command(m: &Manager, cmd: MediaCmd) {
    let Ok(session) = m.GetCurrentSession() else { return };
    let _ = match cmd {
        MediaCmd::TogglePlayPause => session.TryTogglePlayPauseAsync().and_then(|op| op.get()),
        MediaCmd::Next => session.TrySkipNextAsync().and_then(|op| op.get()),
        MediaCmd::Previous => session.TrySkipPreviousAsync().and_then(|op| op.get()),
        MediaCmd::Seek(secs) => {
            let start = session.GetTimelineProperties().and_then(|t| t.StartTime()).map(|t| t.Duration).unwrap_or(0);
            session
                .TryChangePlaybackPositionAsync(start + (secs.max(0.0) * 1e7) as i64)
                .and_then(|op| op.get())
        }
        MediaCmd::Quit => return,
    };
}
