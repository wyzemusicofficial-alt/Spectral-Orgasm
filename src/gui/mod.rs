// src/gui/mod.rs
//
// Editor layout for Spectral Orgasm.
//
// The UI is split into four layers:
//   theme.rs     palette, spacing, panel framing, text helpers
//   widgets.rs   knobs, sliders, toggles, accordion headers, band cards
//   analyzer.rs  spectrum plot + interactive crossover handles
//   this file    section order and the page-level layout
//
// Sections allocate fixed rectangles and paint into them rather than relying on nested
// auto-layout. That is deliberate: the previous implementation fought egui's auto-layout
// (`set_width` inside frames inside horizontal rows) and ended up squeezing two of the
// three band cards and the whole OUTPUT section off-screen.

mod analyzer;
mod theme;
mod widgets;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use atomic_float::AtomicF32;
use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::FloatParam;use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};

use self::analyzer::CrossoverHandle;
use self::theme as th;
use self::widgets as w;
use crate::params::SpectralOrgasmParams;
use crate::spectrum::SpectrumAnalyzer;

/// Height of the utility rack (envelope / output / modes).
const RACK_H: f32 = 116.0;

// ═══════════════════════════════════════════════════════════════════════════════
//  Editor
// ═══════════════════════════════════════════════════════════════════════════════

/// State for the editor window. Created once in `SpectralOrgasm::default()` and moved into
/// the editor the first time the host opens it.
pub struct SpectralOrgasmEditor {
    params: Arc<SpectralOrgasmParams>,
    analyzer: SpectrumAnalyzer,
    /// Shared with the plugin so the GUI axis knows the current sample rate.
    sample_rate: Arc<AtomicF32>,
    /// Captured in `build()`, used to issue parameter changes from widgets.
    gui_ctx: Option<GuiContext>,
    /// Whether the Web-mode comb section is expanded.
    web_open: bool,
    /// Whether the advanced (safety clip / DC blocker) section is expanded.
    advanced_open: bool,
    /// Crossover handle currently being dragged in the analyzer.
    dragging_crossover: Option<CrossoverHandle>,
}

impl SpectralOrgasmEditor {
    pub fn new(
        params: Arc<SpectralOrgasmParams>,
        analyzer: SpectrumAnalyzer,
        sample_rate: Arc<AtomicF32>,
    ) -> Self {
        Self {
            params,
            analyzer,
            sample_rate,
            gui_ctx: None,
            web_open: false,
            advanced_open: false,
            dragging_crossover: None,
        }
    }
}

impl NiceEguiApp for SpectralOrgasmEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        self.gui_ctx = Some(gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        // Drain the ring buffer and recompute the spectrum (GUI thread only).
        self.analyzer.process_fft();

        ui.painter().rect_filled(ui.max_rect(), 0.0, th::BG_APP);

        // ~60 Hz updates keep the analyzer smooth without free-running the CPU.
        ui.ctx()
            .request_repaint_after(Duration::from_millis(16));

        ui.spacing_mut().item_spacing = Vec2::new(th::GAP, th::GAP);

        // Clone so the parameter setter no longer borrows `self`; widgets then borrow
        // individual fields freely.
        let gui = self.gui_ctx.clone();

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            header(ui);

            let Some(gui) = gui else { return };
            let setter = gui.param_setter();

            let low_freq = self.params.low_freq.value();
            let high_freq = self.params.high_freq.value();

            // 1. Band cards.
            ui.add_space(th::SECTION_GAP);
            band_cards(ui, &self.params, &setter, low_freq, high_freq);

            // 2. Integrated spectrum & crossover.
            ui.add_space(th::SECTION_GAP);
            let salt = ui.id().with("analyzer");
            analyzer::show(
                ui,
                salt,
                &mut self.dragging_crossover,
                analyzer::AnalyzerInput {
                    db_bins: &self.analyzer.db_bins,
                    sample_rate: self.sample_rate.load(Ordering::Relaxed),
                    setter: &setter,
                    low: &self.params.low_freq,
                    high: &self.params.high_freq,
                    low_freq,
                    high_freq,
                },
            );

            // 3. Utility rack.
            ui.add_space(th::SECTION_GAP);
            rack(ui, &self.params, &setter);

            // 4. Web-mode comb controls.
            ui.add_space(th::SECTION_GAP);
            let salt = ui.id().with("acc_web");
            w::accordion_header(
                ui,
                salt,
                "WEB MODE CONTROLS",
                self.web_open,
                th::ACCENT_WEB,
                &mut self.web_open,
            );
            if self.web_open {
                web_body(ui, &self.params, &setter);
            }

            // 5. Advanced.
            let salt = ui.id().with("acc_advanced");
            w::accordion_header(
                ui,
                salt,
                "ADVANCED",
                self.advanced_open,
                th::ACCENT,
                &mut self.advanced_open,
            );
            if self.advanced_open {
                advanced_body(ui, &self.params, &setter);
            }

            ui.add_space(th::SECTION_GAP);
            footer(ui);
        });
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Header
// ═══════════════════════════════════════════════════════════════════════════════

