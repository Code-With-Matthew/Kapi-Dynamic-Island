//! The "Tanya Kapi" box: a small dark window under the island with one text field.
//! Enter sends the line to Kapi, the answer shows below it, Esc or a click elsewhere closes it.

use std::cell::RefCell;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::wide;

/// Posted to the box when a file search in the background has finished.
pub const WM_APP_FOUND: u32 = WM_APP + 20;

const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const BG: u32 = 0x001E1C1C; // COLORREF is 0x00BBGGRR
const FIELD: u32 = 0x002E2C2C;
const LINE: u32 = 0x00443F3F;
const TEXT: u32 = 0x00FFFFFF;
const MUTED: u32 = 0x009A9590;
const ACCENT: u32 = 0x00FF840A;
const EDIT_ID: isize = 77;

const HINT: &str = "Coba: ingatkan 15 menit lagi minum air · catat ide tugas · buka unduhan · jadwal besok · bantuan";

struct Ask {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    font_small: HFONT,
    bg: HBRUSH,
    field: HBRUSH,
    old_edit: isize,
    scale: f32,
    you: String,
    answer: String,
    history: Vec<String>,
    hist_pos: usize,
    width: i32,
    /// where the box hangs from (centre x, top y), or where it stands on (bottom y) when the island is low on the screen
    anchor: (i32, i32, bool),
}

thread_local! {
    static ASK: RefCell<Option<Ask>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Ask) -> R) -> Option<R> {
    ASK.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => g.as_mut().map(f),
        Err(_) => None,
    })
}

fn s(scale: f32, v: f32) -> i32 {
    (v * scale).round() as i32
}

pub fn is_open() -> bool {
    with(|a| unsafe { IsWindowVisible(a.hwnd).as_bool() }).unwrap_or(false)
}

pub fn hwnd() -> HWND {
    with(|a| a.hwnd).unwrap_or_default()
}

pub fn close() {
    if let Some(h) = with(|a| a.hwnd) {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

/// Shows the box with its centre at `cx`, hanging from `y` (or standing on `y` when `up`).
pub fn open(cx: i32, y: i32, up: bool, scale: f32) {
    let exists = with(|_| ()).is_some();
    if !exists {
        create(scale);
    }
    let rebuild = with(|a| (a.scale - scale).abs() > 0.01).unwrap_or(false);
    if rebuild {
        destroy();
        create(scale);
    }
    with(|a| a.anchor = (cx, y, up));
    place();
    if let Some((h, e)) = with(|a| (a.hwnd, a.edit)) {
        unsafe {
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetForegroundWindow(h);
            let _ = SetFocus(e);
            SendMessageW(e, EM_SETSEL, WPARAM(0), LPARAM(-1));
        }
    }
}

/// Changes the answer under the field (also used when a search in the background ends).
pub fn set_answer(text: &str) {
    with(|a| a.answer = text.to_string());
    place();
}

fn destroy() {
    let old = ASK.with(|a| a.borrow_mut().take());
    if let Some(a) = old {
        unsafe {
            let _ = DestroyWindow(a.hwnd);
            let _ = DeleteObject(a.font);
            let _ = DeleteObject(a.font_small);
            let _ = DeleteObject(a.bg);
            let _ = DeleteObject(a.field);
        }
    }
}

unsafe fn make_font(px: i32, bold: bool) -> HFONT {
    CreateFontW(
        -px,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        CLEARTYPE_QUALITY.0 as u32,
        0,
        w!("Segoe UI"),
    )
}

fn create(scale: f32) {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("KapiAskBox");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_box),
            hInstance: inst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let width = s(scale, 470.0);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class,
            w!("Tanya Kapi"),
            WS_POPUP,
            0,
            0,
            width,
            s(scale, 120.0),
            None,
            None,
            inst,
            None,
        ) else {
            return;
        };
        // rounded corners on Windows 11 (ignored on Windows 10)
        let round: u32 = 2;
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(33), &round as *const u32 as *const _, 4);
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            10,
            10,
            hwnd,
            HMENU(EDIT_ID as *mut _),
            inst,
            None,
        )
        .unwrap_or_default();
        let font = make_font(s(scale, 15.0), false);
        let font_small = make_font(s(scale, 12.5), false);
        SendMessageW(edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        let cue = wide("Ketik perintah untuk Kapi…");
        SendMessageW(edit, 0x1501 /* EM_SETCUEBANNER */, WPARAM(1), LPARAM(cue.as_ptr() as isize));
        SendMessageW(edit, EM_SETLIMITTEXT, WPARAM(300), LPARAM(0));
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, proc_edit as *const () as usize as isize);
        let a = Ask {
            hwnd,
            edit,
            font,
            font_small,
            bg: CreateSolidBrush(COLORREF(BG)),
            field: CreateSolidBrush(COLORREF(FIELD)),
            old_edit: old,
            scale,
            you: String::new(),
            answer: String::new(),
            history: Vec::new(),
            hist_pos: 0,
            width,
            anchor: (0, 0, false),
        };
        ASK.with(|g| *g.borrow_mut() = Some(a));
    }
}

