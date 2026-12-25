use super::magnification::MagnificationBackend;
use crate::crashlog::log_error;
use crate::lut::{
    build_gamma_ramp, clamp_ramp_deviation, identity_ramp, ramp_max_deviation,
    WINDOWS_GAMMA_SAFE_DEVIATION,
};
use crate::models::{resolve_target_display_id, ColorAdjustments, DisplayInfo, GammaRamp};
use crate::platform::GammaController;
use std::collections::HashMap;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{GetLastError, ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW,
    DISPLAY_DEVICEW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorBackend {
    GammaRamp,
    Magnification,
}

pub struct WindowsGammaController {
    displays: Vec<DisplayTarget>,
    originals: HashMap<String, GammaRamp>,
    last_error: Option<String>,
    target_id: String,
    magnification: MagnificationBackend,
    backend: ColorBackend,
    hue_overlay_active: bool,
}

#[derive(Clone)]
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
            magnification: MagnificationBackend::acquire(),
            backend: ColorBackend::GammaRamp,
            hue_overlay_active: false,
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

    fn restore_device(&mut self, device: &str, id: &str) -> Result<(), String> {
        let ramp = self
            .originals
            .get(id)
            .copied()
            .unwrap_or_else(identity_ramp);
        let gamma_result = write_ramp(device, &ramp);
        let mag_result = self.magnification.reset_identity();
        self.hue_overlay_active = false;
        match (gamma_result, mag_result) {
            (Ok(()), _) => Ok(()),
            (Err(_), Ok(())) if self.magnification.available() => Ok(()),
            (Err(err), _) => Err(err),
        }
    }

    fn apply_adjustments_to_device(
        &mut self,
        device: &str,
        adjustments: &ColorAdjustments,
    ) -> Result<(), String> {
        let ramp = build_gamma_ramp(adjustments);
        let acm_or_hdr = advanced_color_active();
        if acm_or_hdr && self.magnification.available() {
            let _ = write_ramp(device, &identity_ramp());
            self.magnification.apply_adjustments(adjustments)?;
            self.hue_overlay_active = false;
            self.backend = ColorBackend::Magnification;
            return Ok(());
        }

        match write_ramp(device, &ramp) {
            Ok(()) => {
                if self.backend == ColorBackend::Magnification {
                    let _ = self.magnification.reset_identity();
                    self.hue_overlay_active = false;
                }
                self.backend = ColorBackend::GammaRamp;
                self.apply_hue_overlay(adjustments.hue)?;
                Ok(())
            }
            Err(gamma_err) => {
                log_error(&format!(
                    "SetDeviceGammaRamp rejected ramp for {device}: {gamma_err}"
                ));
                if self.magnification.available() {
                    self.magnification.apply_adjustments(adjustments)?;
                    self.hue_overlay_active = false;
                    self.backend = ColorBackend::Magnification;
                    Ok(())
                } else {
                    self.last_error = Some(gamma_err.clone());
                    Err(gamma_err)
                }
            }
        }
    }

    /// A gamma ramp can only transform each channel on its own, so hue
    /// rotation is layered on with the Magnification color matrix. The
    /// matrix is global to the desktop, which matches how the existing
    /// Magnification fallback already behaves.
    fn apply_hue_overlay(&mut self, hue: f32) -> Result<(), String> {
        if hue.abs() < 0.05 {
            if self.hue_overlay_active {
                let _ = self.magnification.reset_identity();
                self.hue_overlay_active = false;
            }
            return Ok(());
        }
        self.magnification.apply_hue(hue)?;
        self.hue_overlay_active = true;
        Ok(())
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
                    log_error(&err);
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

    fn apply_color(&mut self, adjustments: &ColorAdjustments) -> Result<(), String> {
        self.refresh_displays();
        let Some(device) = self.target_device().map(|target| target.device.clone()) else {
            return Err("No active displays were enumerated.".into());
        };
        self.apply_adjustments_to_device(&device, adjustments)
    }

    fn apply_color_to(
        &mut self,
        display_id: &str,
        adjustments: &ColorAdjustments,
    ) -> Result<(), String> {
        self.refresh_displays();
        let Some(device) = self
            .displays
            .iter()
            .find(|item| item.id == display_id || item.device == display_id)
            .map(|display| display.device.clone())
        else {
            return Err(format!("Display {display_id} is not connected."));
        };
        self.apply_adjustments_to_device(&device, adjustments)
    }

    fn restore(&mut self) -> Result<(), String> {
        let mag_result = self.magnification.reset_identity();
        self.hue_overlay_active = false;
        if self.originals.is_empty() {
            return self.apply_ramp(&identity_ramp()).or(mag_result);
        }
        self.refresh_displays();
        let mut restored = 0usize;
        let displays = self.displays.clone();
        for display in &displays {
            if self.restore_device(&display.device, &display.id).is_ok() {
                restored += 1;
            }
        }
        if restored == 0 {
            mag_result?;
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
            .cloned()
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
        !self.displays.is_empty() || self.backend == ColorBackend::Magnification
    }

    fn detail(&self) -> String {
        match self.backend {
            ColorBackend::Magnification => format!(
                "Magnification API on {}. {}",
                self.target_display(),
                self.magnification.detail()
            ),
            ColorBackend::GammaRamp => {
                if self.displays.is_empty() {
                    self.last_error
                        .clone()
                        .unwrap_or_else(|| "Win32 gamma control is unavailable.".into())
                } else if advanced_color_active() {
                    format!(
                        "Gamma Ramp on {} (ACM/HDR detected; Magnification API fallback ready).",
                        self.target_display()
                    )
                } else {
                    format!("Gamma Ramp on {}.", self.target_display())
                }
            }
        }
    }

    fn uses_magnification(&self) -> bool {
        self.backend == ColorBackend::Magnification
    }

    fn current_ramp(&self, display_id: &str) -> Option<GammaRamp> {
        self.displays
            .iter()
            .find(|item| item.id == display_id || item.device == display_id)
            .and_then(|display| read_ramp(&display.device).ok())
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
    let driver: Vec<u16> = "DISPLAY".encode_utf16().chain(std::iter::once(0)).collect();
    let wide: Vec<u16> = device.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hdc = CreateDCW(
            PCWSTR(driver.as_ptr()),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            None,
        );
        if hdc.is_invalid() {
            let err = GetLastError();
            let message = format!("CreateDCW failed for {device} (GetLastError={})", err.0);
            log_error(&message);
            return Err(message);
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
            let err = unsafe { GetLastError() };
            let message = format!(
                "GetDeviceGammaRamp failed for {device} (GetLastError={})",
                err.0
            );
            log_error(&message);
            Err(message)
        }
    })
}

fn write_ramp(device: &str, ramp: &GammaRamp) -> Result<(), String> {
    match set_ramp(device, ramp) {
        Ok(()) => Ok(()),
        Err(first) => {
            if ramp_max_deviation(ramp) > WINDOWS_GAMMA_SAFE_DEVIATION {
                let safer = clamp_ramp_deviation(ramp, WINDOWS_GAMMA_SAFE_DEVIATION);
                log_error(&format!(
                    "{first}; retrying {device} with ±{WINDOWS_GAMMA_SAFE_DEVIATION} gamma clamp"
                ));
                set_ramp(device, &safer)
                    .map_err(|second| format!("{first}; retry failed: {second}"))
            } else {
                Err(first)
            }
        }
    }
}

fn set_ramp(device: &str, ramp: &GammaRamp) -> Result<(), String> {
    with_display_dc(device, |hdc| {
        let ok = unsafe { SetDeviceGammaRamp(hdc, ramp.as_ptr() as *const _) };
        if ok.as_bool() {
            Ok(())
        } else {
            let err = unsafe { GetLastError() };
            let message = format!(
                "SetDeviceGammaRamp failed for {device} (GetLastError={})",
                err.0
            );
            log_error(&message);
            Err(message)
        }
    })
}

fn advanced_color_active() -> bool {
    unsafe {
        let mut path_count = 0u32;
        let mut mode_count = 0u32;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
            != ERROR_SUCCESS
        {
            return false;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        for path in paths.iter().take(path_count as usize) {
            let mut info = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
            info.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
            info.header.size = std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
            info.header.adapterId = path.targetInfo.adapterId;
            info.header.id = path.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut info.header) == 0 {
                let value = info.Anonymous.value;
                let enabled = value & 0b10 != 0;
                if enabled {
                    return true;
                }
            }
        }
        false
    }
}
