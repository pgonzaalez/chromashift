use crate::crashlog::log_error;
use crate::models::GpuBackendStatus;
use libloading::Library;
use std::os::raw::c_void;

const NVAPI_OK: i32 = 0;
const ID_INITIALIZE: u32 = 0x0150_E828;
const ID_UNLOAD: u32 = 0xD22B_DD7E;
const ID_ENUM_DISPLAY: u32 = 0x9ABD_D40D;
const ID_GET_DVC_INFO: u32 = 0x4085_DE45;
const ID_SET_DVC_LEVEL: u32 = 0x1724_09B4;

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type NvInitialize = unsafe extern "C" fn() -> i32;
type NvUnload = unsafe extern "C" fn() -> i32;
type NvEnumDisplay = unsafe extern "C" fn(u32, *mut isize) -> i32;
type NvGetDvcInfo = unsafe extern "C" fn(isize, u32, *mut NvDisplayDvcInfo) -> i32;
type NvSetDvcLevel = unsafe extern "C" fn(isize, u32, u32) -> i32;

#[repr(C)]
struct NvDisplayDvcInfo {
    version: u32,
    current_level: u32,
    min_level: u32,
    max_level: u32,
}

impl NvDisplayDvcInfo {
    fn new() -> Self {
        Self {
            version: (std::mem::size_of::<Self>() as u32) | 0x0001_0000,
            current_level: 0,
            min_level: 0,
            max_level: 0,
        }
    }
}

pub struct NvidiaVibrance {
    _library: Option<Library>,
    initialize: Option<NvInitialize>,
    unload: Option<NvUnload>,
    enum_display: Option<NvEnumDisplay>,
    get_dvc_info: Option<NvGetDvcInfo>,
    set_dvc_level: Option<NvSetDvcLevel>,
    available: bool,
    detail: String,
    originals: Vec<(isize, u32)>,
}

impl NvidiaVibrance {
    pub fn load() -> Self {
        match unsafe { Self::try_load() } {
            Ok(api) => api,
            Err(detail) => {
                log_error(&format!("NvAPI unavailable: {detail}"));
                Self {
                    _library: None,
                    initialize: None,
                    unload: None,
                    enum_display: None,
                    get_dvc_info: None,
                    set_dvc_level: None,
                    available: false,
                    detail,
                    originals: Vec::new(),
                }
            }
        }
    }

    unsafe fn try_load() -> Result<Self, String> {
        let library = Library::new("nvapi64.dll")
            .or_else(|_| Library::new("nvapi.dll"))
            .map_err(|e| format!("nvapi64.dll not loaded: {e}"))?;
        let query: libloading::Symbol<QueryInterface> = library
            .get(b"nvapi_QueryInterface")
            .map_err(|e| format!("nvapi_QueryInterface missing: {e}"))?;

        let initialize = transmute_opt::<NvInitialize>(query(ID_INITIALIZE))?;
        let unload = transmute_opt::<NvUnload>(query(ID_UNLOAD)).ok();
        let enum_display = transmute_opt::<NvEnumDisplay>(query(ID_ENUM_DISPLAY))?;
        let get_dvc_info = transmute_opt::<NvGetDvcInfo>(query(ID_GET_DVC_INFO))?;
        let set_dvc_level = transmute_opt::<NvSetDvcLevel>(query(ID_SET_DVC_LEVEL))?;

        let status = initialize();
        if status != NVAPI_OK {
            let message = format!("NvAPI_Initialize failed with status {status}");
            log_error(&message);
            return Err(message);
        }

        let mut handle: isize = 0;
        let enum_status = enum_display(0, &mut handle);
        if enum_status != NVAPI_OK {
            let message = format!(
                "NvAPI_EnumNvidiaDisplayHandle found no NVIDIA display (status {enum_status})"
            );
            log_error(&message);
            return Err(message);
        }

        Ok(Self {
            _library: Some(library),
            initialize: Some(initialize),
            unload,
            enum_display: Some(enum_display),
            get_dvc_info: Some(get_dvc_info),
            set_dvc_level: Some(set_dvc_level),
            available: true,
            detail: "NVAPI digital vibrance (NvAPI_GetDVCInfo / NvAPI_SetDVCLevel) is ready."
                .into(),
            originals: Vec::new(),
        })
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn status(&self) -> GpuBackendStatus {
        GpuBackendStatus {
            vendor: "NVIDIA".into(),
            available: self.available,
            library: "nvapi64.dll".into(),
            detail: self.detail.clone(),
        }
    }

    fn displays(&self) -> Vec<isize> {
        let Some(enum_display) = self.enum_display else {
            return Vec::new();
        };
        let mut handles = Vec::new();
        for index in 0..16u32 {
            let mut handle: isize = 0;
            let status = unsafe { enum_display(index, &mut handle) };
            if status != NVAPI_OK {
                if index == 0 {
                    log_error(&format!(
                        "NvAPI_EnumNvidiaDisplayHandle({index}) failed with status {status}"
                    ));
                }
                break;
            }
            handles.push(handle);
        }
        handles
    }

    fn read_info(&self, handle: isize) -> Result<NvDisplayDvcInfo, String> {
        let get = self
            .get_dvc_info
            .ok_or_else(|| "NvAPI_GetDVCInfo is unavailable".to_string())?;
        let mut info = NvDisplayDvcInfo::new();
        let status = unsafe { get(handle, 0, &mut info) };
        if status == NVAPI_OK {
            Ok(info)
        } else {
            let message = format!("NvAPI_GetDVCInfo failed with status {status}");
            log_error(&message);
            Err(message)
        }
    }

    pub fn capture_original(&mut self) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        self.originals.clear();
        for handle in self.displays() {
            if let Ok(info) = self.read_info(handle) {
                self.originals.push((handle, info.current_level));
            }
        }
        Ok(())
    }

