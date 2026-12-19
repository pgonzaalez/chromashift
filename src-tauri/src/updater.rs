pub const UPDATER_PUBKEY_PLACEHOLDER: &str = "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY";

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
}
