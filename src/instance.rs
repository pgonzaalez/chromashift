use std::path::{Path, PathBuf};

pub const LEGACY_LOCK_FILE: &str = "chromashift.lock";

#[cfg(windows)]
pub const WINDOWS_MUTEX_NAME: &str = r"Local\ChromaShiftSingleInstance";

/// Claim the process-wide single-instance lock.
///
/// Windows uses a named mutex so a crash or `taskkill /F` cannot leave a stale
/// lock behind. Any leftover `chromashift.lock` from v0.5.0/v0.6.0 is deleted
/// on startup so upgrades launch without manual cleanup.
pub fn claim_single_instance() -> bool {
    claim_single_instance_in(&crate::paths::default_config_dir())
}

pub fn claim_single_instance_in(config_dir: &Path) -> bool {
    let _ = std::fs::create_dir_all(config_dir);
    #[cfg(windows)]
    {
        remove_legacy_lock_file(config_dir);
        claim_windows_mutex()
    }
    #[cfg(not(windows))]
    {
        claim_unix_lock(config_dir)
    }
}

pub fn legacy_lock_path(config_dir: &Path) -> PathBuf {
    config_dir.join(LEGACY_LOCK_FILE)
}

pub fn remove_legacy_lock_file(config_dir: &Path) {
    let _ = std::fs::remove_file(legacy_lock_path(config_dir));
}

#[cfg(windows)]
fn claim_windows_mutex() -> bool {
    use std::sync::OnceLock;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    static MUTEX: OnceLock<isize> = OnceLock::new();
    if MUTEX.get().is_some() {
        return true;
    }

    let mut name: Vec<u16> = WINDOWS_MUTEX_NAME.encode_utf16().collect();
    name.push(0);
    let handle = unsafe { CreateMutexW(None, true, PCWSTR(name.as_ptr())) };
    match handle {
        Ok(handle) => {
            let already_exists =
                unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS;
            if already_exists {
                let _ = unsafe { CloseHandle(handle) };
                crate::crashlog::log_fatal(
                    "another ChromaShift instance already owns Local\\ChromaShiftSingleInstance",
                );
                false
            } else {
                let _ = MUTEX.set(handle_bits(handle));
                true
            }
        }
        Err(err) => {
            // Do not brick startup if the mutex cannot be created.
            crate::crashlog::log_startup(&format!(
                "CreateMutexW failed ({err}); continuing without a named mutex"
            ));
            true
        }
    }
}

#[cfg(windows)]
fn handle_bits(handle: windows::Win32::Foundation::HANDLE) -> isize {
    handle.0 as isize
}

#[cfg(not(windows))]
fn claim_unix_lock(config_dir: &Path) -> bool {
    let path = legacy_lock_path(config_dir);
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            use std::io::Write;
            let _ = write!(file, "{}", std::process::id());
            true
        }
        Err(_) => {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(pid) = raw.trim().parse::<u32>() {
                    if pid_alive(pid) {
                        return false;
                    }
                }
            }
            let _ = std::fs::write(&path, std::process::id().to_string());
            true
        }
    }
}

#[cfg(not(windows))]
fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftover_legacy_lock_file_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let path = legacy_lock_path(dir.path());
        std::fs::write(&path, "12345").unwrap();
        assert!(path.exists());
        remove_legacy_lock_file(dir.path());
        assert!(!path.exists());
    }

    #[cfg(not(windows))]
    #[test]
    fn stale_unix_lock_does_not_block_launch() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(legacy_lock_path(dir.path()), "999999").unwrap();
        assert!(claim_single_instance_in(dir.path()));
        let written = std::fs::read_to_string(legacy_lock_path(dir.path())).unwrap();
        assert_eq!(written.trim(), std::process::id().to_string());
    }

    #[cfg(not(windows))]
    #[test]
    fn live_unix_lock_blocks_second_claim() {
        let dir = tempfile::tempdir().unwrap();
        assert!(claim_single_instance_in(dir.path()));
        assert!(!claim_single_instance_in(dir.path()));
    }

    #[cfg(windows)]
    #[test]
    fn windows_claim_deletes_stale_legacy_lock_and_succeeds() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(legacy_lock_path(dir.path()), "999999").unwrap();
        assert!(claim_single_instance_in(dir.path()));
        assert!(!legacy_lock_path(dir.path()).exists());
        assert!(claim_single_instance_in(dir.path()));
    }
}
