// src/gui/analyzer.rs
//
// The integrated frequency analyzer: real-time FFT spectrum with the three Linkwitz-Riley
// crossover responses drawn over it, plus draggable crossover handles.
//
// Everything is painted into one explicitly allocated panel rectangle so the plot geometry
// can never drift away from its interaction areas.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Shape, Ui, Vec2};
use num_complex::Complex32;

use super::theme as th;
use crate::dsp::biquad::BiquadCoeffs;
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

// ── Metrics ───────────────────────────────────────────────────────────────────

/// Total height of the analyzer panel, header row included.
pub const PANEL_H: f32 = 330.0;

const F_MIN: f32 = 20.0;
const F_MAX: f32 = 20_000.0;
const DB_MIN: f32 = -60.0;
const DB_MAX: f32 = 6.0;

/// Horizontal distance, in pixels, at which a click starts dragging a handle.
const HANDLE_HIT: f32 = 36.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CrossoverHandle {
    Low,
    High,
}

/// Everything the analyzer needs for one frame.
pub struct AnalyzerInput<'a> {
    pub db_bins: &'a [f32],
    pub sample_rate: f32,
    pub setter: &'a ParamSetter<'a>,
    pub low: &'a FloatParam,
    pub high: &'a FloatParam,
    pub low_freq: f32,
    pub high_freq: f32,
}

/// Frequency → x position inside a log-scaled plot.
struct Axis {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    l_min: f32,
    l_max: f32,
}

impl Axis {
    fn new(plot: Rect) -> Self {
        Self {
            left: plot.left(),
            right: plot.right(),
            top: plot.top(),
            bottom: plot.bottom(),
            l_min: F_MIN.log10(),
            l_max: F_MAX.log10(),
        }
    }

    fn x_of(&self, freq: f32) -> f32 {
        let f = freq.clamp(F_MIN, F_MAX);
        let t = (f.log10() - self.l_min) / (self.l_max - self.l_min);
        self.left + t * (self.right - self.left)
    }

    fn freq_at(&self, x: f32) -> f32 {
        let t = ((x - self.left) / (self.right - self.left)).clamp(0.0, 1.0);
        10.0_f32.powf(self.l_min + t * (self.l_max - self.l_min))
    }

    fn y_of(&self, db: f32) -> f32 {
        let t = ((db - DB_MIN) / (DB_MAX - DB_MIN)).clamp(0.0, 1.0);
        self.bottom - t * (self.bottom - self.top)
    }
}

// ── Panel ─────────────────────────────────────────────────────────────────────

pub fn show(ui: &mut Ui, id: Id, dragging: &mut Option<CrossoverHandle>, input: AnalyzerInput<'_>) {
    let width = ui.available_width();
    let (panel, _) = ui.allocate_exact_size(Vec2::new(width, PANEL_H), egui::Sense::hover());

    let painter = ui.painter_at(panel);
    painter.rect_filled(panel, CornerRadius::same(th::HUD_RADIUS), th::BG_PANEL);
    th::hud_surface(
        &painter,
        panel,
        th::NEON_BORDER,
        th::ACCENT,
        th::ACCENT.linear_multiply(0.4),
    );

    draw_header(ui, &painter, panel, &input);

    // Plot canvas inside the panel.
    let graph = Rect::from_min_max(
        Pos2::new(panel.left() + 10.0, panel.top() + 30.0),
        Pos2::new(panel.right() - 10.0, panel.bottom() - 10.0),
    );
    painter.rect_filled(graph, CornerRadius::same(th::HUD_RADIUS), th::BG_GRAPH);
    painter.rect_stroke(
        graph,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, th::NEON_BORDER),
        egui::StrokeKind::Middle,
    );

    // Reserved gutters: right for the dB scale, bottom for the frequency scale.
    let plot = Rect::from_min_max(
        Pos2::new(graph.left() + 8.0, graph.top() + 6.0),
        Pos2::new(graph.right() - 36.0, graph.bottom() - 16.0),
    );
    let axis = Axis::new(plot);

    draw_grid(ui, &painter, graph, plot, &axis);
    draw_spectrum(&painter, plot, &axis, input.db_bins, input.sample_rate);
    draw_crossover_curves(
        &painter,
        &axis,
        input.sample_rate,
        input.low_freq,
        input.high_freq,
    );
    draw_handles(ui, id, dragging, &painter, graph, plot, &axis, &input);
}

