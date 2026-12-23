use serde::{Deserialize, Serialize};

pub const UPDATER_PUBKEY_PLACEHOLDER: &str = "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY";
pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/pgonzaalez/chromashift/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/pgonzaalez/chromashift/releases/latest";

pub fn updater_pubkey_configured(pubkey: &str) -> bool {
    let trimmed = pubkey.trim();
    !trimmed.is_empty() && trimmed != UPDATER_PUBKEY_PLACEHOLDER && trimmed.len() >= 32
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GithubUpdateCheck {
    pub status: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_date: Option<String>,
    pub notes: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub release_url: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: Option<String>,
    html_url: Option<String>,
    published_at: Option<String>,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: Option<String>,
    browser_download_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

pub fn parse_semver(value: &str) -> Option<SemVer> {
    let trimmed = value.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
    })
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

pub fn summarize_notes(body: &str) -> String {
    let cleaned = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.chars().count() > 280 {
        cleaned.chars().take(277).collect::<String>() + "…"
    } else {
        cleaned
    }
}

pub fn pick_windows_installer(assets: &[(String, String)]) -> Option<String> {
    let exe = assets.iter().find(|(name, _)| {
        let lower = name.to_ascii_lowercase();
        lower.ends_with(".exe") && (lower.contains("setup") || lower.contains("chromashift"))
    });
    if let Some((_, url)) = exe {
        return Some(url.clone());
    }
    assets.iter().find_map(|(name, url)| {
        if name.to_ascii_lowercase().ends_with(".exe") {
            Some(url.clone())
        } else {
            None
        }
    })
}

pub fn pick_checksum_url(
    assets: &[(String, String)],
    installer_url: Option<&str>,
) -> Option<String> {
    if let Some(installer_url) = installer_url {
        if let Some((name, _)) = assets.iter().find(|(_, url)| url == installer_url) {
            let expected = format!("{}.sha256", name.to_ascii_lowercase());
            if let Some((_, url)) = assets
                .iter()
                .find(|(candidate, _)| candidate.to_ascii_lowercase() == expected)
            {
                return Some(url.clone());
            }
        }
    }
    assets
        .iter()
        .find(|(name, _)| name.to_ascii_lowercase().ends_with(".sha256"))
        .map(|(_, url)| url.clone())
}

/// Extract the lowercase SHA-256 digest from a `sha256sum`-style file.
pub fn parse_checksum(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(token.to_ascii_lowercase())
}

pub fn sha256_file_hex(path: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|err| err.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    Ok(hex)
}

fn fetch_text(url: &str) -> Result<String, String> {
    if !is_allowed_external_url(url) {
        return Err("unsupported checksum URL".into());
    }
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("ChromaShift/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|err| err.to_string())?;
    let response = client.get(url).send().map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "checksum download failed (HTTP {})",
            response.status().as_u16()
        ));
    }
    response.text().map_err(|err| err.to_string())
}

pub fn parse_github_release_json(
    json: &str,
    current_version: &str,
) -> Result<GithubUpdateCheck, String> {
    let release: GithubRelease =
        serde_json::from_str(json).map_err(|err| format!("invalid release JSON: {err}"))?;
    let tag = release
        .tag_name
        .as_deref()
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| "release is missing tag_name".to_string())?;
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let assets: Vec<(String, String)> = release
        .assets
        .iter()
        .filter_map(|asset| Some((asset.name.clone()?, asset.browser_download_url.clone()?)))
        .collect();
    let installer_url = pick_windows_installer(&assets);
    let checksum_url = pick_checksum_url(&assets, installer_url.as_deref());
    let download_url = installer_url.or_else(|| release.html_url.clone());
    let notes = release
        .body
        .as_deref()
        .map(summarize_notes)
        .filter(|notes| !notes.is_empty());
    let available = is_newer_version(tag, current_version);
    Ok(GithubUpdateCheck {
        status: if available {
            "available".into()
        } else {
            "current".into()
        },
        current_version: current_version.trim_start_matches(['v', 'V']).to_string(),
        latest_version: Some(latest_version),
        release_date: release.published_at,
        notes,
        download_url,
        checksum_url,
        release_url: release
            .html_url
            .or_else(|| Some(GITHUB_RELEASES_URL.into())),
        reason: None,
    })
}

pub fn unavailable_check(current_version: &str, reason: &str) -> GithubUpdateCheck {
    GithubUpdateCheck {
        status: "unavailable".into(),
        current_version: current_version.trim_start_matches(['v', 'V']).to_string(),
        latest_version: None,
        release_date: None,
        notes: None,
        download_url: None,
        checksum_url: None,
        release_url: Some(GITHUB_RELEASES_URL.into()),
        reason: Some(reason.into()),
    }
}

