//! System numbers for the control centre and the game pill: CPU, memory, graphics card and Wi-Fi.
//! A small thread samples them every two seconds, and only while something on screen shows them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Default)]
pub struct Stats {
    /// 0 to 100
    pub cpu: Option<f32>,
    pub ram: Option<f32>,
    /// used and total memory in GB
    pub ram_gb: Option<(f32, f32)>,
    pub gpu: Option<f32>,
    /// network name and signal (0 to 100); None when Wi-Fi is off or not connected
    pub wifi: Option<(String, u32)>,
    /// set once the first sample is in
    pub ready: bool,
}

struct Shared {
    want: AtomicBool,
    quit: AtomicBool,
    stats: Mutex<Stats>,
}

pub struct Sampler {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Sampler {
    pub fn start() -> Sampler {
        let shared = Arc::new(Shared { want: AtomicBool::new(false), quit: AtomicBool::new(false), stats: Mutex::new(Stats::default()) });
        let s2 = shared.clone();
        let thread = std::thread::Builder::new()
            .name("sysinfo".into())
            .spawn(move || run(s2))
            .ok();
        Sampler { shared, thread }
    }

    /// Turns sampling on while the numbers are on screen, and off again (the thread then sleeps without waking).
    pub fn want(&self, on: bool) {
        let was = self.shared.want.swap(on, Ordering::SeqCst);
        if on && !was {
            if let Some(t) = &self.thread {
                t.thread().unpark();
            }
        }
    }

    pub fn get(&self) -> Stats {
        self.shared.stats.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn ft(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

struct Gpu {
    query: isize,
    counter: isize,
}

impl Gpu {
    fn open() -> Option<Gpu> {
        unsafe {
            let mut query = 0isize;
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut counter = 0isize;
            if PdhAddEnglishCounterW(query, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
            Some(Gpu { query, counter })
        }
    }

    /// Busiest graphics card, in percent: the 3D work of all programs on each card added up.
    fn read(&self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut size = 0u32;
            let mut count = 0u32;
            let r = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if r != PDH_MORE_DATA || size == 0 {
                return if r == 0 { Some(0.0) } else { None };
            }
            // the buffer holds the items followed by their names, so it is sized in bytes
            let words = (size as usize).div_ceil(8);
            let mut buf = vec![0u64; words];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
                return None;
            }
            // instance names look like "pid_1234_luid_0x00000000_0x0000D1A6_phys_0_eng_3_engtype_3D"
            let mut per_card: Vec<(String, f64)> = Vec::new();
            for i in 0..count as usize {
                let it = &*items.add(i);
                if it.FmtValue.CStatus != 0 {
                    continue;
                }
                let name = it.szName.to_string().unwrap_or_default();
                let luid = name.split("_luid_").nth(1).map(|s| s.split("_phys").next().unwrap_or(s).to_string()).unwrap_or_default();
                let v = it.FmtValue.Anonymous.doubleValue;
                match per_card.iter_mut().find(|(k, _)| *k == luid) {
                    Some((_, sum)) => *sum += v,
                    None => per_card.push((luid, v)),
                }
            }
            Some(per_card.iter().map(|(_, v)| *v).fold(0.0, f64::max).clamp(0.0, 100.0) as f32)
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn wifi() -> Option<(String, u32)> {
    unsafe {
        let mut ver = 0u32;
        let mut h = HANDLE::default();
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return None;
        }
        let mut found = None;
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
            let n = (*list).dwNumberOfItems as usize;
            let first = (*list).InterfaceInfo.as_ptr();
            for i in 0..n {
                let info = &*first.add(i);
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut size = 0u32;
                let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
                if WlanQueryInterface(h, &info.InterfaceGuid, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None) == 0
                    && !data.is_null()
                {
                    let a = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let ssid = &a.wlanAssociationAttributes.dot11Ssid;
                    let len = (ssid.uSSIDLength as usize).min(32);
                    let name = String::from_utf8_lossy(&ssid.ucSSID[..len]).into_owned();
                    found = Some((name, a.wlanAssociationAttributes.wlanSignalQuality.min(100)));
                    WlanFreeMemory(data);
                    break;
                }
            }
            WlanFreeMemory(list as *const _);
        }
        WlanCloseHandle(h, None);
        found
    }
}

fn run(sh: Arc<Shared>) {
    let mut last: Option<(u64, u64)> = None;
    let mut gpu: Option<Gpu> = None;
    let mut gpu_failed = false;
    let mut round = 0u32;
    loop {
        if sh.quit.load(Ordering::SeqCst) {
            return;
        }
        if !sh.want.load(Ordering::SeqCst) {
            // nobody is looking: drop the counters and sleep until woken
            gpu = None;
            last = None;
            std::thread::park();
            continue;
        }
        let mut st = sh.stats.lock().map(|s| s.clone()).unwrap_or_default();
        unsafe {
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let busy_total = (ft(kernel) + ft(user), ft(idle));
                if let Some((t0, i0)) = last {
                    let dt = busy_total.0.saturating_sub(t0);
                    let di = busy_total.1.saturating_sub(i0);
                    if dt > 0 {
                        st.cpu = Some(((dt - di.min(dt)) as f32 / dt as f32 * 100.0).clamp(0.0, 100.0));
                    }
                }
                last = Some(busy_total);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                st.ram = Some(m.dwMemoryLoad as f32);
                let gb = 1024.0 * 1024.0 * 1024.0;
                st.ram_gb = Some(((m.ullTotalPhys - m.ullAvailPhys) as f32 / gb, m.ullTotalPhys as f32 / gb));
            }
        }
        if gpu.is_none() && !gpu_failed {
            gpu = Gpu::open();
            gpu_failed = gpu.is_none();
        }
        st.gpu = gpu.as_ref().and_then(|g| g.read());
        // Wi-Fi changes slowly; ask every third round
        if round % 3 == 0 {
            st.wifi = wifi();
        }
        round = round.wrapping_add(1);
        st.ready = st.cpu.is_some();
        if let Ok(mut s) = sh.stats.lock() {
            *s = st;
        }
        std::thread::park_timeout(Duration::from_millis(if round <= 1 { 400 } else { 2000 }));
    }
}
