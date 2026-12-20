/// Tanner Helland approximation of black-body color for a temperature in Kelvin.
/// Returns linear-ish sRGB channel values in 0..=255.
#[allow(clippy::excessive_precision)]
pub fn kelvin_to_rgb(kelvin: f32) -> (f32, f32, f32) {
    let temp = (kelvin.clamp(1000.0, 40000.0)) / 100.0;

    let red = if temp <= 66.0 {
        255.0
    } else {
        (329.698_727_446 * (temp - 60.0).powf(-0.133_204_759_2)).clamp(0.0, 255.0)
    };

    let green = if temp <= 66.0 {
        (99.470_802_586_1 * temp.ln() - 161.119_568_166_1).clamp(0.0, 255.0)
    } else {
        (288.122_169_528_3 * (temp - 60.0).powf(-0.075_514_849_2)).clamp(0.0, 255.0)
    };

    let blue = if temp >= 66.0 {
        255.0
    } else if temp <= 19.0 {
        0.0
    } else {
        (138.517_731_223_1 * (temp - 10.0).ln() - 305.044_792_730_7).clamp(0.0, 255.0)
    };

    (red, green, blue)
}

/// Channel multipliers relative to 6500K so the default temperature is identity.
pub fn kelvin_to_multipliers(kelvin: u32) -> (f32, f32, f32) {
    let (r, g, b) = kelvin_to_rgb(kelvin as f32);
    let (r0, g0, b0) = kelvin_to_rgb(6500.0);
    (
        (r / r0).clamp(0.0, 1.35),
        (g / g0).clamp(0.0, 1.35),
        (b / b0).clamp(0.0, 1.35),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_is_near_neutral() {
        let (r, g, b) = kelvin_to_multipliers(6500);
        assert!((r - 1.0).abs() < 0.02, "r={r}");
        assert!((g - 1.0).abs() < 0.02, "g={g}");
        assert!((b - 1.0).abs() < 0.02, "b={b}");
    }

    #[test]
    fn warmer_temperature_reduces_blue() {
        let (_, _, b_warm) = kelvin_to_multipliers(3500);
        let (_, _, b_day) = kelvin_to_multipliers(6500);
        assert!(b_warm < b_day);
        assert!(b_warm < 0.85);
    }

    #[test]
    fn cooler_temperature_reduces_red_relative_to_blue() {
        let (r_cool, _, b_cool) = kelvin_to_multipliers(9000);
        let (r_day, _, b_day) = kelvin_to_multipliers(6500);
        assert!(r_cool / b_cool < r_day / b_day);
    }

    #[test]
    fn extreme_kelvin_values_are_clamped() {
        let low = kelvin_to_rgb(200.0);
        let high = kelvin_to_rgb(80_000.0);
        for channel in [low.0, low.1, low.2, high.0, high.1, high.2] {
            assert!((0.0..=255.0).contains(&channel));
        }
    }
}
