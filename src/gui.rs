// src/gui.rs
// Native egui editor for Spectral Orgasm, built on nice-plug-egui.
//
// The audio thread pushes mono-mix samples into a lock-free rtrb ring buffer. This
// editor drains that buffer on the GUI thread (see `spectrum.rs`), runs the FFT, and
// renders the result with native egui primitives. No FFT or rendering ever runs on
// the audio thread.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use atomic_float::AtomicF32;

use egui::Shape;
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::{BoolParam, FloatParam};
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::widgets;
use nice_plug_egui::{Frame, NiceEguiApp};

use crate::params::SpectralOrgasmParams;
use crate::spectrum::SpectrumAnalyzer;

/// State for the editor window. Created once in `SpectralOrgasm::default()` and moved
/// into the editor the first time the host opens it.
pub struct SpectralOrgasmEditor {
    pub params: Arc<SpectralOrgasmParams>,
    pub analyzer: SpectrumAnalyzer,
    /// Shared with the plugin so the GUI axis knows the current sample rate.
    pub sample_rate: Arc<AtomicF32>,
    /// Captured in `build()`, used to issue parameter changes from widgets.
    pub gui_ctx: Option<GuiContext>,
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
        // Pull the latest audio samples and recompute the spectrum (GUI thread only).
        self.analyzer.process_fft();
        let sample_rate = self.sample_rate.load(Ordering::Relaxed);

        egui::ScrollArea::vertical().show(ui, |ui| {
            render_spectrum(
                ui,
                &self.analyzer.db_bins,
                sample_rate,
                self.params.low_freq.value(),
                self.params.high_freq.value(),
            );

            if let Some(setter) = self.gui_ctx.as_ref().map(|ctx| ctx.param_setter()) {
                ui.separator();
                ui.heading("Spectral Orgasm");

                ui.label("Crossover / Envelope");
                egui::Grid::new("xover").spacing([18.0, 18.0]).show(ui, |ui| {
                    param_knob(ui, "Low Xover", &self.params.low_freq, &setter, 20.0, 500.0);
                    param_knob(ui, "High Xover", &self.params.high_freq, &setter, 1000.0, 16000.0);
                    param_knob(ui, "Env Attack", &self.params.attack_time, &setter, 0.1, 100.0);
                    param_knob(ui, "Env Release", &self.params.release_time, &setter, 10.0, 500.0);
                    ui.end_row();
                });

                ui.separator();
                ui.label("Bands (Attack / Sustain / Gain)");
                egui::Grid::new("bands").spacing([18.0, 18.0]).show(ui, |ui| {
                    param_knob(ui, "Low Atk", &self.params.low_attack, &setter, -24.0, 24.0);
                    param_knob(ui, "Low Sus", &self.params.low_sustain, &setter, -24.0, 24.0);
                    param_knob(ui, "Low Gain", &self.params.low_gain, &setter, -24.0, 24.0);
                    ui.end_row();
                    param_knob(ui, "Mid Atk", &self.params.mid_attack, &setter, -24.0, 24.0);
                    param_knob(ui, "Mid Sus", &self.params.mid_sustain, &setter, -24.0, 24.0);
                    param_knob(ui, "Mid Gain", &self.params.mid_gain, &setter, -24.0, 24.0);
                    ui.end_row();
                    param_knob(ui, "High Atk", &self.params.high_attack, &setter, -24.0, 24.0);
                    param_knob(ui, "High Sus", &self.params.high_sustain, &setter, -24.0, 24.0);
                    param_knob(ui, "High Gain", &self.params.high_gain, &setter, -24.0, 24.0);
                    ui.end_row();
                });

                ui.separator();
                ui.label("I/O");
                egui::Grid::new("io").spacing([18.0, 18.0]).show(ui, |ui| {
                    param_knob(ui, "Input Gain", &self.params.input_gain, &setter, -24.0, 24.0);
                    param_knob(ui, "Output Gain", &self.params.output_gain, &setter, -24.0, 24.0);
                    param_knob(ui, "Mix", &self.params.mix, &setter, 0.0, 100.0);
                    ui.end_row();
                });

                ui.separator();
                ui.label("Comb Filters (Low / Mid / High)");
                ui.horizontal_wrapped(|ui| {
                    param_slider(ui, "Low Delay", &self.params.web_low_delay, &setter);
                    param_slider(ui, "Low FB", &self.params.web_low_feedback, &setter);
                    param_slider(ui, "Low Mix", &self.params.web_low_mix, &setter);
                });
                ui.horizontal_wrapped(|ui| {
                    param_slider(ui, "Mid Delay", &self.params.web_mid_delay, &setter);
                    param_slider(ui, "Mid FB", &self.params.web_mid_feedback, &setter);
                    param_slider(ui, "Mid Mix", &self.params.web_mid_mix, &setter);
                });
                ui.horizontal_wrapped(|ui| {
                    param_slider(ui, "High Delay", &self.params.web_high_delay, &setter);
                    param_slider(ui, "High FB", &self.params.web_high_feedback, &setter);
                    param_slider(ui, "High Mix", &self.params.web_high_mix, &setter);
                });

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    bool_checkbox(ui, "Web Mode", &self.params.web_mode, &setter);
                    bool_checkbox(ui, "Delta", &self.params.delta, &setter);
                    bool_checkbox(ui, "Safety Clip", &self.params.safety_clip, &setter);
                    bool_checkbox(ui, "DC Blocker", &self.params.dc_blocker, &setter);
                });
            }

