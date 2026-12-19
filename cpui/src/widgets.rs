//! Small reusable widgets built from primitive CPUI components.

use std::fmt::Display;

use cpui::{Color, IconName, Ui};

/// One summary card: icon + label + a big value + a quiet subtitle.
///
/// `value` and `sub` receive the UI so callers can format numbers with
/// `format_args!` (no heap allocation per frame).
pub fn stat_card(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    value: impl FnOnce(&mut Ui<'_>),
    sub: impl FnOnce(&mut Ui<'_>),
) {
    let t = ui.theme();
    let surface = t.surface;
    ui.column()
        .w_fill()
        .p(10.0)
        .bg(surface)
        .bordered()
        .rounded(10.0)
        .children(|ui| {
            ui.row().w_fill().gap(9.0).items_center().children(|ui| {
                ui.icon(icon);
                ui.column().gap(1.0).min_w(0.0).children(|ui| {
                    ui.text(label).text_sm().muted();
                    ui.column().gap(0.0).children(value);
                    ui.column().gap(0.0).children(sub);
                });
            });
        });
}

/// A quiet label/value pair used in the stats grids.
pub fn stat_pair(ui: &mut Ui<'_>, label: &str, value: impl Display) {
    ui.column()
        .w_fill()
        .gap(1.0)
        .children(|ui| {
            ui.text(label).text_sm().muted();
            ui.text(value).text_sm().font_bold();
        });
}

/// Formats bytes as MB with one decimal (uses `format_args!` at call sites to
/// keep the UI allocation-free).
pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// Formats bytes as GB with two decimals.
pub fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

/// Soft tinted accent, useful for charts and highlights.
pub fn accent() -> Color {
    Color::hex(0x2f6fed)
}

pub fn violet() -> Color {
    Color::hex(0x7c5cff)
}
