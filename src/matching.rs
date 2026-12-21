use crate::models::{AppColorMode, AppRule, ColorAdjustments, ProcessInfo};
use std::collections::HashMap;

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

/// ChromaShift must never treat its own window as a per-app color trigger.
pub fn is_own_executable(exe_path_or_name: &str) -> bool {
    executable_name(exe_path_or_name) == "chromashift.exe"
}

pub fn is_own_process(pid: u32, exe_path_or_name: &str) -> bool {
    pid == std::process::id() || is_own_executable(exe_path_or_name)
}

pub fn has_enabled_app_rules(rules: &[AppRule]) -> bool {
    rules.iter().any(|rule| rule.enabled)
}

/// Open apps for the Per-App picker: titled windows only, no ChromaShift, unique exe names.
pub fn open_apps_for_picker(processes: Vec<ProcessInfo>) -> Vec<ProcessInfo> {
    let mut by_name: HashMap<String, ProcessInfo> = HashMap::new();
    for process in processes {
        if is_own_process(process.pid, &process.name) || is_own_process(process.pid, &process.path)
        {
            continue;
        }
        if process.title.trim().is_empty() {
            continue;
        }
        let key = executable_name(if process.name.trim().is_empty() {
            &process.path
        } else {
            &process.name
        });
        if key.is_empty() {
            continue;
        }
        match by_name.get(&key) {
            Some(existing) if !existing.title.trim().is_empty() => {}
            _ => {
                by_name.insert(key, process);
            }
        }
    }
    let mut apps: Vec<ProcessInfo> = by_name.into_values().collect();
    apps.sort_by(|a, b| {
        a.title
            .to_ascii_lowercase()
            .cmp(&b.title.to_ascii_lowercase())
            .then(
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
            )
    });
    apps
}

/// Color decision for the current foreground executable.
///
/// An enabled rule applies only while that executable is in front. Anything else,
/// including a disabled rule, falls back to the desktop default profile.
#[derive(Debug, PartialEq)]
pub enum ResolvedColor<'a> {
    RuleProfile {
        rule_id: &'a str,
        profile_id: &'a str,
    },
    RuleCustom {
        rule_id: &'a str,
        adjustments: &'a ColorAdjustments,
    },
    Desktop(&'a str),
}

/// Full-path rules win over bare executable-name rules. Disabled rules are skipped.
/// Unbound apps use `default_profile_id` (the neutral desktop color).
pub fn resolve_foreground<'a>(
    exe_path_or_name: &str,
    rules: &'a [AppRule],
    default_profile_id: &'a str,
) -> ResolvedColor<'a> {
    let Some(rule) = find_rule(exe_path_or_name, rules) else {
        return ResolvedColor::Desktop(default_profile_id);
    };
    match rule.color_mode {
        AppColorMode::Custom => ResolvedColor::RuleCustom {
            rule_id: &rule.id,
            adjustments: &rule.adjustments,
        },
        AppColorMode::Profile => ResolvedColor::RuleProfile {
            rule_id: &rule.id,
            profile_id: &rule.profile_id,
        },
    }
}

/// Profile id for a foreground executable. Custom rules are not profile bindings,
/// so they report the desktop default here. Prefer [`resolve_foreground`] when
/// applying color.
#[allow(dead_code)]
pub fn match_profile_id<'a>(
    exe_path_or_name: &str,
    rules: &'a [AppRule],
    default_profile_id: &'a str,
) -> &'a str {
    match resolve_foreground(exe_path_or_name, rules, default_profile_id) {
        ResolvedColor::RuleProfile { profile_id, .. } => profile_id,
        ResolvedColor::Desktop(profile_id) => profile_id,
        ResolvedColor::RuleCustom { .. } => default_profile_id,
    }
}

