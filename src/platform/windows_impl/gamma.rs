use crate::lut::identity_ramp;
use crate::models::{resolve_target_display_id, DisplayInfo, GammaRamp};
use crate::platform::GammaController;
use std::collections::HashMap;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW,
    DISPLAY_DEVICEW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

pub struct WindowsGammaController {
    displays: Vec<DisplayTarget>,
    originals: HashMap<String, GammaRamp>,
    last_error: Option<String>,
    target_id: String,
}

struct DisplayTarget {
    id: String,
    name: String,
    device: String,
    primary: bool,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl WindowsGammaController {
    pub fn new() -> Self {
        let mut controller = Self {
            displays: Vec::new(),
            originals: HashMap::new(),
            last_error: None,
            target_id: String::new(),
        };
        controller.refresh_displays();
        controller.target_id = controller.resolved_target();
        controller
    }

    fn refresh_displays(&mut self) {
        self.displays = enumerate_displays();
        if self.displays.is_empty() {
            self.last_error = Some("No active displays were enumerated.".into());
        }
        self.target_id = self.resolved_target();
    }

    fn display_infos(&self) -> Vec<DisplayInfo> {
        self.displays
            .iter()
            .map(|d| DisplayInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                device_name: d.device.clone(),
                primary: d.primary,
                is_primary: d.primary,
                x: d.x,
                y: d.y,
                width: d.width,
                height: d.height,
            })
            .collect()
    }

    fn resolved_target(&self) -> String {
        resolve_target_display_id(&self.display_infos(), &self.target_id)
    }

    fn target_device(&self) -> Option<&DisplayTarget> {
        let id = self.resolved_target();
        self.displays
            .iter()
            .find(|display| display.id == id || display.device == id)
    }

    fn restore_device(&self, device: &str, id: &str) -> Result<(), String> {
        let ramp = self
            .originals
            .get(id)
            .copied()
            .unwrap_or_else(identity_ramp);
        write_ramp(device, &ramp)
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
        let Some(device) = self.target_device().map(|target| target.device.clone()) else {
            return Err("No active displays were enumerated.".into());
        };
        write_ramp(&device, ramp)
    }

    fn apply_ramp_to(&mut self, display_id: &str, ramp: &GammaRamp) -> Result<(), String> {
        self.refresh_displays();
        let Some(display) = self
            .displays
            .iter()
            .find(|item| item.id == display_id || item.device == display_id)
        else {
            return Err(format!("Display {display_id} is not connected."));
        };
        write_ramp(&display.device, ramp)
    }

    fn restore(&mut self) -> Result<(), String> {
        if self.originals.is_empty() {
            return self.apply_ramp(&identity_ramp());
        }
        self.refresh_displays();
        let mut restored = 0usize;
        for display in &self.displays {
            if self.restore_device(&display.device, &display.id).is_ok() {
                restored += 1;
            }
        }
        if restored == 0 {
            Err("Failed to restore original gamma ramps.".into())
        } else {
            Ok(())
        }
    }

    fn restore_display(&mut self, display_id: &str) -> Result<(), String> {
        self.refresh_displays();
        let Some(display) = self
            .displays
            .iter()
            .find(|item| item.id == display_id || item.device == display_id)
        else {
            return Ok(());
        };
        self.restore_device(&display.device, &display.id)
    }

    fn set_target_display(&mut self, display_id: &str) -> Result<(), String> {
        self.refresh_displays();
        // Independent per-monitor profiles: switching the editor target must not
        // restore the previous display's gamma ramp.
        self.target_id = resolve_target_display_id(&self.display_infos(), display_id);
        if self.target_id.is_empty() {
            Err("No active displays were enumerated.".into())
        } else {
            Ok(())
        }
    }

    fn target_display(&self) -> String {
        self.resolved_target()
    }

    fn displays(&self) -> Vec<DisplayInfo> {
        self.display_infos()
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
            format!("Win32 SetDeviceGammaRamp on {}.", self.target_display())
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
        let rect = info.monitorInfo.rcMonitor;
        let width = (rect.right - rect.left).max(0);
        let height = (rect.bottom - rect.top).max(0);
        let name = friendly_monitor_name(&device).unwrap_or_else(|| device.clone());
        targets.push(DisplayTarget {
            id: device.clone(),
            name,
            device,
            primary,
            x: rect.left,
            y: rect.top,
            width,
            height,
        });
    }
    BOOL(1)
}

fn friendly_monitor_name(adapter_device: &str) -> Option<String> {
    let wide: Vec<u16> = adapter_device
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut device = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let ok = unsafe { EnumDisplayDevicesW(PCWSTR(wide.as_ptr()), 0, &mut device, 0) };
    if !ok.as_bool() {
        return None;
    }
    let name = wchar_to_string(&device.DeviceString);
    let trimmed = name.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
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
