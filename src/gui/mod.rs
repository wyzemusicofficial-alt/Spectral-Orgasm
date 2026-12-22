// src/gui/mod.rs
//
// Editor layout for Spectral Orgasm.
//
// The UI is split into four layers:
//   theme.rs       palette, spacing, panel framing, text helpers
//   widgets.rs     knobs, sliders, toggles, accordion headers, band cards
//   analyzer.rs    spectrum plot + interactive crossover handles
//   this file      section order and the page-level layout
//
// Section state modules:
//   preset_bar.rs  preset strip (manager, list, selection, import dialog)
//   scale_menu.rs  GUI-scale menu (open flag, persisted default scale)
//
// Sections allocate fixed rectangles and paint into them rather than relying on nested
// auto-layout. That is deliberate: the previous implementation fought egui's auto-layout
// (`set_width` inside frames inside horizontal rows) and ended up squeezing two of the
// three band cards and the whole OUTPUT section off-screen.

mod analyzer;
mod preset_bar;
mod scale_menu;
pub mod settings;
mod theme;
mod widgets;

/// Logical size the layout is designed for at 100 % GUI scale.
pub const BASE_WIDTH: f32 = 1180.0;
pub const BASE_HEIGHT: f32 = 820.0;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use atomic_float::AtomicF32;
use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::FloatParam;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};

use self::analyzer::CrossoverHandle;
use self::preset_bar::PresetBarState;
use self::scale_menu::ScaleMenuState;
use self::settings::UiSettings;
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
    /// Preset strip state (manager, list, selection, import dialog).
    presets: PresetBarState,
    /// Whether the Envelope Shaping section is expanded.
    envelope_open: bool,
    /// Whether the Web-mode comb section is expanded.
    web_open: bool,
    /// Whether the advanced (safety clip / DC blocker) section is expanded.
    advanced_open: bool,
    /// Crossover handle currently being dragged in the analyzer.
    dragging_crossover: Option<CrossoverHandle>,
    /// Title's GUI-scale menu state (open flag + persisted default scale).
    scale_menu: ScaleMenuState,
}

impl SpectralOrgasmEditor {
    pub fn new(
        params: Arc<SpectralOrgasmParams>,
        analyzer: SpectrumAnalyzer,
        sample_rate: Arc<AtomicF32>,
        ui_scale: f32,
    ) -> Self {
        Self {
            params,
            analyzer,
            sample_rate,
            gui_ctx: None,
            presets: PresetBarState::new(None),
            envelope_open: false,
            web_open: false,
            advanced_open: false,
            dragging_crossover: None,
            scale_menu: ScaleMenuState::new(ui_scale),
        }
    }
}