fn header(ui: &mut egui::Ui) {
    const H: f32 = 62.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), H), Sense::hover());
    let painter = ui.painter_at(rect);
    let cx = rect.center().x;

    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 17.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new("SPECTRAL ORGASM")
            .size(26.0)
            .strong()
            .color(th::ACCENT),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 38.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new("3-Band Transient Shaper • by Wyz3Music")
            .size(11.0)
            .color(th::TEXT_DIM),
    );
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(cx, rect.top() + 53.0), Vec2::new(280.0, 1.0)),
        0.0,
        th::ACCENT.linear_multiply(0.22),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Band cards
// ═══════════════════════════════════════════════════════════════════════════════

fn band_cards(
    ui: &mut egui::Ui,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    low_freq: f32,
    high_freq: f32,
) {
    let card_w = ((ui.available_width() - th::GAP * 2.0) / 3.0).floor();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = th::GAP;

        let rows: [(&str, &FloatParam); 3] = [
            ("Attack", &params.low_attack),
            ("Sustain", &params.low_sustain),
            ("Gain", &params.low_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("low");
        w::band_card(
            ui,
            rect,
            salt,
            &th::LOW_BAND,
            &format!("20 - {low_freq:.0} Hz"),
            setter,
            rows,
        );

        let rows = [
            ("Attack", &params.mid_attack),
            ("Sustain", &params.mid_sustain),
            ("Gain", &params.mid_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("mid");
        w::band_card(
            ui,
            rect,
            salt,
            &th::MID_BAND,
            &format!("{low_freq:.0} - {high_freq:.0} Hz"),
            setter,
            rows,
        );

        let rows = [
            ("Attack", &params.high_attack),
            ("Sustain", &params.high_sustain),
            ("Gain", &params.high_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("high");
        w::band_card(
            ui,
            rect,
            salt,
            &th::HIGH_BAND,
            &format!("{high_freq:.0} - 20k Hz"),
            setter,
            rows,
        );
    });
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Utility rack
// ═══════════════════════════════════════════════════════════════════════════════

/// Envelope, output and mode toggles in one framed, three-column strip.
fn rack(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, RACK_H), Sense::hover());

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::RADIUS), th::BG_PANEL);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::RADIUS),
        egui::Stroke::new(1.0, th::BORDER),
        egui::StrokeKind::Middle,
    );

    let margin = th::MARGIN as f32;
    let inner_top = rect.top() + margin;
    let inner_w = rect.width() - margin * 2.0;
    let col_w = (inner_w - w::COLUMN_GAP * 2.0) / 3.0;
    let col_h = RACK_H - margin * 2.0;

    let columns = [0usize, 1, 2].map(|i| {
        Rect::from_min_size(
            Pos2::new(rect.left() + margin + i as f32 * (col_w + w::COLUMN_GAP), inner_top),
            Vec2::new(col_w, col_h),
        )
    });

    // Dividers between columns.
    for i in 1..3 {
        let x = rect.left() + margin + i as f32 * (col_w + w::COLUMN_GAP) - w::COLUMN_GAP * 0.5;
        painter.line_segment(
            [
                Pos2::new(x, inner_top + 2.0),
                Pos2::new(x, rect.bottom() - margin - 2.0),
            ],
            egui::Stroke::new(1.0, th::BORDER_DIVIDER),
        );
    }

    w::slider_column(
        ui,
        columns[0],
        ui.id().with("env"),
        Some(heading("ENVELOPE")),
        &[
            w::Row {
                label: "Attack",
                label_w: 56.0,
                param: &params.attack_time,
                badge_w: 62.0,
            },
            w::Row {
                label: "Release",
                label_w: 56.0,
                param: &params.release_time,
                badge_w: 62.0,
            },
        ],
        setter,
        th::ACCENT,
    );

    w::slider_column(
        ui,
        columns[1],
        ui.id().with("out"),
        Some(heading("OUTPUT")),
        &[
            w::Row {
                label: "In",
                label_w: 56.0,
                param: &params.input_gain,
                badge_w: 62.0,
            },
            w::Row {
                label: "Out",
                label_w: 56.0,
                param: &params.output_gain,
                badge_w: 62.0,
            },
            w::Row {
                label: "Mix",
                label_w: 56.0,
                param: &params.mix,
                badge_w: 62.0,
            },
        ],
        setter,
        th::ACCENT,
    );

    // Modes column: two toggles side by side.
    let col = columns[2];
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), col.top() + 7.0),
        egui::Align2::LEFT_CENTER,
        heading("MODES"),
    );

    let btn_y = col.top() + w::HEADING_H;
    let btn_w = (col.width() - 8.0) * 0.5;
    w::toggle_in(
        ui,
        Rect::from_min_size(Pos2::new(col.left(), btn_y), Vec2::new(btn_w, 24.0)),
        ui.id().with("web_toggle"),
        "WEB",
        &params.web_mode,
        setter,
        th::ACCENT_WEB,
    );
    w::toggle_in(
        ui,
        Rect::from_min_size(
            Pos2::new(col.left() + btn_w + 8.0, btn_y),
            Vec2::new(btn_w, 24.0),
        ),
        ui.id().with("delta_toggle"),
        "Δ",
        &params.delta,
        setter,
        th::ACCENT,
    );

    // Faint captions: fills the column's empty lower half and says what the modes do.
    let caption_y = btn_y + 32.0;
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("WEB - 3-band comb network")
            .size(8.5)
            .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y + 12.0),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("Δ - outputs wet - dry only")
            .size(8.5)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Collapsible sections
