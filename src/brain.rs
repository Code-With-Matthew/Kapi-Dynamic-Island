//! Kapi's brain: plain rules written ahead of time. No internet, no AI service, nothing to pay for.
//! Everything here is ordinary text work (dates, schedule lines, commands, comment lines),
//! so it can be tested on any computer.

use std::collections::HashMap;

// ---------------------------------------------------------------- dates

/// Days since 1970-01-01 for a calendar date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Calendar date for a day number.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 0 = Monday ... 6 = Sunday.
pub fn weekday(day: i64) -> u32 {
    (day + 3).rem_euclid(7) as u32
}

pub const DAY_WORDS: [&str; 7] = ["senin", "selasa", "rabu", "kamis", "jumat", "sabtu", "minggu"];
pub const DAY_NAMES: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
pub const MONTH_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];

/// A moment in local time, in whole minutes since 1970-01-01 00:00.
pub type Stamp = i64;

pub fn stamp(day: i64, min: u32) -> Stamp {
    day * 1440 + min as i64
}

pub fn day_of(s: Stamp) -> i64 {
    s.div_euclid(1440)
}

pub fn min_of(s: Stamp) -> u32 {
    s.rem_euclid(1440) as u32
}

pub fn hm(min: u32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

/// "hari ini", "besok", "lusa", or "Kamis, 24 Des".
pub fn day_label(day: i64, today: i64) -> String {
    match day - today {
        0 => "hari ini".into(),
        1 => "besok".into(),
        2 => "lusa".into(),
        -1 => "kemarin".into(),
        _ => {
            let (_, m, d) = civil_from_days(day);
            format!("{}, {} {}", DAY_NAMES[weekday(day) as usize], d, MONTH_SHORT[(m as usize).clamp(1, 12) - 1])
        }
    }
}

fn day_word(w: &str) -> Option<u32> {
    let w = match w {
        "jum'at" | "jumaat" => "jumat",
        "ahad" => "minggu",
        x => x,
    };
    DAY_WORDS.iter().position(|d| *d == w).map(|i| i as u32)
}

/// "2026-12-17", "17-12-2026", "17/12/2026", "17/12" (this year).
fn parse_date(t: &str, this_year: i64) -> Option<i64> {
    let parts: Vec<&str> = t.split(['-', '/']).collect();
    let nums: Vec<i64> = parts.iter().map(|p| p.parse::<i64>().ok()).collect::<Option<Vec<_>>>()?;
    let (y, m, d) = match nums.as_slice() {
        [a, b, c] if parts[0].len() == 4 => (*a, *b, *c),
        [a, b, c] => (if *c < 100 { 2000 + *c } else { *c }, *b, *a),
        [a, b] => (this_year, *b, *a),
        _ => return None,
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1970..=2200).contains(&y) {
        return None;
    }
    let day = days_from_civil(y, m as u32, d as u32);
    // reject 31 February and the like
    let (_, m2, d2) = civil_from_days(day);
    if m2 != m as u32 || d2 != d as u32 {
        return None;
    }
    Some(day)
}

/// "09:00", "9.30", "21:15". Not a bare number.
fn parse_clock(t: &str) -> Option<u32> {
    let (h, m) = t.split_once([':', '.'])?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if h < 24 && m < 60 && !t.ends_with('.') {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// "9", "21", or a clock like "9:30".
fn parse_hour_or_clock(t: &str) -> Option<u32> {
    if let Some(c) = parse_clock(t) {
        return Some(c);
    }
    let h: u32 = t.parse().ok()?;
    if h <= 24 {
        Some((h % 24) * 60)
    } else {
        None
    }
}

// ---------------------------------------------------------------- schedule

#[derive(Clone, Debug, PartialEq)]
pub enum Repeat {
    /// one day only (day number)
    Once(i64),
    Daily,
    /// Monday to Friday
    Weekdays,
    /// one day a week (0 = Monday)
    Weekly(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub repeat: Repeat,
    /// minute of the day
    pub min: u32,
    pub text: String,
}

impl Entry {
    pub fn on_day(&self, day: i64) -> bool {
        match self.repeat {
            Repeat::Once(d) => d == day,
            Repeat::Daily => true,
            Repeat::Weekdays => weekday(day) < 5,
            Repeat::Weekly(w) => weekday(day) == w,
        }
    }

    /// How the entry is written in jadwal.txt.
    pub fn line(&self) -> String {
        let when = match self.repeat {
            Repeat::Once(d) => {
                let (y, m, dd) = civil_from_days(d);
                format!("{y:04}-{m:02}-{dd:02}")
            }
            Repeat::Daily => "harian".into(),
            Repeat::Weekdays => "hari-kerja".into(),
            Repeat::Weekly(w) => DAY_WORDS[w as usize].into(),
        };
        format!("{} {} {}", when, hm(self.min), self.text)
    }

    /// Short words for how often: "" for once, "tiap hari", "tiap Senin".
    pub fn how_often(&self) -> String {
        match self.repeat {
            Repeat::Once(_) => String::new(),
            Repeat::Daily => "tiap hari".into(),
            Repeat::Weekdays => "tiap hari kerja".into(),
            Repeat::Weekly(w) => format!("tiap {}", DAY_NAMES[w as usize]),
        }
    }
}

/// Reads one line of jadwal.txt. Lines starting with # are notes for people and are skipped.
pub fn parse_entry(line: &str, this_year: i64) -> Option<Entry> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let toks: Vec<&str> = line.split_whitespace().collect();
    let low: Vec<String> = toks.iter().map(|t| t.to_lowercase()).collect();
    let mut i = 0;
    if low.first().is_some_and(|t| t == "setiap" || t == "tiap") {
        i += 1;
    }
    let first = low.get(i)?.as_str();
    let repeat = if first == "harian" || first == "daily" {
        i += 1;
        Repeat::Daily
    } else if first == "hari" && low.get(i + 1).is_some_and(|t| t == "kerja") {
        i += 2;
        Repeat::Weekdays
    } else if first == "hari-kerja" || first == "harikerja" || first == "weekday" {
        i += 1;
        Repeat::Weekdays
    } else if first == "hari" {
        i += 1;
        Repeat::Daily
    } else if let Some(w) = day_word(first) {
        i += 1;
        Repeat::Weekly(w)
    } else if let Some(d) = parse_date(first, this_year) {
        i += 1;
        Repeat::Once(d)
    } else {
        return None;
    };
    if low.get(i).is_some_and(|t| t == "jam" || t == "pukul") {
        i += 1;
    }
    let min = parse_clock(low.get(i)?)?;
    i += 1;
    let text = toks[i..].join(" ");
    let text = text.trim_start_matches(['-', ':', '|']).trim().to_string();
    if text.is_empty() {
        return None;
    }
    Some(Entry { repeat, min, text })
}

pub fn parse_schedule(text: &str, this_year: i64) -> Vec<Entry> {
    text.lines().filter_map(|l| parse_entry(l, this_year)).collect()
}

/// Every time an entry comes due after `from` and up to `to` (both in minutes), oldest first.
pub fn due_between(entries: &[Entry], from: Stamp, to: Stamp) -> Vec<(Stamp, usize)> {
    let mut out = Vec::new();
    if to <= from {
        return out;
    }
    let (d0, d1) = (day_of(from + 1), day_of(to));
    // never look back more than a few days, whatever the numbers say
    let d0 = d0.max(d1 - 3);
    for day in d0..=d1 {
        for (k, e) in entries.iter().enumerate() {
            if e.on_day(day) {
                let s = stamp(day, e.min);
                if s > from && s <= to {
                    out.push((s, k));
                }
            }
        }
    }
    out.sort();
    out
}

/// The entries of one day, in time order.
pub fn day_list(entries: &[Entry], day: i64) -> Vec<(Stamp, usize)> {
    let mut v: Vec<(Stamp, usize)> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.on_day(day))
        .map(|(k, e)| (stamp(day, e.min), k))
        .collect();
    v.sort();
    v
}

/// What comes next today, after `now`.
pub fn next_today(entries: &[Entry], now: Stamp) -> Option<(Stamp, usize)> {
    day_list(entries, day_of(now)).into_iter().find(|(s, _)| *s > now)
}

// ---------------------------------------------------------------- times in commands

#[derive(Clone, Debug, PartialEq)]
pub enum DaySpec {
    None,
    Offset(i64),
    Weekday(u32),
    Date(i64),
}

/// A time said in words, before it is pinned to a date: "15 menit lagi", "besok jam 8 pagi", "tiap senin 07:00".
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub after_min: Option<i64>,
    pub day: DaySpec,
    pub clock: Option<u32>,
    /// pagi 0, siang 1, sore 2, malam 3
    pub part: Option<u8>,
    pub every: Option<Repeat>,
    pub text: String,
}

const FILLER: &[&str] = &[
    "aku", "saya", "gue", "gw", "untuk", "buat", "supaya", "agar", "biar", "pada", "ya", "yaa", "tolong", "dong", "nanti", "nanti,", "kapi", "kapi,", "please",
    "tentang", "soal", "bahwa", "utk", "u/", "pas", "di", "yg", "yang", "mau", "ingetin", "ingatkan", "ingatin", "ingat", "reminder", "alarm", "jadwal",
    "jadwalkan", "tambah", "tambahkan", "lagi", "dalam", "setelah",
];

fn part_word(w: &str) -> Option<u8> {
    match w {
        "pagi" => Some(0),
        "siang" => Some(1),
        "sore" => Some(2),
        "malam" | "malem" => Some(3),
        _ => None,
    }
}

fn number_word(w: &str) -> Option<i64> {
    if let Ok(n) = w.parse::<i64>() {
        return Some(n);
    }
    let n = match w {
        "satu" | "se" | "sejam" => 1,
        "dua" => 2,
        "tiga" => 3,
        "empat" => 4,
        "lima" => 5,
        "enam" => 6,
        "tujuh" => 7,
        "delapan" => 8,
        "sembilan" => 9,
        "sepuluh" => 10,
        "lima belas" => 15,
        "setengah" => return None,
        _ => return None,
    };
    Some(n)
}

/// Pulls the time words out of a sentence; what is left is the message.
pub fn parse_plan(words: &str, this_year: i64) -> Plan {
    let toks: Vec<&str> = words.split_whitespace().collect();
    let low: Vec<String> = toks.iter().map(|t| t.to_lowercase().trim_matches([',', '!', '?']).to_string()).collect();
    let mut used = vec![false; toks.len()];
    let mut plan = Plan { after_min: None, day: DaySpec::None, clock: None, part: None, every: None, text: String::new() };
    let mut i = 0;
    while i < low.len() {
        let w = low[i].as_str();
        let next = low.get(i + 1).map(|s| s.as_str()).unwrap_or("");
        // "setengah jam" = 30 minutes
        if w == "setengah" && next == "jam" {
            plan.after_min = Some(plan.after_min.unwrap_or(0) + 30);
            used[i] = true;
            used[i + 1] = true;
            i += 2;
            continue;
        }
        if w == "sejam" {
            plan.after_min = Some(plan.after_min.unwrap_or(0) + 60);
            used[i] = true;
            i += 1;
            continue;
        }
        // "15 menit", "2 jam" (a length of time); "15m", "2j"
        if let Some(n) = number_word(w) {
            if matches!(next, "menit" | "mnt" | "min" | "menitan") {
                plan.after_min = Some(plan.after_min.unwrap_or(0) + n);
                used[i] = true;
                used[i + 1] = true;
                i += 2;
                continue;
            }
            if matches!(next, "jam" | "jm") && !(i > 0 && (low[i - 1] == "jam" || low[i - 1] == "pukul")) {
                plan.after_min = Some(plan.after_min.unwrap_or(0) + n * 60);
                used[i] = true;
                used[i + 1] = true;
                i += 2;
                continue;
            }
        }
        if let Some(n) = w.strip_suffix('m').and_then(|n| n.parse::<i64>().ok()) {
            plan.after_min = Some(plan.after_min.unwrap_or(0) + n);
            used[i] = true;
            i += 1;
            continue;
        }
        // "jam 9", "pukul 21:30"
        if (w == "jam" || w == "pukul") && !next.is_empty() {
            if let Some(c) = parse_hour_or_clock(next) {
                plan.clock = Some(c);
                used[i] = true;
                used[i + 1] = true;
                i += 2;
                continue;
            }
        }
        if let Some(c) = parse_clock(w) {
            plan.clock = Some(c);
            used[i] = true;
            i += 1;
            continue;
        }
        if let Some(p) = part_word(w) {
            // only a time word when it sits next to other time words ("besok pagi", "jam 9 malam", "nanti malam")
            let near_time = plan.clock.is_some()
                || plan.day != DaySpec::None
                || (i > 0 && matches!(low[i - 1].as_str(), "nanti" | "besok" | "tadi" | "ini" | "lusa"))
                || matches!(next, "ini" | "jam" | "pukul");
            if near_time {
                plan.part = Some(p);
                used[i] = true;
                if next == "ini" {
                    used[i + 1] = true;
                    i += 1;
                }
                i += 1;
                continue;
            }
        }
        match w {
            "besok" => {
                plan.day = DaySpec::Offset(1);
                used[i] = true;
            }
            "lusa" => {
                plan.day = DaySpec::Offset(2);
                used[i] = true;
            }
            "hari" if next == "ini" => {
                plan.day = DaySpec::Offset(0);
                used[i] = true;
                used[i + 1] = true;
                i += 1;
            }
            "hari" if next == "kerja" => {
                plan.every = Some(Repeat::Weekdays);
                used[i] = true;
                used[i + 1] = true;
                if i > 0 && matches!(low[i - 1].as_str(), "setiap" | "tiap") {
                    used[i - 1] = true;
                }
                i += 1;
            }
            "harian" => {
                plan.every = Some(Repeat::Daily);
                used[i] = true;
            }
            "setiap" | "tiap" => {
                if next == "hari" && low.get(i + 2).map(|s| s.as_str()) != Some("kerja") {
                    plan.every = Some(Repeat::Daily);
                    used[i] = true;
                    used[i + 1] = true;
                    i += 1;
                } else if let Some(d) = day_word(next) {
                    plan.every = Some(Repeat::Weekly(d));
                    used[i] = true;
                    used[i + 1] = true;
                    i += 1;
                }
            }
            "tanggal" | "tgl" => {
                if let Some(d) = parse_date(next, this_year) {
                    plan.day = DaySpec::Date(d);
                    used[i] = true;
                    used[i + 1] = true;
                    i += 1;
                }
            }
            _ => {
                if let Some(d) = day_word(w) {
                    if plan.every.is_none() {
                        plan.day = DaySpec::Weekday(d);
                        used[i] = true;
                    }
                } else if w.contains(['-', '/']) {
                    if let Some(d) = parse_date(w, this_year) {
                        plan.day = DaySpec::Date(d);
                        used[i] = true;
                    }
                }
            }
        }
        i += 1;
    }
    // the message: what is left, without the little words around it
    let rest: Vec<&str> = toks
        .iter()
        .zip(low.iter())
        .zip(used.iter())
        .filter(|((_, _), u)| !**u)
        .map(|((t, _), _)| *t)
        .collect();
    let mut a = 0;
    let mut b = rest.len();
    while a < b && FILLER.contains(&rest[a].to_lowercase().trim_matches([',', ':']).as_ref()) {
        a += 1;
    }
    while b > a && FILLER.contains(&rest[b - 1].to_lowercase().trim_matches([',', '.']).as_ref()) {
        b -= 1;
    }
    plan.text = rest[a..b].join(" ").trim_matches([',', ':', '.', ' ']).to_string();
    plan
}

/// Pins a plan to a real time. `now` is the current minute.
pub fn resolve(plan: &Plan, now: Stamp) -> Result<Entry, &'static str> {
    let text = if plan.text.is_empty() { "Pengingat".to_string() } else { plan.text.clone() };
    if let Some(after) = plan.after_min {
        if after <= 0 || after > 60 * 24 * 60 {
            return Err("waktu");
        }
        let s = now + after;
        return Ok(Entry { repeat: Repeat::Once(day_of(s)), min: min_of(s), text });
    }
    let default_part = |p: u8| [7 * 60, 12 * 60, 16 * 60, 19 * 60][p as usize];
    let mut min = match (plan.clock, plan.part) {
        (Some(c), _) => c,
        (None, Some(p)) => default_part(p),
        (None, None) => return Err("jam"),
    };
    // "jam 9 malam" = 21:00, "jam 1 siang" = 13:00, "jam 4 sore" = 16:00
    if let (Some(_), Some(p)) = (plan.clock, plan.part) {
        let h = min / 60;
        let pm = match p {
            // "jam 10 siang" stays 10:00, "jam 2 siang" is 14:00
            1 => h < 7,
            2 => h < 12,
            // "jam 1 malam" is 01:00, "jam 9 malam" is 21:00
            3 => (5..12).contains(&h),
            _ => false,
        };
        if pm {
            min += 12 * 60;
        }
        if p == 0 && h == 12 {
            min -= 12 * 60;
        }
    }
    if let Some(every) = &plan.every {
        let every = match (&plan.day, every) {
            (DaySpec::Weekday(d), Repeat::Daily) => Repeat::Weekly(*d),
            _ => every.clone(),
        };
        return Ok(Entry { repeat: every, min, text });
    }
    let today = day_of(now);
    let now_min = min_of(now);
    let day = match plan.day {
        DaySpec::Offset(n) => today + n,
        DaySpec::Date(d) => d,
        DaySpec::Weekday(w) => {
            let ahead = (w as i64 - weekday(today) as i64).rem_euclid(7);
            if ahead == 0 && min <= now_min {
                today + 7
            } else {
                today + ahead
            }
        }
        DaySpec::None => {
            if min > now_min {
                today
            } else if plan.part.is_none() && plan.clock.is_some_and(|c| c < 12 * 60) && min + 12 * 60 > now_min {
                // "jam 9" said at 14:00 means 21:00 today
                min += 12 * 60;
                today
            } else {
                today + 1
            }
        }
    };
    if stamp(day, min) <= now {
        return Err("lewat");
    }
    Ok(Entry { repeat: Repeat::Once(day), min, text })
}

