//! Kapi's voice, all on this laptop and free: a recording of your own from the `suara` folder,
//! a Piper voice if you put one in the `piper` folder, or a voice that comes with Windows.
//! Speech is made on its own thread so the island never waits for it.

use crate::config::{VoiceEngine, VoiceGender};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceGender as WinGender, VoiceInformation};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::Audio::{waveOutSetVolume, PlaySoundW, HWAVEOUT, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone)]
pub struct Settings {
    pub engine: VoiceEngine,
    pub name: String,
    pub gender: VoiceGender,
    pub rate: f32,
    pub pitch: f32,
    pub volume: u32,
}

enum Job {
    Speak { text: String, file: Option<PathBuf>, gen: u64, set: Settings },
    List(Sender<Vec<String>>),
}

static GEN: AtomicU64 = AtomicU64::new(0);
/// milliseconds after START when the sound now playing ends
static TALK_UNTIL: AtomicU64 = AtomicU64::new(0);
static START: OnceLock<Instant> = OnceLock::new();
static TX: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
/// the sound PlaySound reads from; replaced only after the old one is stopped
static BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// what was used last time, for "daftar suara"
static USED: Mutex<String> = Mutex::new(String::new());
/// something the main thread should tell the user once (no Indonesian voice, Piper failed)
static NOTE: Mutex<Option<String>> = Mutex::new(None);

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn sender() -> Option<Sender<Job>> {
    let m = TX.get_or_init(|| {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("kapi-suara".into()).spawn(move || run(rx));
        Mutex::new(tx)
    });
    m.lock().ok().map(|t| t.clone())
}

/// Says `text`, or plays `file` (a .wav recording) in its place. Anything still playing stops first.
pub fn say(text: &str, file: Option<PathBuf>, set: &Settings) {
    if text.trim().is_empty() && file.is_none() {
        return;
    }
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(tx) = sender() {
        let _ = tx.send(Job::Speak { text: text.to_string(), file, gen, set: set.clone() });
    }
}

/// Stops Kapi mid-sentence.
/// Stopping the sound device can take a moment on some laptops, so it happens on a helper thread and the
/// island never waits for it (a wait there showed as a pause in the animation).
pub fn stop() {
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    TALK_UNTIL.store(0, Ordering::SeqCst);
    let _ = std::thread::Builder::new().name("kapi-diam".into()).spawn(move || {
        // holding BUF keeps this in order with play(); skip it if Kapi was given something new to say meanwhile
        if let Ok(_buf) = BUF.lock() {
            if GEN.load(Ordering::SeqCst) == gen {
                unsafe {
                    let _ = PlaySoundW(PCWSTR::null(), HMODULE::default(), SND_FLAGS(0));
                }
            }
        }
    });
}

/// True while Kapi's voice is playing (used to move her mouth and keep the bubble up).
pub fn talking() -> bool {
    now_ms() < TALK_UNTIL.load(Ordering::SeqCst)
}

pub fn last_used() -> String {
    USED.lock().map(|u| u.clone()).unwrap_or_default()
}

pub fn take_note() -> Option<String> {
    NOTE.lock().ok().and_then(|mut n| n.take())
}

