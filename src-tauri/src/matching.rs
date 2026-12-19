use crate::models::AppRule;

pub fn normalize_separators(value: &str) -> String {
    value.replace('/', "\\")
}

pub fn executable_name(value: &str) -> String {
    let normalized = normalize_separators(value);
    normalized
        .rsplit('\\')
        .next()
        .unwrap_or(&normalized)
        .trim()
        .to_ascii_lowercase()
}

pub fn looks_like_path(value: &str) -> bool {
    value.contains('\\') || value.contains('/') || value.contains(':')
}

/// Resolve the profile id for a foreground executable.
/// Full-path rules win over bare executable-name rules. Unbound apps use `default_profile_id`.
pub fn match_profile_id<'a>(
    exe_path_or_name: &str,
    rules: &'a [AppRule],
    default_profile_id: &'a str,
) -> &'a str {
    if exe_path_or_name.trim().is_empty() {
        return default_profile_id;
    }

    let path_lc = normalize_separators(exe_path_or_name).to_ascii_lowercase();
    let name_lc = executable_name(exe_path_or_name);

    for rule in rules {
        if looks_like_path(&rule.executable) {
            let rule_path = normalize_separators(&rule.executable).to_ascii_lowercase();
            if path_lc == rule_path {
                return &rule.profile_id;
            }
        }
    }

    for rule in rules {
        if executable_name(&rule.executable) == name_lc {
            return &rule.profile_id;
        }
    }

    default_profile_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppRule;

    fn rule(exe: &str, profile: &str) -> AppRule {
        AppRule {
            id: exe.into(),
            executable: exe.into(),
            profile_id: profile.into(),
        }
    }

    #[test]
    fn matches_bare_exe_name_case_insensitively() {
        let rules = vec![rule("cs2.exe", "gaming")];
        assert_eq!(
            match_profile_id(r"C:\Games\cs2.exe", &rules, "default"),
            "gaming"
        );
        assert_eq!(match_profile_id("CS2.EXE", &rules, "default"), "gaming");
    }

    #[test]
    fn unbound_app_falls_back_to_default() {
        let rules = vec![rule("cs2.exe", "gaming")];
        assert_eq!(match_profile_id("Code.exe", &rules, "default"), "default");
    }

    #[test]
    fn full_path_rule_beats_name_rule() {
        let rules = vec![
            rule("Code.exe", "night"),
            rule(r"C:\Tools\Code.exe", "cinema"),
        ];
        assert_eq!(
            match_profile_id(r"C:\Tools\Code.exe", &rules, "default"),
            "cinema"
        );
        assert_eq!(
            match_profile_id(r"C:\Other\Code.exe", &rules, "default"),
            "night"
        );
    }

    #[test]
    fn empty_foreground_uses_default() {
        let rules = vec![rule("cs2.exe", "gaming")];
        assert_eq!(match_profile_id("", &rules, "default"), "default");
    }
}
