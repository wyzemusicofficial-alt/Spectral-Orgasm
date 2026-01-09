use nih_plug::prelude::*;
use nih_plug_egui::egui;

use super::state::SpectrumState;
use super::style::{EQ_VIZ_HEIGHT, HIGH_BAND_ACCENT, LOW_BAND_ACCENT, MID_BAND_ACCENT};
use crate::params::SpectralOrgasmParams;

use spectrum_analyzer::scaling::divide_by_N;
use spectrum_analyzer::windows::hann_window;
use spectrum_analyzer::{samples_fft_to_spectrum, FrequencyLimit};

// -----------------------------------------------------------------------------
// HELPER: Temporal Smoothing
// -----------------------------------------------------------------------------
pub fn apply_temporal_smoothing(
    current: &mut [(f32, f32)],
    previous: &[(f32, f32)],
    attack: f32,
    release: f32,
) {
    if previous.is_empty() {
        return;
    }

    let count = current.len().min(previous.len());

    for i in 0..count {
        let (freq, curr_val) = current[i];
        let (_, prev_val) = previous[i];

        let target = curr_val;
        let diff = target - prev_val;

        let factor = if diff > 0.0 { attack } else { release };

        let new_val = prev_val + diff * factor;
        current[i] = (freq, new_val);
    }
}

// -----------------------------------------------------------------------------
// HELPER: Frequency Smoothing (Spectral Smoothing)
// -----------------------------------------------------------------------------
pub fn apply_frequency_smoothing(data: &mut [(f32, f32)], window_size: usize) {
    if data.len() < window_size || window_size < 2 {
        return;
    }

    let original = data.to_vec();
    let half_window = window_size / 2;

    for i in 0..data.len() {
        let start = i.saturating_sub(half_window);
        let end = (i + half_window + 1).min(data.len());

        let mut sum = 0.0;
        let mut count = 0.0;

        for item in &original[start..end] {
            sum += item.1;
            count += 1.0;
        }

        if count > 0.0 {
            data[i].1 = sum / count;
        }
    }
}

pub fn update_spectrum(state: &mut SpectrumState) {
    // Process audio from ring buffer
    if let Some(consumer) = &mut state.consumer {
        while let Some(sample) = consumer.pop() {
            state.input_buffer.push(sample);
        }

        if state.input_buffer.len() >= 4096 {
            let samples = &state.input_buffer[0..4096];
            let hann = hann_window(samples);

            if let Ok(res) = samples_fft_to_spectrum(
                &hann,
                44100, // Should this be state.sample_rate? Ideally yes, but original used hardcoded 44100
                FrequencyLimit::Range(20.0, 20000.0),
                Some(&divide_by_N),
            ) {
                let mut new_spectrum: Vec<(f32, f32)> = res
                    .data()
                    .iter()
                    .map(|(freq, val)| (freq.val(), val.val()))
                    .collect();

                new_spectrum.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                apply_frequency_smoothing(&mut new_spectrum, 5);

                if state.prev_spectrum.len() != new_spectrum.len() {
                    state.prev_spectrum = new_spectrum.clone();
                }

                apply_temporal_smoothing(&mut new_spectrum, &state.prev_spectrum, 0.6, 0.12);

                state.prev_spectrum = new_spectrum.clone();
                state.spectrum = new_spectrum;
            }

            state.input_buffer.drain(0..4096);
        }
    }
}

// =============================================================================
// EQ-STYLE CROSSOVER VIZ
// =============================================================================