// ═══════════════════════════════════════════════════════════════════════════════

fn web_body(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    th::attached_bottom().show(ui, |ui| {
        let height = w::HEADING_H + w::ROW_PITCH * 2.0 + w::SLIDER_ROW_H;
        let columns = w::three_columns(ui, height);

        for (i, (title, accent)) in [
            ("LOW COMB", th::LOW_BAND.accent),
            ("MID COMB", th::MID_BAND.accent),
            ("HIGH COMB", th::HIGH_BAND.accent),
        ]
        .into_iter()
        .enumerate()
        {
            let (delay, feedback, mix) = match i {
                0 => (
                    &params.web_low_delay,
                    &params.web_low_feedback,
                    &params.web_low_mix,
                ),
                1 => (
                    &params.web_mid_delay,
                    &params.web_mid_feedback,
                    &params.web_mid_mix,
                ),
                _ => (
                    &params.web_high_delay,
                    &params.web_high_feedback,
                    &params.web_high_mix,
                ),
            };

            let salt = ui.id().with(("comb", i));
            w::slider_column(
                ui,
                columns[i],
                salt,
                Some(heading_colored(title, accent)),
                &[
                    w::Row {
                        label: "Delay",
                        label_w: 56.0,
                        param: delay,
                        badge_w: 62.0,
                    },
                    w::Row {
                        label: "Feedback",
                        label_w: 56.0,
                        param: feedback,
                        badge_w: 62.0,
                    },
                    w::Row {
                        label: "Mix",
                        label_w: 56.0,
                        param: mix,
                        badge_w: 62.0,
                    },
                ],
                setter,
                accent,
            );
        }
    });
}

fn advanced_body(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    th::attached_bottom().show(ui, |ui| {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());

        let btn_w = 140.0;
        w::toggle_in(
            ui,
            Rect::from_min_size(rect.left_top(), Vec2::new(btn_w, 24.0)),
            ui.id().with("safety"),
            "SAFETY CLIP",
            &params.safety_clip,
            setter,
            th::ACCENT,
        );
        w::toggle_in(
            ui,
            Rect::from_min_size(
                Pos2::new(rect.left() + btn_w + 8.0, rect.top()),
                Vec2::new(btn_w, 24.0),
            ),
            ui.id().with("dc"),
            "DC BLOCKER",
            &params.dc_blocker,
            setter,
            th::ACCENT,
        );

        th::paint_text(
            ui,
            &ui.painter_at(rect),
            Pos2::new(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            egui::RichText::new("Protection stages, applied at the output.")
                .size(9.5)
                .color(th::TEXT_DIM),
        );
    });
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Footer
// ═══════════════════════════════════════════════════════════════════════════════

fn footer(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter_at(rect);

    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new("DRAG TO ADJUST   •   DOUBLE-CLICK TO RESET   •   SHIFT FOR FINE TUNE")
            .size(9.0)
            .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.right(), rect.center().y),
        egui::Align2::RIGHT_CENTER,
        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(9.0)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Small helpers
// ═══════════════════════════════════════════════════════════════════════════════

fn heading(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(10.0)
        .strong()
        .color(th::TEXT_MUTED)
}

fn heading_colored(text: &str, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).size(10.0).strong().color(color)
}