fn find_rule<'a>(exe_path_or_name: &str, rules: &'a [AppRule]) -> Option<&'a AppRule> {
    if exe_path_or_name.trim().is_empty() {
        return None;
    }

    let path_lc = normalize_separators(exe_path_or_name).to_ascii_lowercase();
    let name_lc = executable_name(exe_path_or_name);

    rules
        .iter()
        .find(|rule| {
            rule.enabled
                && looks_like_path(&rule.executable)
                && normalize_separators(&rule.executable).to_ascii_lowercase() == path_lc
        })
        .or_else(|| {
            rules
                .iter()
                .find(|rule| rule.enabled && executable_name(&rule.executable) == name_lc)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppColorMode, AppRule, ColorAdjustments};

    fn rule(exe: &str, profile: &str) -> AppRule {
        AppRule {
            id: exe.into(),
            executable: exe.into(),
            profile_id: profile.into(),
            ..AppRule::default()
        }
    }

    fn custom(exe: &str, vibrance: f32) -> AppRule {
        AppRule {
            id: format!("custom-{exe}"),
            executable: exe.into(),
            label: exe.into(),
            enabled: true,
            color_mode: AppColorMode::Custom,
            adjustments: ColorAdjustments {
                vibrance,
                ..ColorAdjustments::default()
            },
            ..AppRule::default()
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

    #[test]
    fn disabled_rule_restores_desktop_default() {
        let mut paused = rule("cs2.exe", "gaming");
        paused.enabled = false;
        let rules = vec![paused];
        assert!(matches!(
            resolve_foreground(r"C:\Games\cs2.exe", &rules, "default"),
            ResolvedColor::Desktop("default")
        ));
    }

    #[test]
    fn custom_colors_apply_only_while_that_app_is_foreground() {
        let rules = vec![custom("cs2.exe", 80.0)];
        match resolve_foreground(r"C:\Games\cs2.exe", &rules, "default") {
            ResolvedColor::RuleCustom {
                rule_id,
                adjustments,
            } => {
                assert_eq!(rule_id, "custom-cs2.exe");
                assert!((adjustments.vibrance - 80.0).abs() < f32::EPSILON);
            }
            other => panic!("expected custom colors, got {other:?}"),
        }
        assert!(matches!(
            resolve_foreground("notepad.exe", &rules, "default"),
            ResolvedColor::Desktop("default")
        ));
    }

    #[test]
    fn chromashift_exe_is_recognized_as_own_process() {
        assert!(is_own_executable("chromashift.exe"));
        assert!(is_own_executable(
            r"C:\Users\demo\AppData\Local\ChromaShift\ChromaShift.exe"
        ));
        assert!(!is_own_executable("notepad.exe"));
        assert!(is_own_process(std::process::id(), "other.exe"));
        assert!(!has_enabled_app_rules(&[]));
        let mut paused = rule("cs2.exe", "gaming");
        paused.enabled = false;
        assert!(!has_enabled_app_rules(&[paused]));
        assert!(has_enabled_app_rules(&[rule("cs2.exe", "gaming")]));
    }

    #[test]
    fn open_apps_picker_filters_self_untitled_and_duplicates() {
        let apps = open_apps_for_picker(vec![
            ProcessInfo {
                pid: 1,
                name: "chromashift.exe".into(),
                path: r"C:\ChromaShift\chromashift.exe".into(),
                title: "ChromaShift".into(),
            },
            ProcessInfo {
                pid: 2,
                name: "svchost.exe".into(),
                path: r"C:\Windows\svchost.exe".into(),
                title: String::new(),
            },
            ProcessInfo {
                pid: 3,
                name: "VALORANT-Win64-Shipping.exe".into(),
                path: r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe".into(),
                title: "VALORANT".into(),
            },
            ProcessInfo {
                pid: 4,
                name: "VALORANT-Win64-Shipping.exe".into(),
                path: r"C:\Riot Games\VALORANT\live\VALORANT-Win64-Shipping.exe".into(),
                title: "VALORANT".into(),
            },
            ProcessInfo {
                pid: 5,
                name: "Code.exe".into(),
                path: r"C:\Users\demo\AppData\Local\Programs\Microsoft VS Code\Code.exe".into(),
                title: "Visual Studio Code".into(),
            },
        ]);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].title, "VALORANT");
        assert_eq!(apps[0].name, "VALORANT-Win64-Shipping.exe");
        assert_eq!(apps[1].title, "Visual Studio Code");
    }

    #[test]
    fn switching_to_another_bound_app_uses_that_apps_rule() {
        let rules = vec![custom("cs2.exe", 80.0), rule("Code.exe", "night")];
        assert!(matches!(
            resolve_foreground(r"C:\Apps\Code.exe", &rules, "default"),
            ResolvedColor::RuleProfile {
                profile_id: "night",
                ..
            }
        ));
        assert!(matches!(
            resolve_foreground("explorer.exe", &rules, "default"),
            ResolvedColor::Desktop("default")
        ));
    }
}
