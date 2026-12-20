use crate::models::{is_builtin_profile_id, ColorAdjustments, ColorProfile};

pub const PROFILE_ACCENTS: [&str; 8] = [
    "#0a84ff", "#32d74b", "#ff9f0a", "#bf5af2", "#ff375f", "#64d2ff", "#ffd60a", "#8e8e93",
];

pub fn is_builtin_profile(profile: &ColorProfile) -> bool {
    profile.builtin || is_builtin_profile_id(&profile.id)
}

pub fn create_custom_profile(name: &str, adjustments: ColorAdjustments) -> ColorProfile {
    ColorProfile {
        id: format!("profile-{}", uuid::Uuid::new_v4()),
        name: {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                "Custom".into()
            } else {
                trimmed.to_string()
            }
        },
        builtin: false,
        accent: PROFILE_ACCENTS[0].into(),
        icon: "spark".into(),
        adjustments: adjustments.clamped(),
    }
}

pub fn duplicate_profile(profile: &ColorProfile, name: &str) -> ColorProfile {
    let mut copy = profile.clone();
    copy.id = format!("profile-{}", uuid::Uuid::new_v4());
    copy.name = name.to_string();
    copy.builtin = false;
    copy
}

pub fn rename_profile(profiles: &mut [ColorProfile], id: &str, name: &str) {
    for profile in profiles.iter_mut() {
        if profile.id == id && !is_builtin_profile(profile) {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                profile.name = trimmed.to_string();
            }
        }
    }
}

pub fn update_profile_adjustments(
    profiles: &mut [ColorProfile],
    id: &str,
    adjustments: ColorAdjustments,
) {
    for profile in profiles.iter_mut() {
        if profile.id == id {
            profile.adjustments = adjustments.clone().clamped();
        }
    }
}

pub fn delete_custom_profile(profiles: &mut Vec<ColorProfile>, id: &str) -> bool {
    let Some(target) = profiles.iter().find(|profile| profile.id == id) else {
        return false;
    };
    if is_builtin_profile(target) {
        return false;
    }
    profiles.retain(|profile| profile.id != id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_profiles_cannot_be_deleted() {
        let mut profiles = crate::models::AppConfig::default().profiles;
        assert!(!delete_custom_profile(&mut profiles, "gaming"));
        assert_eq!(profiles.len(), 4);
    }

    #[test]
    fn custom_profile_crud_round_trip() {
        let mut profiles = crate::models::AppConfig::default().profiles;
        let created = create_custom_profile(
            "Studio",
            ColorAdjustments {
                temperature: 5600,
                ..ColorAdjustments::default()
            },
        );
        let id = created.id.clone();
        profiles.push(created);
        rename_profile(&mut profiles, &id, "Studio Night");
        update_profile_adjustments(
            &mut profiles,
            &id,
            ColorAdjustments {
                brightness: 0.88,
                ..ColorAdjustments::default()
            },
        );
        let stored = profiles.iter().find(|profile| profile.id == id).unwrap();
        assert_eq!(stored.name, "Studio Night");
        assert!((stored.adjustments.brightness - 0.88).abs() < f32::EPSILON);
        assert!(delete_custom_profile(&mut profiles, &id));
        assert!(profiles.iter().all(|profile| profile.id != id));
    }
}