/// Every voice Kapi could use, Indonesian ones first. Waits at most two seconds.
pub fn list() -> Vec<String> {
    let (tx, rx) = channel();
    if let Some(s) = sender() {
        let _ = s.send(Job::List(tx));
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default()
}

// ---------------------------------------------------------------- recordings

pub fn voice_dir() -> PathBuf {
    crate::exe_path().with_file_name("suara")
}

/// A recording for one kind of line, e.g. suara\pagi\*.wav. Returns the file and, when a .txt of the
/// same name sits beside it, the words to show in the bubble so text and voice match.
pub fn recording(key: &str, r: u32) -> Option<(PathBuf, Option<String>)> {
    if key.is_empty() {
        return None;
    }
    let dir = voice_dir().join(key);
    let mut wavs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")))
        .collect();
    if wavs.is_empty() {
        return None;
    }
    wavs.sort();
    let pick = wavs[r as usize % wavs.len()].clone();
    let words = crate::config::read_text(&pick.with_extension("txt")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    Some((pick, words))
}

/// Makes the `suara` folder with a short how-to, so it is easy to start recording.
pub fn ensure_voice_dir(keys: &[&str]) -> PathBuf {
    let dir = voice_dir();
    let _ = std::fs::create_dir_all(&dir);
    let how = dir.join("cara-pakai.txt");
    if !how.exists() {
        let mut t = String::from(
            "Rekaman suara Kapi buatanmu sendiri\r\n\
             ===================================\r\n\r\n\
             Buat folder di sini dengan nama jenis kalimat, lalu taruh rekaman .wav di dalamnya.\r\n\
             Contoh: suara\\pagi\\1.wav dan suara\\pagi\\2.wav. Kapi memilih salah satu secara acak.\r\n\
             Kalau ada file .txt dengan nama yang sama (suara\\pagi\\1.txt), tulisan di gelembung\r\n\
             memakai isi file itu supaya sama dengan rekamannya.\r\n\r\n\
             Rekam dengan Perekam Suara Windows atau Audacity, lalu simpan atau ekspor sebagai WAV.\r\n\
             Rekaman hanya dari suaramu sendiri, atau dari orang yang sudah setuju suaranya dipakai.\r\n\r\n\
             Nama folder yang dibaca Kapi:\r\n",
        );
        for k in keys {
            t.push_str("  ");
            t.push_str(k);
            t.push_str("\r\n");
        }
        let _ = std::fs::write(&how, t);
    }
    dir
}

// ---------------------------------------------------------------- the worker

fn run(rx: Receiver<Job>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut synth: Option<SpeechSynthesizer> = None;
    let mut told_no_voice = false;
    let mut told_piper = false;
    while let Ok(job) = rx.recv() {
        match job {
            Job::List(back) => {
                let _ = back.send(all_voices());
            }
            Job::Speak { text, file, gen, set } => {
                let mut wav: Option<Vec<u8>> = None;
                let mut used = String::new();
                if let Some(f) = &file {
                    if let Ok(b) = std::fs::read(f) {
                        used = format!("rekaman {}", f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                        wav = Some(b);
                    }
                }
                if wav.is_none() && set.engine != VoiceEngine::Recordings && !text.trim().is_empty() {
                    if matches!(set.engine, VoiceEngine::Auto | VoiceEngine::Piper) {
                        match piper(&text, &set) {
                            Some(Ok((b, model))) => {
                                used = format!("Piper, {model}");
                                wav = Some(b);
                            }
                            Some(Err(e)) => {
                                if !told_piper {
                                    told_piper = true;
                                    set_note(format!("Suara Piper gagal dipakai ({e}). Aku pakai suara Windows dulu."));
                                }
                            }
                            None => {
                                if set.engine == VoiceEngine::Piper && !told_piper {
                                    told_piper = true;
                                    set_note("Folder piper belum berisi piper.exe dan model .onnx. Aku pakai suara Windows dulu.".into());
                                }
                            }
                        }
                    }
                    if wav.is_none() {
                        match windows_voice(&text, &set, &mut synth) {
                            Ok(Some((b, name))) => {
                                used = format!("Windows, {name}");
                                wav = Some(b);
                            }
                            Ok(None) => {
                                if !told_no_voice {
                                    told_no_voice = true;
                                    set_note(
                                        "Windows di laptop ini belum punya suara bahasa Indonesia, jadi aku cuma menulis. \
                                         Tambahkan lewat Pengaturan, Waktu & bahasa, Ucapan, Tambahkan suara, Bahasa Indonesia."
                                            .into(),
                                    );
                                }
                            }
                            Err(_) => {
                                synth = None;
                            }
                        }
                    }
                }
                // something newer came in, or the bubble was closed, while this was being made
                if GEN.load(Ordering::SeqCst) != gen {
                    continue;
                }
                if let Some(b) = wav {
                    if !used.is_empty() {
                        if let Ok(mut u) = USED.lock() {
                            *u = used;
                        }
                    }
                    play(b, set.volume);
                }
            }
        }
    }
}

fn set_note(t: String) {
    if let Ok(mut n) = NOTE.lock() {
        *n = Some(t);
    }
}

fn play(bytes: Vec<u8>, volume: u32) {
    let secs = wav_seconds(&bytes).unwrap_or(3.0);
    let Ok(mut buf) = BUF.lock() else { return };
    unsafe {
        // stop the old sound before its memory is replaced
        let _ = PlaySoundW(PCWSTR::null(), HMODULE::default(), SND_FLAGS(0));
        let v = (volume.min(100) * 0xFFFF / 100) & 0xFFFF;
        let _ = waveOutSetVolume(HWAVEOUT::default(), v | (v << 16));
    }
    *buf = bytes;
    let ok = unsafe { PlaySoundW(PCWSTR(buf.as_ptr() as *const u16), HMODULE::default(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT).as_bool() };
    if ok {
        TALK_UNTIL.store(now_ms() + (secs * 1000.0) as u64 + 150, Ordering::SeqCst);
    }
}

/// How long a WAV file plays, from its header.
pub fn wav_seconds(b: &[u8]) -> Option<f32> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut i = 12;
    let mut rate = 0u32;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if id == b"fmt " && i + 16 <= b.len() {
            rate = u32::from_le_bytes([b[i + 16], b[i + 17], b[i + 18], b[i + 19]]);
        } else if id == b"data" {
            let len = if len == 0 || len == usize::MAX || i + 8 + len > b.len() { b.len() - i - 8 } else { len };
            return (rate > 0).then(|| len as f32 / rate as f32);
        }
        i += 8 + len + (len & 1);
    }
    None
}

// ---------------------------------------------------------------- Windows voices

struct Found {
    name: String,
    lang: String,
    female: bool,
    info: VoiceInformation,
}

fn voices() -> windows::core::Result<Vec<Found>> {
    let all = SpeechSynthesizer::AllVoices()?;
    let mut out = Vec::new();
    for v in all {
        let name = v.DisplayName().map(|s| s.to_string()).unwrap_or_default();
        let lang = v.Language().map(|s| s.to_string()).unwrap_or_default();
        let female = v.Gender().map(|g| g == WinGender::Female).unwrap_or(false);
        out.push(Found { name, lang, female, info: v });
    }
    Ok(out)
}

/// Picks the voice: the one named in the settings, else an Indonesian one (the asked-for gender first).
fn pick<'a>(all: &'a [Found], set: &Settings) -> Option<&'a Found> {
    let name = set.name.trim().to_lowercase();
    if !name.is_empty() {
        if let Some(v) = all.iter().find(|v| v.name.to_lowercase().contains(&name)) {
            return Some(v);
        }
    }
    let id: Vec<&Found> = all.iter().filter(|v| v.lang.to_lowercase().starts_with("id")).collect();
    let want = |v: &&Found| match set.gender {
        VoiceGender::Female => v.female,
        VoiceGender::Male => !v.female,
        VoiceGender::Any => true,
    };
    id.iter().copied().find(|v| want(v)).or_else(|| id.first().copied())
}

