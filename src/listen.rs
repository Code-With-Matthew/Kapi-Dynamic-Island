//! Kapi's ears: listens to the microphone for "hai Kapi" and the command after it, all on this laptop.
//! Speech is written down by Whisper (whisper.cpp), a free program that runs offline; it is not part of
//! this program and goes in the `whisper` folder next to it, with one model file (for example ggml-base.bin).
//!
//! The microphone is only opened when the settings say so ("dengar = selalu"), or for a few seconds after
//! the listen key. A small loudness check finds where someone speaks; only those pieces are sent to Whisper,
//! so a quiet room costs almost nothing. Nothing leaves the laptop, and the recording is deleted right after.

use crate::brain;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// What the ears picked up, waiting for the main thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// "hai Kapi ..." with what came after the name (may be empty)
    Wake(String),
    /// a line said while Kapi was waiting for a command (after the key, or after she asked something)
    Line(String),
    /// Kapi was waiting, but nothing understandable was said; the reason, for the bubble
    Nothing(String),
    /// Whisper started writing down what was said
    Writing,
    /// a problem to tell about (no microphone, Whisper missing)
    Problem(String),
}

struct Ctl {
    always: bool,
    paused: bool,
    lang: String,
    armed_until: Option<Instant>,
    heard: Vec<Heard>,
    hwnd: isize,
    msg: u32,
    started: bool,
}

fn ctl() -> &'static Mutex<Ctl> {
    static C: OnceLock<Mutex<Ctl>> = OnceLock::new();
    C.get_or_init(|| {
        Mutex::new(Ctl { always: false, paused: false, lang: "id".into(), armed_until: None, heard: Vec::new(), hwnd: 0, msg: 0, started: false })
    })
}

fn lock() -> std::sync::MutexGuard<'static, Ctl> {
    ctl().lock().unwrap_or_else(|e| e.into_inner())
}

static MIC_OPEN: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static THREAD: OnceLock<std::thread::Thread> = OnceLock::new();
/// when Kapi last spoke out loud (ms since start), so her own voice is not taken for a command
static QUIET_UNTIL: AtomicU64 = AtomicU64::new(0);

fn start_time() -> Instant {
    static T: OnceLock<Instant> = OnceLock::new();
    *T.get_or_init(Instant::now)
}

fn now_ms() -> u64 {
    start_time().elapsed().as_millis() as u64
}

fn wake_thread() {
    if let Some(t) = THREAD.get() {
        t.unpark();
    }
}

/// Starts the listening thread (once). It sleeps without touching the microphone until it is needed.
pub fn start(hwnd: HWND, msg: u32) {
    {
        let mut c = lock();
        c.hwnd = hwnd.0 as isize;
        c.msg = msg;
        if c.started {
            return;
        }
        c.started = true;
    }
    let _ = start_time();
    if let Ok(h) = std::thread::Builder::new().name("kapi-dengar".into()).spawn(run) {
        let _ = THREAD.set(h.thread().clone());
    }
}

/// "dengar = selalu": wait for "hai Kapi" all the time. Language is Whisper's code ("id").
pub fn configure(always: bool, lang: &str) {
    {
        let mut c = lock();
        c.always = always;
        c.lang = lang.to_string();
    }
    wake_thread();
}

/// Stops waiting for "hai Kapi" for a while (game mode); the listen key still works.
pub fn pause(on: bool) {
    let changed = {
        let mut c = lock();
        let ch = c.paused != on;
        c.paused = on;
        ch
    };
    if changed {
        wake_thread();
    }
}

/// Listens for one command, without "hai Kapi", for the next few seconds.
pub fn arm(secs: u64) {
    lock().armed_until = Some(Instant::now() + Duration::from_secs(secs));
    wake_thread();
}

pub fn disarm() {
    lock().armed_until = None;
}

#[allow(dead_code)]
pub fn armed() -> bool {
    lock().armed_until.is_some_and(|t| Instant::now() < t)
}

/// The microphone is open right now (for a small sign on the island).
pub fn mic_open() -> bool {
    MIC_OPEN.load(Ordering::Relaxed)
}

/// Whisper is writing down what was said.
pub fn busy() -> bool {
    BUSY.load(Ordering::Relaxed)
}

/// Kapi is about to talk for about this long: do not listen meanwhile.
pub fn hush(ms: u64) {
    let until = now_ms() + ms;
    QUIET_UNTIL.fetch_max(until, Ordering::Relaxed);
}