// ── Header row ────────────────────────────────────────────────────────────────

fn draw_header(ui: &Ui, painter: &egui::Painter, panel: Rect, input: &AnalyzerInput<'_>) {
    let y = panel.top() + 17.0;

    th::paint_text(
        ui,
        painter,
        Pos2::new(panel.left() + 12.0, y),
        egui::Align2::LEFT_CENTER,
        th::caps("SPECTRUM & CROSSOVER", th::FONT_BODY)
            .strong()
            .color(th::TEXT_MUTED),
    );

    // Live band ranges, right aligned.
    let readouts = [
        (
            format!("LOW  {} - {:.0} Hz", F_MIN as i32, input.low_freq),
            th::LOW_BAND.accent,
        ),
        (
            format!("MID  {:.0} - {:.0} Hz", input.low_freq, input.high_freq),
            th::MID_BAND.accent,
        ),
        (
            format!("HIGH  {:.0} - {:.0} Hz", input.high_freq, F_MAX as i32),
            th::HIGH_BAND.accent,
        ),
    ];

    let font = egui::FontId::proportional(th::FONT_LABEL);
    let mut x = panel.right() - 12.0;
    for (text, color) in readouts.iter().rev() {
        let w = painter
            .layout_no_wrap(text.clone(), font.clone(), *color)
            .size()
            .x;
        th::paint_text(
            ui,
            painter,
            Pos2::new(x - w, y),
            egui::Align2::LEFT_CENTER,
            egui::RichText::new(text.as_str())
                .size(th::FONT_LABEL)
                .color(*color),
        );
        x -= w + 18.0;
    }
}

// ── Grid ──────────────────────────────────────────────────────────────────────

fn draw_grid(ui: &Ui, painter: &egui::Painter, graph: Rect, plot: Rect, axis: &Axis) {
    let grid = egui::Stroke::new(0.4, th::PLOT_GRID);

    for db in [6.0, 0.0, -12.0, -24.0, -36.0, -48.0, -60.0] {
        let y = axis.y_of(db);
        let zero = db == 0.0;
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            if zero {
                egui::Stroke::new(0.8, th::PLOT_ZERO)
            } else {
                grid
            },
        );

        let label = if db > 0.0 {
            format!("+{db:.0}")
        } else {
            format!("{db:.0}")
        };
        th::paint_text(
            ui,
            painter,
            Pos2::new(graph.right() - 30.0, y),
            egui::Align2::LEFT_CENTER,
            egui::RichText::new(label)
                .size(th::FONT_MICRO)
                .color(if zero { th::TEXT_PRIMARY } else { th::TEXT_DIM }),
        );
    }

    for freq in [
        50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0,
    ] {
        let x = axis.x_of(freq);
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            grid,
        );
    }

    for (freq, label) in [
        (20.0, "20"),
        (100.0, "100"),
        (1_000.0, "1k"),
        (10_000.0, "10k"),
    ] {
        th::paint_text(
            ui,
            painter,
            Pos2::new(axis.x_of(freq), graph.bottom() - 4.0),
            egui::Align2::CENTER_BOTTOM,
            egui::RichText::new(label)
                .size(th::FONT_MICRO)
                .color(th::TEXT_DIM),
        );
    }
}

// ── Spectrum ──────────────────────────────────────────────────────────────────

