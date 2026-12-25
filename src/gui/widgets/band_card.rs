// src/gui/widgets/band_card.rs
//
// Per-band card: header with solo/bypass chips plus one row of three knobs.

use egui::{CornerRadius, Id, Pos2, Rect, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;

use super::super::theme as th;
use super::{format_param_value, knob, mini_toggle, value_pill, KNOB_PILL_W, KNOB_SIZE, PILL_H};
use crate::params::BandParams;

// ── Band card ─────────────────────────────────────────────────────────────────

/// Height of a band card: header (name, crossover range, rule) plus one row of knobs.
pub const BAND_CARD_H: f32 = 168.0;

/// Three knobs side by side under a colored band header.
///
/// `subtitle` is the band's crossover range and updates live as the user drags the
/// crossover handles in the analyzer above.
pub fn band_card(
    ui: &Ui,
    rect: Rect,
    id: Id,
    theme: &th::BandTheme,
    subtitle: &str,
    band: BandParams<'_>,
    setter: &ParamSetter,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), theme.card_bg);
    th::hud_surface(
        &painter,
        rect,
        theme.card_border,
        theme.accent,
        theme.accent.linear_multiply(0.55),
    );

    let cx = rect.center().x;

    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 13.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(theme.name)
            .size(th::FONT_BAND)
            .extra_letter_spacing(0.8)
            .strong()
            .color(th::TEXT_PRIMARY),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 27.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(subtitle)
            .size(th::FONT_SMALL)
            .color(th::TEXT_DIM),
    );
    painter.rect_filled(
        Rect::from_center_size(
            Pos2::new(cx, rect.top() + 37.0),
            Vec2::new(rect.width() * 0.34, 1.0),
        ),
        0.0,
        theme.accent.linear_multiply(0.25),
    );

    // Compact audition chips in the top-right corner: S = solo, B = bypass.
    let chip_w = 18.0;
    let chip_h = 15.0;
    let chip_gap = 3.0;
    let chip_y = rect.top() + 6.0;
    let bypass_rect = Rect::from_min_size(
        Pos2::new(rect.right() - th::MARGIN as f32 - chip_w, chip_y),
        Vec2::new(chip_w, chip_h),
    );
    let solo_rect = Rect::from_min_size(
        Pos2::new(bypass_rect.left() - chip_gap - chip_w, chip_y),
        Vec2::new(chip_w, chip_h),
    );
    mini_toggle(
        ui,
        solo_rect,
        id.with("solo"),
        "S",
        band.solo,
        setter,
        theme.accent,
        "Solo this band (non-exclusive)",
    );
    mini_toggle(
        ui,
        bypass_rect,
        id.with("bypass"),
        "B",
        band.bypass,
        setter,
        theme.accent,
        "Bypass shaping: hear this band raw at unity gain",
    );

    // Knob columns.
    let margin = th::MARGIN as f32;
    let col_w = (rect.width() - margin * 2.0) / 3.0;
    let knobs_top = rect.top() + 46.0;

    let knobs = [
        ("Attack", band.attack),
        ("Sustain", band.sustain),
        ("Pump", band.pump),
    ];
    for (i, (label, param)) in knobs.into_iter().enumerate() {
        let col_cx = rect.left() + margin + col_w * (i as f32 + 0.5);

        th::paint_text(
            ui,
            &painter,
            Pos2::new(col_cx, knobs_top + 5.0),
            egui::Align2::CENTER_CENTER,
            egui::RichText::new(label)
                .size(th::FONT_LABEL)
                .color(th::TEXT_MUTED),
        );

        let knob_rect = Rect::from_center_size(
            Pos2::new(col_cx, knobs_top + 14.0 + KNOB_SIZE * 0.5),
            Vec2::splat(KNOB_SIZE),
        );
        knob(
            ui,
            knob_rect,
            id.with(("knob", i)),
            param,
            setter,
            theme.accent,
        );

        let pill_rect = Rect::from_center_size(
            Pos2::new(col_cx, knob_rect.bottom() + 7.0 + PILL_H * 0.5),
            Vec2::new(KNOB_PILL_W.min(col_w - 6.0), PILL_H),
        );
        value_pill(
            ui,
            pill_rect,
            id.with(("pill", i)),
            &format_param_value(param),
            param,
            setter,
            theme.accent,
        );
    }
}
