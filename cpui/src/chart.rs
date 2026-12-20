//! CPU-drawn line chart (no GPU, no chart crate).

use cpui::{Color, ColorStop, FillRule, GradientShape, Path, Rect, Sizing, Ui};

/// Fills the exact area between the polyline and the baseline with a vertical
/// fade. Using one polygon (instead of one rectangle per sample) keeps the
/// tint below the line even where the line slopes.
fn fill_under_curve(
    p: &mut cpui::Painter<'_>,
    data: &[f32],
    max: f32,
    color: Color,
    w: f32,
    h: f32,
) {
    let n = data.len();
    if n < 2 {
        return;
    }
    let step = w / (n - 1) as f32;
    let y_of = |v: f32| h - (v.clamp(0.0, max) / max) * (h - 2.0) - 1.0;
    let mut area = Path::new();
    area.move_to(0.0, y_of(data[0]));
    for (i, &v) in data.iter().enumerate().skip(1) {
        area.line_to(i as f32 * step, y_of(v));
    }
    area.line_to(w, h).line_to(0.0, h).close();
    let stops = [
        ColorStop::new(color.alpha(0.16), 0.0),
        ColorStop::new(color.alpha(0.0), 1.0),
    ];
    p.fill_path_gradient(
        &area,
        FillRule::NonZero,
        GradientShape::Linear(180.0),
        &stops,
        Rect::new(0.0, 0.0, w, h),
    );
}

/// Draws `data` as a percentage series on a 0..=`max` vertical scale.
///
/// The area under the curve gets a faint gradient tint that follows the line,
/// plus horizontal grid lines and the end-point marker.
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
        fill_under_curve(p, data, max, color, w, h);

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

/// Compact chart without grid lines or markers, for the resource tiles.
///
/// The canvas is pointer-transparent so clicks on the curve reach the card
/// (container) that owns the tile instead of being swallowed by the chart.
pub fn sparkline(ui: &mut Ui<'_>, data: &[f32], max: f32, color: Color, height: f32) {
    let max = max.max(0.01);
    ui.canvas(Sizing::FILL, height)
        .pointer_events_none()
        .paint(|p| {
        let (w, h) = p.size();
        if w <= 2.0 || h <= 2.0 {
            return;
        }
        let Some(&first) = data.first() else {
            return;
        };
        fill_under_curve(p, data, max, color, w, h);
        let n = data.len();
        let step = if n > 1 { w / (n - 1) as f32 } else { w };
        let y_of = |v: f32| h - (v.clamp(0.0, max) / max) * (h - 2.0) - 1.0;
        let mut prev = (0.0, y_of(first));
        for (i, &v) in data.iter().enumerate().skip(1) {
            let x = i as f32 * step;
            let y = y_of(v);
            p.line(prev, (x, y), 1.4, color);
            prev = (x, y);
        }
    });
}