fn draw_spectrum(
    painter: &egui::Painter,
    plot: Rect,
    axis: &Axis,
    db_bins: &[f32],
    sample_rate: f32,
) {
    let bin_count = db_bins.len();
    if bin_count == 0 || sample_rate <= 0.0 {
        return;
    }

    let bin_res = (sample_rate * 0.5) / bin_count as f32;
    let mut points = Vec::with_capacity(bin_count / 2);

    for (i, db) in db_bins.iter().enumerate() {
        let freq = i as f32 * bin_res;
        if !(F_MIN..=F_MAX).contains(&freq) {
            continue;
        }
        points.push(Pos2::new(
            axis.x_of(freq),
            axis.y_of(db.clamp(DB_MIN, DB_MAX)),
        ));
    }

    if points.len() < 2 {
        return;
    }

    // Convex quad strips. egui tessellates a filled PathShape as a triangle fan from the
    // first point, which turns this concave skyline into fan-shaped wedges anchored at the
    // left edge. One strip per segment is exact, orientation-independent and cheap.
    let color = th::SPECTRUM_FILL;
    let mut mesh = egui::Mesh::default();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(a, color);
        mesh.colored_vertex(b, color);
        mesh.colored_vertex(Pos2::new(b.x, plot.bottom()), color);
        mesh.colored_vertex(Pos2::new(a.x, plot.bottom()), color);
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    painter.add(Shape::mesh(mesh));
    th::glow_stroke(painter, &points, th::ACCENT.linear_multiply(0.5), 1.2);
}

// ── Crossover response curves ─────────────────────────────────────────────────

/// Butterworth Q used by the DSP's Linkwitz-Riley stages.
const LR_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Complex response of one biquad at `freq`, evaluated from the same coefficients the
/// audio path uses.
fn biquad_response(coeffs: &BiquadCoeffs, freq: f32, sample_rate: f32) -> Complex32 {
    let omega = std::f32::consts::TAU * freq / sample_rate.max(1.0);
    let z1 = Complex32::from_polar(1.0, -omega);
    let z2 = z1 * z1;

    let numerator = Complex32::new(coeffs.b0, 0.0) + z1 * coeffs.b1 + z2 * coeffs.b2;
    let denominator = Complex32::new(1.0, 0.0) + z1 * coeffs.a1 + z2 * coeffs.a2;

    numerator / denominator
}

/// Magnitude of one biquad in dB.
fn biquad_db(coeffs: &BiquadCoeffs, freq: f32, sample_rate: f32) -> f32 {
    let magnitude = biquad_response(coeffs, freq, sample_rate).norm();
    20.0 * magnitude.max(1e-4).log10()
}

/// Fourth-order Linkwitz-Riley response from two cascaded identical biquads, in dB.
fn lr4_db(coeffs: &BiquadCoeffs, freq: f32, sample_rate: f32) -> f32 {
    2.0 * biquad_db(coeffs, freq, sample_rate)
}

fn draw_crossover_curves(
    painter: &egui::Painter,
    axis: &Axis,
    sample_rate: f32,
    low: f32,
    high: f32,
) {
    const STEPS: usize = 160;

    // Derive the plot from the exact coefficient formulas used by `LinkwitzRileyFilter`
    // instead of a hand-written magnitude approximation, so display and DSP cannot drift.
    let sr = sample_rate.max(1.0);
    let low_lp = BiquadCoeffs::lowpass(sr, low, LR_Q);
    let low_hp = BiquadCoeffs::highpass(sr, low, LR_Q);
    let high_lp = BiquadCoeffs::lowpass(sr, high, LR_Q);
    let high_hp = BiquadCoeffs::highpass(sr, high, LR_Q);

    let mut curves = [
        (Vec::with_capacity(STEPS + 1), th::LOW_BAND.accent),
        (Vec::with_capacity(STEPS + 1), th::MID_BAND.accent),
        (Vec::with_capacity(STEPS + 1), th::HIGH_BAND.accent),
    ];

    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let freq = 10.0_f32.powf(axis.l_min + t * (axis.l_max - axis.l_min));
        let x = axis.x_of(freq);

        let db_low = lr4_db(&low_lp, freq, sr);
        let db_high = lr4_db(&high_hp, freq, sr);
        let db_mid = lr4_db(&low_hp, freq, sr) + lr4_db(&high_lp, freq, sr);

        curves[0].0.push(Pos2::new(x, axis.y_of(db_low)));
        curves[1]
            .0
            .push(Pos2::new(x, axis.y_of(db_mid.clamp(DB_MIN, DB_MAX))));
        curves[2].0.push(Pos2::new(x, axis.y_of(db_high)));
    }

    for (points, color) in curves {
        th::glow_stroke(painter, &points, color, 1.8);
    }
}