impl NiceEguiApp for SpectralOrgasmEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        gui_ctx: GuiContext,
        frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        // Stock egui widgets (text field, scroll bar, tooltips) use the same palette.
        th::apply_visuals(&egui_ctx);
        self.gui_ctx = Some(gui_ctx);
        // Keep the editor window handle so native dialogs can be owned by the plugin window.
        self.presets
            .set_window_handle(Some(frame.baseview_window().platform_handle()));
        Ok(())
    }

    fn editor_closed(&mut self) {
        // Drop the modal parent handle and any pending import receiver so a late result
        // is ignored rather than applied after reopen.
        self.presets.on_editor_closed();
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        // Drain the ring buffer and recompute the spectrum (GUI thread only).
        self.analyzer.process_fft();

        th::vertical_gradient(ui.painter(), ui.max_rect(), th::BG_TOP, th::BG_BOTTOM);
        // Very faint chassis texture. Panels paint over it, so it only shows in the gutters.
        th::scanlines(ui.painter(), ui.max_rect());

        // ~60 Hz updates keep the analyzer smooth without free-running the CPU.
        ui.ctx().request_repaint_after(Duration::from_millis(16));

        ui.spacing_mut().item_spacing = Vec2::new(th::GAP, 0.0);
        // Layout budget: the page must fit the default window without a scrollbar.
        // At 100 % the content viewport ends at y = 806 (BASE_HEIGHT minus window chrome
        // and ROOT_MARGIN), so the footer bottom must stay at or above that. Vertical
        // rhythm comes from explicit `add_space` calls because item_spacing.y is 0.

        // Clone so the parameter setter no longer borrows `self`; widgets then borrow
        // individual fields freely.
        let gui = self.gui_ctx.clone();

        egui::Frame::new()
            .inner_margin(egui::Margin::same(th::ROOT_MARGIN))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    header(ui, self);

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

                    // 4. Envelope shaping (global scales + per-band multipliers).
                    ui.add_space(th::SECTION_GAP);
                    let salt = ui.id().with("acc_envelope");
                    let header_rect = w::accordion_header(
                        ui,
                        salt,
                        "ENVELOPE SHAPING",
                        self.envelope_open,
                        th::ACCENT,
                        &mut self.envelope_open,
                    );
                    if self.envelope_open {
                        let body_rect = envelope_body(ui, &self.params, &setter);
                        th::seam_blend(ui.painter(), header_rect, body_rect);
                    }

                    // 5. Web-mode comb controls.
                    ui.add_space(th::SECTION_GAP);
                    let salt = ui.id().with("acc_web");
                    let header_rect = w::accordion_header(
                        ui,
                        salt,
                        "WEB MODE CONTROLS",
                        self.web_open,
                        th::ACCENT_WEB,
                        &mut self.web_open,
                    );
                    if self.web_open {
                        let body_rect = web_body(ui, &self.params, &setter);
                        th::seam_blend(ui.painter(), header_rect, body_rect);
                    }

                    // 6. Advanced.
                    ui.add_space(6.0);
                    let salt = ui.id().with("acc_advanced");
                    let header_rect = w::accordion_header(
                        ui,
                        salt,
                        "ADVANCED",
                        self.advanced_open,
                        th::ACCENT,
                        &mut self.advanced_open,
                    );
                    if self.advanced_open {
                        let body_rect = advanced_body(
                            ui,
                            &self.params,
                            &setter,
                            self.sample_rate.load(Ordering::Relaxed),
                        );
                        th::seam_blend(ui.painter(), header_rect, body_rect);
                    }

                    ui.add_space(th::SECTION_GAP);
                    footer(ui);
                });
            });

        // The grip lives outside the scroll area so it stays pinned to the window corner.
        ui_scale_grip(ui);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Header
// ═══════════════════════════════════════════════════════════════════════════════

fn header(ui: &mut egui::Ui, editor: &mut SpectralOrgasmEditor) {
    const H: f32 = 48.0;
    let (rect, _response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), H), Sense::hover());
    let painter = ui.painter_at(rect);

    // Brand block, left aligned. The wordmark doubles as the GUI-scale menu button
    // (Serum's logo menu equivalent), so the click target hugs the drawn text.
    let text_rect = th::glow_text(
        ui,
        &painter,
        Pos2::new(rect.left() + 2.0, rect.center().y - 7.0),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new("SPECTRAL ORGASM")
            .size(th::FONT_WORDMARK)
            .strong()
            .color(th::ACCENT),
        th::ACCENT.linear_multiply(th::TITLE_GLOW_ALPHA),
    );
    let title_rect = text_rect.expand2(Vec2::new(10.0, 7.0));
    let title_resp = ui.interact(title_rect, ui.id().with("gui_scale_button"), Sense::click());
    if title_resp.clicked() {
        editor.scale_menu.toggle();
    }
    if title_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    th::chevron(
        &painter,
        Pos2::new(text_rect.right() + 10.0, text_rect.center().y),
        4.5,
        editor.scale_menu.is_open(),
        if title_resp.hovered() {
            th::ACCENT
        } else {
            th::TEXT_DIM
        },
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left() + 2.0, rect.center().y + 12.0),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new("3-Band Transient Shaper • by J-HYE")
            .size(th::FONT_LABEL)
            .color(th::TEXT_MUTED),
    );

    // The preset strip shares the row with the brand, so the header costs one 48 px band
    // instead of a title band plus a separate bar.
    let preset_left = (text_rect.right() + 26.0)
        .max(rect.left() + 250.0)
        .min(rect.right() - 360.0);
    let preset_rect = Rect::from_min_max(
        Pos2::new(preset_left, rect.top() + (H - 36.0) * 0.5),
        Pos2::new(rect.right(), rect.top() + (H + 36.0) * 0.5),
    );
    editor
        .presets
        .show(ui, preset_rect, &editor.params, editor.gui_ctx.as_ref());

    if editor.scale_menu.is_open() {
        editor.scale_menu.show(ui, &title_rect);
    }
}

