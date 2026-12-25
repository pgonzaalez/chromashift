use crate::color_temp::kelvin_to_multipliers;
use crate::models::ColorAdjustments;

/// 5×5 color matrix used by `MagSetFullscreenColorEffect`.
///
/// Layout matches GDI+ / Magnification: `out[j] = sum_i in[i] * transform[i][j]`
/// with `in = [R, G, B, A, 1]`. The last row holds translation.
pub type MagColorMatrix = [[f32; 5]; 5];

const LUMA_R: f32 = 0.2126;
const LUMA_G: f32 = 0.7152;
const LUMA_B: f32 = 0.0722;

pub fn identity_matrix() -> MagColorMatrix {
    [
        [1.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn is_identity_matrix(matrix: &MagColorMatrix) -> bool {
    let identity = identity_matrix();
    for row in 0..5 {
        for col in 0..5 {
            if (matrix[row][col] - identity[row][col]).abs() > 1e-4 {
                return false;
            }
        }
    }
    true
}

/// Build a Magnification color matrix from ChromaShift adjustments.
///
/// Gamma is a non-linear curve and cannot be expressed as a 5×5 matrix; the
/// Windows backend still writes gamma through `SetDeviceGammaRamp` when that
/// path is accepted. Brightness, contrast, RGB gain, temperature, and
/// saturation/vibrance are encoded here so ACM/HDR desktops still change.
pub fn adjustments_to_matrix(adjustments: &ColorAdjustments) -> MagColorMatrix {
    let adj = adjustments.clone().clamped();
    if is_neutral_matrix_adjustments(&adj) {
        return identity_matrix();
    }

    let saturation = 1.0 + (adj.vibrance / 100.0);
    let (tint_r, tint_g, tint_b) = kelvin_to_multipliers(adj.temperature);
    let scale_r = adj.brightness * adj.gain_r * tint_r;
    let scale_g = adj.brightness * adj.gain_g * tint_g;
    let scale_b = adj.brightness * adj.gain_b * tint_b;

    let mut matrix = hue_rotation_matrix(adj.hue);
    matrix = multiply(&matrix, &saturation_matrix(saturation));
    matrix = multiply(&matrix, &contrast_matrix(adj.contrast));
    matrix = multiply(&matrix, &scale_matrix(scale_r, scale_g, scale_b));
    matrix
}

/// Pure hue rotation as a 5×5 color matrix, in degrees.
///
/// Uses the same linear-RGB matrix as CSS/SVG `hue-rotate`, expressed in
/// ChromaShift's row-vector convention: `out[j] = sum_i in[i] * m[i][j]`.
pub fn hue_rotation_matrix(degrees: f32) -> MagColorMatrix {
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    let mut matrix = identity_matrix();
    matrix[0][0] = 0.213 + cos * 0.787 - sin * 0.213;
    matrix[0][1] = 0.213 - cos * 0.213 + sin * 0.143;
    matrix[0][2] = 0.213 - cos * 0.213 - sin * 0.787;
    matrix[1][0] = 0.715 - cos * 0.715 - sin * 0.715;
    matrix[1][1] = 0.715 + cos * 0.285 + sin * 0.140;
    matrix[1][2] = 0.715 - cos * 0.715 + sin * 0.715;
    matrix[2][0] = 0.072 - cos * 0.072 + sin * 0.928;
    matrix[2][1] = 0.072 - cos * 0.072 - sin * 0.283;
    matrix[2][2] = 0.072 + cos * 0.928 + sin * 0.072;
    matrix
}

pub fn apply_matrix(matrix: &MagColorMatrix, rgb: [f32; 3]) -> [f32; 3] {
    let input = [rgb[0], rgb[1], rgb[2], 1.0, 1.0];
    let mut output = [0.0f32; 3];
    for (dst, slot) in output.iter_mut().enumerate() {
        let mut sum = 0.0;
        for src in 0..5 {
            sum += input[src] * matrix[src][dst];
        }
        *slot = sum;
    }
    output
}

fn is_neutral_matrix_adjustments(adj: &ColorAdjustments) -> bool {
    (adj.brightness - 1.0).abs() < f32::EPSILON
        && (adj.contrast - 1.0).abs() < f32::EPSILON
        && adj.temperature == crate::models::DEFAULT_TEMPERATURE_K
        && adj.hue.abs() < f32::EPSILON
        && adj.vibrance.abs() < f32::EPSILON
        && (adj.gain_r - 1.0).abs() < f32::EPSILON
        && (adj.gain_g - 1.0).abs() < f32::EPSILON
        && (adj.gain_b - 1.0).abs() < f32::EPSILON
}

fn saturation_matrix(saturation: f32) -> MagColorMatrix {
    let s = saturation;
    let inv = 1.0 - s;
    let mut matrix = identity_matrix();
    matrix[0][0] = inv * LUMA_R + s;
    matrix[0][1] = inv * LUMA_R;
    matrix[0][2] = inv * LUMA_R;
    matrix[1][0] = inv * LUMA_G;
    matrix[1][1] = inv * LUMA_G + s;
    matrix[1][2] = inv * LUMA_G;
    matrix[2][0] = inv * LUMA_B;
    matrix[2][1] = inv * LUMA_B;
    matrix[2][2] = inv * LUMA_B + s;
    matrix
}

fn contrast_matrix(contrast: f32) -> MagColorMatrix {
    let mut matrix = identity_matrix();
    let translate = 0.5 * (1.0 - contrast);
    matrix[0][0] = contrast;
    matrix[1][1] = contrast;
    matrix[2][2] = contrast;
    matrix[4][0] = translate;
    matrix[4][1] = translate;
    matrix[4][2] = translate;
    matrix
}

fn scale_matrix(r: f32, g: f32, b: f32) -> MagColorMatrix {
    let mut matrix = identity_matrix();
    matrix[0][0] = r;
    matrix[1][1] = g;
    matrix[2][2] = b;
    matrix
}

fn multiply(a: &MagColorMatrix, b: &MagColorMatrix) -> MagColorMatrix {
    let mut out = [[0.0f32; 5]; 5];
    for i in 0..5 {
        for j in 0..5 {
            let mut sum = 0.0;
            for k in 0..5 {
                sum += a[i][k] * b[k][j];
            }
            out[i][j] = sum;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ColorAdjustments;

    fn assert_near(actual: f32, expected: f32, label: &str) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "{label}: {actual} vs {expected}"
        );
    }

    #[test]
    fn neutral_adjustments_produce_identity_matrix() {
        let matrix = adjustments_to_matrix(&ColorAdjustments::default());
        assert!(is_identity_matrix(&matrix));
        let out = apply_matrix(&matrix, [0.25, 0.5, 0.75]);
        assert_near(out[0], 0.25, "r");
        assert_near(out[1], 0.5, "g");
        assert_near(out[2], 0.75, "b");
    }

    #[test]
    fn brightness_scales_all_channels() {
        let matrix = adjustments_to_matrix(&ColorAdjustments {
            brightness: 0.5,
            ..ColorAdjustments::default()
        });
        let out = apply_matrix(&matrix, [0.8, 0.6, 0.4]);
        assert_near(out[0], 0.4, "r");
        assert_near(out[1], 0.3, "g");
        assert_near(out[2], 0.2, "b");
    }

    #[test]
    fn contrast_scales_around_mid_gray() {
        let matrix = adjustments_to_matrix(&ColorAdjustments {
            contrast: 1.5,
            ..ColorAdjustments::default()
        });
        let mid = apply_matrix(&matrix, [0.5, 0.5, 0.5]);
        assert_near(mid[0], 0.5, "mid r");
        let high = apply_matrix(&matrix, [1.0, 1.0, 1.0]);
        assert_near(high[0], 1.25, "high r");
        let low = apply_matrix(&matrix, [0.0, 0.0, 0.0]);
        assert_near(low[0], -0.25, "low r");
    }

    #[test]
    fn warm_temperature_reduces_blue() {
        let matrix = adjustments_to_matrix(&ColorAdjustments {
            temperature: 3400,
            ..ColorAdjustments::default()
        });
        let out = apply_matrix(&matrix, [1.0, 1.0, 1.0]);
        assert!(out[2] < out[0], "blue {} red {}", out[2], out[0]);
        assert!(out[2] < 0.85);
    }

    #[test]
    fn vibrance_increases_saturation() {
        let gray = [0.5, 0.5, 0.5];
        let color = [0.8, 0.2, 0.2];
        let neutral = apply_matrix(&adjustments_to_matrix(&ColorAdjustments::default()), color);
        let boosted = apply_matrix(
            &adjustments_to_matrix(&ColorAdjustments {
                vibrance: 80.0,
                ..ColorAdjustments::default()
            }),
            color,
        );
        let gray_out = apply_matrix(
            &adjustments_to_matrix(&ColorAdjustments {
                vibrance: 80.0,
                ..ColorAdjustments::default()
            }),
            gray,
        );
        assert_near(gray_out[0], 0.5, "gray r");
        assert_near(gray_out[1], 0.5, "gray g");
        let spread = |rgb: [f32; 3]| (rgb[0] - rgb[1]).abs() + (rgb[1] - rgb[2]).abs();
        assert!(spread(boosted) > spread(neutral));
    }

    #[test]
    fn hue_rotation_shifts_primaries() {
        let neutral = apply_matrix(
            &adjustments_to_matrix(&ColorAdjustments::default()),
            [1.0, 0.0, 0.0],
        );
        assert_near(neutral[0], 1.0, "neutral red");
        assert_near(neutral[1], 0.0, "neutral green");

        let rotated = apply_matrix(
            &adjustments_to_matrix(&ColorAdjustments {
                hue: 120.0,
                ..ColorAdjustments::default()
            }),
            [1.0, 0.0, 0.0],
        );
        assert!(
            rotated[1] > rotated[0],
            "red should move toward green: {rotated:?}"
        );
        assert!(rotated[1] > 0.2);

        let back = apply_matrix(&hue_rotation_matrix(120.0), [0.0, 1.0, 0.0]);
        assert!(back[2] > back[1], "green should move toward blue: {back:?}");
    }

    #[test]
    fn zero_hue_is_identity() {
        let matrix = hue_rotation_matrix(0.0);
        assert!(is_identity_matrix(&matrix));
    }

    #[test]
    fn rgb_gain_scales_each_channel() {
        let matrix = adjustments_to_matrix(&ColorAdjustments {
            gain_r: 1.20,
            gain_g: 1.00,
            gain_b: 0.50,
            ..ColorAdjustments::default()
        });
        let out = apply_matrix(&matrix, [1.0, 1.0, 1.0]);
        assert!(out[0] > out[1]);
        assert!(out[1] > out[2]);
        assert_near(out[2], 0.5, "blue gain");
    }
}
