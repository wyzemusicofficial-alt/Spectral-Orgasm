// src/gui/rack.rs
//
// The utility row: timing, output and mode windows.

use egui::{Pos2, Rect, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::widgets as w;
use super::{skin, theme as th};
use crate::params::SpectralOrgasmParams;

/// One labelled knob. `gain_db` shows the range minimum as `-inf`.
struct Knob<'a> {
    label: &'a str,
    param: &'a FloatParam,
    gain_db: bool,
}

pub(super) fn show(ui: &Ui, rect: Rect, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let inner = rect.width() - th::GAP * 2.0;
    let timing = rect.with_max_x(rect.left() + (inner * 0.28).round());
    let output = Rect::from_min_size(
        Pos2::new(timing.right() + th::GAP, rect.top()),
        Vec2::new((inner * 0.41).round(), rect.height()),
    );
    let modes_window = rect.with_min_x(output.right() + th::GAP);

    knob_window(
        ui,
        timing,
        "TIMING",
        &[
            Knob {
                label: "Attack",
                param: &params.attack_time,
                gain_db: false,
            },
            Knob {
                label: "Release",
                param: &params.release_time,
                gain_db: false,
            },
        ],
        setter,
    );
    knob_window(
        ui,
        output,
        "OUTPUT",
        &[
            Knob {
                label: "In",
                param: &params.input_gain,
                gain_db: true,
            },
            Knob {
                label: "Out",
                param: &params.output_gain,
                gain_db: true,
            },
            Knob {
                label: "Mix",
                param: &params.mix,
                gain_db: false,
            },
        ],
        setter,
    );
    modes(ui, modes_window, params, setter);
}

fn knob_window(ui: &Ui, window: Rect, name: &str, knobs: &[Knob<'_>], setter: &ParamSetter) {
    const GAP: f32 = 8.0;
    const PILL_W: f32 = 80.0;

    let painter = ui.painter_at(window.expand(8.0));
    skin::glass(&painter, window);
    let body = skin::title_bar(ui, &painter, window, name, ".sys", th::ICE);
    let salt = ui.id().with(name);

    let cell_w = body.width() / knobs.len() as f32;
    let group_w = w::UTILITY_KNOB_SIZE + GAP + PILL_W;
    for (i, knob) in knobs.iter().enumerate() {
        let left = body.left() + cell_w * i as f32 + (cell_w - group_w) * 0.5;
        let knob_rect = Rect::from_min_size(
            Pos2::new(left, body.center().y - w::UTILITY_KNOB_SIZE * 0.5),
            Vec2::splat(w::UTILITY_KNOB_SIZE),
        );
        w::utility_knob(ui, knob_rect, salt.with(i), knob.param, setter, th::ICE);

        let x = knob_rect.right() + GAP + PILL_W * 0.5;
        th::paint_text(
            ui,
            &painter,
            Pos2::new(x, body.center().y - 11.0),
            egui::Align2::CENTER_CENTER,
            th::text(knob.label, th::FONT_LABEL, th::TEXT_SOFT),
        );
        let pill = Rect::from_center_size(
            Pos2::new(x, body.center().y + 10.0),
            Vec2::new(PILL_W, 20.0),
        );
        w::value_pill(
            ui,
            pill,
            salt.with(("pill", i)),
            &w::format_slider_value(knob.param, knob.gain_db),
            knob.param,
            setter,
            th::ICE,
        );
    }
}

fn modes(ui: &Ui, window: Rect, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let painter = ui.painter_at(window.expand(8.0));
    skin::glass(&painter, window);
    let body = skin::title_bar(ui, &painter, window, "MODES", ".exe", th::MINT);

    let key_w = (body.width() - th::PAD * 2.0 - th::GAP) * 0.5;
    let first = Rect::from_min_size(
        Pos2::new(body.left() + th::PAD, body.top() + 14.0),
        Vec2::new(key_w, 32.0),
    );
    let second = first.translate(Vec2::new(key_w + th::GAP, 0.0));
    for (rect, salt, label, param, accent, caption) in [
        (
            first,
            "web_toggle",
            "WEB",
            &params.web_mode,
            th::MINT,
            "3-band comb network",
        ),
        (
            second,
            "delta_toggle",
            "Δ",
            &params.delta,
            th::ICE,
            "Hear wet minus dry only",
        ),
    ] {
        w::toggle_in(
            ui,
            rect,
            ui.id().with(salt),
            label,
            param,
            setter,
            accent,
            true,
        );
        th::paint_text(
            ui,
            &painter,
            Pos2::new(rect.center().x, rect.bottom() + 17.0),
            egui::Align2::CENTER_CENTER,
            th::text(caption, th::FONT_LABEL, th::TEXT_SOFT),
        );
    }
}
