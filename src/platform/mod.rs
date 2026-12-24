use crate::lut::build_gamma_ramp;
use crate::models::{
    BackendStatus, ColorAdjustments, DisplayInfo, ForegroundApp, GammaRamp, GpuBackendStatus,
    ProcessInfo,
};
use std::sync::mpsc::Sender;

#[cfg(not(windows))]
mod stub;
#[cfg(windows)]
mod windows_impl;

#[cfg(not(windows))]
pub use stub::{create_gamma_controller, create_process_monitor, create_vibrance_controller};
#[cfg(windows)]
pub use windows_impl::{
    create_gamma_controller, create_process_monitor, create_vibrance_controller,
};

pub trait GammaController: Send {
    fn capture_original(&mut self) -> Result<(), String>;
    fn apply_ramp(&mut self, ramp: &GammaRamp) -> Result<(), String>;
    fn apply_ramp_to(&mut self, display_id: &str, ramp: &GammaRamp) -> Result<(), String>;
    fn restore(&mut self) -> Result<(), String>;
    fn restore_display(&mut self, display_id: &str) -> Result<(), String>;
    fn set_target_display(&mut self, display_id: &str) -> Result<(), String>;
    fn target_display(&self) -> String;
    fn displays(&self) -> Vec<DisplayInfo>;
    fn available(&self) -> bool;
    fn detail(&self) -> String;

    fn apply_color(&mut self, adjustments: &ColorAdjustments) -> Result<(), String> {
        self.apply_ramp(&build_gamma_ramp(adjustments))
    }

    fn apply_color_to(
        &mut self,
        display_id: &str,
        adjustments: &ColorAdjustments,
    ) -> Result<(), String> {
        self.apply_ramp_to(display_id, &build_gamma_ramp(adjustments))
    }

    fn current_ramp(&self, _display_id: &str) -> Option<GammaRamp> {
        None
    }

    fn uses_magnification(&self) -> bool {
        false
    }
}

pub trait VibranceController: Send {
    fn capture_original(&mut self) -> Result<(), String>;
    fn apply_vibrance(&mut self, percent: f32) -> Result<(), String>;
    fn restore(&mut self) -> Result<(), String>;
    fn statuses(&self) -> Vec<GpuBackendStatus>;
}

pub trait ProcessMonitor: Send {
    fn list_processes(&self) -> Vec<ProcessInfo>;
    fn current_foreground(&self) -> Option<ForegroundApp>;
    fn start_watching(&mut self, tx: Sender<ForegroundApp>) -> Result<(), String>;
}

pub fn backend_status(
    gamma: &dyn GammaController,
    vibrance: &dyn VibranceController,
) -> BackendStatus {
    BackendStatus {
        platform: if cfg!(windows) {
            "windows".into()
        } else {
            std::env::consts::OS.into()
        },
        gamma_available: gamma.available(),
        gamma_detail: gamma.detail(),
        displays: gamma.displays(),
        gpu_backends: vibrance.statuses(),
    }
}

/// Give the process a stable taskbar identity so Windows does not group it under
/// a stale shortcut icon left behind by older builds.
pub fn set_app_user_model_id() {
    #[cfg(windows)]
    {
        use windows::core::w;
        use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
        let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(w!("ChromaShift.Desktop")) };
    }
}

/// Ask Explorer to drop cached icons so shortcuts and taskbar entries pick up
/// the current ChromaShift logo after an install or update.
pub fn refresh_shell_icons() {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
}

/// Paint the native Windows title bar with the app's own chrome colors so the
/// caption does not appear as a differently tinted strip above the toolbar.
/// Colors are `0xRRGGBB`; the call is a no-op where DWM color attributes are
/// unsupported or off Windows.
pub fn style_window_caption(hwnd: isize, dark: bool, caption: u32, text: u32) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::core::BOOL;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
        };

        fn colorref(rgb: u32) -> u32 {
            let r = (rgb >> 16) & 0xFF;
            let g = (rgb >> 8) & 0xFF;
            let b = rgb & 0xFF;
            r | (g << 8) | (b << 16)
        }

        let hwnd = HWND(hwnd as *mut c_void);
        let immersive: BOOL = dark.into();
        let caption = colorref(caption);
        let text = colorref(text);
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &immersive as *const _ as *const c_void,
                std::mem::size_of::<BOOL>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption as *const _ as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                &text as *const _ as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, dark, caption, text);
    }
}