/// Serum-style corner grip: drag it to change the GUI scale.
///
/// Deliberately *not* a window resize. The page is built from fixed rectangles, so a
/// taller/wider window only adds canvas — changing the zoom factor scales the whole
/// layout, which is what Serum's corner drag does. `BASE_WIDTH` is the logical width the
/// window keeps at every scale, so `drag_delta / BASE_WIDTH` is the exact physical
/// growth ratio.
fn ui_scale_grip(ui: &mut egui::Ui) {
    const SIZE: f32 = 20.0;

    let rect = Rect::from_min_size(
        ui.max_rect().right_bottom() - Vec2::splat(SIZE + 2.0),
        Vec2::splat(SIZE),
    );
    let resp = ui.interact(rect, ui.id().with("ui_scale_grip"), Sense::drag());

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    }

    if resp.dragged() {
        let current = ui.ctx().zoom_factor();
        let target = UiSettings::clamp_scale(current * (1.0 + resp.drag_delta().x / BASE_WIDTH));
        // 1 % steps keep the value stable against pointer jitter.
        let target = (target * 100.0).round() / 100.0;
        if (target - current).abs() > 0.004 {
            ui.ctx().set_zoom_factor(target);
        }
        ui.ctx().request_repaint();
    }

    let hot = resp.hovered() || resp.dragged();
    let color = if hot { th::ACCENT } else { th::TEXT_MUTED };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_INSET);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(
            1.0,
            if hot {
                th::ACCENT.linear_multiply(0.6)
            } else {
                th::NEON_BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    let corner = rect.right_bottom() - Vec2::splat(3.0);
    let mut w = 4.0;
    while w <= SIZE - 4.0 {
        painter.line_segment(
            [
                Pos2::new(corner.x - w, corner.y),
                Pos2::new(corner.x, corner.y - w),
            ],
            egui::Stroke::new(1.2, color),
        );
        w += 4.0;
    }
}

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
            &params.low_solo,
            &params.low_bypass,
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
            &params.mid_solo,
            &params.mid_bypass,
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
            &params.high_solo,
            &params.high_bypass,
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
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_PANEL);
    th::hud_surface(
        &painter,
        rect,
        th::NEON_BORDER,
        th::ACCENT,
        th::ACCENT.linear_multiply(0.4),
    );

    let margin = th::MARGIN as f32;
    let inner_top = rect.top() + margin;
    let inner_w = rect.width() - margin * 2.0;
    let col_w = (inner_w - w::COLUMN_GAP * 2.0) / 3.0;
    let col_h = RACK_H - margin * 2.0;

    let columns = [0usize, 1, 2].map(|i| {
        Rect::from_min_size(
            Pos2::new(
                rect.left() + margin + i as f32 * (col_w + w::COLUMN_GAP),
                inner_top,
            ),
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
                gain_db: false,
            },
            w::Row {
                label: "Release",
                label_w: 56.0,
                param: &params.release_time,
                badge_w: 62.0,
                gain_db: false,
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
                gain_db: true,
            },
            w::Row {
                label: "Out",
                label_w: 56.0,
                param: &params.output_gain,
                badge_w: 62.0,
                gain_db: true,
            },
            w::Row {
                label: "Mix",
                label_w: 56.0,
                param: &params.mix,
                badge_w: 62.0,
                gain_db: false,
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
        true,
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
        true,
    );

    // Faint captions: fills the column's empty lower half and says what the modes do.
    let caption_y = btn_y + 32.0;
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("WEB - 3-band comb network")
            .size(th::FONT_MICRO)
            .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y + 12.0),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("Δ - outputs wet - dry only")
            .size(th::FONT_MICRO)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Collapsible sections
// ═══════════════════════════════════════════════════════════════════════════════

/// Global envelope shaping: time/slow scales, curve, and the 12 per-band multipliers (U-4).
fn envelope_body(
    ui: &mut egui::Ui,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
) -> egui::Rect {
    th::attached_bottom()
        .show(ui, |ui| {
            // Row 1: global controls.
            let global_h = w::HEADING_H + w::SLIDER_ROW_H;
            let columns = w::three_columns(ui, global_h);
            w::slider_column(
                ui,
                columns[0],
                ui.id().with("env_global_time"),
                Some(heading("GLOBAL")),
                &[w::Row {
                    label: "Time Scale",
                    label_w: 72.0,
                    param: &params.env_time_scale,
                    badge_w: 62.0,
                    gain_db: false,
                }],
                setter,
                th::ACCENT,
            );
            w::slider_column(
                ui,
                columns[1],
                ui.id().with("env_global_slow"),
                Some(heading_colored("SLOW ENVELOPE", th::ACCENT)),
                &[w::Row {
                    label: "Slow Scale",
                    label_w: 72.0,
                    param: &params.env_slow_scale,
                    badge_w: 62.0,
                    gain_db: false,
                }],
                setter,
                th::ACCENT,
            );
            w::slider_column(
                ui,
                columns[2],
                ui.id().with("env_global_curve"),
                Some(heading_colored("FOLLOWER CURVE", th::ACCENT)),
                &[w::Row {
                    label: "Curve",
                    label_w: 72.0,
                    param: &params.env_curve,
                    badge_w: 62.0,
                    gain_db: false,
                }],
                setter,
                th::ACCENT,
            );

            ui.add_space(6.0);

            // Row 2: per-band envelope multipliers (the 12 host params, now visible).
            let mult_h = w::HEADING_H + w::ROW_PITCH * 3.0 + w::SLIDER_ROW_H;
            let columns = w::three_columns(ui, mult_h);
            let bands = [
                (
                    "LOW BAND",
                    th::LOW_BAND.accent,
                    &params.low_fast_attack_mult,
                    &params.low_fast_release_mult,
                    &params.low_slow_attack_mult,
                    &params.low_slow_release_mult,
                ),
                (
                    "MID BAND",
                    th::MID_BAND.accent,
                    &params.mid_fast_attack_mult,
                    &params.mid_fast_release_mult,
                    &params.mid_slow_attack_mult,
                    &params.mid_slow_release_mult,
                ),
                (
                    "HIGH BAND",
                    th::HIGH_BAND.accent,
                    &params.high_fast_attack_mult,
                    &params.high_fast_release_mult,
                    &params.high_slow_attack_mult,
                    &params.high_slow_release_mult,
                ),
            ];
            for (i, (title, accent, fast_a, fast_r, slow_a, slow_r)) in
                bands.into_iter().enumerate()
            {
                w::slider_column(
                    ui,
                    columns[i],
                    ui.id().with(("env_mult", i)),
                    Some(heading_colored(title, accent)),
                    &[
                        w::Row {
                            label: "Fast Atk",
                            label_w: 62.0,
                            param: fast_a,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Fast Rel",
                            label_w: 62.0,
                            param: fast_r,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Slow Atk",
                            label_w: 62.0,
                            param: slow_a,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Slow Rel",
                            label_w: 62.0,
                            param: slow_r,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                    ],
                    setter,
                    accent,
                );
            }
        })
        .response
        .rect
}

fn web_body(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) -> egui::Rect {
    th::attached_bottom()
        .show(ui, |ui| {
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
                            gain_db: false,
                        },
                        w::Row {
                            label: "Feedback",
                            label_w: 56.0,
                            param: feedback,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Mix",
                            label_w: 56.0,
                            param: mix,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                    ],
                    setter,
                    accent,
                );
            }
        })
        .response
        .rect
}

