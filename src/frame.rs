//! A frame clock that ticks with the screen's refresh (vsync), so movement is as smooth as the display allows.
//! It only runs while something on the island moves; when all is still, the thread sleeps and costs nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

struct Shared {
    run: Mutex<bool>,
    wake: Condvar,
    /// a frame message is waiting in the queue; do not post another until it is handled
    pending: AtomicBool,
}

pub struct FrameClock {
    shared: Arc<Shared>,
    on: bool,
}

impl FrameClock {
    pub fn start(hwnd: HWND, msg: u32) -> FrameClock {
        let shared = Arc::new(Shared { run: Mutex::new(false), wake: Condvar::new(), pending: AtomicBool::new(false) });
        let s = shared.clone();
        let raw = hwnd.0 as isize;
        std::thread::spawn(move || loop {
            {
                let mut run = s.run.lock().unwrap_or_else(|e| e.into_inner());
                while !*run {
                    run = s.wake.wait(run).unwrap_or_else(|e| e.into_inner());
                }
            }
            // DwmFlush returns once the compositor has shown the next frame, about every 16.7 ms on a 60 Hz screen
            if unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(16));
            }
            if !s.pending.swap(true, Ordering::AcqRel) {
                unsafe {
                    if PostMessageW(HWND(raw as *mut _), msg, WPARAM(0), LPARAM(0)).is_err() {
                        s.pending.store(false, Ordering::Release);
                    }
                }
            }
        });
        FrameClock { shared, on: false }
    }

    /// Call when the frame message is handled, so the next one can be posted.
    pub fn done(&self) {
        self.shared.pending.store(false, Ordering::Release);
    }

    pub fn running(&self) -> bool {
        self.on
    }

    pub fn set(&mut self, on: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        let mut run = self.shared.run.lock().unwrap_or_else(|e| e.into_inner());
        *run = on;
        self.shared.wake.notify_all();
    }

}
