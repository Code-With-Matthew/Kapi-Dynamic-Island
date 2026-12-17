use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

pub struct Volume {
    enumerator: Option<IMMDeviceEnumerator>,
    endpoint: Option<IAudioEndpointVolume>,
    device_id: String,
}

impl Volume {
    pub fn new() -> Self {
        let mut v = Volume { enumerator: None, endpoint: None, device_id: String::new() };
        v.refresh_device();
        v
    }

    /// Returns true when the default output device changed (or was found again).
    pub fn refresh_device(&mut self) -> bool {
        unsafe {
            if self.enumerator.is_none() {
                self.enumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            }
            let Some(en) = &self.enumerator else { return false };
            let dev = match en.GetDefaultAudioEndpoint(eRender, eConsole) {
                Ok(d) => d,
                Err(_) => {
                    let had = self.endpoint.is_some();
                    self.endpoint = None;
                    self.device_id.clear();
                    return had;
                }
            };
            let id = match dev.GetId() {
                Ok(p) => {
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                }
                Err(_) => String::new(),
            };
            if self.endpoint.is_some() && id == self.device_id {
                return false;
            }
            self.endpoint = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok();
            self.device_id = id;
            true
        }
    }

    pub fn read(&mut self) -> Option<(f32, bool)> {
        let result = {
            let ep = self.endpoint.as_ref()?;
            unsafe {
                match (ep.GetMasterVolumeLevelScalar(), ep.GetMute()) {
                    (Ok(v), Ok(m)) => Some((v, m.as_bool())),
                    _ => None,
                }
            }
        };
        if result.is_none() {
            self.endpoint = None;
            self.device_id.clear();
        }
        result
    }

    pub fn set_level(&mut self, level: f32) -> bool {
        let Some(ep) = self.endpoint.as_ref() else { return false };
        unsafe { ep.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()).is_ok() }
    }

    pub fn set_mute(&mut self, mute: bool) -> bool {
        let Some(ep) = self.endpoint.as_ref() else { return false };
        unsafe { ep.SetMute(mute, std::ptr::null()).is_ok() }
    }
}