pub fn classify_http_status(status: u16) -> &'static str {
    match status {
        404 => "notFound",
        403 | 429 => "rateLimit",
        _ => "offline",
    }
}

pub fn fetch_latest_release(current_version: &str) -> GithubUpdateCheck {
    let client = match reqwest::blocking::Client::builder()
        .user_agent(format!("ChromaShift/{current_version}"))
        .timeout(std::time::Duration::from_secs(8))
        .build()
    {
        Ok(client) => client,
        Err(_) => return unavailable_check(current_version, "offline"),
    };

    let response = match client
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
    {
        Ok(response) => response,
        Err(_) => return unavailable_check(current_version, "offline"),
    };

    let status = response.status().as_u16();
    if !response.status().is_success() {
        return unavailable_check(current_version, classify_http_status(status));
    }

    match response.text() {
        Ok(body) => parse_github_release_json(&body, current_version)
            .unwrap_or_else(|_| unavailable_check(current_version, "offline")),
        Err(_) => unavailable_check(current_version, "offline"),
    }
}

pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("https://github.com/pgonzaalez/chromashift/")
        || trimmed.starts_with("https://api.github.com/repos/pgonzaalez/chromashift/")
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    if !is_allowed_external_url(url) {
        return Err("unsupported URL".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
}

pub fn is_installer_url_allowed(url: &str) -> bool {
    let trimmed = url.trim();
    is_allowed_external_url(trimmed)
        && trimmed
            .split(['?', '#'])
            .next()
            .map(|path| path.to_ascii_lowercase().ends_with(".exe"))
            .unwrap_or(false)
}

pub fn staged_installer_path(version: &str) -> std::path::PathBuf {
    let version = version.trim().trim_start_matches(['v', 'V']);
    std::env::temp_dir().join(format!("ChromaShift_{version}_update_setup.exe"))
}

/// Download the release installer to `dest`, verify its published SHA-256
/// checksum, and only then move it into place. Writes to a `.part` file first.
pub fn download_installer(
    url: &str,
    checksum_url: &str,
    dest: &std::path::Path,
) -> Result<u64, String> {
    if !is_installer_url_allowed(url) {
        return Err("unsupported download URL".into());
    }
    let checksum_text = fetch_text(checksum_url)?;
    let expected = parse_checksum(&checksum_text)
        .ok_or_else(|| "release checksum file is malformed".to_string())?;
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("ChromaShift/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|err| err.to_string())?;
    let response = client.get(url).send().map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "download failed (HTTP {})",
            response.status().as_u16()
        ));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let part = dest.with_extension("exe.part");
    let mut file = std::fs::File::create(&part).map_err(|err| err.to_string())?;
    let mut response = response;
    let bytes = std::io::copy(&mut response, &mut file).map_err(|err| {
        let _ = std::fs::remove_file(&part);
        err.to_string()
    })?;
    drop(file);
    if bytes < 100_000 {
        let _ = std::fs::remove_file(&part);
        return Err("downloaded installer is unexpectedly small".into());
    }
    let actual = sha256_file_hex(&part)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "installer checksum mismatch (expected {expected}, got {actual})"
        ));
    }
    if std::fs::rename(&part, dest).is_err() {
        let _ = std::fs::remove_file(dest);
        if let Err(err) = std::fs::rename(&part, dest) {
            let _ = std::fs::remove_file(&part);
            return Err(err.to_string());
        }
    }
    Ok(bytes)
}