            // Keep the spectrum animating while the editor is open.
            ui.ctx().request_repaint();
        });
    }
}

/// Draw a native egui rotary knob. Returns `Some(new_value)` while the user is dragging it.
fn draw_knob(
    ui: &mut egui::Ui,
    label: &str,
    value: f32,
    min: f32,
    max: f32,
) -> Option<f32> {
    let size = egui::vec2(74.0, 74.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::drag());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) / 2.0) - 6.0;

    let t = ((value - min) / (max - min)).clamp(0.0, 1.0);
    let a_min = std::f32::consts::PI * 0.75;
    let a_max = std::f32::consts::PI * 2.25;
    let angle = a_min + t * (a_max - a_min);

    // Background track.
    painter.circle_stroke(center, radius, egui::Stroke::new(3.0, egui::Color32::from_gray(60)));
    // Value arc.
    draw_arc(
        &painter,
        center,
        radius,
        a_min,
        angle,
        egui::Stroke::new(3.0, egui::Color32::from_rgb(0, 255, 200)),
    );
    // Pointer.
    let tip = center + radius * egui::Vec2::new(angle.cos(), angle.sin());
    painter.line_segment(
        [center, tip],
        egui::Stroke::new(2.0, egui::Color32::from_rgb(0, 255, 200)),
    );

    let mut new_value = value;
    if response.dragged() {
        let delta = (-response.drag_delta().y / 200.0) * (max - min);
        new_value = (value + delta).clamp(min, max);
    }

    painter.text(
        center + egui::vec2(0.0, radius + 8.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.0),
        egui::Color32::from_gray(200),
    );
    painter.text(
        center + egui::vec2(0.0, radius + 22.0),
        egui::Align2::CENTER_CENTER,
        format!("{value:.2}"),
        egui::FontId::proportional(10.0),
        egui::Color32::from_gray(150),
    );

    if response.dragged() {
        Some(new_value)
    } else {
        None
    }
}

/// Draw an arc segment from `start` to `end` (radians) around `center`.
fn draw_arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    end: f32,
    stroke: egui::Stroke,
) {
    let span = (end - start).abs();
    let steps = ((span * 32.0 / std::f32::consts::PI) as usize + 1).clamp(1, 64);
    let mut prev = center + radius * egui::Vec2::new(start.cos(), start.sin());
    for i in 1..=steps {
        let a = start + (end - start) * (i as f32 / steps as f32);
        let p = center + radius * egui::Vec2::new(a.cos(), a.sin());
        painter.line_segment([prev, p], stroke);
        prev = p;
    }
}

/// Map a parameter to a knob and apply changes through the `ParamSetter`.
fn param_knob(
    ui: &mut egui::Ui,
    label: &str,
    param: &FloatParam,
    setter: &ParamSetter,
    min: f32,
    max: f32,
) {
    let value = param.value();
    if let Some(new_value) = draw_knob(ui, label, value, min, max) {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, new_value);
        setter.end_set_parameter(param);
    }
}