// ── Handles & interaction ─────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn draw_handles(
    ui: &Ui,
    id: Id,
    dragging: &mut Option<CrossoverHandle>,
    painter: &egui::Painter,
    graph: Rect,
    plot: Rect,
    axis: &Axis,
    input: &AnalyzerInput<'_>,
) {
    let response = ui.interact(graph, id, egui::Sense::click_and_drag());

    let x_low = axis.x_of(input.low_freq);
    let x_high = axis.x_of(input.high_freq);
    let y_cross = axis.y_of(-6.0);
    let label_y = plot.top() + 11.0;

    // Guide lines.
    for (x, color) in [(x_low, th::LOW_BAND.accent), (x_high, th::HIGH_BAND.accent)] {
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            egui::Stroke::new(0.8, color.linear_multiply(0.25)),
        );
    }

    // Band names, parked below the handle labels so the two never collide.
    let mid_freq = (input.low_freq * input.high_freq).sqrt();
    let x_mid = axis.x_of(mid_freq);
    for (x, text, color) in [
        (
            axis.x_of((F_MIN * input.low_freq).sqrt()),
            "LOW",
            th::LOW_BAND.accent,
        ),
        (x_mid, "MID", th::MID_BAND.accent),
        (
            axis.x_of((input.high_freq * F_MAX).sqrt()),
            "HIGH",
            th::HIGH_BAND.accent,
        ),
    ] {
        th::paint_text(
            ui,
            painter,
            Pos2::new(x, plot.top() + 40.0),
            egui::Align2::CENTER_CENTER,
            egui::RichText::new(text)
                .size(th::FONT_BODY)
                .color(color.linear_multiply(0.45)),
        );
    }

    // Handles. The two wide halo discs are clipped to the plot area so a handle at the
    // extreme frequencies cannot paint over the graph border or the axis gutters.
    let bloom_painter = painter.with_clip_rect(plot);
    for (x, color) in [(x_low, th::LOW_BAND.accent), (x_high, th::HIGH_BAND.accent)] {
        let center = Pos2::new(x, y_cross);
        bloom_painter.circle_filled(
            center,
            th::HANDLE_BLOOM_R,
            color.linear_multiply(th::HANDLE_BLOOM_ALPHA),
        );
        bloom_painter.circle_filled(center, 12.0, color.linear_multiply(0.06));
        painter.circle_filled(center, 8.0, th::BG_GRAPH);
        painter.circle_stroke(center, 8.0, egui::Stroke::new(2.5, color));
        painter.circle_filled(center, 2.0, color.linear_multiply(0.6));
    }

    // Frequency labels.
    for (x, freq, color) in [
        (x_low, input.low_freq, th::LOW_BAND.accent),
        (x_mid, mid_freq, th::MID_BAND.accent),
        (x_high, input.high_freq, th::HIGH_BAND.accent),
    ] {
        draw_freq_label(
            painter,
            Pos2::new(x, label_y),
            &format!("{freq:.0} Hz"),
            color,
        );
    }

    // ── Interaction ──
    if response.hovered() {
        if let Some(pos) = response.hover_pos() {
            let near = (pos.x - x_low).abs().min((pos.x - x_high).abs()) < HANDLE_HIT
                && pos.y > plot.top();
            if near && dragging.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
    }

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let dist_low = (pos.x - x_low).abs();
            let dist_high = (pos.x - x_high).abs();
            if dist_low < HANDLE_HIT && dist_low <= dist_high {
                *dragging = Some(CrossoverHandle::Low);
                input.setter.begin_set_parameter(input.low);
            } else if dist_high < HANDLE_HIT {
                *dragging = Some(CrossoverHandle::High);
                input.setter.begin_set_parameter(input.high);
            }
        }
    }

    if response.dragged() {
        if let (Some(pos), Some(handle)) = (response.interact_pointer_pos(), *dragging) {
            let freq = axis.freq_at(pos.x);
            match handle {
                CrossoverHandle::Low => {
                    let max = (input.high_freq - 100.0).max(30.0);
                    input.setter.set_parameter(input.low, freq.clamp(20.0, max));
                }
                CrossoverHandle::High => {
                    let min = (input.low_freq + 100.0).min(15_000.0);
                    input
                        .setter
                        .set_parameter(input.high, freq.clamp(min, 16_000.0));
                }
            }
        }
    }

    if response.drag_stopped() {
        match dragging.take() {
            Some(CrossoverHandle::Low) => input.setter.end_set_parameter(input.low),
            Some(CrossoverHandle::High) => input.setter.end_set_parameter(input.high),
            None => {}
        }
    }
}