/// Launch the NSIS installer silently. Silent installs relaunch the app themselves.
#[cfg(windows)]
pub fn launch_installer(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(path)
        .arg("/S")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[cfg(not(windows))]
pub fn launch_installer(_path: &std::path::Path) -> Result<(), String> {
    Err("in-app updates are only supported on Windows".into())
}

/// True when the running executable lives in the installer's install directory.
/// Portable or development builds still get update checks, but never self-replace.
#[cfg(windows)]
pub fn is_installed_build() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(exe_dir) = exe.parent() else {
        return false;
    };
    let exe_dir = normalize_dir(exe_dir);
    if let Some(dir) = installed_dir_from_registry() {
        if normalize_dir(&dir) == exe_dir {
            return true;
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let fallback = std::path::PathBuf::from(local).join("ChromaShift");
        if normalize_dir(&fallback) == exe_dir {
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_installed_build() -> bool {
    false
}

#[cfg(windows)]
fn normalize_dir(path: &std::path::Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

#[cfg(windows)]
fn installed_dir_from_registry() -> Option<std::path::PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\ChromaShift")
        .ok()?;
    let dir: String = key.get_value("InstallDir").ok()?;
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(trimmed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_and_empty_keys_are_not_configured() {
        assert!(!updater_pubkey_configured(""));
        assert!(!updater_pubkey_configured("   "));
        assert!(!updater_pubkey_configured(UPDATER_PUBKEY_PLACEHOLDER));
    }

    #[test]
    fn realistic_public_key_is_configured() {
        assert!(updater_pubkey_configured(
            "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZDODJBQzM0RTY1QzE4QzEKUldUSkZGem1OS3lJLy8xMjM0NTY3ODkwYWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXoK"
        ));
    }

    #[test]
    fn parses_semver_tags_with_or_without_v_prefix() {
        assert_eq!(
            parse_semver("v0.3.1"),
            Some(SemVer {
                major: 0,
                minor: 3,
                patch: 1
            })
        );
        assert_eq!(
            parse_semver("0.4.0"),
            Some(SemVer {
                major: 0,
                minor: 4,
                patch: 0
            })
        );
        assert!(parse_semver("not-a-version").is_none());
    }

    #[test]
    fn compares_semver_for_update_availability() {
        assert!(is_newer_version("v0.3.1", "0.3.0"));
        assert!(is_newer_version("v0.4.0", "v0.3.9"));
        assert!(!is_newer_version("v0.4.0", "0.4.0"));
        assert!(is_newer_version("v0.4.1", "0.4.0"));
        assert!(!is_newer_version("v0.3.0", "0.3.0"));
        assert!(!is_newer_version("v0.2.9", "0.3.0"));
    }

    #[test]
    fn parses_github_release_payload_and_picks_setup_exe() {
        let json = r#"{
          "tag_name": "v0.3.1",
          "html_url": "https://github.com/pgonzaalez/chromashift/releases/tag/v0.3.1",
          "published_at": "2026-12-20T10:00:00Z",
          "body": "Per-display targeting\n\nConfirmation before apply.",
          "assets": [
            {
              "name": "ChromaShift_0.3.1_x64_en-US.msi",
              "browser_download_url": "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64_en-US.msi"
            },
            {
              "name": "ChromaShift_0.3.1_x64-setup.exe",
              "browser_download_url": "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe"
            },
            {
              "name": "ChromaShift_0.3.1_x64-setup.exe.sha256",
              "browser_download_url": "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe.sha256"
            }
          ]
        }"#;
        let parsed = parse_github_release_json(json, "0.3.0").unwrap();
        assert_eq!(parsed.status, "available");
        assert_eq!(parsed.latest_version.as_deref(), Some("0.3.1"));
        assert_eq!(
            parsed.download_url.as_deref(),
            Some("https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe")
        );
        assert_eq!(
            parsed.checksum_url.as_deref(),
            Some("https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe.sha256")
        );
        assert!(parsed.notes.unwrap().contains("Per-display targeting"));
    }

    #[test]
    fn current_release_is_not_marked_available() {
        let json = r#"{
          "tag_name": "v0.3.0",
          "html_url": "https://github.com/pgonzaalez/chromashift/releases/tag/v0.3.0",
          "published_at": "2026-12-19T12:00:00Z",
          "body": "Current build",
          "assets": []
        }"#;
        let parsed = parse_github_release_json(json, "0.3.0").unwrap();
        assert_eq!(parsed.status, "current");
    }

    #[test]
    fn classifies_github_http_failures() {
        assert_eq!(classify_http_status(404), "notFound");
        assert_eq!(classify_http_status(403), "rateLimit");
        assert_eq!(classify_http_status(429), "rateLimit");
        assert_eq!(classify_http_status(500), "offline");
    }

    #[test]
    fn only_chromashift_installer_urls_are_downloadable() {
        assert!(is_installer_url_allowed(
            "https://github.com/pgonzaalez/chromashift/releases/download/v0.7.1/ChromaShift_0.7.1_x64-setup.exe"
        ));
        assert!(!is_installer_url_allowed(
            "https://github.com/pgonzaalez/chromashift/releases/tag/v0.7.1"
        ));
        assert!(!is_installer_url_allowed(
            "https://evil.example.com/ChromaShift_0.7.1_x64-setup.exe"
        ));
    }

    #[test]
    fn staged_installer_path_is_temp_and_versioned() {
        let path = staged_installer_path("v0.7.2");
        assert!(path.starts_with(std::env::temp_dir()));
        let name = path.file_name().unwrap().to_string_lossy();
        assert!(name.contains("0.7.2"));
        assert!(name.ends_with(".exe"));
    }

    #[test]
    fn parses_sha256sum_style_checksums() {
        let digest = "A".repeat(64);
        assert_eq!(
            parse_checksum(&format!("{digest}  ChromaShift_0.7.3_x64-setup.exe\n")),
            Some("a".repeat(64))
        );
        assert!(parse_checksum("not-a-hash").is_none());
        assert!(parse_checksum(&"a".repeat(63)).is_none());
        assert!(parse_checksum(&format!("{}  file", "g".repeat(64))).is_none());
    }

    #[test]
    fn computes_sha256_of_installed_binary() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("payload.bin");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            sha256_file_hex(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
