//! CPU-drawn line chart (no GPU, no chart crate).

use cpui::{Color, Rect, Sizing, Ui};

/// Draws `data` as a percentage series on a 0..=`max` vertical scale.
///
/// The area under the curve gets a faint tint (one thin column per sample),
/// plus the horizontal grid lines and the end-point marker.
pub fn line_chart(ui: &mut Ui<'_>, data: &[f32], max: f32, color: Color, height: f32) {
    let max = max.max(0.01);
    ui.canvas(Sizing::FILL, height).paint(|p| {
        let (w, h) = p.size();
        let theme = p.theme();
        let grid = theme.foreground.mix(theme.surface, 0.90);
        let muted = theme.foreground.mix(theme.surface, 0.75);
        if w <= 2.0 || h <= 2.0 {
            return;
        }

        for i in 1..4 {
            let y = h * i as f32 / 4.0;
            p.rect(Rect::new(0.0, y, w, 1.0), grid);
        }
        p.rect(Rect::new(0.0, 0.0, 1.0, h), muted);

        let Some(&first) = data.first() else {
            return;
        };
        let n = data.len();
        let step = if n > 1 { w / (n - 1) as f32 } else { w };
        let y_of = |v: f32| h - (v.clamp(0.0, max) / max) * (h - 2.0) - 1.0;

        // Faint area under the curve, drawn before the line.
        if n > 1 {
            let fill = color.alpha(0.10);
            for (i, &v) in data.iter().enumerate() {
                let x = i as f32 * step;
                let y = y_of(v);
                p.rect(
                    Rect::new(x, y, step.max(1.0), (h - y).max(0.0)),
                    fill,
                );
            }
        }

        // The line itself.
        let mut prev = (0.0, y_of(first));
        for (i, &v) in data.iter().enumerate().skip(1) {
            let x = i as f32 * step;
            let y = y_of(v);
            p.line(prev, (x, y), 1.8, color);
            prev = (x, y);
        }

        // End-point marker.
        let (x, y) = prev;
        p.rounded(
            Rect::new((x - 3.0).min(w - 6.0).max(0.0), y - 3.0, 6.0, 6.0),
            3.0,
            color,
        );
    });
}
