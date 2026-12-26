// src/gui/widgets/band_card.rs
//
// Per-band window: title bar with range and solo/bypass keys, then one row of three knobs.

use egui::{Id, Pos2, Rect, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;

use super::super::{skin, theme as th};
use super::{format_param_value, knob, mini_toggle, value_pill, KNOB_PILL_W, KNOB_SIZE, PILL_H};
use crate::params::BandParams;

/// Band `index` (low, mid, high) as a window with three knobs side by side.
///
/// `range` is the band's crossover range and updates live as the user drags the
/// crossover handles in the analyzer.
pub fn band_card(
    ui: &Ui,
    rect: Rect,
    id: Id,
    index: usize,
    range: &str,
    band: BandParams<'_>,
    setter: &ParamSetter,
) {
    let accent = th::BAND_COLORS[index];
    let painter = ui.painter_at(rect.expand(8.0));
    skin::glass(&painter, rect);
    let body = skin::title_bar(ui, &painter, rect, th::BAND_NAMES[index], ".band", accent);

    // Audition keys at the right of the title bar: S = solo, B = bypass.
    let chip = Vec2::new(24.0, 20.0);
    let chip_y = rect.top() + (th::TITLE_H - chip.y) * 0.5 + 0.5;
    let bypass_rect = Rect::from_min_size(Pos2::new(rect.right() - 8.0 - chip.x, chip_y), chip);
    let solo_rect = bypass_rect.translate(Vec2::new(-(chip.x + 4.0), 0.0));
    mini_toggle(
        ui,
        solo_rect,
        id.with("solo"),
        "S",
        band.solo,
        setter,
        accent,
        "Solo this band (non-exclusive)",
    );
    mini_toggle(
        ui,
        bypass_rect,
        id.with("bypass"),
        "B",
        band.bypass,
        setter,
        accent,
        "Bypass shaping: hear this band raw at unity gain",
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(solo_rect.left() - 10.0, solo_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        th::text(range, th::FONT_LABEL, th::TEXT),
    );

    // Knob columns.
    let col_w = (rect.width() - th::PAD * 2.0) / 3.0;
    let knobs = [
        ("Attack", band.attack),
        ("Sustain", band.sustain),
        ("Pump", band.pump),
    ];
    for (i, (label, param)) in knobs.into_iter().enumerate() {
        let col_cx = rect.left() + th::PAD + col_w * (i as f32 + 0.5);

        th::paint_text(
            ui,
            &painter,
            Pos2::new(col_cx, body.top() + 15.0),
            egui::Align2::CENTER_CENTER,
            th::text(label, th::FONT_LABEL, th::TEXT_SOFT),
        );

        let knob_rect = Rect::from_center_size(
            Pos2::new(col_cx, body.top() + 27.0 + KNOB_SIZE * 0.5),
            Vec2::splat(KNOB_SIZE),
        );
        knob(ui, knob_rect, id.with(("knob", i)), param, setter, accent);

        let pill_rect = Rect::from_center_size(
            Pos2::new(col_cx, knob_rect.bottom() + 6.0 + PILL_H * 0.5),
            Vec2::new(KNOB_PILL_W.min(col_w - 6.0), PILL_H),
        );
        value_pill(
            ui,
            pill_rect,
            id.with(("pill", i)),
            &format_param_value(param),
            param,
            setter,
            accent,
        );
    }
}
