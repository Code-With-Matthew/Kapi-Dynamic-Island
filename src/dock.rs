//! The app row of the control centre: open windows grouped by program, plus pinned programs.
//! It reads what the taskbar would show, and switches to, minimizes, starts or closes programs.

use std::collections::HashMap;
use std::path::Path;

use windows::core::{w, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, FILE_FLAGS_AND_ATTRIBUTES};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gfx;
use crate::shell;

/// One button in the app row.
pub struct Item {
    /// what groups windows together: the program's path in lower case (or "uwp:<window>" when unknown)
    pub key: String,
    /// the program (or shortcut) to start for a new window
    pub path: String,
    pub name: String,
    /// open windows, front-most first, with their titles
    pub windows: Vec<(HWND, String)>,
    pub pinned: bool,
}

impl Item {
    pub fn running(&self) -> bool {
        !self.windows.is_empty()
    }

    /// A program installed from the Microsoft Store cannot be started from its file or pinned by path.
    pub fn can_pin(&self) -> bool {
        !self.key.starts_with("uwp:") && !self.path.to_ascii_lowercase().contains("\\windowsapps\\")
    }
}

struct Look {
    name: String,
    icon: Option<gfx::Image>,
}

pub struct Dock {
    pub items: Vec<Item>,
    /// keys in the order they first appeared, so buttons do not jump around
    order: Vec<String>,
    cache: HashMap<String, Look>,
    icon_px: i32,
    /// group of the window that was in front when the row was last read
    pub front: Option<String>,
}

impl Dock {
    pub fn new() -> Dock {
        Dock { items: Vec::new(), order: Vec::new(), cache: HashMap::new(), icon_px: 0, front: None }
    }

    pub fn icon(&self, key: &str) -> Option<&gfx::Image> {
        self.cache.get(key).and_then(|l| l.icon.as_ref())
    }

    /// Reads the open windows again. `pinned` holds paths of programs or shortcuts from the settings.
    pub fn refresh(&mut self, own: &[HWND], pinned: &[String], icon_px: i32) {
        if icon_px != self.icon_px {
            self.cache.clear();
            self.icon_px = icon_px;
        }
        let wins = top_windows(own);
        let fg = unsafe { GetForegroundWindow() };
        self.front = None;
        let mut items: Vec<Item> = Vec::new();
        // pinned programs first, in the order written in the settings
        for p in pinned {
            let target = resolve(p);
            let key = target.to_ascii_lowercase();
            if items.iter().any(|i| i.key == key) {
                continue;
            }
            let look_key = key.clone();
            let name = if p.to_ascii_lowercase().ends_with(".lnk") {
                Path::new(p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
            } else {
                String::new()
            };
            self.ensure_look(&look_key, p, None, &name);
            items.push(Item { key, path: p.clone(), name: self.cache[&look_key].name.clone(), windows: Vec::new(), pinned: true });
        }
        for w in wins {
            if let Some(i) = items.iter_mut().find(|i| i.key == w.key) {
                i.windows.push((w.hwnd, w.title.clone()));
            } else {
                self.ensure_look(&w.key, &w.path, if w.uwp { Some(w.hwnd) } else { None }, if w.uwp { &w.title } else { "" });
                items.push(Item {
                    key: w.key.clone(),
                    path: w.path.clone(),
                    name: self.cache[&w.key].name.clone(),
                    windows: vec![(w.hwnd, w.title.clone())],
                    pinned: false,
                });
            }
            if w.hwnd == fg {
                self.front = Some(w.key.clone());
            }
        }
        // running programs that are not pinned keep the order in which they first appeared
        for i in items.iter().filter(|i| !i.pinned) {
            if !self.order.contains(&i.key) {
                self.order.push(i.key.clone());
            }
        }
        self.order.retain(|k| items.iter().any(|i| &i.key == k && !i.pinned));
        let (mut pins, mut rest): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| i.pinned);
        rest.sort_by_key(|i| self.order.iter().position(|k| *k == i.key).unwrap_or(usize::MAX));
        pins.append(&mut rest);
        self.items = pins;
        // forget pictures of programs that are gone, so memory stays small
        if self.cache.len() > 64 {
            let keep: Vec<String> = self.items.iter().map(|i| i.key.clone()).collect();
            self.cache.retain(|k, _| keep.contains(k));
        }
    }

    fn ensure_look(&mut self, key: &str, path: &str, hwnd: Option<HWND>, fallback_name: &str) {
        if self.cache.contains_key(key) {
            return;
        }
        let name = if !fallback_name.is_empty() { fallback_name.to_string() } else { friendly_name(path) };
        let px = self.icon_px.max(16);
        let mut icon = hwnd.and_then(|h| window_icon(h, px));
        if icon.is_none() {
            icon = file_icon(path, px);
        }
        if icon.is_none() {
            if let Some(h) = hwnd {
                icon = window_icon(h, px);
            }
        }
        self.cache.insert(key.to_string(), Look { name, icon });
    }
}

