use crate::color_temp::kelvin_to_multipliers;
use crate::models::{ColorAdjustments, GammaRamp};

/// Maximum allowed deviation from the identity ramp. Windows rejects ramps that
/// wander too far from linear, so we clamp to this window.
pub const WINDOWS_GAMMA_MAX_DEVIATION: i32 = 32768;

/// Safer deviation used when `SetDeviceGammaRamp` rejects a wide ramp and
/// `GdiIcmGammaRange` is missing from the ICM registry key.
pub const WINDOWS_GAMMA_SAFE_DEVIATION: i32 = 16384;

pub fn identity_ramp() -> GammaRamp {
    let mut ramp = [[0u16; 256]; 3];
    for i in 0..256 {
        let value = (i as u16).saturating_mul(257);
        ramp[0][i] = value;
        ramp[1][i] = value;
        ramp[2][i] = value;
    }
    ramp
}

pub fn clamp_windows_gamma_value(index: usize, value: i32) -> u16 {
    clamp_gamma_value_with_deviation(index, value, WINDOWS_GAMMA_MAX_DEVIATION)
}

pub fn clamp_gamma_value_with_deviation(index: usize, value: i32, max_deviation: i32) -> u16 {
    let identity = (index as i32) * 257;
    let min = (identity - max_deviation).max(0);
    let max = (identity + max_deviation).min(65535);
    value.clamp(min, max) as u16
}

pub fn clamp_ramp_deviation(ramp: &GammaRamp, max_deviation: i32) -> GammaRamp {
    let mut clamped = *ramp;
    for channel in clamped.iter_mut() {
        for (i, slot) in channel.iter_mut().enumerate() {
            *slot = clamp_gamma_value_with_deviation(i, *slot as i32, max_deviation);
        }
        for i in 1..256 {
            if channel[i] < channel[i - 1] {
                channel[i] = channel[i - 1];
            }
        }
    }
    clamped
}

pub fn ramp_max_deviation(ramp: &GammaRamp) -> i32 {
    let mut max = 0;
    for channel in ramp.iter() {
        for (i, value) in channel.iter().enumerate() {
            let identity = (i as i32) * 257;
            max = max.max((*value as i32 - identity).abs());
        }
    }
    max
}

fn apply_curve(
    sample: f32,
    brightness: f32,
    contrast: f32,
    gamma: f32,
    tint: f32,
    gain: f32,
) -> f32 {
    let mut y = sample;
    y = (y - 0.5) * contrast + 0.5;
    y *= brightness;
    y = y.clamp(0.0, 1.0);
    let safe_gamma = gamma.max(0.05);
    y = y.powf(1.0 / safe_gamma);
    y *= tint;
    y *= gain;
    y.clamp(0.0, 1.0)
}

pub fn build_gamma_ramp(adjustments: &ColorAdjustments) -> GammaRamp {
    let adj = adjustments.clone().clamped();
    let (tint_r, tint_g, tint_b) = kelvin_to_multipliers(adj.temperature);
    let gamma_r = if adj.per_channel_gamma {
        adj.gamma * adj.gamma_r
    } else {
        adj.gamma
    };
    let gamma_g = if adj.per_channel_gamma {
        adj.gamma * adj.gamma_g
    } else {
        adj.gamma
    };
    let gamma_b = if adj.per_channel_gamma {
        adj.gamma * adj.gamma_b
    } else {
        adj.gamma
    };

    let mut ramp = [[0u16; 256]; 3];
    let gammas = [gamma_r, gamma_g, gamma_b];
    let tints = [tint_r, tint_g, tint_b];
    let gains = [adj.gain_r, adj.gain_g, adj.gain_b];
    for (channel, ramp_channel) in ramp.iter_mut().enumerate() {
        for (i, slot) in ramp_channel.iter_mut().enumerate() {
            let x = i as f32 / 255.0;
            let value = apply_curve(
                x,
                adj.brightness,
                adj.contrast,
                gammas[channel],
                tints[channel],
                gains[channel],
            );
            let raw = (value * 65535.0).round() as i32;
            *slot = clamp_windows_gamma_value(i, raw);
        }
    }

    enforce_monotonic(&mut ramp);
    ramp
}