// ---------------------------------------------------------------- commands

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Good,
    Okay,
    Tired,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Help,
    Hello,
    Thanks,
    HowAreYou,
    Mood(Mood),
    Time,
    Date,
    Battery,
    Open(String),
    Find(String),
    Pick(usize),
    Remind(Plan),
    List(i64),
    ListAll,
    Delete(usize),
    Note(String),
    Notes,
    NoteDelete(usize),
    NotesOpen,
    ScheduleOpen,
    Focus(Option<u32>),
    FocusStop,
    Mode(String),
    Mute(bool),
    Voice(bool),
    VoiceTest,
    VoiceList,
    Repeat,
    /// "baju ngoding", "ganti baju kerja", "baju" (what she wears now)
    Outfit(String),
    /// play, pause, next and previous song
    Media(MediaAct),
    /// louder, softer, mute, or a level from 0 to 100
    Volume(VolAct),
    /// lock the laptop (Win+L)
    Lock,
    /// open the screen snipping tool
    Screenshot,
    /// search the web in the default browser
    Web(String),
    /// stop listening for "hai Kapi" (true turns it on again)
    Listen(bool),
    Dash,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaAct {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VolAct {
    Up,
    Down,
    Mute,
    Unmute,
    Set(u32),
}

const LEAD: &[&str] = &["tolong", "kapi", "kapi,", "coba", "please", "bisa", "bisakah", "dong", "hey", "hei", "eh", "pls", "mohon"];

/// Reads what was typed into the Kapi box.
pub fn parse_command(input: &str, this_year: i64) -> Cmd {
    let raw = input.trim();
    let toks: Vec<&str> = raw.split_whitespace().collect();
    let mut start = 0;
    while start < toks.len() && LEAD.contains(&toks[start].to_lowercase().as_str()) {
        start += 1;
    }
    let toks = &toks[start..];
    if toks.is_empty() {
        return if raw == "?" { Cmd::Help } else { Cmd::Unknown };
    }
    let low: Vec<String> = toks.iter().map(|t| t.to_lowercase().trim_matches(['?', '!', '.', ',']).to_string()).collect();
    let all = low.join(" ");
    let rest = |n: usize| toks[n.min(toks.len())..].join(" ").trim().to_string();
    let w0 = low[0].as_str();
    let w1 = low.get(1).map(|s| s.as_str()).unwrap_or("");

    if all.is_empty() || all == "bantuan" || all == "help" || all == "bisa apa" || all == "kamu bisa apa" || all == "perintah" || raw == "?" {
        return Cmd::Help;
    }
    if let Ok(n) = all.parse::<usize>() {
        return Cmd::Pick(n);
    }
    if matches!(all.as_str(), "makasih" | "terima kasih" | "trims" | "thanks" | "thx" | "mksh" | "makasi" | "terimakasih" | "tq" | "ok makasih")
        || all.starts_with("makasih")
        || all.starts_with("terima kasih")
    {
        return Cmd::Thanks;
    }
    if matches!(all.as_str(), "halo" | "hai" | "hi" | "hello" | "hey" | "pagi" | "siang" | "sore" | "malam" | "selamat pagi" | "selamat siang" | "selamat sore" | "selamat malam" | "halo kapi" | "hai kapi") {
        return Cmd::Hello;
    }
    if all.contains("apa kabar") || all == "kabar" || all == "gimana kabarmu" || all == "kabarmu" {
        return Cmd::HowAreYou;
    }
    if matches!(all.as_str(), "baik" | "aku baik" | "saya baik" | "baik baik saja" | "baik-baik saja" | "senang" | "seneng" | "mantap" | "sehat") {
        return Cmd::Mood(Mood::Good);
    }
    if matches!(all.as_str(), "biasa" | "biasa aja" | "biasa saja" | "lumayan" | "so so" | "gitu deh") {
        return Cmd::Mood(Mood::Okay);
    }
    if matches!(all.as_str(), "capek" | "capai" | "lelah" | "lagi capek" | "aku capek" | "saya capek" | "ngantuk" | "sedih" | "lagi sedih" | "pusing" | "stres" | "stress") {
        return Cmd::Mood(Mood::Tired);
    }
    if all == "jam" || all.contains("jam berapa") || all == "sekarang jam" || all == "pukul berapa" {
        return Cmd::Time;
    }
    if all.contains("tanggal berapa") || all.contains("hari apa") || all == "tanggal" || all == "hari ini" {
        return Cmd::Date;
    }
    if w0 == "baterai" || w0 == "batre" || w0 == "batrai" || w0 == "battery" || all.contains("sisa baterai") {
        return Cmd::Battery;
    }
    if matches!(all.as_str(), "suara mati" | "matikan suara" | "matikan suaramu" | "jangan bersuara" | "tanpa suara" | "bisu" | "suara off" | "jangan ngomong" | "pelankan dulu") {
        return Cmd::Voice(false);
    }
    if matches!(all.as_str(), "suara nyala" | "nyalakan suara" | "nyalakan suaramu" | "bersuara" | "pakai suara" | "suara on" | "bicara pakai suara" | "suara lagi") {
        return Cmd::Voice(true);
    }
    if w0 == "baju" || w0 == "pakaian" || ((w0 == "ganti" || w0 == "pakai") && (w1 == "baju" || w1 == "pakaian")) {
        let n = if w0 == "baju" || w0 == "pakaian" { 1 } else { 2 };
        let word = low[n.min(low.len())..].iter().filter(|t| !matches!(t.as_str(), "kamu" | "mu" | "apa" | "jadi" | "ke" | "yang")).cloned().collect::<Vec<_>>().join(" ");
        return Cmd::Outfit(word);
    }
    if matches!(all.as_str(), "tes suara" | "test suara" | "coba suara" | "cek suara" | "coba bicara" | "coba ngomong") {
        return Cmd::VoiceTest;
    }
    if matches!(all.as_str(), "suara" | "daftar suara" | "suara apa" | "pilihan suara" | "suaramu" | "suara apa saja") {
        return Cmd::VoiceList;
    }
    if matches!(all.as_str(), "ulangi" | "ulang" | "apa tadi" | "bilang apa tadi" | "tadi bilang apa" | "ulangi lagi") {
        return Cmd::Repeat;
    }
    if matches!(all.as_str(), "diam" | "diam dulu" | "bisukan" | "mute" | "jangan komentar" | "stop komentar" | "matikan komentar" | "senyap") {
        return Cmd::Mute(true);
    }
    if matches!(all.as_str(), "boleh komentar" | "nyalakan komentar" | "unmute" | "bicara lagi" | "ngomong lagi" | "komentar lagi") {
        return Cmd::Mute(false);
    }
    if matches!(all.as_str(), "pusat kontrol" | "buka pusat kontrol" | "taskbar" | "pusat") {
        return Cmd::Dash;
    }
    // "buatkan saya reminder ...", "bikin pengingat ...", "pasang alarm ..."
    if matches!(w0, "buat" | "buatkan" | "buatin" | "bikin" | "bikinin" | "bikinkan" | "pasang" | "pasangkan" | "set" | "setel" | "atur" | "aturkan" | "tambahkan" | "tambah") {
        let mut n = 1;
        while n < low.len() && matches!(low[n].as_str(), "saya" | "aku" | "gue" | "gw" | "sebuah" | "satu" | "1" | "ya" | "dong" | "untukku" | "buat" | "untuk") {
            n += 1;
        }
        if n < low.len() && matches!(low[n].as_str(), "reminder" | "pengingat" | "alarm" | "jadwal" | "pengingatan") {
            return Cmd::Remind(parse_plan(&rest(n + 1), this_year));
        }
        if n < low.len() && matches!(low[n].as_str(), "catatan" | "note") {
            let text = rest(n + 1).trim_start_matches(':').trim().to_string();
            return if text.is_empty() { Cmd::Notes } else { Cmd::Note(text) };
        }
    }
    // music and video
    if matches!(all.as_str(), "putar" | "putar lagu" | "putar musik" | "play" | "lanjutkan lagu" | "lanjut putar" | "mainkan lagu" | "nyalakan lagu" | "lanjutkan musik" | "putar lagi") {
        return Cmd::Media(MediaAct::Play);
    }
    if matches!(all.as_str(), "jeda" | "pause" | "stop lagu" | "hentikan lagu" | "jeda lagu" | "jeda musik" | "berhentikan lagu" | "matikan lagu" | "stop musik" | "hentikan musik") {
        return Cmd::Media(MediaAct::Pause);
    }
    if matches!(all.as_str(), "lagu berikutnya" | "lagu selanjutnya" | "next" | "lagu lain" | "skip" | "lewati lagu" | "ganti lagu" | "berikutnya" | "selanjutnya") {
        return Cmd::Media(MediaAct::Next);
    }
    if matches!(all.as_str(), "lagu sebelumnya" | "previous" | "sebelumnya" | "lagu tadi" | "kembali ke lagu tadi") {
        return Cmd::Media(MediaAct::Previous);
    }
    // volume
    if w0 == "volume" || w0 == "suara" && matches!(w1, "keraskan" | "kecilkan" | "pelankan" | "besarkan") {
        if let Some(n) = low.iter().find_map(|t| t.trim_end_matches('%').parse::<u32>().ok()).filter(|n| *n <= 100) {
            return Cmd::Volume(VolAct::Set(n));
        }
    }
    if matches!(all.as_str(), "keraskan" | "keraskan suara" | "besarkan suara" | "volume naik" | "naikkan volume" | "keraskan volume" | "besarkan volume" | "volume up" | "lebih keras" | "suara keraskan" | "suara besarkan") {
        return Cmd::Volume(VolAct::Up);
    }
    if matches!(all.as_str(), "kecilkan" | "kecilkan suara" | "pelankan suara" | "volume turun" | "turunkan volume" | "kecilkan volume" | "pelankan volume" | "volume down" | "lebih pelan" | "suara kecilkan" | "suara pelankan") {
        return Cmd::Volume(VolAct::Down);
    }
    if matches!(all.as_str(), "senyapkan" | "senyapkan laptop" | "matikan volume" | "volume mati" | "mute volume" | "bisukan laptop") {
        return Cmd::Volume(VolAct::Mute);
    }
    if matches!(all.as_str(), "nyalakan volume" | "volume nyala" | "unmute volume" | "bunyikan lagi") {
        return Cmd::Volume(VolAct::Unmute);
    }
    // the laptop
    if matches!(all.as_str(), "kunci laptop" | "kunci layar" | "kunci komputer" | "lock" | "lock screen" | "kunci pc") {
        return Cmd::Lock;
    }
    if matches!(all.as_str(), "screenshot" | "tangkap layar" | "ambil screenshot" | "potong layar" | "ss layar" | "foto layar" | "ambil tangkapan layar") {
        return Cmd::Screenshot;
    }
    // "cari di google resep nasi goreng", "googling cuaca pontianak"
    if (w0 == "cari" || w0 == "carikan") && (w1 == "di" || w1 == "pakai") && matches!(low.get(2).map(|s| s.as_str()), Some("google" | "internet" | "web" | "youtube")) && low.len() > 3 {
        let yt = low[2] == "youtube";
        let q = rest(3);
        return Cmd::Web(if yt { format!("youtube:{q}") } else { q });
    }
    if matches!(w0, "googling" | "google" | "googlekan") && low.len() > 1 {
        return Cmd::Web(rest(1));
    }
    // the microphone
    if matches!(all.as_str(), "berhenti dengar" | "berhenti mendengar" | "jangan dengar" | "jangan dengarkan" | "matikan mikrofon" | "matikan mic" | "stop dengar" | "tutup telinga" | "dengar mati") {
        return Cmd::Listen(false);
    }
    if matches!(all.as_str(), "dengarkan aku" | "nyalakan mikrofon" | "nyalakan mic" | "dengar nyala" | "mulai dengar" | "dengarkan" | "dengar") {
        return Cmd::Listen(true);
    }
    // notes
    if (w0 == "buka" || w0 == "lihat") && (w1 == "catatan" || w1 == "catatanku") && low.len() == 2 {
        return if w0 == "buka" { Cmd::NotesOpen } else { Cmd::Notes };
    }
    if (w0 == "buka" || w0 == "edit") && w1 == "jadwal" && low.len() == 2 {
        return Cmd::ScheduleOpen;
    }
    if w0 == "hapus" && (w1 == "catatan" || w1 == "jadwal") {
        let n = low.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        return if w1 == "catatan" { Cmd::NoteDelete(n) } else { Cmd::Delete(n) };
    }
    if matches!(all.as_str(), "catatan" | "catatanku" | "daftar catatan" | "semua catatan" | "lihat catatan") {
        return Cmd::Notes;
    }
    if matches!(w0, "catat" | "simpan" | "note" | "tulis") || w0 == "catatan:" {
        let mut n = 1;
        if w0 == "simpan" && w1 == "catatan" {
            n = 2;
        }
        let text = rest(n).trim_start_matches(':').trim().to_string();
        return if text.is_empty() { Cmd::Notes } else { Cmd::Note(text) };
    }
    // focus timer and modes
    if matches!(all.as_str(), "stop" | "berhenti" | "stop fokus" | "berhenti fokus" | "selesai fokus" | "akhiri fokus" | "batal fokus" | "hentikan fokus") {
        return Cmd::FocusStop;
    }
    if w0 == "fokus" || w0 == "pomodoro" || (w0 == "mulai" && w1 == "fokus") {
        let n = low.iter().find_map(|t| t.parse::<u32>().ok()).filter(|n| (1..=240).contains(n));
        return Cmd::Focus(n);
    }
    if w0 == "mode" && !w1.is_empty() {
        return Cmd::Mode(w1.to_string());
    }
    // schedule
    if matches!(all.as_str(), "jadwal" | "jadwal hari ini" | "jadwalku" | "agenda" | "agenda hari ini" | "acara hari ini" | "hari ini ada apa") {
        return Cmd::List(0);
    }
    if matches!(all.as_str(), "jadwal besok" | "agenda besok" | "besok ada apa") {
        return Cmd::List(1);
    }
    if matches!(all.as_str(), "semua jadwal" | "jadwal semua" | "daftar jadwal" | "pengingat" | "semua pengingat") {
        return Cmd::ListAll;
    }
    if matches!(w0, "ingatkan" | "ingetin" | "ingatin" | "ingat" | "reminder" | "alarm" | "jadwalkan")
        || (w0 == "jadwal" && low.len() > 1)
        || (w0 == "tambah" && w1 == "jadwal")
    {
        let skip = if w0 == "tambah" { 2 } else { 1 };
        return Cmd::Remind(parse_plan(&rest(skip), this_year));
    }
    // files, folders and apps
    if matches!(w0, "buka" | "jalankan" | "open" | "bukain" | "bukakan") && low.len() > 1 {
        let mut n = 1;
        while n < low.len() && matches!(low[n].as_str(), "folder" | "file" | "aplikasi" | "app" | "berkas" | "dokumen" if low.len() > n + 1) {
            n += 1;
        }
        // keep "folder" for "buka folder kuliah"? the word itself is not part of the name
        return Cmd::Open(rest(n));
    }
    if matches!(w0, "cari" | "temukan" | "carikan" | "search" | "find") && low.len() > 1 {
        let mut n = 1;
        while n < low.len() && matches!(low[n].as_str(), "file" | "folder" | "berkas") && low.len() > n + 1 {
            n += 1;
        }
        return Cmd::Find(rest(n));
    }
    Cmd::Unknown
}

// ---------------------------------------------------------------- spoken commands

/// Small number words in Indonesian, for turning speech into digits.
fn spoken_number(w: &str) -> Option<i64> {
    Some(match w {
        "nol" => 0,
        "satu" | "se" => 1,
        "dua" => 2,
        "tiga" => 3,
        "empat" => 4,
        "lima" => 5,
        "enam" => 6,
        "tujuh" => 7,
        "delapan" => 8,
        "sembilan" => 9,
        "sepuluh" => 10,
        "sebelas" => 11,
        "seratus" => 100,
        _ => return None,
    })
}

/// Turns what the speech recogniser wrote into the kind of line the Kapi box expects:
/// lower case, no full stops or commas, and number words as digits
/// ("jam delapan malam" -> "jam 8 malam", "dua puluh lima menit" -> "25 menit", "setengah sembilan" -> "8:30").
pub fn normalize_spoken(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for raw in text.split_whitespace() {
        let w = raw.to_lowercase();
        // keep clock times like 8.30 or 20:00, drop punctuation around words
        let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '%').to_string();
        if w.is_empty() {
            continue;
        }
        // "dua-duanya" style joins are kept as they are
        words.push(w);
    }
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        // "setengah delapan" is half past seven
        if w == "setengah" {
            if let Some(n) = words.get(i + 1).and_then(|x| spoken_number(x).or_else(|| x.parse().ok())).filter(|n| (1..=24).contains(n)) {
                out.push(format!("{}:30", n - 1));
                i += 2;
                continue;
            }
        }
        if let Some(mut n) = spoken_number(w) {
            let mut j = i + 1;
            // "dua belas", "dua puluh", "dua puluh lima", "seratus dua puluh"
            if let Some(next) = words.get(j) {
                if next == "belas" && n < 10 {
                    n += 10;
                    j += 1;
                } else if next == "puluh" && (1..10).contains(&n) {
                    n *= 10;
                    j += 1;
                    if let Some(u) = words.get(j).and_then(|x| spoken_number(x)).filter(|u| (1..10).contains(u)) {
                        n += u;
                        j += 1;
                    }
                }
            }
            // "se" alone is not a number ("se" + word was already joined by the recogniser if meant)
            if w == "se" && j == i + 1 {
                out.push(w.to_string());
                i += 1;
                continue;
            }
            out.push(n.to_string());
            i = j;
            continue;
        }
        out.push(w.to_string());
        i += 1;
    }
    out.join(" ")
}

