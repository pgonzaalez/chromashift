#[cfg(not(windows))]
use std::path::PathBuf;

pub fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_autostart(enabled)
    }
    #[cfg(not(windows))]
    {
        linux_autostart(enabled)
    }
}

#[cfg(windows)]
fn windows_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|err| err.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        key.set_value("ChromaShift", &exe.to_string_lossy().as_ref())
            .map_err(|err| err.to_string())?;
    } else {
        let _ = key.delete_value("ChromaShift");
    }
    Ok(())
}

#[cfg(not(windows))]
fn linux_autostart(enabled: bool) -> Result<(), String> {
    let path = linux_autostart_path();
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=ChromaShift\nExec={}\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(&path, desktop).map_err(|err| err.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn linux_autostart_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg)
                .join("autostart")
                .join("chromashift.desktop");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join(".config")
        .join("autostart")
        .join("chromashift.desktop")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_autostart_round_trip_in_temp_home() {
        if cfg!(windows) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_CONFIG_HOME", dir.path());
        apply_autostart(true).unwrap();
        let path = dir.path().join("autostart").join("chromashift.desktop");
        assert!(path.exists());
        apply_autostart(false).unwrap();
        assert!(!path.exists());
    }
}
