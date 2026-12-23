//! Refresh third-party shell replacements (currently Kiri Dock / Notch) that
//! keep their own icon cache keyed by executable path. Windows shell caches are
//! handled separately by `platform::refresh_shell_icons`.

use base64::Engine as _;
use serde_json::Value;
use std::path::{Path, PathBuf};

const KIRI_ICON_CACHE: &str = "icons_cache_v2.json";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/256x256.png");

/// Kiri keys its icon cache by AUMID (`com.chromashift.app`) or executable path.
pub fn is_chromashift_icon_key(key: &str) -> bool {
    let normalized = key.replace('/', "\\").to_ascii_lowercase();
    if normalized == "com.chromashift.app" {
        return true;
    }
    let name = normalized.rsplit('\\').next().unwrap_or(&normalized);
    name == "chromashift.exe"
}

pub fn app_icon_data_url() -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(APP_ICON_PNG)
    )
}

/// Replace stale ChromaShift entries in a Kiri `icons_cache_v2.json` payload.
/// Returns the updated JSON when something changed, or `None` otherwise.
pub fn update_icon_cache_json(raw: &str, data_url: &str) -> Option<String> {
    let mut value: Value = serde_json::from_str(raw).ok()?;
    let map = value.as_object_mut()?;
    let mut changed = false;
    for (key, cached) in map.iter_mut() {
        if is_chromashift_icon_key(key) && cached.as_str() != Some(data_url) {
            *cached = Value::String(data_url.to_string());
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    serde_json::to_string(&value).ok()
}

fn kiri_data_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("com.unaimedina.kiri"))
}

fn write_icon_cache(path: &Path, contents: &str) -> bool {
    let temp = path.with_extension("json.tmp");
    if std::fs::write(&temp, contents).is_err() {
        return false;
    }
    if std::fs::rename(&temp, path).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(path);
    let renamed = std::fs::rename(&temp, path).is_ok();
    if !renamed {
        let _ = std::fs::remove_file(&temp);
    }
    renamed
}

fn pending_icon_cache_update(dir: &Path, data_url: &str) -> Option<(PathBuf, String)> {
    let path = dir.join(KIRI_ICON_CACHE);
    let raw = std::fs::read_to_string(&path).ok()?;
    let updated = update_icon_cache_json(&raw, data_url)?;
    Some((path, updated))
}

/// Update Kiri's cached ChromaShift icon. Returns true when the cache changed.
pub fn sync_kiri_icon_cache() -> bool {
    let Some(dir) = kiri_data_dir() else {
        return false;
    };
    let data_url = app_icon_data_url();
    let Some((path, updated)) = pending_icon_cache_update(&dir, &data_url) else {
        return false;
    };
    write_icon_cache(&path, &updated)
}

pub fn sync_kiri_icon_cache_in(dir: &Path, data_url: &str) -> bool {
    let Some((path, updated)) = pending_icon_cache_update(dir, data_url) else {
        return false;
    };
    write_icon_cache(&path, &updated)
}

#[cfg(windows)]
fn kiri_process_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let name = String::from_utf16_lossy(&entry.szExeFile)
                    .trim_end_matches('\0')
                    .to_ascii_lowercase();
                if name == "kiri.exe" {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

#[cfg(not(windows))]
fn kiri_process_running() -> bool {
    false
}

#[cfg(windows)]
fn kiri_executable() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let exe = PathBuf::from(local)
        .join("Programs")
        .join("Kiri")
        .join("kiri.exe");
    exe.exists().then_some(exe)
}

#[cfg(windows)]
fn stop_kiri() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill")
        .args(["/IM", "kiri.exe", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    std::thread::sleep(std::time::Duration::from_millis(900));
}

#[cfg(windows)]
fn start_kiri(exe: &Path) {
    if let Some(parent) = exe.parent() {
        let _ = std::process::Command::new(exe).current_dir(parent).spawn();
    }
}

/// Called once on startup: patch Kiri's icon cache off the UI thread. When the
/// cache changed and Kiri was running, restart it so the dock and Windows-key
/// launcher reload the new ChromaShift logo.
pub fn refresh_on_startup() {
    let _ = std::thread::Builder::new()
        .name("chromashift-shell-cache".into())
        .spawn(|| {
            #[cfg(windows)]
            {
                let Some(dir) = kiri_data_dir() else {
                    return;
                };
                let data_url = app_icon_data_url();
                let Some((path, updated)) = pending_icon_cache_update(&dir, &data_url) else {
                    return;
                };
                let exe = kiri_executable();
                let was_running = exe.is_some() && kiri_process_running();
                if was_running {
                    stop_kiri();
                }
                write_icon_cache(&path, &updated);
                if was_running {
                    if let Some(exe) = exe {
                        start_kiri(&exe);
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let _ = sync_kiri_icon_cache();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_chromashift_cache_keys_only() {
        assert!(is_chromashift_icon_key("com.chromashift.app"));
        assert!(is_chromashift_icon_key(
            r"C:\Users\me\AppData\Local\ChromaShift\chromashift.exe"
        ));
        assert!(is_chromashift_icon_key(
            r"C:\Users\me\chromashift\target\debug\chromashift.exe"
        ));
        assert!(!is_chromashift_icon_key(
            r"C:\Users\me\Downloads\ChromaShift_0.7.2_x64-setup.exe"
        ));
        assert!(!is_chromashift_icon_key("com.discord.app"));
    }

    #[test]
    fn updates_only_chromashift_entries() {
        let raw = r#"{
          "com.chromashift.app": "old-a",
          "C:\\Users\\me\\AppData\\Local\\ChromaShift\\chromashift.exe": "old-b",
          "C:\\Windows\\explorer.exe": "keep"
        }"#;
        let updated = update_icon_cache_json(raw, "data:image/png;base64,NEW").unwrap();
        let parsed: Value = serde_json::from_str(&updated).unwrap();
        assert_eq!(parsed["com.chromashift.app"], "data:image/png;base64,NEW");
        assert_eq!(
            parsed[r"C:\Users\me\AppData\Local\ChromaShift\chromashift.exe"],
            "data:image/png;base64,NEW"
        );
        assert_eq!(parsed[r"C:\Windows\explorer.exe"], "keep");
        assert!(update_icon_cache_json(&updated, "data:image/png;base64,NEW").is_none());
        assert!(update_icon_cache_json("not json", "x").is_none());
    }

    #[test]
    fn sync_writes_cache_file_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(KIRI_ICON_CACHE);
        std::fs::write(&path, r#"{"com.chromashift.app":"old","other":"value"}"#).unwrap();
        assert!(sync_kiri_icon_cache_in(
            dir.path(),
            "data:image/png;base64,NEW"
        ));
        let parsed: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["com.chromashift.app"], "data:image/png;base64,NEW");
        assert_eq!(parsed["other"], "value");
        assert!(!sync_kiri_icon_cache_in(
            dir.path(),
            "data:image/png;base64,NEW"
        ));
    }
}