/// Small rounded label with a translucent backing, used for the crossover readouts.
fn draw_freq_label(painter: &egui::Painter, center: Pos2, text: &str, color: Color32) {
    let font = egui::FontId::proportional(th::FONT_SMALL);
    let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
    let size = Vec2::new(galley.size().x + 8.0, galley.size().y + 4.0);

    let rect = Rect::from_center_size(center, size);
    painter.rect_filled(rect, 3.0, th::FREQ_LABEL_BG);
    painter.galley(rect.left_top() + Vec2::new(4.0, 2.0), galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lr4_response(coeffs: &BiquadCoeffs, freq: f32, sample_rate: f32) -> Complex32 {
        let single = biquad_response(coeffs, freq, sample_rate);
        single * single
    }

    fn db(response: Complex32) -> f32 {
        20.0 * response.norm().max(1e-12).log10()
    }

    #[test]
    fn lr4_curve_matches_cutoff_slope_and_flat_sum() {
        let sample_rate = 48_000.0;
        let low = 200.0;
        let high = 4_000.0;

        let low_lp = BiquadCoeffs::lowpass(sample_rate, low, LR_Q);
        let low_hp = BiquadCoeffs::highpass(sample_rate, low, LR_Q);
        let high_lp = BiquadCoeffs::lowpass(sample_rate, high, LR_Q);
        let high_hp = BiquadCoeffs::highpass(sample_rate, high, LR_Q);

        // Both LR4 sides are -6.02 dB at their crossover.
        let low_at_cutoff = db(lr4_response(&low_lp, low, sample_rate));
        let low_hp_at_cutoff = db(lr4_response(&low_hp, low, sample_rate));
        let high_at_cutoff = db(lr4_response(&high_hp, high, sample_rate));
        for (label, value) in [
            ("low lowpass", low_at_cutoff),
            ("low highpass", low_hp_at_cutoff),
            ("high highpass", high_at_cutoff),
        ] {
            assert!(
                (value - (-6.0206)).abs() < 0.05,
                "{label} at cutoff was {value} dB, expected -6.02 dB"
            );
        }

        // LR4 low-pass slope is ~24 dB/octave in the stopband.
        let at_8x = db(lr4_response(&low_lp, 8.0 * low, sample_rate));
        let at_16x = db(lr4_response(&low_lp, 16.0 * low, sample_rate));
        let slope_per_octave = at_8x - at_16x;
        assert!(
            (slope_per_octave - 24.0).abs() < 1.0,
            "LR4 slope was {slope_per_octave} dB/oct, expected ~24"
        );

        // The three band responses must sum to roughly unity. This 3-way LR4 topology is
        // not a mathematically exact allpass (the two crossovers interact), so the
        // analogue sum dips by ~0.3 % near the lower crossover; anything larger would
        // mean the displayed curves no longer match the filters.
        for freq in [
            20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 4_000.0, 10_000.0, 20_000.0,
        ] {
            let low_band = lr4_response(&low_lp, freq, sample_rate);
            let mid_band = lr4_response(&low_hp, freq, sample_rate)
                * lr4_response(&high_lp, freq, sample_rate);
            let high_band = lr4_response(&high_hp, freq, sample_rate);
            let sum = low_band + mid_band + high_band;
            assert!(
                (sum.norm() - 1.0).abs() < 0.01,
                "band sum at {freq} Hz had magnitude {}, expected ~1.0",
                sum.norm()
            );
        }
    }
}