/// Map a parameter to a horizontal slider and apply changes through the `ParamSetter`.
fn param_slider(ui: &mut egui::Ui, label: &str, param: &FloatParam, setter: &ParamSetter) {
    ui.vertical(|ui| {
        ui.label(label);
        ui.add(widgets::ParamSlider::for_param(param, setter));
    });
}

/// Checkbox wired to a boolean parameter via the `ParamSetter`.
fn bool_checkbox(ui: &mut egui::Ui, label: &str, param: &BoolParam, setter: &ParamSetter) {
    let mut v = param.value();
    if ui.checkbox(&mut v, label).clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, v);
        setter.end_set_parameter(param);
    }
}

/// Render the dB spectrum on a logarithmic frequency axis using native egui primitives
/// (no third-party plotting crate). The GUI thread only ever calls this.
fn render_spectrum(
    ui: &mut egui::Ui,
    db_bins: &[f32],
    sample_rate: f32,
    low_freq: f32,
    high_freq: f32,
) {
    let bin_count = db_bins.len();
    if bin_count == 0 {
        return;
    }

    let bin_resolution = (sample_rate / 2.0) / bin_count as f32;

    let (rect, _response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 260.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    // Background.
    painter.rect_filled(rect, 0.0, egui::Color32::from_gray(18));

    let f_min = 20.0_f32;
    let f_max = 20000.0_f32;
    let l_min = f_min.log10();
    let l_max = f_max.log10();
    let db_min = -80.0_f32;
    let db_max = 12.0_f32;

    let x_of = |freq: f32| -> f32 {
        let l = freq.log10();
        rect.left() + ((l - l_min) / (l_max - l_min)) * rect.width()
    };
    let y_of = |db: f32| -> f32 {
        rect.bottom() - ((db - db_min) / (db_max - db_min)) * rect.height()
    };

    // Frequency grid lines (logarithmic positions).
    for &freq in &[100.0_f32, 1000.0, 10000.0] {
        let x = x_of(freq);
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, egui::Color32::from_gray(45)),
        );
    }
    // dB grid lines.
    for &db in &[-60.0_f32, -40.0, -20.0, 0.0] {
        let y = y_of(db);
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            egui::Stroke::new(1.0, egui::Color32::from_gray(45)),
        );
    }

    // Build the spectrum polyline (only bins within the audible/painted range).
    let mut points: Vec<egui::Pos2> = Vec::with_capacity(bin_count);
    for i in 0..bin_count {
        let freq = i as f32 * bin_resolution;
        if freq < f_min || freq > f_max {
            continue;
        }
        let db = db_bins[i].clamp(db_min, db_max);
        points.push(egui::pos2(x_of(freq), y_of(db)));
    }

    if points.len() >= 2 {
        // Filled area down to the baseline.
        let mut fill = points.clone();
        fill.push(egui::pos2(rect.right(), rect.bottom()));
        fill.push(egui::pos2(rect.left(), rect.bottom()));
        painter.add(Shape::convex_polygon(
            fill,
            egui::Color32::from_rgba_premultiplied(0, 255, 200, 40),
            egui::Stroke::NONE,
        ));

        // Spectrum line.
        painter.add(Shape::line(
            points,
            egui::Stroke::new(1.5, egui::Color32::from_rgb(0, 255, 200)),
        ));
    }

    // Crossover markers.
    let x_low = x_of(low_freq.clamp(f_min, f_max));
    let x_high = x_of(high_freq.clamp(f_min, f_max));
    painter.line_segment(
        [egui::pos2(x_low, rect.top()), egui::pos2(x_low, rect.bottom())],
        egui::Stroke::new(1.5, egui::Color32::from_rgb(0, 180, 216)),
    );
    painter.line_segment(
        [egui::pos2(x_high, rect.top()), egui::pos2(x_high, rect.bottom())],
        egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 77, 109)),
    );

    // Axis labels.
    painter.text(
        egui::pos2(rect.left() + 4.0, rect.top() + 2.0),
        egui::Align2::LEFT_TOP,
        "Spectrum (20 Hz - 20 kHz, log)",
        egui::FontId::proportional(11.0),
        egui::Color32::from_gray(170),
    );
    painter.text(
        egui::pos2(rect.right() - 4.0, rect.bottom() - 14.0),
        egui::Align2::RIGHT_BOTTOM,
        "0 dB",
        egui::FontId::proportional(10.0),
        egui::Color32::from_gray(120),
    );
}