/// Height the answer needs at the box's width.
unsafe fn text_height(hdc: HDC, font: HFONT, text: &str, width: i32) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let old = SelectObject(hdc, font);
    let mut ws = wide(text);
    ws.pop();
    let mut rc = RECT { left: 0, top: 0, right: width, bottom: 0 };
    DrawTextW(hdc, &mut ws, &mut rc, DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX | DT_EXPANDTABS);
    SelectObject(hdc, old);
    rc.bottom
}

struct Layout {
    pad: i32,
    title_h: i32,
    field_y: i32,
    field_h: i32,
    you_y: i32,
    you_h: i32,
    ans_y: i32,
    ans_h: i32,
    total: i32,
}

fn layout(a: &Ask) -> Layout {
    let sc = a.scale;
    let pad = s(sc, 14.0);
    let title_h = s(sc, 18.0);
    let field_y = pad + title_h + s(sc, 8.0);
    let field_h = s(sc, 36.0);
    let inner = a.width - pad * 2;
    unsafe {
        let hdc = GetDC(a.hwnd);
        let you = if a.you.is_empty() { String::new() } else { format!("Kamu: {}", a.you) };
        let you_h = text_height(hdc, a.font_small, &you, inner);
        let ans = if a.answer.is_empty() { HINT.to_string() } else { a.answer.clone() };
        let font = if a.answer.is_empty() { a.font_small } else { a.font };
        let ans_h = text_height(hdc, font, &ans, inner).min(s(sc, 380.0));
        ReleaseDC(a.hwnd, hdc);
        let you_y = field_y + field_h + s(sc, 10.0);
        let ans_y = you_y + if you_h > 0 { you_h + s(sc, 4.0) } else { 0 };
        Layout { pad, title_h, field_y, field_h, you_y, you_h, ans_y, ans_h, total: ans_y + ans_h + pad }
    }
}