#[allow(clippy::too_many_arguments)]
pub fn draw_eq_style_crossover(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &std::sync::Arc<SpectralOrgasmParams>,
    spectrum: Option<&[(f32, f32)]>,
) {
    let (response, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width(), EQ_VIZ_HEIGHT),
        egui::Sense::click_and_drag(),
    );

    let rect = response.rect;
    let low_freq = params.low_freq.value();
    let high_freq = params.high_freq.value();

    painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(8, 10, 14));

    if let Some(spectrum_data) = spectrum {
        if !spectrum_data.is_empty() {
            let mut stroke_points = Vec::with_capacity(spectrum_data.len());

            let min_db = -64.0;
            let max_db = 48.0;
            let db_range = max_db - min_db;

            for (freq, val) in spectrum_data {
                let tilt_factor = (*freq / 1000.0).powf(0.75);
                let tilted_mag = val * tilt_factor;

                let db_val = if tilted_mag > 0.000_000_1 {
                    20.0 * tilted_mag.log10() + 50.0
                } else {
                    min_db
                };

                let norm_height = ((db_val - min_db) / db_range).clamp(0.0, 1.0);
                let x = freq_to_x_log(*freq, rect.left(), rect.right());
                let height = norm_height * rect.height();
                let y = rect.bottom() - height;

                if x >= rect.left() && x <= rect.right() {
                    stroke_points.push(egui::Pos2::new(x, y));
                }
            }

            if !stroke_points.is_empty() {
                use egui::epaint::{Mesh, Vertex};

                let mut mesh = Mesh::default();
                let fill_color = egui::Color32::from_rgba_unmultiplied(0, 100, 255, 50);

                for point in &stroke_points {
                    mesh.vertices.push(Vertex {
                        pos: *point,
                        uv: egui::Pos2::ZERO,
                        color: fill_color,
                    });

                    mesh.vertices.push(Vertex {
                        pos: egui::Pos2::new(point.x, rect.bottom()),
                        uv: egui::Pos2::ZERO,
                        color: fill_color,
                    });
                }

                let n_points = stroke_points.len();
                for i in 0..(n_points - 1) {
                    let i_u32 = i as u32;
                    let top_curr = i_u32 * 2;
                    let bot_curr = i_u32 * 2 + 1;
                    let top_next = i_u32 * 2 + 2;
                    let bot_next = i_u32 * 2 + 3;

                    mesh.add_triangle(top_curr, bot_curr, top_next);
                    mesh.add_triangle(bot_curr, top_next, bot_next);
                }

                painter.add(egui::Shape::mesh(mesh));

                painter.add(egui::Shape::line(
                    stroke_points,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                ));

                let mut labels = vec![48.0, 36.0, 24.0, 12.0, 0.0];
                let mut current_n = -3.0;
                while current_n >= min_db {
                    labels.push(current_n);
                    current_n -= 3.0;
                }

                for db in labels {
                    if db < min_db {
                        continue;
                    }

                    let norm_y = ((db - min_db) / db_range).clamp(0.0, 1.0);
                    let y = rect.bottom() - (norm_y * rect.height());

                    let is_zero = db.abs() < 0.1;
                    let line_color = if is_zero {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 80)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 25)
                    };

                    let line_width = if is_zero { 1.5 } else { 1.0 };

                    painter.line_segment(
                        [
                            egui::Pos2::new(rect.right() - 40.0, y),
                            egui::Pos2::new(rect.right() - 25.0, y),
                        ],
                        egui::Stroke::new(line_width, line_color),
                    );
                }
            }
        }
    }

    for i in 0..=4 {
        let y = rect.top() + (rect.height() * i as f32 / 4.0);
        painter.line_segment(
            [
                egui::Pos2::new(rect.left(), y),
                egui::Pos2::new(rect.right(), y),
            ],
            egui::Stroke::new(0.5, egui::Color32::from_rgb(30, 35, 45)),
        );
    }

    let freq_markers = [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0,
    ];
    for freq in freq_markers.iter() {
        let x = freq_to_x_log(*freq, rect.left(), rect.right());
        painter.line_segment(
            [
                egui::Pos2::new(x, rect.top()),
                egui::Pos2::new(x, rect.bottom()),
            ],
            egui::Stroke::new(0.5, egui::Color32::from_rgb(30, 35, 45)),
        );
    }

    let curve_rect = egui::Rect::from_min_max(
        egui::Pos2::new(rect.left(), rect.top()),
        egui::Pos2::new(rect.right(), rect.bottom() - 25.0),
    );

    draw_lr4_response_curve(
        &painter,
        curve_rect,
        rect.left(),
        rect.right(),
        low_freq,
        high_freq,
        LOW_BAND_ACCENT,
        MID_BAND_ACCENT,
        HIGH_BAND_ACCENT,
    );

    let low_x = freq_to_x_log(low_freq, rect.left(), rect.right());
    let high_x = freq_to_x_log(high_freq, rect.left(), rect.right());
    let handle_radius = 7.0;
    let mid_y = curve_rect.center().y;

    painter.circle_filled(
        egui::Pos2::new(low_x, mid_y),
        handle_radius,
        egui::Color32::from_rgb(20, 25, 30),
    );
    painter.circle_stroke(
        egui::Pos2::new(low_x, mid_y),
        handle_radius,
        egui::Stroke::new(2.0, LOW_BAND_ACCENT),
    );

    painter.circle_filled(
        egui::Pos2::new(high_x, mid_y),
        handle_radius,
        egui::Color32::from_rgb(20, 25, 30),
    );
    painter.circle_stroke(
        egui::Pos2::new(high_x, mid_y),
        handle_radius,
        egui::Stroke::new(2.0, HIGH_BAND_ACCENT),
    );

    let label_y = rect.bottom() - 12.0;
    for (freq, label) in [
        (20.0, "20"),
        (100.0, "100"),
        (1000.0, "1k"),
        (10000.0, "10k"),
        (20000.0, "20k"),
    ] {
        let x = freq_to_x_log(freq, rect.left(), rect.right());
        painter.text(
            egui::Pos2::new(x, label_y),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(8.0),
            egui::Color32::from_rgb(100, 110, 130),
        );
    }

    if response.dragged() {
        if let Some(drag_pos) = response.interact_pointer_pos() {
            let drag_x = drag_pos.x;
            let low_dist = (drag_x - low_x).abs();
            let high_dist = (drag_x - high_x).abs();

            if low_dist < 30.0 || high_dist < 30.0 {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                let new_freq = x_to_freq_log(drag_x, rect.left(), rect.right());

                if low_dist < high_dist {
                    let clamped_freq = new_freq.clamp(20.0, high_freq - 50.0);
                    setter.begin_set_parameter(&params.low_freq);
                    setter.set_parameter(&params.low_freq, clamped_freq);
                    setter.end_set_parameter(&params.low_freq);
                } else {
                    let clamped_freq = new_freq.clamp(low_freq + 50.0, 16000.0);
                    setter.begin_set_parameter(&params.high_freq);
                    setter.set_parameter(&params.high_freq, clamped_freq);
                    setter.end_set_parameter(&params.high_freq);
                }
            }
        }
    }

    if response.hovered() {
        if let Some(hover_pos) = response.hover_pos() {
            let hover_x = hover_pos.x;
            if (hover_x - low_x).abs() < 30.0 || (hover_x - high_x).abs() < 30.0 {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
    }
}

pub fn freq_to_x_log(freq: f32, left: f32, right: f32) -> f32 {
    let log_min = 20.0_f32.log10();
    let log_max = 20000.0_f32.log10();
    let log_freq = freq.clamp(20.0, 20000.0).log10();
    left + ((log_freq - log_min) / (log_max - log_min)) * (right - left)
}

pub fn x_to_freq_log(x: f32, left: f32, right: f32) -> f32 {
    let log_min = 20.0_f32.log10();
    let log_max = 20000.0_f32.log10();
    let normalized = (x - left) / (right - left);
    let log_freq = log_min + normalized * (log_max - log_min);
    10.0_f32.powf(log_freq)
}

#[allow(clippy::too_many_arguments)]
fn draw_lr4_response_curve(
    painter: &egui::Painter,
    rect: egui::Rect,
    left: f32,
    right: f32,
    low_freq: f32,
    high_freq: f32,
    low_color: egui::Color32,
    mid_color: egui::Color32,
    high_color: egui::Color32,
) {
    let num_points = 150;
    let center_y = rect.center().y;
    let scale = rect.height() * 0.35;

    let log_min = 20.0_f32.log10();
    let log_max = 20000.0_f32.log10();

    let mut prev_low_y = center_y;
    let mut prev_mid_y = center_y;
    let mut prev_high_y = center_y;
    let mut prev_x = left;

    for i in 0..num_points {
        let t = i as f32 / (num_points - 1) as f32;
        let log_freq_val = log_min + t * (log_max - log_min);
        let freq = 10.0_f32.powf(log_freq_val);

        let low_gain = lr4_response(freq, low_freq, true);
        let high_gain = lr4_response(freq, high_freq, false);
        let mid_gain = (1.0 - low_gain) * (1.0 - high_gain);

        let low_db = 20.0 * low_gain.max(0.001).log10();
        let mid_db = 20.0 * mid_gain.max(0.001).log10();
        let high_db = 20.0 * high_gain.max(0.001).log10();

        let x = freq_to_x_log(freq, left, right);

        let low_y = center_y - (low_db / 12.0) * scale;
        let mid_y = center_y - (mid_db / 12.0) * scale;
        let high_y = center_y - (high_db / 12.0) * scale;

        if i > 0 {
            painter.line_segment(
                [
                    egui::Pos2::new(prev_x, prev_low_y),
                    egui::Pos2::new(x, low_y),
                ],
                egui::Stroke::new(1.8, low_color.linear_multiply(0.7)),
            );

            painter.line_segment(
                [
                    egui::Pos2::new(prev_x, prev_mid_y),
                    egui::Pos2::new(x, mid_y),
                ],
                egui::Stroke::new(1.8, mid_color.linear_multiply(0.7)),
            );

            painter.line_segment(
                [
                    egui::Pos2::new(prev_x, prev_high_y),
                    egui::Pos2::new(x, high_y),
                ],
                egui::Stroke::new(1.8, high_color.linear_multiply(0.7)),
            );
        }

        prev_x = x;
        prev_low_y = low_y;
        prev_mid_y = mid_y;
        prev_high_y = high_y;
    }
}

fn lr4_response(freq: f32, cutoff: f32, is_lowpass: bool) -> f32 {
    let ratio = freq / cutoff;
    let ratio_sq = ratio * ratio;

    let butter2 = 1.0 / (1.0 + ratio_sq).sqrt();
    let lr4 = butter2 * butter2;

    if is_lowpass {
        lr4
    } else {
        (1.0 - lr4 * lr4).sqrt()
    }
}