fn enforce_monotonic(ramp: &mut GammaRamp) {
    for channel in ramp.iter_mut() {
        for i in 1..256 {
            if channel[i] < channel[i - 1] {
                channel[i] = channel[i - 1];
            }
        }
    }
}

pub fn ramp_to_preview_points(ramp: &GammaRamp) -> Vec<[f32; 3]> {
    (0..256)
        .map(|i| {
            [
                ramp[0][i] as f32 / 65535.0,
                ramp[1][i] as f32 / 65535.0,
                ramp[2][i] as f32 / 65535.0,
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ColorAdjustments;

    #[test]
    fn identity_adjustments_produce_near_linear_ramp() {
        let ramp = build_gamma_ramp(&ColorAdjustments::default());
        for (channel, ramp_channel) in ramp.iter().enumerate() {
            for (i, value) in ramp_channel.iter().enumerate() {
                let identity = (i as u16).saturating_mul(257);
                let delta = (*value as i32 - identity as i32).abs();
                assert!(delta <= 400, "channel {channel} index {i} delta {delta}");
            }
        }
    }

    #[test]
    fn ramp_is_monotonic_and_clamped() {
        let adj = ColorAdjustments {
            brightness: 1.5,
            contrast: 1.6,
            gamma: 0.5,
            temperature: 3200,
            vibrance: 80.0,
            ..ColorAdjustments::default()
        };
        let ramp = build_gamma_ramp(&adj);
        for ramp_channel in ramp.iter() {
            for (i, value) in ramp_channel.iter().enumerate() {
                let identity = (i as i32) * 257;
                let sample = *value as i32;
                assert!(sample >= (identity - WINDOWS_GAMMA_MAX_DEVIATION).max(0));
                assert!(sample <= (identity + WINDOWS_GAMMA_MAX_DEVIATION).min(65535));
                if i > 0 {
                    assert!(*value >= ramp_channel[i - 1]);
                }
            }
        }
    }

    #[test]
    fn higher_gamma_brightens_midtones() {
        let low = build_gamma_ramp(&ColorAdjustments {
            gamma: 0.7,
            ..ColorAdjustments::default()
        });
        let high = build_gamma_ramp(&ColorAdjustments {
            gamma: 1.6,
            ..ColorAdjustments::default()
        });
        assert!(high[1][128] > low[1][128]);
    }

    #[test]
    fn warm_temperature_lowers_blue_channel() {
        let ramp = build_gamma_ramp(&ColorAdjustments {
            temperature: 3400,
            ..ColorAdjustments::default()
        });
        assert!(ramp[2][200] < ramp[0][200]);
    }

    #[test]
    fn per_channel_gamma_separates_curves() {
        let ramp = build_gamma_ramp(&ColorAdjustments {
            per_channel_gamma: true,
            gamma_r: 1.6,
            gamma_g: 1.0,
            gamma_b: 0.7,
            ..ColorAdjustments::default()
        });
        assert!(ramp[0][128] > ramp[1][128]);
        assert!(ramp[1][128] > ramp[2][128]);
    }

    #[test]
    fn identity_ramp_ends_are_exact() {
        let ramp = identity_ramp();
        assert_eq!(ramp[0][0], 0);
        assert_eq!(ramp[1][255], 65535);
    }

    #[test]
    fn rgb_gain_scales_each_channel() {
        let ramp = build_gamma_ramp(&ColorAdjustments {
            gain_r: 1.20,
            gain_g: 1.00,
            gain_b: 0.50,
            ..ColorAdjustments::default()
        });
        assert!(ramp[0][200] > ramp[1][200]);
        assert!(ramp[1][200] > ramp[2][200]);
    }

    #[test]
    fn default_gain_matches_legacy_identity() {
        let ramp = build_gamma_ramp(&ColorAdjustments::default());
        let identity = identity_ramp();
        for channel in 0..3 {
            for i in 0..256 {
                let delta = (ramp[channel][i] as i32 - identity[channel][i] as i32).abs();
                assert!(delta <= 400, "channel {channel} index {i} delta {delta}");
            }
        }
    }
}
