use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// `%LOCALAPPDATA%\ChromaShift\crash.log` on Windows, otherwise the app config dir.
pub fn crash_log_path() -> PathBuf {
    crash_log_dir().join("crash.log")
}

pub fn crash_log_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("ChromaShift");
            }
        }
    }
    crate::paths::default_config_dir()
}

pub fn install_panic_hook() {
    let path = crash_log_path();
    let _ = LOG_PATH.set(path);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut message = format!("panic: {info}");
        if let Some(location) = info.location() {
            message.push_str(&format!(
                " ({}:{}:{})",
                location.file(),
                location.line(),
                location.column()
            ));
        }
        let _ = append_line(&message);
        previous(info);
    }));
}

pub fn log_startup(message: &str) {
    let _ = append_line(&format!("startup: {message}"));
}

pub fn log_fatal(message: &str) {
    let _ = append_line(&format!("fatal: {message}"));
}

pub fn log_error(message: &str) {
    let _ = append_line(&format!("error: {message}"));
}

fn append_line(message: &str) -> std::io::Result<()> {
    let path = LOG_PATH.get().cloned().unwrap_or_else(crash_log_path);
    append_line_to(&path, message)
}

fn append_line_to(path: &std::path::Path, message: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    writeln!(file, "[{stamp}] {message}")?;
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_log_lives_under_chromashift_on_windows_or_config_dir() {
        let path = crash_log_path();
        assert_eq!(path.file_name().unwrap(), "crash.log");
        #[cfg(windows)]
        {
            if std::env::var_os("LOCALAPPDATA").is_some() {
                assert!(path.ends_with(PathBuf::from("ChromaShift").join("crash.log")));
            }
        }
        #[cfg(not(windows))]
        {
            assert!(path.starts_with(crate::paths::default_config_dir()));
        }
    }

    #[test]
    fn append_line_writes_startup_and_fatal_messages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("crash.log");
        append_line_to(&path, "startup: hello").unwrap();
        append_line_to(&path, "fatal: boom").unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("startup: hello"));
        assert!(raw.contains("fatal: boom"));
    }
}