pub fn take() -> Vec<Heard> {
    std::mem::take(&mut lock().heard)
}

fn post(h: Heard) {
    let (hwnd, msg) = {
        let mut c = lock();
        c.heard.push(h);
        (c.hwnd, c.msg)
    };
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(HWND(hwnd as *mut _), msg, WPARAM(0), LPARAM(0));
        }
    }
}

// ---------------------------------------------------------------- the log

/// `dengar.log` next to the program: what the ears did, so a problem can be seen and sent.
/// What was said is only written when Kapi was called or waiting; other talk in the room is not.
pub fn log_path() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("dengar.log"))).unwrap_or_else(|| PathBuf::from("dengar.log"))
}

pub fn log(line: &str) {
    use std::io::Write;
    let path = log_path();
    // kept small: past 256 KB it starts over
    let fresh = std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false);
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true);
    if fresh {
        opts.write(true).truncate(true);
    } else {
        opts.append(true);
    }
    if let Ok(mut f) = opts.open(&path) {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let _ = write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}\r\n",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, line.replace('\n', " | ").replace('\r', "")
        );
    }
}

// ---------------------------------------------------------------- finding Whisper

pub fn whisper_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("whisper"))).unwrap_or_else(|| PathBuf::from("whisper"))
}

/// The Whisper program and model, or a sentence saying what is missing.
pub fn whisper() -> Result<(PathBuf, PathBuf), String> {
    let dir = whisper_dir();
    if !dir.is_dir() {
        return Err(format!("Folder whisper belum ada. Buat folder {} lalu isi dengan program Whisper dan satu model.", dir.display()));
    }
    let mut exes = Vec::new();
    let mut models = Vec::new();
    collect(&dir, 0, &mut exes, &mut models);
    // newer releases keep a small main.exe that only says "use whisper-cli.exe"; those are left out
    let real = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len() >= 100 * 1024).unwrap_or(false);
    let named = |name: &str| exes.iter().filter(|p| p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))).cloned().collect::<Vec<_>>();
    let exe = ["whisper-cli.exe", "whisper.exe", "main.exe"].iter().find_map(|name| named(name).into_iter().find(real));
    let Some(exe) = exe else {
        return Err(if named("main.exe").is_empty() {
            "Program whisper-cli.exe belum ada di folder whisper.".into()
        } else {
            "Di folder whisper hanya ada main.exe yang kecil, yaitu pengalih ke whisper-cli.exe. Ambil whisper-cli.exe dari zip Whisper yang sama dan taruh di folder yang sama.".into()
        });
    };
    // a model that knows Indonesian: base or small; the ".en" models only know English
    let score = |p: &PathBuf| {
        let n = p.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
        let lang = if n.contains(".en.") { 50 } else { 0 };
        let size = if n.contains("base") {
            0
        } else if n.contains("small") {
            1
        } else if n.contains("tiny") {
            2
        } else if n.contains("medium") {
            3
        } else {
            4
        };
        lang + size
    };
    models.sort_by_key(score);
    let Some(model) = models.into_iter().next() else {
        return Err("Model Whisper belum ada. Taruh satu file model, misalnya ggml-base.bin, di folder whisper.".into());
    };
    Ok((exe, model))
}

fn collect(dir: &Path, depth: u32, exes: &mut Vec<PathBuf>, models: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 2 {
                collect(&p, depth + 1, exes, models);
            }
            continue;
        }
        let n = p.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
        if n.ends_with(".exe") {
            exes.push(p);
        } else if n.starts_with("ggml") && n.ends_with(".bin") && !n.contains("silero") && !n.contains("vad") {
            models.push(p);
        }
    }
}

// ---------------------------------------------------------------- the microphone

const RATE: u32 = 16_000;
/// one block of sound: 30 ms
const BLOCK: usize = 480;
const BLOCKS: usize = 10;

struct Mic {
    h: HWAVEIN,
    bufs: Vec<Box<[i16; BLOCK]>>,
    hdrs: Vec<Box<WAVEHDR>>,
    next: usize,
}