fn windows_voice(text: &str, set: &Settings, synth: &mut Option<SpeechSynthesizer>) -> windows::core::Result<Option<(Vec<u8>, String)>> {
    let all = voices()?;
    let Some(v) = pick(&all, set) else { return Ok(None) };
    let s = match synth {
        Some(s) => s.clone(),
        None => {
            let s = SpeechSynthesizer::new()?;
            *synth = Some(s.clone());
            s
        }
    };
    s.SetVoice(&v.info)?;
    if let Ok(o) = s.Options() {
        let _ = o.SetSpeakingRate(set.rate.clamp(0.5, 3.0) as f64);
        let _ = o.SetAudioPitch(set.pitch.clamp(0.0, 2.0) as f64);
        let _ = o.SetAudioVolume(1.0);
    }
    let stream = s.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.get()?;
    let size = stream.Size()? as u32;
    let input = stream.GetInputStreamAt(0)?;
    let reader = DataReader::CreateDataReader(&input)?;
    reader.LoadAsync(size)?.get()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;
    Ok(Some((buf, v.name.clone())))
}

fn all_voices() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(mut all) = voices() {
        all.sort_by_key(|v| (!v.lang.to_lowercase().starts_with("id"), v.name.clone()));
        for v in all {
            out.push(format!("Windows: {} ({}, {})", v.name, v.lang, if v.female { "perempuan" } else { "laki-laki" }));
        }
    }
    for m in piper_models() {
        out.push(format!("Piper: {}", m.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()));
    }
    out
}

// ---------------------------------------------------------------- Piper

fn piper_dir() -> PathBuf {
    crate::exe_path().with_file_name("piper")
}

fn piper_models() -> Vec<PathBuf> {
    let mut m: Vec<PathBuf> = std::fs::read_dir(piper_dir())
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("onnx"))).collect())
        .unwrap_or_default();
    m.sort();
    m
}

/// None when Piper is not there; Some(Err) when it is there but did not work.
fn piper(text: &str, set: &Settings) -> Option<Result<(Vec<u8>, String), String>> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let dir = piper_dir();
    let exe = dir.join("piper.exe");
    let models = piper_models();
    if !exe.exists() || models.is_empty() {
        return None;
    }
    let name = set.name.trim().to_lowercase();
    let model = models
        .iter()
        .find(|m| !name.is_empty() && m.to_string_lossy().to_lowercase().contains(&name))
        .or_else(|| models.iter().find(|m| m.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("id"))))
        .unwrap_or(&models[0])
        .clone();
    let out = std::env::temp_dir().join("kapi-suara.wav");
    let _ = std::fs::remove_file(&out);
    let length = format!("{:.2}", 1.0 / set.rate.clamp(0.5, 3.0));
    let child = Command::new(&exe)
        .current_dir(&dir)
        .arg("--model")
        .arg(&model)
        .arg("--output_file")
        .arg(&out)
        .arg("--length_scale")
        .arg(&length)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return Some(Err(e.to_string())),
    };
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(text.replace('\n', " ").as_bytes());
        let _ = si.write_all(b"\n");
    }
    // a sentence takes a second or two; give up after 20
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                return Some(Err("terlalu lama".into()));
            }
        }
    }
    let stem = model.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match std::fs::read(&out) {
        Ok(b) if wav_seconds(&b).is_some() => Some(Ok((b, stem))),
        _ => Some(Err("tidak menghasilkan suara".into())),
    }
}