struct Win {
    hwnd: HWND,
    key: String,
    path: String,
    title: String,
    uwp: bool,
}

/// Windows that the taskbar would show, front-most first.
fn top_windows(own: &[HWND]) -> Vec<Win> {
    let mut all: Vec<HWND> = Vec::new();
    unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<HWND>);
        v.push(h);
        TRUE
    }
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
    }
    let mut out = Vec::new();
    for h in all {
        if own.contains(&h) || !is_app_window(h) {
            continue;
        }
        let title = window_title(h);
        let (path, uwp) = match exe_of_window(h) {
            Some(p) => {
                let uwp = p.to_ascii_lowercase().ends_with("\\applicationframehost.exe");
                (p, uwp)
            }
            None => continue,
        };
        let key = if uwp { format!("uwp:{}", title.to_ascii_lowercase()) } else { path.to_ascii_lowercase() };
        out.push(Win { hwnd: h, key, path, title, uwp });
    }
    out
}

/// The same rule Alt+Tab and the taskbar use, roughly: visible, not hidden by the system, a real app window with a title.
pub fn is_app_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || shell::cloaked(h) {
            return false;
        }
        if GetWindowTextLengthW(h) == 0 {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let app = ex & WS_EX_APPWINDOW.0 != 0;
        if !app {
            if ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0 {
                return false;
            }
            if GetWindow(h, GW_OWNER).is_ok_and(|o| !o.0.is_null()) {
                return false;
            }
        }
        let cls = shell::class_of(h);
        !matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "DynamicIslandRingan"
        )
    }
}

pub fn window_title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn exe_of_pid(pid: u32) -> Option<String> {
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(proc);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// The program file behind a window. Store apps live inside a frame window; look for the app inside it.
pub fn exe_of_window(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let path = exe_of_pid(pid)?;
        if path.to_ascii_lowercase().ends_with("\\applicationframehost.exe") {
            let mut found = (pid, 0u32);
            unsafe extern "system" fn child(c: HWND, lp: LPARAM) -> BOOL {
                let f = &mut *(lp.0 as *mut (u32, u32));
                let mut p = 0u32;
                GetWindowThreadProcessId(c, Some(&mut p));
                if p != 0 && p != f.0 {
                    f.1 = p;
                    return FALSE;
                }
                TRUE
            }
            let _ = EnumChildWindows(h, Some(child), LPARAM(&mut found as *mut _ as isize));
            if found.1 != 0 {
                if let Some(real) = exe_of_pid(found.1) {
                    return Some(real);
                }
            }
        }
        Some(path)
    }
}

/// The name a program gives itself ("Google Chrome", "Visual Studio Code"), or its file name.
pub fn friendly_name(path: &str) -> String {
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let target = if path.to_ascii_lowercase().ends_with(".lnk") { return stem } else { path };
    unsafe {
        let wide = gfx::wide(target);
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return title_case(&stem);
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, data.as_mut_ptr() as *mut _).is_err() {
            return title_case(&stem);
        }
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut langs: Vec<(u16, u16)> = Vec::new();
        if VerQueryValueW(data.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() && !ptr.is_null() {
            let n = len as usize / 4;
            let p = ptr as *const u16;
            for i in 0..n {
                langs.push((*p.add(i * 2), *p.add(i * 2 + 1)));
            }
        }
        langs.push((0x0409, 0x04B0));
        langs.push((0x0409, 0x04E4));
        for (lang, cp) in langs {
            let q = gfx::wide(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", lang, cp));
            let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut l = 0u32;
            if VerQueryValueW(data.as_ptr() as *const _, PCWSTR(q.as_ptr()), &mut p, &mut l).as_bool() && !p.is_null() && l > 1 {
                let s = std::slice::from_raw_parts(p as *const u16, l as usize);
                let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                let name = String::from_utf16_lossy(&s[..end]).trim().to_string();
                if !name.is_empty() && name.len() <= 40 {
                    return name;
                }
            }
        }
    }
    title_case(&stem)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The program a shortcut points to (so a pinned shortcut and its open windows share one button).
fn resolve(path: &str) -> String {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return path.to_string();
    }
    unsafe {
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return path.to_string() };
        let Ok(file) = link.cast::<IPersistFile>() else { return path.to_string() };
        let wide = gfx::wide(path);
        if file.Load(PCWSTR(wide.as_ptr()), STGM_READ).is_err() {
            return path.to_string();
        }
        let mut buf = vec![0u16; 1024];
        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
            if n > 0 {
                return String::from_utf16_lossy(&buf[..n]);
            }
        }
        path.to_string()
    }
}

