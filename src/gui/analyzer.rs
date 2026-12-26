// src/gui/analyzer.rs
//
// The integrated frequency analyzer: real-time FFT spectrum with the three Linkwitz-Riley
// crossover responses drawn over it, plus draggable crossover handles.
//
// Everything is painted into one explicitly allocated panel rectangle so the plot geometry
// can never drift away from its interaction areas.

use egui::epaint::PathStroke;
use egui::{Color32, CornerRadius, Id, Pos2, Rect, Shape, Ui, Vec2};
use num_complex::Complex32;

use super::skin::{self, glow};
use super::widgets::{value_box, ValueBox};
use super::{sprites, theme as th};
use crate::dsp::biquad::BiquadCoeffs;
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{FloatParam, Param};

// ── Metrics ───────────────────────────────────────────────────────────────────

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

pub fn show(
    ui: &Ui,
    panel: Rect,
    id: Id,
    dragging: &mut Option<CrossoverHandle>,
    input: AnalyzerInput<'_>,
) {
    let painter = ui.painter_at(panel.expand(8.0));
    skin::glass(&painter, panel);
    let body = skin::title_bar(ui, &painter, panel, "ANALYZER", ".vis", th::ICE);

    // The screen inside the window.
    let graph = body.shrink2(Vec2::new(10.0, 8.0));
    skin::well(&painter, graph, th::ICE.gamma_multiply(0.4));

    // Reserved gutters: right for the dB scale, bottom for the frequency scale.
    let plot = Rect::from_min_max(
        Pos2::new(graph.left() + 8.0, graph.top() + 6.0),
        Pos2::new(graph.right() - 36.0, graph.bottom() - 17.0),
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
    skin::glare(&painter, graph);
    draw_handles(ui, id, dragging, &painter, graph, plot, &axis, &input);
}
// ── Grid ──────────────────────────────────────────────────────────────────────

fn draw_grid(ui: &Ui, painter: &egui::Painter, graph: Rect, plot: Rect, axis: &Axis) {
    let grid = egui::Stroke::new(1.0, th::GRID);

    for db in [6.0, 0.0, -12.0, -24.0, -36.0, -48.0, -60.0] {
        let y = axis.y_of(db);
        let zero = db == 0.0;
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            if zero {
                egui::Stroke::new(1.0, th::GRID_STRONG)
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
            th::text(
                label,
                th::FONT_CAPTION,
                if zero { th::TEXT } else { th::TEXT_DIM },
            ),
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
            Pos2::new(axis.x_of(freq), graph.bottom() - 2.0),
            egui::Align2::CENTER_BOTTOM,
            th::text(label, th::FONT_CAPTION, th::TEXT_DIM),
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
    let mut levels = Vec::with_capacity(bin_count / 2);

    for (i, db) in db_bins.iter().enumerate() {
        let freq = i as f32 * bin_res;
        if !(F_MIN..=F_MAX).contains(&freq) {
            continue;
        }
        levels.push((axis.x_of(freq), *db));
    }

    let points: Vec<Pos2> = levels
        .iter()
        .map(|&(x, db)| Pos2::new(x, axis.y_of(db)))
        .collect();
    if points.len() < 2 {
        return;
    }

    // Convex quad strips. egui tessellates a filled PathShape as a triangle fan from the
    // first point, which turns this concave skyline into fan-shaped wedges anchored at the
    // left edge. One strip per segment is exact, orientation-independent and cheap.
    let across = move |x: f32| (x - plot.left()) / plot.width();
    let mut mesh = egui::Mesh::default();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let i = mesh.vertices.len() as u32;
        for p in [a, b] {
            mesh.colored_vertex(p, spectrum_color(across(p.x)).gamma_multiply(0.5));
        }
        for p in [b, a] {
            let floor = Pos2::new(p.x, plot.bottom());
            mesh.colored_vertex(floor, spectrum_color(across(p.x)).gamma_multiply(0.06));
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    painter.add(Shape::mesh(mesh));
    let skyline = PathStroke::new_uv(1.2, move |_, p| {
        spectrum_color(across(p.x)).gamma_multiply(0.85)
    });
    for run in above_floor(&levels, axis) {
        painter.add(Shape::line(run, skyline.clone()));
    }
}

/// Turn `(x, dB)` samples into the polylines that are above the plot floor, each ending
/// exactly on it. Without this a filter's stopband is clamped into a line along the bottom.
fn above_floor(levels: &[(f32, f32)], axis: &Axis) -> Vec<Vec<Pos2>> {
    let at = |x: f32, db: f32| Pos2::new(x, axis.y_of(db));
    let mut runs = Vec::new();
    let mut run = Vec::new();
    let mut previous: Option<(f32, f32)> = None;
    for &(x, db) in levels {
        let inside = db > DB_MIN;
        if let Some((px, pdb)) = previous {
            if inside != (pdb > DB_MIN) {
                let t = (DB_MIN - pdb) / (db - pdb);
                run.push(at(px + (x - px) * t, DB_MIN));
                if !inside {
                    runs.push(std::mem::take(&mut run));
                }
            }
        }
        if inside {
            run.push(at(x, db));
        }
        previous = Some((x, db));
    }
    runs.push(run);
    runs.retain(|run| run.len() > 1);
    runs
}

/// The spectrum runs through the three band colours from left to right.
fn spectrum_color(t: f32) -> Color32 {
    if t < 0.5 {
        skin::mix(th::PINK, th::LAVENDER, t * 2.0)
    } else {
        skin::mix(th::LAVENDER, th::CYAN, t * 2.0 - 1.0)
    }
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

    let mut curves = th::BAND_COLORS.map(|color| (Vec::with_capacity(STEPS + 1), color));

    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let freq = 10.0_f32.powf(axis.l_min + t * (axis.l_max - axis.l_min));
        let x = axis.x_of(freq);

        let db_low = lr4_db(&low_lp, freq, sr);
        let db_high = lr4_db(&high_hp, freq, sr);
        let db_mid = lr4_db(&low_hp, freq, sr) + lr4_db(&high_lp, freq, sr);

        curves[0].0.push((x, db_low));
        curves[1].0.push((x, db_mid));
        curves[2].0.push((x, db_high));
    }

    for (levels, color) in curves {
        for points in above_floor(&levels, axis) {
            for (width, strength) in [(8.0, 0.08), (4.5, 0.18)] {
                let halo = egui::Stroke::new(width, glow(color, strength));
                painter.add(Shape::line(points.clone(), halo));
            }
            painter.add(Shape::line(points, egui::Stroke::new(2.0, color)));
        }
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

    let [low_color, mid_color, high_color] = th::BAND_COLORS;

    // Guide lines.
    for (x, color) in [(x_low, low_color), (x_high, high_color)] {
        painter.line_segment(
            [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
            egui::Stroke::new(1.0, color.gamma_multiply(0.35)),
        );
    }

    // Band names, parked below the handle labels so the two never collide.
    let mid_freq = (input.low_freq * input.high_freq).sqrt();
    let x_mid = axis.x_of(mid_freq);
    let name_at = [
        axis.x_of((F_MIN * input.low_freq).sqrt()),
        x_mid,
        axis.x_of((input.high_freq * F_MAX).sqrt()),
    ];
    for ((x, name), color) in name_at.into_iter().zip(th::BAND_NAMES).zip(th::BAND_COLORS) {
        th::paint_text(
            ui,
            painter,
            Pos2::new(x, plot.top() + 40.0),
            egui::Align2::CENTER_CENTER,
            th::bold(name, th::FONT_TITLE, color.gamma_multiply(0.85)),
        );
    }

    // Handles: chrome beads in a lit, band-coloured ring.
    for (x, color) in [(x_low, low_color), (x_high, high_color)] {
        let center = Pos2::new(x, y_cross);
        painter.circle_filled(center, 17.0, glow(color, 0.1));
        painter.circle_filled(center, 13.0, glow(color, 0.16));
        sprites::bead(painter, center, 8.5, 0.0);
        painter.circle_stroke(center, 10.0, egui::Stroke::new(2.0, color));
    }

    // Frequency labels. The middle one is derived, so only the two crossovers take typing.
    // Clicks only: a drag that starts on a label still moves the handle underneath.
    for (x, freq, color, edit) in [
        (
            x_low,
            input.low_freq,
            low_color,
            Some((input.low, low_limits(input.high_freq))),
        ),
        (x_mid, mid_freq, mid_color, None),
        (
            x_high,
            input.high_freq,
            high_color,
            Some((input.high, high_limits(input.low_freq))),
        ),
    ] {
        let center = Pos2::new(x, label_y);
        let text = format!("{freq:.0} Hz");
        if let Some((param, limits)) = edit {
            let config = ValueBox {
                param,
                setter: input.setter,
                sense: egui::Sense::CLICK,
                enabled: true,
                reset_on_double_click: false,
                font_size: th::FONT_CAPTION,
                limits: Some(limits),
            };
            let rect = freq_label_rect(painter, center, &text);
            let id = id.with(("freq", param.name()));
            if value_box(ui, rect, id, &text, &config).is_none() {
                continue;
            }
        }
        draw_freq_label(painter, center, &text, color);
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
                    let (min, max) = low_limits(input.high_freq);
                    input.setter.set_parameter(input.low, freq.clamp(min, max));
                }
                CrossoverHandle::High => {
                    let (min, max) = high_limits(input.low_freq);
                    input.setter.set_parameter(input.high, freq.clamp(min, max));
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

/// Where each crossover may sit, given the other one.
fn low_limits(high_freq: f32) -> (f32, f32) {
    (20.0, (high_freq - 100.0).max(30.0))
}

fn high_limits(low_freq: f32) -> (f32, f32) {
    ((low_freq + 100.0).min(15_000.0), 16_000.0)
}

fn freq_label_rect(painter: &egui::Painter, center: Pos2, text: &str) -> Rect {
    let font = egui::FontId::proportional(th::FONT_CAPTION);
    let galley = painter.layout_no_wrap(text.to_string(), font, th::TEXT);
    Rect::from_center_size(center, galley.size() + Vec2::new(12.0, 4.0))
}

/// Small framed label used for the crossover readouts.
fn draw_freq_label(painter: &egui::Painter, center: Pos2, text: &str, color: Color32) {
    let font = egui::FontId::proportional(th::FONT_CAPTION);
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let rect = freq_label_rect(painter, center, text);
    let radius = CornerRadius::same(th::RADIUS);
    painter.rect_filled(rect, radius, th::WELL);
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.0, color.gamma_multiply(0.5)),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.left_top() + Vec2::new(6.0, 2.0), galley, color);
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
    fn curves_end_on_the_floor_instead_of_running_along_it() {
        let axis = Axis::new(Rect::from_min_max(Pos2::ZERO, Pos2::new(100.0, 66.0)));
        let floor = axis.y_of(DB_MIN);
        let levels = [
            (0.0, -90.0),
            (10.0, -30.0),
            (20.0, 0.0),
            (30.0, -30.0),
            (40.0, -90.0),
            (50.0, -90.0),
        ];

        let runs = above_floor(&levels, &axis);

        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert_eq!(run.first(), Some(&Pos2::new(5.0, floor)));
        assert_eq!(run.last(), Some(&Pos2::new(35.0, floor)));
        assert_eq!(run.len(), 5);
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