impl Mic {
    fn open() -> Option<Mic> {
        unsafe {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut h = HWAVEIN::default();
            if waveInOpen(Some(&mut h), WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) != 0 {
                return None;
            }
            let mut m = Mic { h, bufs: Vec::new(), hdrs: Vec::new(), next: 0 };
            for _ in 0..BLOCKS {
                let mut b = Box::new([0i16; BLOCK]);
                let mut hdr = Box::new(WAVEHDR {
                    lpData: windows::core::PSTR(b.as_mut_ptr() as *mut u8),
                    dwBufferLength: (BLOCK * 2) as u32,
                    ..Default::default()
                });
                waveInPrepareHeader(h, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32);
                waveInAddBuffer(h, &mut *hdr, std::mem::size_of::<WAVEHDR>() as u32);
                m.bufs.push(b);
                m.hdrs.push(hdr);
            }
            if waveInStart(h) != 0 {
                drop(m);
                return None;
            }
            MIC_OPEN.store(true, Ordering::Relaxed);
            Some(m)
        }
    }

    /// Hands every finished block to `f`, oldest first, and gives the block back to the driver.
    /// Blocks finish in the order they were queued, so the walk starts at the oldest one.
    fn drain(&mut self, mut f: impl FnMut(&[i16])) {
        for _ in 0..self.hdrs.len() {
            let i = self.next;
            if self.hdrs[i].dwFlags & WHDR_DONE == 0 {
                break;
            }
            let n = (self.hdrs[i].dwBytesRecorded as usize / 2).min(BLOCK);
            f(&self.bufs[i][..n]);
            unsafe {
                self.hdrs[i].dwFlags &= !WHDR_DONE;
                self.hdrs[i].dwBytesRecorded = 0;
                waveInAddBuffer(self.h, &mut *self.hdrs[i], std::mem::size_of::<WAVEHDR>() as u32);
            }
            self.next = (i + 1) % self.hdrs.len();
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        unsafe {
            let _ = waveInStop(self.h);
            let _ = waveInReset(self.h);
            for hdr in self.hdrs.iter_mut() {
                waveInUnprepareHeader(self.h, &mut **hdr, std::mem::size_of::<WAVEHDR>() as u32);
            }
            let _ = waveInClose(self.h);
        }
        MIC_OPEN.store(false, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------- finding speech in the sound

/// Splits the sound into pieces of speech by loudness, with a floor that follows the room's noise.
pub struct Cutter {
    floor: f32,
    pre: std::collections::VecDeque<Vec<i16>>,
    cur: Vec<i16>,
    talking: bool,
    loud_blocks: u32,
    quiet_blocks: u32,
    run: u32,
    /// while a command is awaited, quieter speech counts too
    pub sensitive: bool,
    /// loudness of the last block (0 to 32767), for the log
    pub last_rms: f32,
}

impl Cutter {
    pub fn new() -> Cutter {
        Cutter { floor: 250.0, pre: Default::default(), cur: Vec::new(), talking: false, loud_blocks: 0, quiet_blocks: 0, run: 0, sensitive: false, last_rms: 0.0 }
    }

    pub fn reset(&mut self) {
        self.pre.clear();
        self.cur.clear();
        self.talking = false;
        self.loud_blocks = 0;
        self.quiet_blocks = 0;
        self.run = 0;
    }

    /// Feeds one block; returns a finished piece of speech when one ends.
    pub fn feed(&mut self, block: &[i16]) -> Option<Vec<i16>> {
        if block.is_empty() {
            return None;
        }
        let rms = (block.iter().map(|&s| (s as f32) * (s as f32)).sum::<f32>() / block.len() as f32).sqrt();
        self.last_rms = rms;
        let loud = if self.sensitive { rms > (self.floor * 2.2).max(110.0) } else { rms > (self.floor * 3.0).max(250.0) };
        // the floor sinks fast to quiet and rises slowly with steady noise (a fan, an air conditioner)
        if !loud {
            self.floor = if rms < self.floor { self.floor * 0.9 + rms * 0.1 } else { self.floor * 0.98 + rms * 0.02 };
        } else {
            self.floor = self.floor * 0.999 + rms * 0.001;
        }
        self.floor = self.floor.clamp(30.0, 4000.0);
        if !self.talking {
            self.pre.push_back(block.to_vec());
            while self.pre.len() > 10 {
                self.pre.pop_front();
            }
            self.run = if loud { self.run + 1 } else { 0 };
            if self.run >= 3 {
                self.talking = true;
                self.cur = self.pre.drain(..).flatten().collect();
                self.loud_blocks = self.run;
                self.quiet_blocks = 0;
            }
            return None;
        }
        self.cur.extend_from_slice(block);
        if loud {
            self.loud_blocks += 1;
            self.quiet_blocks = 0;
        } else {
            self.quiet_blocks += 1;
        }
        // speech ends after 0.75 s of quiet, or at 10 s
        let too_long = self.cur.len() >= RATE as usize * 10;
        if self.quiet_blocks >= 25 || too_long {
            let piece = std::mem::take(&mut self.cur);
            let enough = self.loud_blocks >= if self.sensitive { 5 } else { 8 };
            self.reset();
            return if enough { Some(piece) } else { None };
        }
        None
    }
}

impl Cutter {
    /// The speech heard so far, when it has to end now (the wait ran out mid-sentence).
    pub fn flush(&mut self) -> Option<Vec<i16>> {
        let piece = if self.talking && self.loud_blocks >= 3 { Some(std::mem::take(&mut self.cur)) } else { None };
        self.reset();
        piece
    }
}

/// Loudness of a piece: (average, loudest 30 ms block), both 0 to 32767.
fn levels(samples: &[i16]) -> (f32, f32) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let mut peak = 0.0f32;
    let mut sum = 0.0f64;
    for b in samples.chunks(BLOCK) {
        let e = b.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>();
        sum += e;
        peak = peak.max(((e / b.len() as f64).sqrt()) as f32);
    }
    (((sum / samples.len() as f64).sqrt()) as f32, peak)
}

/// Makes quiet speech louder before Whisper reads it (at most 12 times), so a soft laptop microphone still works.
fn boost(samples: &mut [i16]) {
    let top = samples.iter().map(|&x| (x as i32).unsigned_abs()).max().unwrap_or(0);
    if top == 0 {
        return;
    }
    let gain = (26000.0 / top as f32).clamp(1.0, 12.0);
    if gain > 1.05 {
        for x in samples.iter_mut() {
            *x = ((*x as f32) * gain).clamp(-32768.0, 32767.0) as i16;
        }
    }
}

/// Loudness as a rough percent for people (30 ms RMS; ordinary speech near the laptop is about 5 to 30).
fn pct(rms: f32) -> u32 {
    (rms / 32767.0 * 100.0).round() as u32
}

// ---------------------------------------------------------------- writing it down

fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// Takes Whisper's printed lines and keeps the words: no timestamps, no [BLANK_AUDIO] or (musik).
pub fn clean_transcript(out: &str) -> String {
    let mut words = Vec::new();
    for line in out.lines() {
        let mut l = line.trim();
        // "[00:00:00.000 --> 00:00:02.000]   text" when timestamps were left on
        if l.starts_with('[') {
            if let Some(i) = l.find(']') {
                let inside = &l[1..i];
                if inside.contains("-->") {
                    l = l[i + 1..].trim();
                }
            }
        }
        let mut s = String::new();
        let mut depth = 0;
        for c in l.chars() {
            match c {
                '[' | '(' | '*' if depth == 0 => depth = 1,
                ']' | ')' | '*' if depth == 1 => depth = 0,
                _ if depth == 0 => s.push(c),
                _ => {}
            }
        }
        let s = s.trim();
        if !s.is_empty() {
            words.push(s.to_string());
        }
    }
    words.join(" ")
}

fn transcribe(samples: &[i16], lang: &str) -> Result<String, String> {
    let (exe, model) = whisper()?;
    let mut samples = samples.to_vec();
    boost(&mut samples);
    let wav = std::env::temp_dir().join(format!("kapi-dengar-{}.wav", std::process::id()));
    std::fs::write(&wav, wav_bytes(&samples)).map_err(|_| "Rekaman sementara tidak bisa disimpan.".to_string())?;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 4);
    let mut cmd = Command::new(&exe);
    cmd.arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&wav)
        .arg("-l")
        .arg(lang)
        .args(["-nt", "-np", "-bs", "1", "-bo", "1", "-t"])
        .arg(threads.to_string())
        // the name, written once, helps Whisper spell it the same way every time
        .args(["--prompt", "Hai Kapi."])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    log(&format!(
        "whisper: {} -m {} -l {lang} -t {threads}, rekaman {:.1} detik",
        exe.display(),
        model.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        samples.len() as f32 / RATE as f32
    ));
    let t0 = Instant::now();
    let result = (|| {
        let mut child = cmd.spawn().map_err(|e| {
            log(&format!("whisper tidak bisa dijalankan: {e}"));
            "Program Whisper tidak bisa dijalankan. Lihat dengar.log.".to_string()
        })?;
        let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
            std::thread::spawn(move || {
                let mut b = Vec::new();
                if let Some(mut o) = pipe {
                    let _ = o.read_to_end(&mut b);
                }
                String::from_utf8_lossy(&b).into_owned()
            })
        };
        let out = read(child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>));
        let err = read(child.stderr.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>));
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st.code(),
                Ok(None) if t0.elapsed() > Duration::from_secs(30) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    log("whisper lebih dari 30 detik, dihentikan");
                    return Err("Whisper terlalu lama. Coba model yang lebih kecil, misalnya ggml-base.bin.".to_string());
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => break None,
            }
        };
        let out = out.join().unwrap_or_default();
        let err = err.join().unwrap_or_default();
        let tail: Vec<&str> = err.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let tail = tail[tail.len().saturating_sub(6)..].join(" | ");
        log(&format!(
            "whisper selesai {:.1} detik, kode {}, keluaran: \"{}\"",
            t0.elapsed().as_secs_f32(),
            status.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            out.trim().chars().take(300).collect::<String>()
        ));
        if !tail.is_empty() {
            log(&format!("whisper pesan: {}", tail.chars().take(600).collect::<String>()));
        }
        if status.is_some_and(|c| c != 0) {
            let deprecated = err.to_lowercase().contains("deprecated");
            return Err(if deprecated {
                "Program Whisper yang terpilih hanya pengalih. Taruh whisper-cli.exe di folder whisper.".to_string()
            } else {
                format!("Whisper gagal (kode {}). Lihat dengar.log di folder program.", status.unwrap_or(-1))
            });
        }
        Ok(clean_transcript(&out))
    })();
    let _ = std::fs::remove_file(&wav);
    result
}

