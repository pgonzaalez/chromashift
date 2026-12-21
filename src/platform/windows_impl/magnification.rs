use crate::crashlog::log_error;
use crate::mag_effect::{adjustments_to_matrix, identity_matrix, MagColorMatrix};
use crate::models::ColorAdjustments;
use libloading::Library;
use windows::Win32::Foundation::GetLastError;

type MagInit = unsafe extern "system" fn() -> i32;
type MagUninit = unsafe extern "system" fn() -> i32;
type MagSetFullscreen = unsafe extern "system" fn(*mut MagColorEffect) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct MagColorEffect {
    transform: MagColorMatrix,
}

pub struct MagnificationBackend {
    _library: Option<Library>,
    initialize: Option<MagInit>,
    uninitialize: Option<MagUninit>,
    set_fullscreen: Option<MagSetFullscreen>,
    initialized: bool,
    available: bool,
    detail: String,
}

impl MagnificationBackend {
    pub fn load() -> Self {
        match unsafe { Self::try_load() } {
            Ok(api) => api,
            Err(detail) => {
                log_error(&format!("Magnification API unavailable: {detail}"));
                Self {
                    _library: None,
                    initialize: None,
                    uninitialize: None,
                    set_fullscreen: None,
                    initialized: false,
                    available: false,
                    detail,
                }
            }
        }
    }

    unsafe fn try_load() -> Result<Self, String> {
        let library = Library::new("Magnification.dll")
            .map_err(|e| format!("Magnification.dll not loaded: {e}"))?;
        let initialize = *library
            .get::<MagInit>(b"MagInitialize")
            .map_err(|e| format!("MagInitialize missing: {e}"))?;
        let uninitialize = library
            .get::<MagUninit>(b"MagUninitialize")
            .ok()
            .map(|symbol| *symbol);
        let set_fullscreen = *library
            .get::<MagSetFullscreen>(b"MagSetFullscreenColorEffect")
            .map_err(|e| format!("MagSetFullscreenColorEffect missing: {e}"))?;
        let ok = initialize();
        if ok == 0 {
            let err = GetLastError();
            return Err(format!("MagInitialize failed (GetLastError={})", err.0));
        }
        Ok(Self {
            _library: Some(library),
            initialize: Some(initialize),
            uninitialize,
            set_fullscreen: Some(set_fullscreen),
            initialized: true,
            available: true,
            detail: "Magnification API fullscreen color effect is ready.".into(),
        })
    }

    pub fn available(&self) -> bool {
        self.available && self.initialized
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub fn apply_adjustments(&mut self, adjustments: &ColorAdjustments) -> Result<(), String> {
        self.set_matrix(&adjustments_to_matrix(adjustments))
    }

    pub fn reset_identity(&mut self) -> Result<(), String> {
        if !self.available() {
            return Ok(());
        }
        self.set_matrix(&identity_matrix())
    }

    fn set_matrix(&mut self, matrix: &MagColorMatrix) -> Result<(), String> {
        if !self.available() {
            return Err(self.detail.clone());
        }
        let Some(set_fullscreen) = self.set_fullscreen else {
            return Err("MagSetFullscreenColorEffect is unavailable.".into());
        };
        let mut effect = MagColorEffect { transform: *matrix };
        let ok = unsafe { set_fullscreen(&mut effect) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            let message = format!(
                "MagSetFullscreenColorEffect failed (GetLastError={})",
                err.0
            );
            log_error(&message);
            Err(message)
        } else {
            Ok(())
        }
    }
}

impl Drop for MagnificationBackend {
    fn drop(&mut self) {
        if self.initialized {
            let _ = self.reset_identity();
            if let Some(uninitialize) = self.uninitialize {
                unsafe {
                    let _ = uninitialize();
                }
            }
            self.initialized = false;
        }
        let _ = self.initialize;
    }
}
