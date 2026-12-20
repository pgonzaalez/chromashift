use crate::models::ColorAdjustments;

pub const SAFETY_COUNTDOWN_SECONDS: u32 = 15;

/// Settings that can make a display hard to read. Confirming one of these
/// starts the 15-second keep-or-revert guard.
pub fn is_extreme_adjustments(adjustments: &ColorAdjustments) -> bool {
    let adj = adjustments.clone().clamped();
    if adj.brightness <= 0.55 {
        return true;
    }
    if adj.contrast <= 0.55 || adj.contrast >= 1.65 {
        return true;
    }
    if adj.gamma <= 0.55 || adj.gamma >= 2.40 {
        return true;
    }
    if adj.per_channel_gamma
        && (channel_gamma_extreme(adj.gamma_r)
            || channel_gamma_extreme(adj.gamma_g)
            || channel_gamma_extreme(adj.gamma_b))
    {
        return true;
    }
    if gain_extreme(adj.gain_r) || gain_extreme(adj.gain_g) || gain_extreme(adj.gain_b) {
        return true;
    }
    if adj.temperature <= 2000 || adj.temperature >= 9500 {
        return true;
    }
    false
}

fn channel_gamma_extreme(value: f32) -> bool {
    value <= 0.55 || value >= 2.40
}

fn gain_extreme(value: f32) -> bool {
    value <= 0.58 || value >= 1.18
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_settings_are_safe() {
        assert!(!is_extreme_adjustments(&ColorAdjustments::default()));
    }

    #[test]
    fn very_low_brightness_is_extreme() {
        assert!(is_extreme_adjustments(&ColorAdjustments {
            brightness: 0.45,
            ..ColorAdjustments::default()
        }));
        assert!(!is_extreme_adjustments(&ColorAdjustments {
            brightness: 0.70,
            ..ColorAdjustments::default()
        }));
    }

    #[test]
    fn extreme_contrast_and_gamma_are_flagged() {
        assert!(is_extreme_adjustments(&ColorAdjustments {
            contrast: 1.75,
            ..ColorAdjustments::default()
        }));
        assert!(is_extreme_adjustments(&ColorAdjustments {
            gamma: 0.45,
            ..ColorAdjustments::default()
        }));
        assert!(!is_extreme_adjustments(&ColorAdjustments {
            contrast: 1.12,
            gamma: 1.05,
            ..ColorAdjustments::default()
        }));
    }

    #[test]
    fn rgb_gain_cut_or_boost_is_extreme() {
        assert!(is_extreme_adjustments(&ColorAdjustments {
            gain_r: 0.50,
            ..ColorAdjustments::default()
        }));
        assert!(is_extreme_adjustments(&ColorAdjustments {
            gain_b: 1.20,
            ..ColorAdjustments::default()
        }));
        assert!(!is_extreme_adjustments(&ColorAdjustments {
            gain_g: 0.92,
            ..ColorAdjustments::default()
        }));
    }
}
