// src/gui/panel.rs
//
// The tabbed window at the bottom: envelope shaping, web-mode comb and advanced controls.

use egui::{Pos2, Rect, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;

use super::widgets as w;
use super::{skin, theme as th};
use crate::params::SpectralOrgasmParams;

const TABS: [&str; 3] = ["ENVELOPE", "WEB", "ADVANCED"];
/// Height of the strip holding the tabs.
const STRIP_H: f32 = 36.0;

pub(super) fn show(
    ui: &Ui,
    rect: Rect,
    tab: &mut usize,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    host_sample_rate: f32,
) {
    let painter = ui.painter_at(rect.expand(8.0));
    skin::glass(&painter, rect);

    let tabs = Rect::from_min_size(rect.min + Vec2::new(th::PAD, 7.0), Vec2::new(330.0, 26.0));
    if let Some(next) = w::segmented(
        ui,
        tabs,
        ui.id().with("tabs"),
        &TABS,
        *tab,
        th::CHROME_LIGHT,
    ) {
        *tab = next;
    }
    painter.hline(
        rect.x_range().shrink(1.0),
        rect.top() + STRIP_H + 2.0,
        egui::Stroke::new(1.0, th::GRID_STRONG),
    );

    let body = Rect::from_min_max(
        Pos2::new(rect.left() + th::PAD, rect.top() + STRIP_H + 8.0),
        rect.max - Vec2::new(th::PAD, 4.0),
    );
    match *tab {
        0 => envelope(ui, body, params, setter),
        1 => {
            if !params.web_mode.value() {
                th::paint_text(
                    ui,
                    &painter,
                    Pos2::new(rect.right() - th::PAD, tabs.center().y),
                    egui::Align2::RIGHT_CENTER,
                    th::text(
                        "Web mode is off. Turn it on in MODES to hear these.",
                        th::FONT_LABEL,
                        th::TEXT_SOFT,
                    ),
                );
            }
            web(ui, body, params, setter);
        }
        _ => advanced(ui, body, params, setter, host_sample_rate),
    }
}

fn heading(text: &str, color: egui::Color32) -> Option<egui::RichText> {
    Some(th::bold(text, th::FONT_LABEL, color))
}

/// Global envelope shaping: time/slow scales, curve, and the 12 per-band multipliers (U-4).
fn envelope(ui: &Ui, body: Rect, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let [global, low, mid, high] = w::split_columns(&ui.painter_at(body), body);

    let row = |label, param| w::Row {
        label,
        label_w: 72.0,
        param,
        badge_w: 66.0,
        gain_db: false,
    };
    w::slider_column(
        ui,
        global,
        ui.id().with("env_global"),
        heading("ALL BANDS", th::ICE),
        &[
            row("Time Scale", &params.env_time_scale),
            row("Slow Scale", &params.env_slow_scale),
            row("Curve", &params.env_curve),
        ],
        setter,
        th::ICE,
    );

    let columns = [low, mid, high];
    let titles = ["LOW BAND", "MID BAND", "HIGH BAND"];
    for (i, band) in params.bands().into_iter().enumerate() {
        let accent = th::BAND_COLORS[i];
        w::slider_column(
            ui,
            columns[i],
            ui.id().with(("env_mult", i)),
            heading(titles[i], accent),
            &[
                row("Fast Atk", band.fast_attack_mult),
                row("Fast Rel", band.fast_release_mult),
                row("Slow Atk", band.slow_attack_mult),
                row("Slow Rel", band.slow_release_mult),
                row("Gain", band.gain),
            ],
            setter,
            accent,
        );
    }
}

/// Web-mode comb controls.
fn web(ui: &Ui, body: Rect, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let columns: [Rect; 3] = w::split_columns(&ui.painter_at(body), body);
    let titles = ["LOW COMB", "MID COMB", "HIGH COMB"];

    let row = |label, param| w::Row {
        label,
        label_w: 62.0,
        param,
        badge_w: 66.0,
        gain_db: false,
    };
    for (i, band) in params.bands().into_iter().enumerate() {
        let accent = th::BAND_COLORS[i];
        w::slider_column(
            ui,
            columns[i],
            ui.id().with(("comb", i)),
            heading(titles[i], accent),
            &[
                row("Delay", band.comb_delay),
                row("Feedback", band.comb_feedback),
                row("Mix", band.comb_mix),
            ],
            setter,
            accent,
        );
    }
}

/// Safety clip, DC blocker, stereo detection and oversampling.
fn advanced(
    ui: &Ui,
    rect: Rect,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    host_sample_rate: f32,
) {
    const ROW_PITCH: f32 = 33.0;
    const ROW_H: f32 = 25.0;
    const BADGE_W: f32 = 66.0;

    let painter = ui.painter_at(rect);
    let clip_enabled = params.safety_clip.value();
    let row_y = |row: usize| rect.top() + 2.0 + row as f32 * ROW_PITCH;
    let caption = |row: usize, x: f32, text: String, color| {
        th::paint_text(
            ui,
            &painter,
            Pos2::new(x, row_y(row) + ROW_H * 0.5),
            egui::Align2::LEFT_CENTER,
            th::text(text, th::FONT_LABEL, color),
        );
    };

    // Row 1: master toggles.
    let btn_w = 140.0;
    let first = Rect::from_min_size(Pos2::new(rect.left(), row_y(0)), Vec2::new(btn_w, ROW_H));
    w::toggle_in(
        ui,
        first,
        ui.id().with("safety"),
        "SAFETY CLIP",
        &params.safety_clip,
        setter,
        th::ICE,
        true,
    );
    w::toggle_in(
        ui,
        first.translate(Vec2::new(btn_w + 8.0, 0.0)),
        ui.id().with("dc"),
        "DC BLOCKER",
        &params.dc_blocker,
        setter,
        th::ICE,
        true,
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.right(), first.center().y),
        egui::Align2::RIGHT_CENTER,
        th::text(
            "DC blocker at input  •  safety clip curve at output.",
            th::FONT_LABEL,
            th::TEXT_DIM,
        ),
    );

    // Row 2: safety-clip curve controls, dimmed while safety clip is off.
    w::toggle_in(
        ui,
        first.translate(Vec2::new(0.0, ROW_PITCH)),
        ui.id().with("soft_clip"),
        "SOFT CLIP",
        &params.clip_soft,
        setter,
        th::ICE,
        clip_enabled,
    );
    let gap = 24.0;
    let start_x = rect.left() + btn_w + 16.0;
    let cell_w = (rect.right() - start_x - gap * 2.0) / 3.0;
    for (i, (label, param)) in [
        ("Threshold", &params.clip_threshold),
        ("Knee", &params.clip_knee),
        ("Ceiling", &params.clip_ceiling),
    ]
    .into_iter()
    .enumerate()
    {
        let row = Rect::from_min_size(
            Pos2::new(start_x + i as f32 * (cell_w + gap), row_y(1)),
            Vec2::new(cell_w, ROW_H),
        );
        let label_w = 62.0;
        let config = w::SliderConfig {
            label,
            label_w,
            param,
            track_w: (cell_w - label_w - BADGE_W - 16.0).max(40.0),
            badge_w: BADGE_W,
            gain_db: false,
            enabled: clip_enabled,
        };
        let id = ui.id().with(("clip_slider", i));
        w::slider(ui, row, id, &config, setter, th::ICE);
    }

    // Row 3: stereo detection routing (independent / linked / mid-side + link).
    let seg_x = rect.left() + 124.0;
    let seg_w = 340.0;
    caption(2, rect.left(), "STEREO DETECTION".into(), th::TEXT_SOFT);
    w::int_selector(
        ui,
        Rect::from_min_size(Pos2::new(seg_x, row_y(2)), Vec2::new(seg_w, ROW_H)),
        ui.id().with("stereo_mode"),
        &["INDEPENDENT", "LINKED", "MID/SIDE"],
        &params.stereo_mode,
        setter,
        th::ICE,
    );
    let link_row = Rect::from_min_max(
        Pos2::new(seg_x + seg_w + 24.0, row_y(2)),
        Pos2::new(rect.right(), row_y(2) + ROW_H),
    );
    let label_w = 46.0;
    let config = w::SliderConfig {
        label: "Link",
        label_w,
        param: &params.stereo_link,
        track_w: (link_row.width() - label_w - BADGE_W - 16.0).max(40.0),
        badge_w: BADGE_W,
        gain_db: false,
        enabled: params.stereo_mode.value() == 1,
    };
    let id = ui.id().with("stereo_link");
    w::slider(ui, link_row, id, &config, setter, th::ICE);

    // Row 4: optional 2x / 4x oversampling + reported host latency.
    let over_w = 240.0;
    caption(3, rect.left(), "OVERSAMPLING".into(), th::TEXT_SOFT);
    w::int_selector(
        ui,
        Rect::from_min_size(Pos2::new(seg_x, row_y(3)), Vec2::new(over_w, ROW_H)),
        ui.id().with("oversample"),
        &["OFF", "2X", "4X"],
        &params.oversample,
        setter,
        th::ICE,
    );
    let latency = crate::dsp::oversample::latency_for_param(
        params.oversample.value().clamp(0, 2) as u8,
        host_sample_rate,
    );
    let text = format!("Latency: {latency} samples");
    caption(3, seg_x + over_w + 18.0, text, th::TEXT_DIM);
}