    pub fn apply_vibrance(&mut self, percent: f32) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        let Some(set) = self.set_dvc_level else {
            log_error("NvAPI_SetDVCLevel is unavailable");
            return Ok(());
        };
        let mut applied = 0usize;
        for handle in self.displays() {
            let info = match self.read_info(handle) {
                Ok(info) => info,
                Err(err) => {
                    log_error(&err);
                    continue;
                }
            };
            let level = map_vibrance(
                percent,
                info.min_level,
                info.min_level,
                info.max_level,
                true,
            );
            let status = unsafe { set(handle, 0, level) };
            if status == NVAPI_OK {
                applied += 1;
            } else {
                log_error(&format!(
                    "NvAPI_SetDVCLevel failed with status {status} on handle {handle}"
                ));
            }
        }
        if applied == 0 {
            log_error("NvAPI_SetDVCLevel did not update any display.");
        }
        Ok(())
    }

    pub fn restore(&mut self) -> Result<(), String> {
        if !self.available {
            return Ok(());
        }
        let Some(set) = self.set_dvc_level else {
            return Ok(());
        };
        if self.originals.is_empty() {
            return self.apply_vibrance(0.0);
        }
        for (handle, level) in &self.originals {
            unsafe {
                let _ = set(*handle, 0, *level);
            }
        }
        Ok(())
    }
}

impl Drop for NvidiaVibrance {
    fn drop(&mut self) {
        if let Some(unload) = self.unload {
            unsafe {
                let _ = unload();
            }
        }
        let _ = self.initialize;
    }
}

fn transmute_opt<T: Copy>(ptr: *mut c_void) -> Result<T, String> {
    if ptr.is_null() {
        Err("NVAPI QueryInterface returned a null function pointer.".into())
    } else {
        Ok(unsafe { std::mem::transmute_copy(&ptr) })
    }
}

/// Map a 0-100 vibrance slider onto the driver range.
/// 0 keeps the captured/default level; 100 reaches the driver maximum.
fn map_vibrance(
    percent: f32,
    min: u32,
    default_or_current: u32,
    max: u32,
    zero_is_default: bool,
) -> u32 {
    let pct = (percent.clamp(0.0, 100.0) / 100.0) as f64;
    if zero_is_default {
        let start = default_or_current.max(min);
        let span = max.saturating_sub(start) as f64;
        (start as f64 + span * pct).round() as u32
    } else {
        let span = max.saturating_sub(min) as f64;
        (min as f64 + span * pct).round() as u32
    }
}