// ---------------------------------------------------------------- the thread

/// One wait for a command (after the key, or after "hai Kapi" alone, or after Kapi asked something).
struct Session {
    until: Instant,
    /// everything heard during the wait, in case the speech was too soft for the cutter
    rec: Vec<i16>,
    loudest: f32,
}

fn end_session(s: &Session) {
    let mut c = lock();
    if c.armed_until.is_some_and(|t| t <= s.until) {
        c.armed_until = None;
    }
}

fn mic_names() -> String {
    unsafe {
        let n = waveInGetNumDevs();
        let mut names = Vec::new();
        for i in 0..n {
            let mut caps = WAVEINCAPSW::default();
            if waveInGetDevCapsW(i as usize, &mut caps, std::mem::size_of::<WAVEINCAPSW>() as u32) == 0 {
                let name = caps.szPname;
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                names.push(String::from_utf16_lossy(&name[..len]));
            }
        }
        if names.is_empty() {
            "tidak ada mikrofon".into()
        } else {
            names.join(", ")
        }
    }
}

/// Writes down a piece said while Kapi waited, and tells the main thread what it was.
fn finish_session(s: Session, piece: Vec<i16>, lang: &str) {
    let (avg, peak) = levels(&piece);
    log(&format!("potongan ucapan {:.1} detik, rata-rata {}%, paling keras {}%", piece.len() as f32 / RATE as f32, pct(avg), pct(peak)));
    end_session(&s);
    post(Heard::Writing);
    BUSY.store(true, Ordering::Relaxed);
    let text = transcribe(&piece, lang);
    BUSY.store(false, Ordering::Relaxed);
    match text {
        Ok(t) => {
            let line = brain::normalize_spoken(&t);
            log(&format!("terdengar: \"{line}\""));
            if let Some(rest) = brain::split_wake(&line) {
                post(Heard::Wake(rest));
            } else if brain::is_noise_phrase(&line) {
                post(Heard::Nothing(if line.is_empty() {
                    "Whisper tidak menulis apa pun dari suaramu.".into()
                } else {
                    format!("Yang terdengar cuma \"{line}\".")
                }));
            } else {
                post(Heard::Line(line));
            }
        }
        Err(e) => post(Heard::Problem(e)),
    }
}

