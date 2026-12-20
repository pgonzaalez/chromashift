use chromashift::lut::{build_gamma_ramp, ramp_to_preview_points};
use chromashift::models::ColorAdjustments;
use gpui_kit::*;

pub fn curve_points(adjustments: &ColorAdjustments) -> Vec<[f32; 3]> {
    ramp_to_preview_points(&build_gamma_ramp(adjustments))
}

pub fn paint_lut_curve(
    bounds: Bounds<Pixels>,
    adjustments: &ColorAdjustments,
    dark: bool,
    window: &mut Window,
) {
    let pad = px(16.);
    let plot = Bounds::new(
        point(bounds.origin.x + pad, bounds.origin.y + pad),
        size(
            (bounds.size.width - pad * 2.).max(px(1.)),
            (bounds.size.height - pad * 2.).max(px(1.)),
        ),
    );

    let canvas = if dark { rgb(0x242426) } else { rgb(0xF2F2F7) };
    window.paint_quad(fill(bounds, canvas).corner_radii(px(12.)));

    let grid = if dark {
        rgba(0xFFFFFF14)
    } else {
        rgba(0x00000014)
    };
    for step in 1..4 {
        let x = plot.origin.x + plot.size.width * (step as f32 / 4.);
        let y = plot.origin.y + plot.size.height * (step as f32 / 4.);
        window.paint_quad(fill(
            Bounds::new(point(x, plot.origin.y), size(px(1.), plot.size.height)),
            grid,
        ));
        window.paint_quad(fill(
            Bounds::new(point(plot.origin.x, y), size(plot.size.width, px(1.))),
            grid,
        ));
    }

    let mut identity = PathBuilder::stroke(px(1.25));
    identity.move_to(point(plot.origin.x, plot.origin.y + plot.size.height));
    identity.line_to(point(plot.origin.x + plot.size.width, plot.origin.y));
    if let Ok(path) = identity.build() {
        window.paint_path(
            path,
            if dark {
                rgba(0xEBEBF538)
            } else {
                rgba(0x3C3C4347)
            },
        );
    }

    let points = curve_points(adjustments);
    let colors = [rgba(0xFF453AE6), rgba(0x30D158E6), rgba(0x0A84FFE6)];
    for (channel, color) in colors.into_iter().enumerate() {
        let mut builder = PathBuilder::stroke(px(2.));
        for (index, sample) in points.iter().enumerate() {
            let x = plot.origin.x + plot.size.width * (index as f32 / 255.);
            let y = plot.origin.y + plot.size.height * (1.0 - sample[channel]);
            if index == 0 {
                builder.move_to(point(x, y));
            } else {
                builder.line_to(point(x, y));
            }
        }
        if let Ok(path) = builder.build() {
            window.paint_path(path, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_points_follow_lut_math() {
        let points = curve_points(&ColorAdjustments {
            temperature: 3400,
            ..ColorAdjustments::default()
        });
        assert_eq!(points.len(), 256);
        assert!(points[200][2] < points[200][0]);
    }
}