/// Ways the recogniser may write Kapi's name.
const WAKE_NAMES: &[&str] = &["kapi", "capi", "kappi", "kapih", "kapy", "kappy", "cappy", "capy", "kaphi", "khapi", "cappi"];
const WAKE_LEAD: &[&str] = &["hai", "hi", "hei", "hey", "halo", "hallo", "helo", "hello", "oke", "ok", "okay", "eh", "ayo", "yo", "pagi", "malam", "siang", "sore", "selamat"];

/// When a spoken line starts with "hai Kapi" (or just "Kapi"), returns what comes after the name.
/// The line should already be normalised.
pub fn split_wake(line: &str) -> Option<String> {
    let toks: Vec<String> = line
        .split_whitespace()
        .map(|t| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
        .filter(|t| !t.is_empty())
        .collect();
    // "haikapi" written as one word
    if let Some(first) = toks.first() {
        for lead in ["hai", "hi", "hei", "hey", "halo"] {
            if let Some(name) = first.strip_prefix(lead) {
                if !name.is_empty() && (WAKE_NAMES.contains(&name) || sounds_like_kapi(name)) {
                    return Some(toks[1..].join(" "));
                }
            }
        }
    }
    let mut i = 0;
    while i < toks.len() && i < 3 && WAKE_LEAD.contains(&toks[i].as_str()) {
        i += 1;
    }
    if i >= toks.len() {
        return None;
    }
    let led = i > 0;
    if WAKE_NAMES.contains(&toks[i].as_str()) || (led && sounds_like_kapi(&toks[i])) {
        return Some(toks[i + 1..].join(" "));
    }
    // "kak pi", "ka pi": the name heard as two words
    if led && i + 1 < toks.len() && toks[i].len() <= 3 && sounds_like_kapi(&format!("{}{}", toks[i], toks[i + 1])) {
        return Some(toks[i + 2..].join(" "));
    }
    None
}

/// The ways Whisper tends to write "Kapi" (kafi, gapi, kabi, capie, kak pi...): only trusted after "hai".
fn sounds_like_kapi(word: &str) -> bool {
    let w: Vec<char> = word.to_lowercase().chars().collect();
    if w.len() < 3 || w.len() > 7 {
        return false;
    }
    let mut i = 0;
    if !matches!(w[i], 'k' | 'c' | 'g' | 'q') {
        return false;
    }
    i += 1;
    while i < w.len() && matches!(w[i], 'h' | 'k') {
        i += 1;
    }
    if i >= w.len() || !matches!(w[i], 'a' | 'e') {
        return false;
    }
    i += 1;
    // "kakpi": the k of "kak" before the p
    if i + 1 < w.len() && w[i] == 'k' && matches!(w[i + 1], 'p' | 'f' | 'b') {
        i += 1;
    }
    let p0 = i;
    while i < w.len() && matches!(w[i], 'p' | 'f' | 'b' | 'h') {
        i += 1;
    }
    if i == p0 || i - p0 > 3 {
        return false;
    }
    let rest: String = w[i..].iter().collect();
    matches!(rest.as_str(), "i" | "y" | "ie" | "ih" | "ee" | "e" | "ii" | "iy")
}

/// Phrases the recogniser tends to invent from noise or silence; never taken as a command.
pub fn is_noise_phrase(line: &str) -> bool {
    let l = line.trim();
    l.is_empty()
        || l.len() < 2
        || l.starts_with("terima kasih telah menonton")
        || l.starts_with("terima kasih sudah menonton")
        || l.starts_with("jangan lupa like")
        || l.starts_with("subtitle")
        || l.starts_with("teks oleh")
        || l.contains("blank_audio")
        || l.starts_with("musik")
        || l == "terima kasih"
        || l == "ya"
}

// ---------------------------------------------------------------- finding files

fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c == '_' || c == '-' || c == '.' { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How well a file or folder name fits what was asked; lower is better, None is no fit.
pub fn match_score(name: &str, query: &str) -> Option<u32> {
    let q = plain(query);
    if q.is_empty() {
        return None;
    }
    let stem = match name.rsplit_once('.') {
        Some((s, ext)) if !s.is_empty() && ext.len() <= 5 => s,
        _ => name,
    };
    let n = plain(stem);
    let full = plain(name);
    if n == q || full == q {
        return Some(0);
    }
    if n.starts_with(&q) {
        return Some(1);
    }
    if full.contains(&q) {
        return Some(2);
    }
    if q.split(' ').all(|w| full.contains(w)) {
        return Some(3);
    }
    None
}

// ---------------------------------------------------------------- notes

pub fn note_line(now: Stamp, text: &str) -> String {
    let (y, m, d) = civil_from_days(day_of(now));
    format!("{y:04}-{m:02}-{d:02} {}  {}", hm(min_of(now)), text.replace(['\r', '\n'], " "))
}

/// The notes in catatan.txt, oldest first, without the date in front.
pub fn notes_of(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| {
            let l = l.trim();
            let mut it = l.splitn(3, ' ');
            let (a, b, c) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
            if a.len() == 10 && a.chars().nth(4) == Some('-') && parse_clock(b).is_some() {
                (format!("{a} {b}"), c.trim().to_string())
            } else {
                (String::new(), l.to_string())
            }
        })
        .collect()
}

// ---------------------------------------------------------------- what Kapi says

/// Kapi's lines, by situation. A line may hold {nama}, {, nama}, {jam}, {menit}, {teks}, {n} and {waktu}.
pub const BUILTIN: &[(&str, &[&str])] = &[
    ("pagi", &[
        "Selamat pagi{, nama}! Semoga harimu lancar.",
        "Pagi{, nama}! Siap mulai hari ini?",
        "Pagi! Jangan lupa sarapan dulu sebelum sibuk.",
        "Selamat pagi{, nama}. Aku sudah siap bantu dari sini.",
    ]),
    ("siang", &[
        "Selamat siang{, nama}! Sudah makan siang belum?",
        "Siang{, nama}! Semangat lanjut kerjanya.",
        "Siang! Kalau capek, istirahat sebentar juga boleh.",
    ]),
    ("sore", &[
        "Selamat sore{, nama}! Tinggal sedikit lagi harinya.",
        "Sore{, nama}! Gimana harinya sejauh ini?",
        "Sore! Jangan lupa minum air ya.",
    ]),
    ("malam", &[
        "Selamat malam{, nama}! Jangan terlalu larut ya.",
        "Malam{, nama}! Masih ada yang mau dikerjakan?",
        "Malam! Kalau sudah selesai, istirahat yang cukup ya.",
    ]),
    ("jadwal_pagi", &[
        "Hari ini ada {n} jadwal. Yang pertama {waktu} {teks}.",
        "Ada {n} jadwal hari ini, mulai {waktu}: {teks}.",
    ]),
    ("tanya_kabar", &[
        "Gimana kabarmu hari ini{, nama}?",
        "Hari ini kamu lagi gimana{, nama}?",
        "Boleh tanya? Kabarmu hari ini gimana?",
    ]),
    ("kabar_baik", &[
        "Senang dengarnya! Ayo kita bikin hari ini produktif.",
        "Mantap! Aku ikut semangat.",
        "Asyik. Kalau ada yang perlu diingatkan, bilang aku ya.",
    ]),
    ("kabar_biasa", &[
        "Oke, pelan-pelan aja. Satu-satu pasti beres.",
        "Hari biasa juga tidak apa-apa. Aku temani dari sini.",
        "Siap. Kalau mau, aku bisa nyalakan timer fokus.",
    ]),
    ("kabar_capek", &[
        "Wah, jangan dipaksa ya. Istirahat sebentar juga bagian dari kerja.",
        "Semoga cepat segar lagi. Mau aku ingatkan istirahat nanti?",
        "Pelan-pelan aja hari ini. Aku jaga jadwalmu.",
    ]),
    ("lama", &[
        "Laptopnya sudah dipakai {jam} jam nonstop nih. Istirahatkan mata sebentar yuk.",
        "Sudah {jam} jam di depan layar. Coba berdiri dan regangkan badan dulu.",
        "{jam} jam tanpa jeda! Minum air dan lihat jauh sebentar ya.",
    ]),
    ("begadang", &[
        "Sudah malam banget nih. Jangan begadang terus ya.",
        "Sudah lewat jam 11. Besok masih ada hari, istirahat dulu?",
        "Malam makin larut. Kalau bisa, lanjut besok saja.",
    ]),
    ("kembali", &[
        "Selamat datang kembali{, nama}!",
        "Eh, sudah balik. Lanjut lagi?",
        "Halo lagi! Aku tetap di sini dari tadi.",
    ]),
    ("baterai_lemah", &[
        "Baterai tinggal {n}%. Siapkan charger ya.",
        "Baterainya mulai habis, tinggal {n}%.",
    ]),
    ("baterai_kritis", &[
        "Baterai tinggal {n}%! Colokkan charger sekarang supaya kerjaan tidak hilang.",
        "Gawat, baterai {n}%. Simpan pekerjaanmu dan colokkan charger.",
    ]),
    ("dicas", &[
        "Makasih sudah dicas. Aku lega.",
        "Charger terpasang. Aman lagi!",
    ]),
    ("penuh", &[
        "Baterai sudah penuh. Charger boleh dicabut.",
        "Baterai 100%. Siap dibawa ke mana saja.",
    ]),
    ("musik", &[
        "Lagunya enak nih.",
        "Wah, ada musik. Aku ikut goyang ya.",
        "Kerja sambil dengar musik memang lebih seru.",
    ]),
    ("ngoding", &[
        "Mulai ngoding? Semangat, semoga tidak banyak bug!",
        "Waktunya ngoding. Aku diam dulu biar kamu fokus.",
        "Selamat ngoding{, nama}. Jangan lupa simpan dan commit ya.",
    ]),
    ("fokus_selesai", &[
        "Sesi fokus selesai! Istirahat {menit} menit dulu.",
        "Kerja bagus. Sekarang istirahat {menit} menit ya.",
    ]),
    ("istirahat_selesai", &[
        "Istirahat selesai. Siap lanjut?",
        "Waktu istirahat habis. Mulai sesi berikutnya kalau sudah siap.",
    ]),
    ("jadwal_dekat", &[
        "{menit} menit lagi: {teks}.",
        "Sebentar lagi, jam {waktu}: {teks}.",
    ]),
    ("jadwal_sekarang", &[
        "Sekarang: {teks}.",
        "Sudah jam {waktu}. Waktunya {teks}.",
    ]),
    ("jadwal_terlewat", &[
        "Tadi jam {waktu} ada: {teks}.",
    ]),
    ("iseng", &[
        "Jangan lupa minum air ya.",
        "Sudah lihat ke luar jendela hari ini? Mata juga butuh pemandangan jauh.",
        "Kalau ada yang perlu diingat, ketik saja ke aku.",
        "Aku di sini kalau kamu butuh catatan cepat.",
        "Posisi duduknya sudah nyaman belum?",
    ]),
    ("halo", &[
        "Halo{, nama}! Ada yang bisa aku bantu?",
        "Hai! Mau aku ingatkan sesuatu atau bukakan file?",
    ]),
    ("terima_kasih", &[
        "Sama-sama!",
        "Siap, kapan saja.",
        "Sama-sama{, nama}. Senang bisa bantu.",
    ]),
    ("kabar_kapi", &[
        "Aku baik! Selalu siap di atas layar. Kamu gimana?",
        "Baik dong. Kamu sendiri gimana hari ini?",
    ]),
    ("tidak_paham", &[
        "Maaf, aku belum paham. Ketik \"bantuan\" untuk lihat yang aku bisa.",
        "Hmm, itu belum aku pelajari. Coba ketik \"bantuan\".",
    ]),
];

/// Kapi's lines, with any lines the person wrote in kapi-kata.txt taking the place of the built-in ones.
#[derive(Default)]
pub struct Lines {
    custom: HashMap<String, Vec<String>>,
}

impl Lines {
    /// kapi-kata.txt: a [situasi] line, then one line per sentence. Lines starting with # are skipped.
    pub fn parse(text: &str) -> Lines {
        let mut custom: HashMap<String, Vec<String>> = HashMap::new();
        let mut cur: Option<String> = None;
        for l in text.lines() {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            if l.starts_with('[') && l.ends_with(']') {
                let k = l[1..l.len() - 1].trim().to_lowercase().replace([' ', '-'], "_");
                custom.entry(k.clone()).or_default();
                cur = Some(k);
            } else if let Some(k) = &cur {
                custom.entry(k.clone()).or_default().push(l.to_string());
            }
        }
        custom.retain(|_, v| !v.is_empty());
        Lines { custom }
    }

    pub fn all(&self, key: &str) -> Vec<&str> {
        if let Some(v) = self.custom.get(key) {
            return v.iter().map(|s| s.as_str()).collect();
        }
        BUILTIN.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_vec()).unwrap_or_default()
    }

    /// One line for the situation, not the same as `avoid` when there is a choice.
    pub fn pick(&self, key: &str, rng: u32, avoid: &str) -> String {
        let v = self.all(key);
        if v.is_empty() {
            return String::new();
        }
        let mut k = rng as usize % v.len();
        if v.len() > 1 && v[k] == avoid {
            k = (k + 1) % v.len();
        }
        v[k].to_string()
    }
}