fn advanced_body(
    ui: &mut egui::Ui,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    host_sample_rate: f32,
) -> egui::Rect {
    th::attached_bottom()
        .show(ui, |ui| {
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 124.0), Sense::hover());
            let clip_enabled = params.safety_clip.value();

            // Row 1: master toggles keep their original positions.
            let btn_w = 140.0;
            w::toggle_in(
                ui,
                Rect::from_min_size(rect.left_top(), Vec2::new(btn_w, 24.0)),
                ui.id().with("safety"),
                "SAFETY CLIP",
                &params.safety_clip,
                setter,
                th::ACCENT,
                true,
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
                true,
            );

            th::paint_text(
                ui,
                &ui.painter_at(rect),
                Pos2::new(rect.right(), rect.top() + 13.0),
                egui::Align2::RIGHT_CENTER,
                egui::RichText::new("DC blocker at input  •  safety clip curve at output.")
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_DIM),
            );

            // Row 2: safety-clip curve controls, dimmed while safety clip is off.
            let clip_y = rect.top() + 34.0;
            w::toggle_in(
                ui,
                Rect::from_min_size(Pos2::new(rect.left(), clip_y), Vec2::new(btn_w, 24.0)),
                ui.id().with("soft_clip"),
                "SOFT CLIP",
                &params.clip_soft,
                setter,
                th::ACCENT,
                clip_enabled,
            );

            let gap = 16.0;
            let start_x = rect.left() + btn_w + 8.0;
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
                    Pos2::new(start_x + i as f32 * (cell_w + gap), clip_y),
                    Vec2::new(cell_w, 24.0),
                );
                let label_w = 62.0;
                let badge_w = 62.0;
                let config = w::SliderConfig {
                    label,
                    label_w,
                    param,
                    track_w: (cell_w - label_w - badge_w - 16.0).max(40.0),
                    badge_w,
                    gain_db: false,
                    enabled: clip_enabled,
                };
                w::slider(
                    ui,
                    row,
                    ui.id().with(("clip_slider", i)),
                    &config,
                    setter,
                    th::ACCENT,
                );
            }

            // Row 3: stereo detection routing (independent / linked / mid-side + link).
            let stereo_y = rect.top() + 64.0;
            let seg_x = rect.left() + 104.0;
            let seg_w = 330.0;
            th::paint_text(
                ui,
                &ui.painter_at(rect),
                Pos2::new(rect.left(), stereo_y + 12.0),
                egui::Align2::LEFT_CENTER,
                egui::RichText::new("STEREO DETECTION")
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_MUTED),
            );
            w::segmented(
                ui,
                Rect::from_min_size(Pos2::new(seg_x, stereo_y), Vec2::new(seg_w, 24.0)),
                ui.id().with("stereo_mode"),
                &["INDEPENDENT", "LINKED", "MID/SIDE"],
                &params.stereo_mode,
                setter,
                th::ACCENT,
                true,
            );
            let linked = params.stereo_mode.value() == 1;
            let link_x = seg_x + seg_w + 18.0;
            let link_w = rect.right() - link_x;
            let link_row = Rect::from_min_size(
                Pos2::new(link_x, stereo_y),
                Vec2::new(link_w.max(120.0), 24.0),
            );
            let label_w = 46.0;
            let badge_w = 62.0;
            let config = w::SliderConfig {
                label: "Link",
                label_w,
                param: &params.stereo_link,
                track_w: (link_row.width() - label_w - badge_w - 16.0).max(40.0),
                badge_w,
                gain_db: false,
                enabled: linked,
            };
            w::slider(
                ui,
                link_row,
                ui.id().with("stereo_link"),
                &config,
                setter,
                th::ACCENT,
            );

            // Row 4: optional 2x / 4x oversampling + reported host latency.
            let over_y = rect.top() + 94.0;
            th::paint_text(
                ui,
                &ui.painter_at(rect),
                Pos2::new(rect.left(), over_y + 12.0),
                egui::Align2::LEFT_CENTER,
                egui::RichText::new("OVERSAMPLING")
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_MUTED),
            );
            let over_w = 240.0;
            w::segmented(
                ui,
                Rect::from_min_size(Pos2::new(seg_x, over_y), Vec2::new(over_w, 24.0)),
                ui.id().with("oversample"),
                &["OFF", "2X", "4X"],
                &params.oversample,
                setter,
                th::ACCENT,
                true,
            );
            let latency = crate::dsp::oversample::latency_for_param(
                params.oversample.value().clamp(0, 2) as u8,
                host_sample_rate,
            );
            th::paint_text(
                ui,
                &ui.painter_at(rect),
                Pos2::new(seg_x + over_w + 18.0, over_y + 12.0),
                egui::Align2::LEFT_CENTER,
                egui::RichText::new(format!("Latency: {latency} samples"))
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_DIM),
            );
        })
        .response
        .rect
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Footer
// ═══════════════════════════════════════════════════════════════════════════════

