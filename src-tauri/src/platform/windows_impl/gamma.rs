use crate::lut::identity_ramp;
use crate::models::{DisplayInfo, GammaRamp};
use crate::platform::GammaController;
use std::collections::HashMap;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

pub struct WindowsGammaController {
    displays: Vec<DisplayTarget>,
    originals: HashMap<String, GammaRamp>,
    last_error: Option<String>,
}

struct DisplayTarget {
    id: String,
    name: String,
    device: String,
    primary: bool,
}

impl WindowsGammaController {
    pub fn new() -> Self {
        let mut controller = Self {
            displays: Vec::new(),
            originals: HashMap::new(),
            last_error: None,
        };
        controller.refresh_displays();
        controller
    }

    fn refresh_displays(&mut self) {
        self.displays = enumerate_displays();
        if self.displays.is_empty() {
            self.last_error = Some("No active displays were enumerated.".into());
        }
    }
}

impl GammaController for WindowsGammaController {
    fn capture_original(&mut self) -> Result<(), String> {
        self.refresh_displays();
        self.originals.clear();
        let mut captured = 0usize;
        for display in &self.displays {
            match read_ramp(&display.device) {
                Ok(ramp) => {
                    self.originals.insert(display.id.clone(), ramp);
                    captured += 1;
                }
                Err(err) => {
                    self.last_error = Some(err);
                }
            }
        }
        if captured == 0 {
            Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "Unable to read the current gamma ramp.".into()))
        } else {
            Ok(())
        }
    }

    fn apply_ramp(&mut self, ramp: &GammaRamp) -> Result<(), String> {
        self.refresh_displays();
        let mut applied = 0usize;
        let mut last_err = None;
        for display in &self.displays {
            match write_ramp(&display.device, ramp) {
                Ok(()) => applied += 1,
                Err(err) => last_err = Some(err),
            }
        }
        if applied == 0 {
            Err(last_err.unwrap_or_else(|| "SetDeviceGammaRamp failed on every display.".into()))
        } else {
            Ok(())
        }
    }

    fn restore(&mut self) -> Result<(), String> {
        if self.originals.is_empty() {
            return self.apply_ramp(&identity_ramp());
        }
        self.refresh_displays();
        let mut restored = 0usize;
        for display in &self.displays {
            let ramp = self
                .originals
                .get(&display.id)
                .copied()
                .unwrap_or_else(identity_ramp);
            if write_ramp(&display.device, &ramp).is_ok() {
                restored += 1;
            }
        }
        if restored == 0 {
            Err("Failed to restore original gamma ramps.".into())
        } else {
            Ok(())
        }
    }

    fn displays(&self) -> Vec<DisplayInfo> {
        self.displays
            .iter()
            .map(|d| DisplayInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                primary: d.primary,
            })
            .collect()
    }

    fn available(&self) -> bool {
        !self.displays.is_empty()
    }

    fn detail(&self) -> String {
        if self.displays.is_empty() {
            self.last_error
                .clone()
                .unwrap_or_else(|| "Win32 gamma control is unavailable.".into())
        } else {
            format!(
                "Win32 SetDeviceGammaRamp on {} display(s).",
                self.displays.len()
            )
        }
    }
}

fn enumerate_displays() -> Vec<DisplayTarget> {
    let mut targets: Vec<DisplayTarget> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut targets as *mut _ as isize),
        );
    }
    targets
}

unsafe extern "system" fn monitor_enum_proc(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let targets = &mut *(lparam.0 as *mut Vec<DisplayTarget>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
        let device = wchar_to_string(&info.szDevice);
        let primary = info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0;
        let name = if primary {
            format!("{device} (primary)")
        } else {
            device.clone()
        };
        targets.push(DisplayTarget {
            id: device.clone(),
            name,
            device,
            primary,
        });
    }
    BOOL(1)
}

fn wchar_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn with_display_dc<T>(device: &str, f: impl FnOnce(HDC) -> Result<T, String>) -> Result<T, String> {
    let wide: Vec<u16> = device.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hdc = CreateDCW(
            PCWSTR(wide.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            None,
        );
        if hdc.is_invalid() {
            return Err(format!("CreateDCW failed for {device}"));
        }
        let result = f(hdc);
        let _ = DeleteDC(hdc);
        result
    }
}

fn read_ramp(device: &str) -> Result<GammaRamp, String> {
    with_display_dc(device, |hdc| {
        let mut ramp: GammaRamp = [[0u16; 256]; 3];
        let ok = unsafe { GetDeviceGammaRamp(hdc, ramp.as_mut_ptr() as *mut _) };
        if ok.as_bool() {
            Ok(ramp)
        } else {
            Err(format!("GetDeviceGammaRamp failed for {device}"))
        }
    })
}

fn write_ramp(device: &str, ramp: &GammaRamp) -> Result<(), String> {
    with_display_dc(device, |hdc| {
        let ok = unsafe { SetDeviceGammaRamp(hdc, ramp.as_ptr() as *const _) };
        if ok.as_bool() {
            Ok(())
        } else {
            Err(format!("SetDeviceGammaRamp failed for {device}"))
        }
    })
}