/// Fills in {nama}, {, nama} and the other blanks.
pub fn fill(line: &str, name: &str, vals: &[(&str, &str)]) -> String {
    let name = name.trim();
    let mut s = line.replace("{, nama}", &if name.is_empty() { String::new() } else { format!(", {name}") });
    s = s.replace("{nama}", if name.is_empty() { "kamu" } else { name });
    for (k, v) in vals {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

pub const HELP: &str = "Yang bisa aku bantu:\n\
• ingatkan 15 menit lagi minum air\n\
• ingatkan besok jam 8 pagi kuliah PPBO\n\
• jadwal tiap senin 07:00 upacara\n\
• jadwal, jadwal besok, semua jadwal, hapus jadwal 2\n\
• catat beli kertas A4 · catatan · hapus catatan 1\n\
• buka dokumen / unduhan / chrome / nama file\n\
• cari laporan · lalu ketik nomornya untuk membuka\n\
• fokus 25 · stop · mode game / fokus / biasa / otomatis\n\
• jam berapa · hari apa · baterai · diam · boleh komentar\n\
• tes suara · suara mati · suara nyala · ulangi · daftar suara\n\
• baju · baju ngoding / kerja / game / tidur / biasa / otomatis\n\
• putar / jeda / lagu berikutnya · volume 40 / keraskan / kecilkan / bisukan laptop\n\
• kunci laptop · screenshot · cari di google / youtube ...\n\
• suara: \"hai Kapi, buatkan reminder\" (nyalakan di menu Kapi > Perintah suara)";

/// Turns a bubble's text into something a voice reads well: times, percents and symbols in words,
/// emoji and odd marks left out.
pub fn speech_text(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // HH:MM or HH.MM after "jam"/"pukul"
        if c.is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let h: String = chars[i..j].iter().collect();
            let digit = |k: usize| chars.get(k).is_some_and(|d| d.is_ascii_digit());
            let sep_ok = chars.get(j).is_some_and(|&d| d == ':' || (d == '.' && out.trim_end().to_lowercase().ends_with("jam")));
            let tail_ok = !digit(j + 3) && !(chars.get(j + 3).is_some_and(|&d| d == ':' || d == '.') && digit(j + 4));
            let lead_ok = !(i > 0 && (chars[i - 1] == '.' || chars[i - 1] == ':') && i > 1 && chars[i - 2].is_ascii_digit());
            if h.len() <= 2 && sep_ok && digit(j + 1) && digit(j + 2) && tail_ok && lead_ok
            {
                let hh: u32 = h.parse().unwrap_or(0);
                let mm: u32 = format!("{}{}", chars[j + 1], chars[j + 2]).parse().unwrap_or(0);
                if hh <= 24 && mm < 60 {
                    if mm == 0 {
                        out.push_str(&hh.to_string());
                    } else {
                        out.push_str(&format!("{hh} lewat {mm}"));
                    }
                    i = j + 3;
                    continue;
                }
            }
            out.push_str(&h);
            i = j;
            continue;
        }
        match c {
            '%' => out.push_str(" persen"),
            '+' => out.push(' '),
            '&' => out.push_str(" dan "),
            '/' => out.push_str(" atau "),
            '•' | '·' | '|' | '_' | '*' | '#' | '"' | '“' | '”' | '`' | '~' | '<' | '>' | '[' | ']' | '{' | '}' => out.push(' '),
            '\n' | '\r' | '\t' => out.push_str(". "),
            c if c.is_alphanumeric() || c.is_whitespace() || ".,!?;:'()-".contains(c) => out.push(c),
            _ => {}
        }
        i += 1;
    }
    let mut clean = String::new();
    for w in out.split_whitespace() {
        if !clean.is_empty() {
            clean.push(' ');
        }
        clean.push_str(w);
    }
    let clean = clean.replace(" .", ".").replace(". .", ".").replace("..", ".");
    let clean = clean.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    if clean.chars().count() > 400 {
        let cut: String = clean.chars().take(400).collect();
        match cut.rfind(['.', '!', '?']) {
            Some(p) if p > 80 => cut[..=p].to_string(),
            _ => cut,
        }
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spoken_lines() {
        use super::*;
        assert_eq!(normalize_spoken("Hai Kapi, tolong buatkan saya reminder."), "hai kapi tolong buatkan saya reminder");
        assert_eq!(normalize_spoken("jam delapan malam belajar"), "jam 8 malam belajar");
        assert_eq!(normalize_spoken("dua puluh lima menit lagi"), "25 menit lagi");
        assert_eq!(normalize_spoken("jam dua belas siang"), "jam 12 siang");
        assert_eq!(normalize_spoken("jam setengah sembilan"), "jam 8:30");
        assert_eq!(normalize_spoken("jam 20.30."), "jam 20.30");
        assert_eq!(split_wake("hai kapi tolong buatkan saya reminder").as_deref(), Some("tolong buatkan saya reminder"));
        assert_eq!(split_wake("kapi jam berapa").as_deref(), Some("jam berapa"));
        assert_eq!(split_wake("hai capi").as_deref(), Some(""));
        assert_eq!(split_wake("aku mau makan"), None);
        assert!(is_noise_phrase("terima kasih telah menonton"));
        assert!(!is_noise_phrase("jam berapa"));
    }

    #[test]
    fn voice_commands() {
        use super::*;
        match parse_command("tolong buatkan saya reminder", 2026) {
            Cmd::Remind(p) => assert!(p.clock.is_none() && p.after_min.is_none()),
            other => panic!("{other:?}"),
        }
        match parse_command("bikin pengingat jam 8 malam belajar", 2026) {
            Cmd::Remind(p) => {
                assert_eq!(p.clock, Some(8 * 60));
                assert_eq!(p.text, "belajar");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(parse_command("lagu berikutnya", 2026), Cmd::Media(MediaAct::Next));
        assert_eq!(parse_command("jeda lagu", 2026), Cmd::Media(MediaAct::Pause));
        assert_eq!(parse_command("keraskan suara", 2026), Cmd::Volume(VolAct::Up));
        assert_eq!(parse_command("volume 40", 2026), Cmd::Volume(VolAct::Set(40)));
        assert_eq!(parse_command("kunci laptop", 2026), Cmd::Lock);
        assert_eq!(parse_command("cari di google resep nasi goreng", 2026), Cmd::Web("resep nasi goreng".into()));
        assert_eq!(parse_command("berhenti dengar", 2026), Cmd::Listen(false));
        assert_eq!(parse_command("buat catatan beli galon", 2026), Cmd::Note("beli galon".into()));
    }

    #[test]
    fn wake_variants() {
        use super::*;
        for l in ["hai kapi buatkan reminder", "hai kafi buatkan reminder", "hi capi buatkan reminder", "hai, kapi, buatkan reminder", "haikapi buatkan reminder", "hai kak pi buatkan reminder", "halo gapi buatkan reminder", "hai kappie buatkan reminder", "kapi buatkan reminder", "oke kabi buatkan reminder"] {
            assert_eq!(split_wake(l).as_deref(), Some("buatkan reminder"), "{l}");
        }
        assert_eq!(split_wake("hai kapi").as_deref(), Some(""));
        for l in ["kopi susu satu", "kafe dekat sini", "hai apa kabar", "capek banget hari ini", "hai kawan"] {
            assert_eq!(split_wake(l), None, "{l}");
        }
    }

    use super::*;

    fn at(y: i64, m: u32, d: u32, h: u32, mi: u32) -> Stamp {
        stamp(days_from_civil(y, m, d), h * 60 + mi)
    }

    #[test]
    fn speech() {
        assert_eq!(speech_text("Pengingat jam 14:30: kuliah PPBO"), "Pengingat jam 14 lewat 30: kuliah PPBO");
        assert_eq!(speech_text("Besok 08:00 ✨ upacara"), "Besok 8 upacara");
        assert_eq!(speech_text("Baterai tinggal 20%"), "Baterai tinggal 20 persen");
        assert_eq!(speech_text("jam 21.05 telepon"), "jam 21 lewat 5 telepon");
        assert_eq!(speech_text("versi 1.2 dan 3:45:10"), "versi 1.2 dan 3:45:10");
        assert_eq!(speech_text("Tekan Alt+K\n• tes"), "Tekan Alt K. tes");
        assert!(matches!(parse_command("tes suara", 2026), Cmd::VoiceTest));
        assert!(matches!(parse_command("baju ngoding", 2026), Cmd::Outfit(w) if w == "ngoding"));
        assert!(matches!(parse_command("ganti baju kerja", 2026), Cmd::Outfit(w) if w == "kerja"));
        assert!(matches!(parse_command("kapi ganti baju jadi piyama", 2026), Cmd::Outfit(w) if w == "piyama"));
        assert!(matches!(parse_command("baju", 2026), Cmd::Outfit(w) if w.is_empty()));
        assert!(matches!(parse_command("kapi matikan suara", 2026), Cmd::Voice(false)));
        assert!(matches!(parse_command("ulangi", 2026), Cmd::Repeat));
        assert!(matches!(parse_command("diam", 2026), Cmd::Mute(true)));
    }

    #[test]
    fn dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        let d = days_from_civil(2026, 12, 16);
        assert_eq!(civil_from_days(d), (2026, 12, 16));
        assert_eq!(weekday(d), 2); // Wednesday
        assert_eq!(weekday(days_from_civil(2026, 12, 21)), 0); // Monday
        assert_eq!(parse_date("2026-02-30", 2026), None);
        assert_eq!(parse_date("17/12", 2026), Some(d + 1));
        assert_eq!(day_label(d + 1, d), "besok");
        assert_eq!(day_label(d + 8, d), "Kamis, 24 Des");
    }

    #[test]
    fn schedule_lines() {
        let txt = "# komentar\n2026-12-17 09:00 Kuliah PPBO\nharian 21:00 Siapkan tas\nsetiap senin jam 07:00 Upacara\nhari kerja 06:30 Bangun\njumat 13.00 - Ibadah\nrusak\n";
        let e = parse_schedule(txt, 2026);
        assert_eq!(e.len(), 5);
        assert_eq!(e[0].repeat, Repeat::Once(days_from_civil(2026, 12, 17)));
        assert_eq!(e[0].text, "Kuliah PPBO");
        assert_eq!(e[1].repeat, Repeat::Daily);
        assert_eq!(e[2].repeat, Repeat::Weekly(0));
        assert_eq!(e[3].repeat, Repeat::Weekdays);
        assert_eq!(e[4].text, "Ibadah");
        for x in &e {
            assert_eq!(parse_entry(&x.line(), 2026).as_ref(), Some(x));
        }
        let now = at(2026, 12, 16, 20, 0);
        let due = due_between(&e, now, now + 60);
        assert_eq!(due.len(), 1);
        assert_eq!(e[due[0].1].text, "Siapkan tas");
        // Thursday 17 Dec: class at 9, alarm 6:30, bag 21:00
        let day = day_list(&e, days_from_civil(2026, 12, 17));
        let names: Vec<&str> = day.iter().map(|(_, k)| e[*k].text.as_str()).collect();
        assert_eq!(names, ["Bangun", "Kuliah PPBO", "Siapkan tas"]);
        assert_eq!(next_today(&e, at(2026, 12, 17, 7, 0)).map(|x| x.1), Some(0));
    }

    #[test]
    fn plans() {
        let now = at(2026, 12, 16, 14, 0); // Wednesday 14:00
        let r = |s: &str| resolve(&parse_plan(s, 2026), now);
        let e = r("15 menit lagi minum air").unwrap();
        assert_eq!((e.min, e.text.as_str()), (14 * 60 + 15, "minum air"));
        let e = r("aku untuk angkat jemuran setengah jam lagi").unwrap();
        assert_eq!((e.min, e.text.as_str()), (14 * 60 + 30, "angkat jemuran"));
        let e = r("besok jam 8 pagi kuliah PPBO").unwrap();
        assert_eq!(e.repeat, Repeat::Once(day_of(now) + 1));
        assert_eq!((e.min, e.text.as_str()), (8 * 60, "kuliah PPBO"));
        let e = r("jam 9 kerjakan laporan").unwrap();
        assert_eq!((e.min, e.repeat.clone()), (21 * 60, Repeat::Once(day_of(now))));
        let e = r("jam 9 malam telepon ibu").unwrap();
        assert_eq!(e.min, 21 * 60);
        assert_eq!(e.text, "telepon ibu");
        let e = r("jam 10 siang belanja").unwrap();
        assert_eq!((e.min, e.repeat.clone()), (10 * 60, Repeat::Once(day_of(now) + 1)));
        let e = r("jam 1 malam matikan laptop").unwrap();
        assert_eq!((e.min, e.repeat.clone()), (60, Repeat::Once(day_of(now) + 1)));
        let e = r("jam 1 siang makan").unwrap();
        assert_eq!(e.repeat, Repeat::Once(day_of(now) + 1));
        assert_eq!(e.min, 13 * 60);
        let e = r("tiap senin 07:00 upacara").unwrap();
        assert_eq!((e.repeat, e.min), (Repeat::Weekly(0), 7 * 60));
        let e = r("setiap hari jam 21:30 siapkan tas").unwrap();
        assert_eq!(e.repeat, Repeat::Daily);
        let e = r("hari kerja 06:00 olahraga").unwrap();
        assert_eq!(e.repeat, Repeat::Weekdays);
        assert_eq!(e.text, "olahraga");
        let e = r("rabu 10:00 rapat").unwrap(); // today is Wednesday and 10:00 has passed
        assert_eq!(e.repeat, Repeat::Once(day_of(now) + 7));
        let e = r("nanti malam belajar").unwrap();
        assert_eq!(e.min, 19 * 60);
        let e = r("2 jam lagi cek oven").unwrap();
        assert_eq!(e.min, 16 * 60);
        let e = r("tanggal 24/12 08:00 ke gereja").unwrap();
        assert_eq!(e.repeat, Repeat::Once(days_from_civil(2026, 12, 24)));
        assert_eq!(e.text, "ke gereja");
        assert_eq!(r("minum air"), Err("jam"));
        assert_eq!(r("2026-12-01 08:00 lewat"), Err("lewat"));
        // "pagi" alone in the message stays part of the message
        let e = r("10 menit lagi siram tanaman pagi").unwrap();
        assert_eq!(e.text, "siram tanaman pagi");
    }

    #[test]
    fn commands() {
        let p = |s: &str| parse_command(s, 2026);
        assert_eq!(p("bantuan"), Cmd::Help);
        assert_eq!(p("Kapi, jam berapa?"), Cmd::Time);
        assert_eq!(p("hari apa sekarang"), Cmd::Date);
        assert_eq!(p("makasih ya"), Cmd::Thanks);
        assert_eq!(p("halo"), Cmd::Hello);
        assert_eq!(p("apa kabar kapi"), Cmd::HowAreYou);
        assert_eq!(p("lagi capek"), Cmd::Mood(Mood::Tired));
        assert_eq!(p("2"), Cmd::Pick(2));
        assert_eq!(p("buka folder Unduhan"), Cmd::Open("Unduhan".into()));
        assert_eq!(p("tolong buka laporan akhir"), Cmd::Open("laporan akhir".into()));
        assert_eq!(p("buka catatan"), Cmd::NotesOpen);
        assert_eq!(p("buka jadwal"), Cmd::ScheduleOpen);
        assert_eq!(p("cari file proposal"), Cmd::Find("proposal".into()));
        assert_eq!(p("catat beli kertas A4"), Cmd::Note("beli kertas A4".into()));
        assert_eq!(p("catatan"), Cmd::Notes);
        assert_eq!(p("hapus catatan 3"), Cmd::NoteDelete(3));
        assert_eq!(p("hapus jadwal 2"), Cmd::Delete(2));
        assert_eq!(p("jadwal"), Cmd::List(0));
        assert_eq!(p("jadwal besok"), Cmd::List(1));
        assert_eq!(p("semua jadwal"), Cmd::ListAll);
        assert_eq!(p("fokus 50"), Cmd::Focus(Some(50)));
        assert_eq!(p("fokus"), Cmd::Focus(None));
        assert_eq!(p("stop"), Cmd::FocusStop);
        assert_eq!(p("mode game"), Cmd::Mode("game".into()));
        assert_eq!(p("diam"), Cmd::Mute(true));
        assert_eq!(p("boleh komentar"), Cmd::Mute(false));
        assert_eq!(p("asdf qwer"), Cmd::Unknown);
        match p("ingatkan 15 menit lagi minum air") {
            Cmd::Remind(plan) => assert_eq!((plan.after_min, plan.text.as_str()), (Some(15), "minum air")),
            x => panic!("{x:?}"),
        }
        match p("jadwal senin 07:00 upacara") {
            Cmd::Remind(plan) => assert_eq!(plan.day, DaySpec::Weekday(0)),
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn files_and_notes() {
        assert_eq!(match_score("Laporan_Akhir.docx", "laporan akhir"), Some(0));
        assert_eq!(match_score("laporan akhir revisi.pdf", "laporan akhir"), Some(1));
        assert_eq!(match_score("Bab 2 laporan.docx", "laporan"), Some(2));
        assert_eq!(match_score("akhir-laporan-v2.docx", "laporan akhir"), Some(3));
        assert_eq!(match_score("foto.png", "laporan"), None);
        let now = at(2026, 12, 16, 21, 5);
        let l = note_line(now, "beli kertas");
        assert_eq!(l, "2026-12-16 21:05  beli kertas");
        let n = notes_of(&format!("{l}\nide tanpa tanggal\n"));
        assert_eq!(n[0], ("2026-12-16 21:05".into(), "beli kertas".into()));
        assert_eq!(n[1].1, "ide tanpa tanggal");
    }

    #[test]
    fn lines() {
        let l = Lines::parse("[pagi]\nPagi bos{, nama}!\n[ kosong ]\n");
        assert_eq!(l.all("pagi"), vec!["Pagi bos{, nama}!"]);
        assert!(l.all("kosong").is_empty());
        assert!(!l.all("siang").is_empty());
        assert_eq!(fill(&l.pick("pagi", 7, ""), "Matthew", &[]), "Pagi bos, Matthew!");
        assert_eq!(fill("Pagi{, nama}! {n}%", "", &[("n", "20")]), "Pagi! 20%");
        for (k, v) in BUILTIN {
            assert!(!v.is_empty(), "{k}");
        }
        let a = Lines::default();
        let first = a.pick("musik", 0, "");
        assert_ne!(a.pick("musik", 0, &first), first);
    }
}