/// Sizes and places the box for the current answer.
fn place() {
    let Some((hwnd, edit, (cx, y, up), width, l, sc)) = with(|a| (a.hwnd, a.edit, a.anchor, a.width, layout(a), a.scale)) else { return };
    unsafe {
        let mon = MonitorFromPoint(POINT { x: cx, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let wr = mi.rcWork;
        let x = (cx - width / 2).clamp(wr.left + 4, (wr.right - width - 4).max(wr.left + 4));
        let top = if up { y - l.total } else { y };
        let top = top.clamp(wr.top + 2, (wr.bottom - l.total - 2).max(wr.top + 2));
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, top, width, l.total, SWP_NOACTIVATE);
        let ex = l.pad + s(sc, 10.0);
        let eh = s(sc, 22.0);
        let _ = MoveWindow(edit, ex, l.field_y + (l.field_h - eh) / 2, width - ex * 2, eh, true);
        let _ = InvalidateRect(hwnd, None, true);
    }
}

fn send() {
    let Some(edit) = with(|a| a.edit) else { return };
    let text = unsafe {
        let n = GetWindowTextLengthW(edit);
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(edit, &mut buf);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        return;
    }
    with(|a| {
        a.you = text.clone();
        a.answer = "…".into();
        if a.history.last() != Some(&text) {
            a.history.push(text.clone());
            if a.history.len() > 30 {
                a.history.remove(0);
            }
        }
        a.hist_pos = a.history.len();
    });
    unsafe {
        let _ = SetWindowTextW(edit, w!(""));
    }
    let answer = crate::with_app(|app| app.kapi_answer(&text)).unwrap_or_default();
    // the command may have closed the box (it opened something else); the answer is still kept for next time
    set_answer(&answer);
}

fn recall(step: i32) {
    let Some((edit, line)) = with(|a| {
        if a.history.is_empty() {
            return (a.edit, None);
        }
        let n = a.history.len() as i32;
        let pos = (a.hist_pos as i32 + step).clamp(0, n);
        a.hist_pos = pos as usize;
        (a.edit, Some(a.history.get(pos as usize).cloned().unwrap_or_default()))
    }) else {
        return;
    };
    if let Some(line) = line {
        let w = wide(&line);
        unsafe {
            let _ = SetWindowTextW(edit, PCWSTR(w.as_ptr()));
            SendMessageW(edit, EM_SETSEL, WPARAM(line.encode_utf16().count()), LPARAM(-1));
        }
    }
}

unsafe extern "system" fn proc_edit(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let old = with(|a| a.old_edit).unwrap_or(0);
    match msg {
        WM_KEYDOWN if wp.0 as u16 == VK_RETURN.0 => {
            send();
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            close();
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 as u16 == VK_UP.0 => {
            recall(-1);
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 as u16 == VK_DOWN.0 => {
            recall(1);
            return LRESULT(0);
        }
        // no beep for Enter and Esc
        WM_CHAR if wp.0 == 13 || wp.0 == 27 => return LRESULT(0),
        _ => {}
    }
    if old == 0 {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let f: WNDPROC = std::mem::transmute(old);
    CallWindowProcW(f, hwnd, msg, wp, lp)
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let info = with(|a| {
        (
            layout(a),
            a.width,
            a.font,
            a.font_small,
            a.bg,
            a.field,
            if a.you.is_empty() { String::new() } else { format!("Kamu: {}", a.you) },
            a.answer.clone(),
            a.scale,
        )
    });
    if let Some((l, width, font, small, bg, field, you, answer, sc)) = info {
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        FillRect(hdc, &rc, bg);
        // a hairline frame, so the box stands out on a dark page too
        let pen = CreatePen(PS_SOLID, 1, COLORREF(LINE));
        let oldp = SelectObject(hdc, pen);
        let oldb = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = RoundRect(hdc, 0, 0, rc.right, rc.bottom, s(sc, 16.0), s(sc, 16.0));
        // the field
        SelectObject(hdc, field);
        let fpen = CreatePen(PS_SOLID, 1, COLORREF(ACCENT));
        SelectObject(hdc, fpen);
        let _ = RoundRect(hdc, l.pad, l.field_y, width - l.pad, l.field_y + l.field_h, s(sc, 12.0), s(sc, 12.0));
        SelectObject(hdc, oldb);
        SelectObject(hdc, oldp);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(fpen);
        SetBkMode(hdc, TRANSPARENT);
        let draw = |text: &str, f: HFONT, color: u32, y: i32, h: i32, flags: DRAW_TEXT_FORMAT| {
            if text.is_empty() {
                return;
            }
            let old = SelectObject(hdc, f);
            SetTextColor(hdc, COLORREF(color));
            let mut ws = wide(text);
            ws.pop();
            let mut r = RECT { left: l.pad, top: y, right: width - l.pad, bottom: y + h };
            DrawTextW(hdc, &mut ws, &mut r, flags | DT_NOPREFIX | DT_EXPANDTABS);
            SelectObject(hdc, old);
        };
        draw("Tanya Kapi", font, TEXT, l.pad, l.title_h, DT_SINGLELINE | DT_VCENTER | DT_LEFT);
        draw("Enter kirim · Esc tutup", small, MUTED, l.pad, l.title_h, DT_SINGLELINE | DT_VCENTER | DT_RIGHT);
        draw(&you, small, MUTED, l.you_y, l.you_h, DT_WORDBREAK);
        if answer.is_empty() {
            draw(HINT, small, MUTED, l.ans_y, l.ans_h, DT_WORDBREAK);
        } else {
            draw(&answer, font, TEXT, l.ans_y, l.ans_h, DT_WORDBREAK | DT_END_ELLIPSIS);
        }
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn proc_box(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wp.0 as *mut _);
            SetTextColor(hdc, COLORREF(TEXT));
            SetBkColor(hdc, COLORREF(FIELD));
            let b = with(|a| a.field).unwrap_or_default();
            LRESULT(b.0 as isize)
        }
        WM_ACTIVATE => {
            // a click anywhere else closes the box
            if (wp.0 & 0xFFFF) == 0 {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else if let Some(e) = with(|a| a.edit) {
                let _ = SetFocus(e);
            }
            LRESULT(0)
        }
        WM_SETFOCUS => {
            if let Some(e) = with(|a| a.edit) {
                let _ = SetFocus(e);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(e) = with(|a| a.edit) {
                let _ = SetFocus(e);
            }
            LRESULT(0)
        }
        WM_APP_FOUND => {
            if let Some(text) = crate::with_app(|app| app.kapi_found()) {
                if !text.is_empty() {
                    set_answer(&text);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
