//! Looking at the desktop around the island: which window sits under it, what colour its title bar is,
//! and reserving a strip of the screen (an "app bar") so maximized windows start below the island.

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CAPTION_BUTTON_BOUNDS, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC, CLR_INVALID};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the island finds where it sits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ctx {
    /// Nothing under it but the desktop (or a window well below it).
    Free,
    /// A maximized (or top-filling) window: the island tucks into its title bar strip.
    /// `band` is the strip's height in pixels from the top of the work area, `color` the strip's colour.
    Strip { band: i32, color: u32 },
    /// A normal window whose top edge reaches under the island: the island steps aside.
    Overlap,
}

fn rect_of(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err()
            || r.right <= r.left
        {
            GetWindowRect(hwnd, &mut r).ok()?;
        }
    }
    Some(r)
}

pub fn class_of(hwnd: HWND) -> String {
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut cls) } as usize;
    String::from_utf16_lossy(&cls[..n])
}

pub fn cloaked(hwnd: HWND) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut v as *mut _ as *mut _, 4).is_ok() && v != 0 }
}

fn intersects(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Reads one screen pixel as 0xAARRGGBB.
pub fn screen_pixel(x: i32, y: i32) -> Option<u32> {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y);
        ReleaseDC(None, dc);
        if c.0 == CLR_INVALID {
            return None;
        }
        let (r, g, b) = (c.0 & 0xFF, (c.0 >> 8) & 0xFF, (c.0 >> 16) & 0xFF);
        Some(0xFF00_0000 | (r << 16) | (g << 8) | b)
    }
}

pub fn luminance(c: u32) -> f32 {
    let f = |s: u32| ((c >> s) & 0xFF) as f32 / 255.0;
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}

/// Finds the top-most real window that reaches into `spot` (the island's resting place, screen pixels)
/// and says how the island should behave. `area_top` is the top of the work area, `scale` the DPI scale.
pub fn scan(own: &[HWND], spot: RECT, area_top: i32, scale: f32) -> Ctx {
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        let mut guard = 0;
        while !h.0.is_null() && guard < 2000 {
            guard += 1;
            let next = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
            let skip = own.contains(&h)
                || !IsWindowVisible(h).as_bool()
                || IsIconic(h).as_bool()
                || cloaked(h);
            if !skip {
                let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
                let overlay = ex & WS_EX_TRANSPARENT.0 != 0 || (ex & WS_EX_NOACTIVATE.0 != 0 && ex & WS_EX_TOPMOST.0 != 0);
                let tool = ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0;
                if !overlay && !tool {
                    if let Some(r) = rect_of(h) {
                        if intersects(&r, &spot) {
                            let cls = class_of(h);
                            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                                return Ctx::Free;
                            }
                            let tops = r.top <= area_top + (4.0 * scale) as i32;
                            let spans = r.left <= spot.left && r.right >= spot.right;
                            if tops && spans {
                                let band = band_height(h, &cls, area_top, scale);
                                return Ctx::Strip { band, color: 0 };
                            }
                            return Ctx::Overlap;
                        }
                    }
                }
            }
            h = next;
        }
        Ctx::Free
    }
}

/// How tall the title bar (or browser tab strip) of a window at the top of the screen is, in pixels.
fn band_height(hwnd: HWND, cls: &str, area_top: i32, scale: f32) -> i32 {
    let lo = (22.0 * scale) as i32;
    let hi = (64.0 * scale) as i32;
    unsafe {
        let mut cb = RECT::default();
        let mut wr = RECT::default();
        if DwmGetWindowAttribute(hwnd, DWMWA_CAPTION_BUTTON_BOUNDS, &mut cb as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_ok()
            && cb.bottom > cb.top
            && GetWindowRect(hwnd, &mut wr).is_ok()
        {
            let band = wr.top + cb.bottom - area_top;
            if (lo..=hi).contains(&band) && !cls.starts_with("Chrome_WidgetWin") && !cls.starts_with("Mozilla") {
                return band;
            }
        }
    }
    // browsers draw their own tab strip, about 40 px tall at 100 %
    if cls.starts_with("Chrome_WidgetWin") || cls.starts_with("Mozilla") {
        return (40.0 * scale).round() as i32;
    }
    ((32.0 * scale).round() as i32).clamp(lo, hi)
}

/// Reads the colour of the title strip on both sides of the island and picks the one that looks like
/// empty strip (browsers put tabs on the left, so the right side usually wins).
pub fn strip_color(left_x: i32, right_x: i32, y: i32) -> Option<u32> {
    let r = screen_pixel(right_x, y);
    let l = screen_pixel(left_x, y);
    match (l, r) {
        (Some(a), Some(b)) => {
            if (luminance(a) - luminance(b)).abs() < 0.04 {
                Some(b)
            } else {
                // a tab is usually lighter than the empty strip around it in dark themes, darker in light ones
                let dark = luminance(b) < 0.5;
                Some(if (luminance(a) < luminance(b)) == dark { a } else { b })
            }
        }
        (a, b) => b.or(a),
    }
}

/// A strip reserved at the top of the screen, so maximized windows start below the island.
pub struct AppBar {
    hwnd: HWND,
    pub rc: RECT,
    height: i32,
}

impl AppBar {
    pub fn new(hwnd: HWND, msg: u32) -> Option<AppBar> {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: msg,
            ..Default::default()
        };
        if unsafe { SHAppBarMessage(ABM_NEW, &mut abd) } == 0 {
            return None;
        }
        Some(AppBar { hwnd, rc: RECT::default(), height: 0 })
    }

    /// Reserves `height` pixels along the top of `monitor`.
    pub fn place(&mut self, monitor: RECT, height: i32) {
        self.height = height;
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.hwnd,
            uEdge: ABE_TOP,
            rc: RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.top + height },
            ..Default::default()
        };
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            // another bar (a taskbar at the top) may push ours down; keep our height below it
            abd.rc.bottom = abd.rc.top + height;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        self.rc = abd.rc;
    }

    pub fn height(&self) -> i32 {
        self.height
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        let mut abd = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, ..Default::default() };
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
    }
}

#[allow(dead_code)]
const _TRAY: windows::core::PCWSTR = w!("Shell_TrayWnd");