fn footer(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter_at(rect);

    // Neon finish: a hairline rule along the top edge, with a short accent tick at the
    // start. Both live inside the footer's own 20 px band; the text is untouched.
    // Half-pixel offset: a 1 px stroke centred on the clip edge would be cut in half.
    let rule_y = rect.top() + 0.5;
    painter.line_segment(
        [
            Pos2::new(rect.left(), rule_y),
            Pos2::new(rect.right(), rule_y),
        ],
        egui::Stroke::new(1.0, th::NEON_BORDER),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left(), rule_y),
            Pos2::new(rect.left() + th::FOOTER_TICK_LEN, rule_y),
        ],
        egui::Stroke::new(1.0, th::ACCENT.linear_multiply(0.4)),
    );

    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new(
            "DRAG TO ADJUST   •   DOUBLE-CLICK TO RESET   •   SHIFT FOR FINE TUNE   •   DRAG CORNER TO SCALE",
        )
        .size(th::FONT_SMALL)
        .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.right(), rect.center().y),
        egui::Align2::RIGHT_CENTER,
        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(th::FONT_SMALL)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Small helpers
// ═══════════════════════════════════════════════════════════════════════════════

fn heading(text: &str) -> egui::RichText {
    th::caps(text, th::FONT_BODY).strong().color(th::TEXT_MUTED)
}

fn heading_colored(text: &str, color: egui::Color32) -> egui::RichText {
    th::caps(text, th::FONT_BODY).strong().color(color)
}
