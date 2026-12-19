use serde::{Deserialize, Serialize};

pub const UPDATER_PUBKEY_PLACEHOLDER: &str = "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY";
pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/pgonzaalez/chromashift/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/pgonzaalez/chromashift/releases/latest";

pub fn updater_pubkey_configured(pubkey: &str) -> bool {
    let trimmed = pubkey.trim();
    !trimmed.is_empty() && trimmed != UPDATER_PUBKEY_PLACEHOLDER && trimmed.len() >= 32
}

pub fn pubkey_from_config(config: &tauri::Config) -> Option<String> {
    config
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("pubkey"))
        .and_then(|value| value.as_str())
        .map(ToOwned::to_owned)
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
    let download_url = pick_windows_installer(&assets).or_else(|| release.html_url.clone());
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

pub async fn fetch_latest_release(current_version: &str) -> GithubUpdateCheck {
    let client = match reqwest::Client::builder()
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
        .await
    {
        Ok(response) => response,
        Err(_) => return unavailable_check(current_version, "offline"),
    };

    let status = response.status().as_u16();
    if !response.status().is_success() {
        return unavailable_check(current_version, classify_http_status(status));
    }

    match response.text().await {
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
            .map_err(|err| err.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|err| err.to_string())?;
        return Ok(());
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|err| err.to_string())?;
        Ok(())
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
}