/// The program's own picture at about `px` pixels, from the system's large icon list.
fn file_icon(path: &str, px: i32) -> Option<gfx::Image> {
    unsafe {
        let wide = gfx::wide(path);
        let mut sfi = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        if r == 0 {
            return None;
        }
        let list_kind = if px > 48 { SHIL_JUMBO } else { SHIL_EXTRALARGE };
        let list: IImageList = SHGetImageList(list_kind as i32).ok()?;
        let icon = list.GetIcon(sfi.iIcon, ILD_TRANSPARENT.0).ok()?;
        let img = icon_to_image(icon, px);
        let _ = DestroyIcon(icon);
        img
    }
}

/// The picture a window shows in its title bar (used for Store apps, whose program file has no good icon).
fn window_icon(h: HWND, px: i32) -> Option<gfx::Image> {
    unsafe {
        for kind in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
            let mut r = 0usize;
            let ok = SendMessageTimeoutW(h, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 60, Some(&mut r));
            if ok.0 != 0 && r != 0 {
                if let Some(img) = icon_to_image(HICON(r as *mut _), px) {
                    return Some(img);
                }
            }
        }
        let c = GetClassLongPtrW(h, GCLP_HICON);
        if c != 0 {
            return icon_to_image(HICON(c as *mut _), px);
        }
        None
    }
}

/// Draws an icon twice, on black and on white, and works out its see-through edges from the difference.
fn icon_to_image(icon: HICON, px: i32) -> Option<gfx::Image> {
    unsafe {
        let screen = GetDC(None);
        let hdc = CreateCompatibleDC(screen);
        ReleaseDC(None, screen);
        let Some((bmp, bits)) = gfx::dib(hdc, px, px) else {
            let _ = DeleteDC(hdc);
            return None;
        };
        let old = SelectObject(hdc, bmp);
        let n = (px * px) as usize;
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, n);
        let mut on_black = vec![0u32; n];
        let mut ok = true;
        for (fill, store) in [(0u32, true), (0x00FF_FFFFu32, false)] {
            pixels.fill(fill);
            if DrawIconEx(hdc, 0, 0, icon, px, px, 0, None, DI_NORMAL).is_err() {
                ok = false;
                break;
            }
            let _ = GdiFlush();
            if store {
                on_black.copy_from_slice(pixels);
            }
        }
        let mut out = vec![0u32; n];
        if ok {
            for i in 0..n {
                let b = on_black[i];
                let wt = pixels[i];
                let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as i32;
                // white minus black is how much of the background shows through
                let through = ((ch(wt, 16) - ch(b, 16)) + (ch(wt, 8) - ch(b, 8)) + (ch(wt, 0) - ch(b, 0))) / 3;
                let a = (255 - through).clamp(0, 255) as u32;
                let cl = |s: u32| (ch(b, s) as u32).min(a);
                out[i] = (a << 24) | (cl(16) << 16) | (cl(8) << 8) | cl(0);
            }
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(hdc);
        if !ok || out.iter().all(|p| p >> 24 == 0) {
            return None;
        }
        gfx::Image::from_raw(px, px, out)
    }
}

/// Brings a window to the front (restoring it if it was minimized).
pub fn focus(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        if !SetForegroundWindow(h).as_bool() {
            SwitchToThisWindow(h, true);
        }
    }
}

/// What a click on a button does, like the taskbar: start it, bring it forward, step through its windows, or minimize it.
pub fn activate(item: &Item) {
    let Some(&(first, _)) = item.windows.first() else {
        launch(&item.path);
        return;
    };
    unsafe {
        let fg = GetForegroundWindow();
        if item.windows.iter().any(|(h, _)| *h == fg) {
            if item.windows.len() == 1 {
                let _ = ShowWindow(fg, SW_MINIMIZE);
            } else if let Some(&(back, _)) = item.windows.last() {
                // windows are listed front-most first, so the last one has been behind the longest:
                // each click brings the next one forward
                focus(back);
            }
            return;
        }
    }
    focus(first);
}

pub fn launch(path: &str) {
    let wide = gfx::wide(path);
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

/// Asks every window of the program to close (the program may still ask to save first).
pub fn close_all(item: &Item) {
    for (h, _) in &item.windows {
        unsafe {
            let _ = PostMessageW(*h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Just the file name of the program in front, in lower case ("code.exe"), for modes and time counting.
pub fn front_exe() -> Option<(HWND, String)> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return None;
        }
        let p = exe_of_window(fg)?;
        Some((fg, p))
    }
}