fn run() {
    let mut mic: Option<Mic> = None;
    let mut cut = Cutter::new();
    let mut told_no_mic = false;
    let mut told_whisper = false;
    let mut session: Option<Session> = None;
    log("pendengar Kapi mulai");
    loop {
        let (always, paused, lang, armed_until) = {
            let c = lock();
            (c.always, c.paused, c.lang.clone(), c.armed_until)
        };
        let now = Instant::now();
        match (armed_until, session.as_mut()) {
            (Some(t), None) if now < t => {
                cut.reset();
                session = Some(Session { until: t, rec: Vec::new(), loudest: 0.0 });
                log("menunggu perintah");
            }
            (Some(t), None) if now >= t => {
                lock().armed_until = None;
            }
            (Some(t), Some(s)) => s.until = s.until.max(t),
            (None, Some(_)) => {
                session = None;
                cut.reset();
                log("berhenti menunggu");
            }
            _ => {}
        }
        let want = session.is_some() || (always && !paused);
        if !want {
            if mic.take().is_some() {
                cut.reset();
                log("mikrofon ditutup");
            }
            std::thread::park_timeout(Duration::from_millis(500));
            continue;
        }
        if mic.is_none() {
            // Whisper is checked before the microphone opens: no point listening without it
            if let Err(e) = whisper() {
                log(&format!("Whisper belum siap: {e}"));
                if !told_whisper || session.is_some() {
                    post(Heard::Problem(e));
                }
                told_whisper = true;
                if let Some(s) = session.take() {
                    end_session(&s);
                }
                std::thread::park_timeout(Duration::from_secs(20));
                continue;
            }
            told_whisper = false;
            mic = Mic::open();
            if mic.is_none() {
                log(&format!("mikrofon tidak bisa dibuka; perangkat: {}", mic_names()));
                if !told_no_mic || session.is_some() {
                    post(Heard::Problem("Mikrofon tidak bisa dibuka. Cek apakah ada mikrofon, dan di Pengaturan Windows, Privasi, Mikrofon, izinkan aplikasi desktop memakai mikrofon.".into()));
                }
                told_no_mic = true;
                if let Some(s) = session.take() {
                    end_session(&s);
                }
                std::thread::park_timeout(Duration::from_secs(20));
                continue;
            }
            if let Ok((exe, model)) = whisper() {
                log(&format!("mikrofon dibuka; perangkat: {}; whisper: {}; model: {}", mic_names(), exe.display(), model.display()));
            }
            told_no_mic = false;
            cut.reset();
        }
        std::thread::sleep(Duration::from_millis(40));
        // while Kapi talks, her own voice is thrown away
        let hushed = crate::voice::talking() || now_ms() < QUIET_UNTIL.load(Ordering::Relaxed);
        cut.sensitive = session.is_some();
        let mut pieces = Vec::new();
        if let Some(m) = mic.as_mut() {
            m.drain(|b| {
                if hushed {
                    return;
                }
                if let Some(s) = session.as_mut() {
                    if s.rec.len() < RATE as usize * 20 {
                        s.rec.extend_from_slice(b);
                    }
                }
                if let Some(p) = cut.feed(b) {
                    pieces.push(p);
                }
                if let Some(s) = session.as_mut() {
                    s.loudest = s.loudest.max(cut.last_rms);
                }
            });
        }
        if hushed {
            cut.reset();
            QUIET_UNTIL.fetch_max(now_ms() + if crate::voice::talking() { 350 } else { 0 }, Ordering::Relaxed);
            continue;
        }
        // the wait ran out: use what was heard, even if it was soft or still going
        if let Some(s) = session.as_ref() {
            let late = Instant::now() >= s.until;
            let still_talking = cut.talking && Instant::now() < s.until + Duration::from_secs(4);
            if late && pieces.is_empty() && !still_talking {
                let s = session.take().unwrap();
                if let Some(p) = cut.flush() {
                    finish_session(s, p, &lang);
                } else if s.loudest >= 90.0 && s.rec.len() >= RATE as usize / 2 {
                    log(&format!("tidak ada potongan ucapan yang jelas (paling keras {}%), seluruh rekaman dikirim ke Whisper", pct(s.loudest)));
                    let rec = s.rec.clone();
                    finish_session(s, rec, &lang);
                } else {
                    log(&format!("waktu habis, mikrofon hampir sunyi (paling keras {}%)", pct(s.loudest)));
                    end_session(&s);
                    post(Heard::Nothing(format!(
                        "Mikrofon hampir tidak menangkap suara (paling keras {}%). Cek mikrofon yang dipilih Windows, atau bicara lebih dekat.",
                        pct(s.loudest)
                    )));
                }
                if let Some(m) = mic.as_mut() {
                    m.drain(|_| {});
                }
                cut.reset();
                continue;
            }
        }
        let had = !pieces.is_empty();
        for piece in pieces {
            if let Some(s) = session.take() {
                finish_session(s, piece, &lang);
            } else {
                // a wake word is short; long talk in the room is not sent to Whisper
                if piece.len() > RATE as usize * 7 {
                    log(&format!("potongan {:.1} detik dilewati (terlalu panjang untuk \"hai Kapi\")", piece.len() as f32 / RATE as f32));
                    continue;
                }
                BUSY.store(true, Ordering::Relaxed);
                let text = transcribe(&piece, &lang);
                BUSY.store(false, Ordering::Relaxed);
                match text {
                    Ok(t) => {
                        let line = brain::normalize_spoken(&t);
                        if let Some(rest) = brain::split_wake(&line) {
                            log(&format!("kata panggil terdengar: \"{line}\""));
                            post(Heard::Wake(rest));
                        } else {
                            // other talk in the room: only its first words, to see how Whisper writes "hai Kapi"
                            let start: Vec<&str> = line.split_whitespace().take(3).collect();
                            log(&format!("tanpa kata panggil, awalnya: \"{}\"", start.join(" ")));
                        }
                    }
                    Err(e) => post(Heard::Problem(e)),
                }
            }
            break;
        }
        if had {
            // sound that arrived while Whisper worked is old now
            if let Some(m) = mic.as_mut() {
                m.drain(|_| {});
            }
            cut.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_whisper_output() {
        assert_eq!(clean_transcript(" Hai Kapi, jam berapa sekarang?\n"), "Hai Kapi, jam berapa sekarang?");
        assert_eq!(clean_transcript("[00:00:00.000 --> 00:00:02.000]   Hai Kapi.\n"), "Hai Kapi.");
        assert_eq!(clean_transcript(" [BLANK_AUDIO]\n"), "");
        assert_eq!(clean_transcript(" (musik) Hai Kapi\n"), "Hai Kapi");
    }

    #[test]
    fn finds_speech() {
        let mut c = Cutter::new();
        let quiet = [0i16; BLOCK];
        let loud: Vec<i16> = (0..BLOCK).map(|i| if i % 2 == 0 { 3000 } else { -3000 }).collect();
        for _ in 0..20 {
            assert!(c.feed(&quiet).is_none());
        }
        for _ in 0..20 {
            assert!(c.feed(&loud).is_none());
        }
        let mut got = None;
        for _ in 0..30 {
            if let Some(p) = c.feed(&quiet) {
                got = Some(p);
            }
        }
        let p = got.expect("a piece of speech");
        // the loud part, the 0.3 s before it and the quiet tail
        assert!(p.len() >= 20 * BLOCK);
        // a short click is not speech
        for _ in 0..4 {
            c.feed(&loud);
        }
        for _ in 0..30 {
            assert!(c.feed(&quiet).is_none());
        }
    }

    #[test]
    fn soft_speech_while_waiting() {
        let soft: Vec<i16> = (0..BLOCK).map(|i| if i % 2 == 0 { 180 } else { -180 }).collect();
        let quiet = [3i16; BLOCK];
        // not taken as speech while only "hai Kapi" is awaited
        let mut c = Cutter::new();
        for _ in 0..30 {
            c.feed(&quiet);
        }
        for _ in 0..20 {
            c.feed(&soft);
        }
        assert!(!c.talking);
        // taken while a command is awaited
        let mut c = Cutter::new();
        c.sensitive = true;
        for _ in 0..30 {
            c.feed(&quiet);
        }
        for _ in 0..20 {
            c.feed(&soft);
        }
        assert!(c.talking);
        assert!(c.flush().is_some());
        assert!(!c.talking);
    }

    #[test]
    fn boosts_soft_sound() {
        let mut s = vec![100i16, -200, 50];
        boost(&mut s);
        assert_eq!(s, vec![1200, -2400, 600]);
        let mut loud = vec![30000i16, -30000];
        boost(&mut loud);
        assert_eq!(loud, vec![30000, -30000]);
        let (avg, peak) = levels(&[1000i16; BLOCK * 2]);
        assert!((avg - 1000.0).abs() < 1.0 && (peak - 1000.0).abs() < 1.0);
    }

    #[test]
    fn wav_header() {
        let b = wav_bytes(&[1, 2, 3]);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(b.len(), 44 + 6);
        assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), 16_000);
    }
}
