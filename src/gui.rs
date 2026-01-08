use crate::SpectralOrgasmParams;

use nih_plug::prelude::*;

use nih_plug_egui::{create_egui_editor, egui, EguiState};

use ringbuf::{Consumer, HeapRb};

use spectrum_analyzer::scaling::divide_by_N;

use spectrum_analyzer::windows::hann_window;

use spectrum_analyzer::{samples_fft_to_spectrum, FrequencyLimit};

use std::sync::{Arc, Mutex};

pub use nih_plug_egui::EguiState as EditorState;

// Layout Constants
const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 1080;
const BAND_SECTION_HEIGHT: f32 = 200.0;
const CROSSOVER_SECTION_HEIGHT: f32 = 360.0;
const WEB_MODE_COMB_HEIGHT: f32 = 110.0;
const SECTION_SPACING: f32 = 18.0;
const EQ_VIZ_HEIGHT: f32 = 260.0;

// Color Constants
const BG_PRIMARY: egui::Color32 = egui::Color32::from_rgb(10, 12, 16);
const BG_SECONDARY: egui::Color32 = egui::Color32::from_rgb(18, 22, 28);
const ACCENT_TITLE: egui::Color32 = egui::Color32::from_rgb(100, 200, 255);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(200, 210, 220);
const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(170, 180, 190);
const TEXT_TERTIARY: egui::Color32 = egui::Color32::from_rgb(110, 120, 140);

// Band Colors
const LOW_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(80, 160, 220);
const LOW_BAND_BG: egui::Color32 = egui::Color32::from_rgb(35, 70, 110);
const MID_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(180, 100, 220);
const MID_BAND_BG: egui::Color32 = egui::Color32::from_rgb(80, 45, 100);
const HIGH_BAND_ACCENT: egui::Color32 = egui::Color32::from_rgb(220, 100, 100);
const HIGH_BAND_BG: egui::Color32 = egui::Color32::from_rgb(100, 45, 45);

pub fn default_state() -> Arc<EguiState> {
    EguiState::from_size(WINDOW_WIDTH, WINDOW_HEIGHT)
}

pub struct SpectrumState {
    pub consumer: Option<Consumer<f32, Arc<HeapRb<f32>>>>,
    pub input_buffer: Vec<f32>,
    pub spectrum: Vec<(f32, f32)>,
    pub prev_spectrum: Vec<(f32, f32)>,
    pub show_expert_settings: bool,

    // Fields for editable value state
    pub editing_id: Option<egui::Id>,
    pub editing_text: String,
}

impl SpectrumState {
    #[allow(clippy::type_complexity)]
    fn new(
        consumer_source: Arc<Mutex<Option<Consumer<f32, Arc<HeapRb<f32>>>>>>,
        _params: &Arc<SpectralOrgasmParams>,
    ) -> Self {
        let consumer = consumer_source.lock().unwrap().take();
        Self {
            consumer,
            input_buffer: Vec::with_capacity(4096),
            spectrum: Vec::new(),
            prev_spectrum: Vec::new(),
            show_expert_settings: false,
            editing_id: None,
            editing_text: String::new(),
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn create(
    params: Arc<SpectralOrgasmParams>,
    editor_state: Arc<EguiState>,
    sample_consumer: Arc<Mutex<Option<Consumer<f32, Arc<HeapRb<f32>>>>>>,
) -> Option<Box<dyn Editor>> {
    let params_clone = params.clone();
    create_egui_editor(
        editor_state,
        SpectrumState::new(sample_consumer, &params),
        |_, _| {},
        move |ctx, setter, state| {
            draw(ctx, setter, &params_clone, state);
        },
    )
}

// -----------------------------------------------------------------------------
// HELPER: Temporal Smoothing
// -----------------------------------------------------------------------------
fn apply_temporal_smoothing(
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
fn apply_frequency_smoothing(data: &mut [(f32, f32)], window_size: usize) {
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

// =============================================================================
// HELPER: Editable Value Box (Click to type)
// =============================================================================

/// Draws an editable value box that allows clicking to type a value directly.
/// - Click to enter edit mode and type a value
/// - Press Enter or click outside to confirm
/// - Press Escape to cancel
/// - Right-click to reset to default
#[allow(clippy::too_many_arguments)]
fn draw_editable_value(
    ui: &mut egui::Ui,
    state: &mut SpectrumState,
    setter: &ParamSetter,
    param: &FloatParam,
    min: f32,
    max: f32,
    speed: f32,
    suffix: &str,
    decimals: usize,
    size: [f32; 2],
) -> egui::Response {
    let id = ui.make_persistent_id(param.name());
    let current_value = param.value();
    let default_value = param.default_plain_value();

    // Check if we're currently editing this specific field
    let is_editing = state.editing_id == Some(id);

    if is_editing {
        // TEXT EDIT MODE: Show a TextEdit for reliable keyboard input
        let response = ui.add_sized(
            size,
            egui::TextEdit::singleline(&mut state.editing_text)
                .id(id)
                .font(egui::TextStyle::Body)
                .horizontal_align(egui::Align::Center),
        );

        // Request focus on first frame of editing
        if !response.has_focus() {
            response.request_focus();
        }

        // Check for confirmation (Enter) or cancellation (Escape)
        let enter_pressed = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let lost_focus = response.lost_focus();

        if enter_pressed || (lost_focus && !escape_pressed) {
            // Try to parse the text and apply the value
            // Strip suffix and whitespace before parsing
            let text_to_parse = state
                .editing_text
                .trim()
                .trim_end_matches(suffix.trim())
                .trim();

            if let Ok(new_value) = text_to_parse.parse::<f32>() {
                let clamped_value = new_value.clamp(min, max);
                setter.begin_set_parameter(param);
                setter.set_parameter(param, clamped_value);
                setter.end_set_parameter(param);
            }
            state.editing_id = None;
            state.editing_text.clear();
        } else if escape_pressed {
            // Cancel without applying
            state.editing_id = None;
            state.editing_text.clear();
        }

        response
    } else {
        // DISPLAY MODE: Show a DragValue that can be clicked to enter edit mode
        let mut display_value = current_value;
        let initial_value = display_value;

        let response = ui.add_sized(
            size,
            egui::DragValue::new(&mut display_value)
                .speed(speed)
                .range(min..=max)
                .suffix(suffix)
                .fixed_decimals(decimals)
                .update_while_editing(false), // Don't update while editing - we handle that ourselves
        );

        // Update parameter if dragged
        if (display_value - initial_value).abs() > 0.0001 {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, display_value);
            setter.end_set_parameter(param);
        }

        // Click or double-click to enter text edit mode
        // Note: clicked() may not fire if DragValue captures the event, so we also check gained_focus
        if response.clicked() || response.double_clicked() || response.gained_focus() {
            state.editing_id = Some(id);
            // Pre-fill with current value formatted to the specified decimals (no suffix)
            state.editing_text = format!("{:.prec$}", current_value, prec = decimals);
        }

        // Right-click to reset to default
        if response.secondary_clicked() {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, default_value);
            setter.end_set_parameter(param);
        }

        response
    }
}

// =============================================================================
// MAIN SECTIONS
// =============================================================================

fn draw(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    // Apply professional styling (text styles, visuals, etc.)
    setup_custom_styles(ctx);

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
                44100,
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

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(BG_PRIMARY).inner_margin(18.0))
        .show(ctx, |ui| {
            // Apply visual styling for high-precision numeric boxes
            ui.visuals_mut().extreme_bg_color = egui::Color32::from_rgb(25, 28, 35);
            ui.visuals_mut().widgets.inactive.corner_radius = egui::CornerRadius::same(3);
            ui.visuals_mut().widgets.hovered.corner_radius = egui::CornerRadius::same(3);
            ui.visuals_mut().widgets.active.corner_radius = egui::CornerRadius::same(3);

            // Better text selection colors for typing mode
            ui.visuals_mut().selection.bg_fill = egui::Color32::from_rgb(80, 160, 220);
            ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);

            egui::ScrollArea::vertical()
                .max_height(WINDOW_HEIGHT as f32 - 36.0)
                .show(ui, |ui| {
                    draw_title_section(ui);
                    ui.add_space(8.0);

                    draw_three_band_controls(ui, setter, params, state);
                    ui.add_space(12.0);

                    draw_bottom_control_sections(ui, setter, params, state);
                    ui.add_space(8.0);

                    draw_footer_and_toggles(ui, setter, params, state);
                    ui.add_space(8.0);

                    if params.web_mode.value() {
                        draw_web_mode_section(ui, setter, params, state);
                        ui.add_space(8.0);
                    }

                    if state.show_expert_settings {
                        draw_expert_section(ui, setter, params, state);
                    }
                });
        });

    ctx.request_repaint();
}

fn draw_title_section(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(5.0);

        ui.heading(
            egui::RichText::new("SPECTRAL ORGASM")
                .color(ACCENT_TITLE)
                .size(30.0)
                .strong(),
        );

        ui.label(
            egui::RichText::new("3-Band Transient Shaper • by Wyz3Music")
                .color(egui::Color32::from_rgb(150, 160, 180))
                .size(12.0),
        );

        ui.add_space(5.0);
    });
}

fn draw_three_band_controls(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    ui.push_id("bands_section", |ui| {
        ui.spacing_mut().item_spacing.x = SECTION_SPACING;

        ui.columns(3, |columns| {
            let band_configs = [
                (
                    "LOW",
                    LOW_BAND_ACCENT,
                    LOW_BAND_BG,
                    &params.low_attack,
                    &params.low_sustain,
                ),
                (
                    "MID",
                    MID_BAND_ACCENT,
                    MID_BAND_BG,
                    &params.mid_attack,
                    &params.mid_sustain,
                ),
                (
                    "HIGH",
                    HIGH_BAND_ACCENT,
                    HIGH_BAND_BG,
                    &params.high_attack,
                    &params.high_sustain,
                ),
            ];

            for (i, (title, accent, bg, attack, sustain)) in band_configs.iter().enumerate() {
                columns[i].allocate_ui_with_layout(
                    egui::vec2(columns[i].available_width(), BAND_SECTION_HEIGHT),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        draw_band_section(ui, setter, state, title, *accent, *bg, attack, sustain);
                    },
                );
            }
        });
    });
}

fn draw_bottom_control_sections(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    // Clone spectrum data to avoid borrow conflicts
    let spectrum_data = if state.spectrum.is_empty() {
        Vec::new()
    } else {
        state.spectrum.clone()
    };

    let spectrum_slice = if spectrum_data.is_empty() {
        None
    } else {
        Some(spectrum_data.as_slice())
    };

    ui.horizontal(|ui| {
        let available_width = ui.available_width();
        let left_width = available_width * 0.40;
        let right_width = available_width * 0.60 - SECTION_SPACING;

        ui.spacing_mut().item_spacing.x = SECTION_SPACING;

        ui.allocate_ui_with_layout(
            egui::vec2(left_width, CROSSOVER_SECTION_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_crossover_section(ui, setter, params, spectrum_slice);
            },
        );

        ui.allocate_ui_with_layout(
            egui::vec2(right_width, CROSSOVER_SECTION_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_envelope_section(ui, setter, params, state);
                ui.add_space(SECTION_SPACING);
                draw_output_section(ui, setter, params, state);
            },
        );
    });
}

fn draw_footer_and_toggles(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    _state: &mut SpectrumState,
) {
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("Attack: Boost/cut transients • Sustain: Boost/cut body")
                .color(TEXT_TERTIARY)
                .size(10.0),
        );

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            let mut web_mode = params.web_mode.value();
            let web_btn = egui::Button::new(
                egui::RichText::new(if web_mode { "🕸 WEB: ON" } else { "WEB: OFF" })
                    .size(13.0)
                    .strong()
                    .color(if web_mode {
                        egui::Color32::from_rgb(10, 15, 20)
                    } else {
                        egui::Color32::from_rgb(170, 180, 190)
                    }),
            )
            .fill(if web_mode {
                egui::Color32::from_rgb(0, 255, 180)
            } else {
                egui::Color32::from_rgb(45, 50, 60)
            })
            .min_size(egui::vec2(130.0, 30.0));

            if ui.add(web_btn).clicked() {
                web_mode = !web_mode;
                setter.begin_set_parameter(&params.web_mode);
                setter.set_parameter(&params.web_mode, web_mode);
                setter.end_set_parameter(&params.web_mode);
            }

            let mut delta = params.delta.value();
            let delta_btn = egui::Button::new(
                egui::RichText::new(if delta { "Δ: ON" } else { "Δ: OFF" })
                    .size(13.0)
                    .strong()
                    .color(if delta {
                        egui::Color32::from_rgb(255, 255, 255)
                    } else {
                        egui::Color32::from_rgb(170, 180, 190)
                    }),
            )
            .fill(if delta {
                egui::Color32::from_rgb(255, 100, 100)
            } else {
                egui::Color32::from_rgb(45, 50, 60)
            })
            .min_size(egui::vec2(90.0, 30.0));

            if ui.add(delta_btn).clicked() {
                delta = !delta;
                setter.begin_set_parameter(&params.delta);
                setter.set_parameter(&params.delta, delta);
                setter.end_set_parameter(&params.delta);
            }
        });
    });
}

// =============================================================================
// BAND SECTION
// =============================================================================

#[allow(clippy::too_many_arguments)]
fn draw_band_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    state: &mut SpectrumState,
    title: &str,
    accent_color: egui::Color32,
    bg_color: egui::Color32,
    attack_param: &FloatParam,
    sustain_param: &FloatParam,
) {
    egui::Frame::NONE
        .fill(bg_color)
        .corner_radius(10.0)
        .stroke(egui::Stroke::new(2.0, accent_color))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(BAND_SECTION_HEIGHT - 24.0);

            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .color(accent_color)
                        .size(16.0)
                        .strong(),
                );
            });

            ui.add_space(10.0);

            draw_parameter_knob(
                ui,
                setter,
                state,
                "Attack",
                attack_param,
                -24.0,
                24.0,
                accent_color,
                52.0,
                " dB",
            );

            ui.add_space(10.0);

            draw_parameter_knob(
                ui,
                setter,
                state,
                "Sustain",
                sustain_param,
                -24.0,
                24.0,
                accent_color,
                52.0,
                " dB",
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_parameter_knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    state: &mut SpectrumState,
    label: &str,
    param: &FloatParam,
    min: f32,
    max: f32,
    accent_color: egui::Color32,
    size: f32,
    unit: &str,
) {
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(label).color(TEXT_PRIMARY).size(11.0));

        ui.add_space(3.0);

        let mut value = param.value();
        let initial = value;
        let default_value = param.default_plain_value();

        let response = draw_knob(ui, &mut value, min, max, accent_color, size);

        if (value - initial).abs() > 0.001 {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, value);
            setter.end_set_parameter(param);
        }

        if response.double_clicked() || response.secondary_clicked() {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, default_value);
            setter.end_set_parameter(param);
        }

        ui.add_space(2.0);

        // Editable value box with click-to-type using the draw_editable_value helper
        draw_editable_value(
            ui,
            state,
            setter,
            param,
            min,
            max,
            0.1,
            unit,
            1,
            [70.0, 20.0],
        );
    });
}

// =============================================================================
// EQ-STYLE CROSSOVER SECTION
// =============================================================================

fn draw_crossover_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    spectrum: Option<&[(f32, f32)]>,
) {
    egui::Frame::NONE
        .fill(BG_SECONDARY)
        .corner_radius(8.0)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 60, 75)))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("CROSSOVER")
                        .color(egui::Color32::from_rgb(140, 160, 190))
                        .size(13.0)
                        .strong(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // HIGH FREQUENCY
                    let mut high_freq = params.high_freq.value();
                    let initial_high = high_freq;

                    let drag_high = ui.add_sized(
                        [80.0, 20.0],
                        egui::DragValue::new(&mut high_freq)
                            .speed(10.0)
                            .range(params.low_freq.value() + 50.0..=16000.0)
                            .suffix(" Hz")
                            .fixed_decimals(0)
                            .update_while_editing(true),
                    );

                    if drag_high.clicked() {
                        drag_high.request_focus();
                    }

                    if drag_high.has_focus()
                        && ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
                        })
                    {
                        drag_high.surrender_focus();
                    }

                    if (high_freq - initial_high).abs() > 0.1 {
                        setter.begin_set_parameter(&params.high_freq);
                        setter.set_parameter(&params.high_freq, high_freq);
                        setter.end_set_parameter(&params.high_freq);
                    }

                    if drag_high.secondary_clicked() {
                        setter.begin_set_parameter(&params.high_freq);
                        setter.set_parameter(
                            &params.high_freq,
                            params.high_freq.default_plain_value(),
                        );
                        setter.end_set_parameter(&params.high_freq);
                    }

                    ui.label(egui::RichText::new("High:").color(TEXT_TERTIARY).size(10.0));

                    ui.add_space(12.0);

                    // LOW FREQUENCY
                    let mut low_freq = params.low_freq.value();
                    let initial_low = low_freq;

                    let drag_low = ui.add_sized(
                        [80.0, 20.0],
                        egui::DragValue::new(&mut low_freq)
                            .speed(1.0)
                            .range(20.0..=params.high_freq.value() - 50.0)
                            .suffix(" Hz")
                            .fixed_decimals(0)
                            .update_while_editing(true),
                    );

                    if drag_low.clicked() {
                        drag_low.request_focus();
                    }

                    if drag_low.has_focus()
                        && ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
                        })
                    {
                        drag_low.surrender_focus();
                    }

                    if (low_freq - initial_low).abs() > 0.1 {
                        setter.begin_set_parameter(&params.low_freq);
                        setter.set_parameter(&params.low_freq, low_freq);
                        setter.end_set_parameter(&params.low_freq);
                    }

                    if drag_low.secondary_clicked() {
                        setter.begin_set_parameter(&params.low_freq);
                        setter
                            .set_parameter(&params.low_freq, params.low_freq.default_plain_value());
                        setter.end_set_parameter(&params.low_freq);
                    }

                    ui.label(egui::RichText::new("Low:").color(TEXT_TERTIARY).size(10.0));
                });
            });

            ui.add_space(8.0);

            draw_eq_style_crossover(ui, setter, params, spectrum);
        });
}

fn draw_eq_style_crossover(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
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

                    let show_text = if db > 0.0 {
                        (db % 12.0).abs() < 0.1
                    } else if db < 0.0 {
                        (db.abs() % 6.0).abs() < 0.1
                    } else {
                        true
                    };

                    if show_text {
                        painter.text(
                            egui::Pos2::new(rect.right() - 4.0, y),
                            egui::Align2::RIGHT_CENTER,
                            format!("{:.0}", db),
                            egui::FontId::proportional(10.0),
                            egui::Color32::from_rgb(0, 255, 160),
                        );
                    }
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

    painter.text(
        egui::Pos2::new(low_x, rect.top() + 10.0),
        egui::Align2::CENTER_CENTER,
        format!("{:.0}Hz", low_freq),
        egui::FontId::proportional(10.0),
        LOW_BAND_ACCENT,
    );

    painter.text(
        egui::Pos2::new(high_x, rect.top() + 10.0),
        egui::Align2::CENTER_CENTER,
        format!("{:.0}Hz", high_freq),
        egui::FontId::proportional(10.0),
        HIGH_BAND_ACCENT,
    );

    let center_freq = (low_freq * high_freq).sqrt();
    let center_x = (low_x + high_x) / 2.0;

    painter.text(
        egui::Pos2::new(center_x, rect.top() + 10.0),
        egui::Align2::CENTER_CENTER,
        format!("{:.0}Hz", center_freq),
        egui::FontId::proportional(10.0),
        MID_BAND_ACCENT,
    );

    let mid_label_y = curve_rect.center().y - 20.0;

    painter.text(
        egui::Pos2::new((rect.left() + low_x) / 2.0, mid_label_y),
        egui::Align2::CENTER_CENTER,
        "LOW",
        egui::FontId::proportional(11.0),
        LOW_BAND_ACCENT.linear_multiply(0.8),
    );

    let mid_center_x = (low_x + high_x) / 2.0;

    painter.text(
        egui::Pos2::new(mid_center_x, mid_label_y),
        egui::Align2::CENTER_CENTER,
        "MID",
        egui::FontId::proportional(11.0),
        MID_BAND_ACCENT.linear_multiply(0.8),
    );

    let mid_range_text = format!("{:.0}Hz - {:.1}kHz", low_freq, high_freq / 1000.0);

    painter.text(
        egui::Pos2::new(mid_center_x, mid_label_y + 14.0),
        egui::Align2::CENTER_CENTER,
        mid_range_text,
        egui::FontId::proportional(9.0),
        MID_BAND_ACCENT.linear_multiply(0.6),
    );

    painter.text(
        egui::Pos2::new((high_x + rect.right()) / 2.0, mid_label_y),
        egui::Align2::CENTER_CENTER,
        "HIGH",
        egui::FontId::proportional(11.0),
        HIGH_BAND_ACCENT.linear_multiply(0.8),
    );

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

fn freq_to_x_log(freq: f32, left: f32, right: f32) -> f32 {
    let log_min = 20.0_f32.log10();
    let log_max = 20000.0_f32.log10();
    let log_freq = freq.clamp(20.0, 20000.0).log10();
    left + ((log_freq - log_min) / (log_max - log_min)) * (right - left)
}

fn x_to_freq_log(x: f32, left: f32, right: f32) -> f32 {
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

// =============================================================================
// ENVELOPE SECTION
// =============================================================================

fn draw_envelope_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    egui::Frame::NONE
        .fill(BG_SECONDARY)
        .corner_radius(8.0)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 60, 75)))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.label(
                egui::RichText::new("ENVELOPE")
                    .color(egui::Color32::from_rgb(140, 160, 190))
                    .size(13.0)
                    .strong(),
            );

            ui.add_space(8.0);

            // --- ATTACK TIME ---
            ui.label(
                egui::RichText::new("Attack Time")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );

            ui.horizontal(|ui| {
                let mut attack_time = params.attack_time.value();
                let initial_attack = attack_time;

                let response_attack = ui.add(
                    egui::Slider::new(&mut attack_time, 0.1..=100.0)
                        .logarithmic(true)
                        .show_value(false),
                );

                // Update from slider drag
                if (attack_time - initial_attack).abs() > 0.01 {
                    setter.begin_set_parameter(&params.attack_time);
                    setter.set_parameter(&params.attack_time, attack_time);
                    setter.end_set_parameter(&params.attack_time);
                }

                // Right-click slider to reset
                if response_attack.secondary_clicked() {
                    setter.begin_set_parameter(&params.attack_time);
                    setter.set_parameter(
                        &params.attack_time,
                        params.attack_time.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.attack_time);
                }

                // Editable value box with click-to-type
                draw_editable_value(
                    ui,
                    state,
                    setter,
                    &params.attack_time,
                    0.1,
                    100.0,
                    1.0,
                    " ms",
                    1,
                    [70.0, 20.0],
                );
            });

            ui.add_space(5.0);

            // --- RELEASE TIME ---
            ui.label(
                egui::RichText::new("Release Time")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );

            ui.horizontal(|ui| {
                let mut release_time = params.release_time.value();
                let initial_release = release_time;

                let response_release = ui.add(
                    egui::Slider::new(&mut release_time, 10.0..=500.0)
                        .logarithmic(true)
                        .show_value(false),
                );

                // Update from slider drag
                if (release_time - initial_release).abs() > 0.01 {
                    setter.begin_set_parameter(&params.release_time);
                    setter.set_parameter(&params.release_time, release_time);
                    setter.end_set_parameter(&params.release_time);
                }

                // Right-click slider to reset
                if response_release.secondary_clicked() {
                    setter.begin_set_parameter(&params.release_time);
                    setter.set_parameter(
                        &params.release_time,
                        params.release_time.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.release_time);
                }

                // Editable value box with click-to-type
                draw_editable_value(
                    ui,
                    state,
                    setter,
                    &params.release_time,
                    10.0,
                    500.0,
                    1.0,
                    " ms",
                    1,
                    [70.0, 20.0],
                );
            });
        });
}

// =============================================================================
// OUTPUT SECTION
// =============================================================================

fn draw_output_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    egui::Frame::NONE
        .fill(BG_SECONDARY)
        .corner_radius(8.0)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(50, 60, 75)))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.label(
                egui::RichText::new("OUTPUT")
                    .color(egui::Color32::from_rgb(140, 160, 190))
                    .size(13.0)
                    .strong(),
            );

            ui.add_space(8.0);

            // INPUT GAIN
            ui.label(
                egui::RichText::new("Input Gain")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );

            ui.horizontal(|ui| {
                let mut input_gain = params.input_gain.value();
                let initial_input = input_gain;

                let response_input =
                    ui.add(egui::Slider::new(&mut input_gain, -24.0..=24.0).show_value(false));

                // Update from slider drag
                if (input_gain - initial_input).abs() > 0.001 {
                    setter.begin_set_parameter(&params.input_gain);
                    setter.set_parameter(&params.input_gain, input_gain);
                    setter.end_set_parameter(&params.input_gain);
                }

                // Right-click slider to reset
                if response_input.secondary_clicked() {
                    setter.begin_set_parameter(&params.input_gain);
                    setter
                        .set_parameter(&params.input_gain, params.input_gain.default_plain_value());
                    setter.end_set_parameter(&params.input_gain);
                }

                // Editable value box with click-to-type
                draw_editable_value(
                    ui,
                    state,
                    setter,
                    &params.input_gain,
                    -24.0,
                    24.0,
                    0.1,
                    " dB",
                    1,
                    [70.0, 20.0],
                );
            });

            ui.add_space(3.0);

            // OUTPUT GAIN
            ui.label(
                egui::RichText::new("Output Gain")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );

            ui.horizontal(|ui| {
                let mut output_gain = params.output_gain.value();
                let initial_output = output_gain;

                let response_output =
                    ui.add(egui::Slider::new(&mut output_gain, -24.0..=24.0).show_value(false));

                // Update from slider drag
                if (output_gain - initial_output).abs() > 0.001 {
                    setter.begin_set_parameter(&params.output_gain);
                    setter.set_parameter(&params.output_gain, output_gain);
                    setter.end_set_parameter(&params.output_gain);
                }

                // Right-click slider to reset
                if response_output.secondary_clicked() {
                    setter.begin_set_parameter(&params.output_gain);
                    setter.set_parameter(
                        &params.output_gain,
                        params.output_gain.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.output_gain);
                }

                // Editable value box with click-to-type
                draw_editable_value(
                    ui,
                    state,
                    setter,
                    &params.output_gain,
                    -24.0,
                    24.0,
                    0.1,
                    " dB",
                    1,
                    [70.0, 20.0],
                );
            });

            ui.add_space(3.0);

            // MIX
            ui.label(egui::RichText::new("Mix").color(TEXT_SECONDARY).size(10.0));

            ui.horizontal(|ui| {
                let mut mix = params.mix.value();
                let initial_mix = mix;

                let response_mix =
                    ui.add(egui::Slider::new(&mut mix, 0.0..=100.0).show_value(false));

                // Update from slider drag
                if (mix - initial_mix).abs() > 0.1 {
                    setter.begin_set_parameter(&params.mix);
                    setter.set_parameter(&params.mix, mix);
                    setter.end_set_parameter(&params.mix);
                }

                // Right-click slider to reset
                if response_mix.secondary_clicked() {
                    setter.begin_set_parameter(&params.mix);
                    setter.set_parameter(&params.mix, params.mix.default_plain_value());
                    setter.end_set_parameter(&params.mix);
                }

                // Editable value box with click-to-type
                draw_editable_value(
                    ui,
                    state,
                    setter,
                    &params.mix,
                    0.0,
                    100.0,
                    1.0,
                    " %",
                    0,
                    [70.0, 20.0],
                );
            });
        });
}

// =============================================================================
// WEB MODE SECTION
// =============================================================================

fn draw_web_mode_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(15, 25, 35))
        .corner_radius(10.0)
        .stroke(egui::Stroke::new(2.0, egui::Color32::from_rgb(0, 200, 180)))
        .inner_margin(15.0)
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("🕸 WEB MODE CONTROLS")
                        .color(egui::Color32::from_rgb(0, 255, 200))
                        .size(14.0)
                        .strong(),
                );
            });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                let available_width = ui.available_width();
                let col_width = (available_width - SECTION_SPACING * 2.0) / 3.0;
                ui.spacing_mut().item_spacing.x = SECTION_SPACING;

                // LOW band
                ui.allocate_ui_with_layout(
                    egui::vec2(col_width, WEB_MODE_COMB_HEIGHT),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        draw_comb_controls(
                            ui,
                            setter,
                            state,
                            "LOW",
                            LOW_BAND_ACCENT,
                            &params.web_low_delay,
                            &params.web_low_feedback,
                            &params.web_low_mix,
                        );
                    },
                );

                // MID band
                ui.allocate_ui_with_layout(
                    egui::vec2(col_width, WEB_MODE_COMB_HEIGHT),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        draw_comb_controls(
                            ui,
                            setter,
                            state,
                            "MID",
                            MID_BAND_ACCENT,
                            &params.web_mid_delay,
                            &params.web_mid_feedback,
                            &params.web_mid_mix,
                        );
                    },
                );

                // HIGH band
                ui.allocate_ui_with_layout(
                    egui::vec2(col_width, WEB_MODE_COMB_HEIGHT),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        draw_comb_controls(
                            ui,
                            setter,
                            state,
                            "HIGH",
                            HIGH_BAND_ACCENT,
                            &params.web_high_delay,
                            &params.web_high_feedback,
                            &params.web_high_mix,
                        );
                    },
                );
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_comb_controls(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    state: &mut SpectrumState,
    title: &str,
    color: egui::Color32,
    delay_param: &FloatParam,
    feedback_param: &FloatParam,
    mix_param: &FloatParam,
) {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());

        ui.label(egui::RichText::new(title).color(color).size(13.0).strong());

        ui.add_space(6.0);

        // DELAY
        ui.label(
            egui::RichText::new("Delay")
                .color(egui::Color32::from_rgb(180, 190, 200))
                .size(10.0),
        );

        ui.horizontal(|ui| {
            let mut delay = delay_param.value();
            let initial_delay = delay;

            let response_delay = ui.add(
                egui::Slider::new(&mut delay, 0.1..=50.0)
                    .logarithmic(true)
                    .show_value(false),
            );

            // Update from slider drag
            if (delay - initial_delay).abs() > 0.01 {
                setter.begin_set_parameter(delay_param);
                setter.set_parameter(delay_param, delay);
                setter.end_set_parameter(delay_param);
            }

            // Right-click slider to reset
            if response_delay.secondary_clicked() {
                setter.begin_set_parameter(delay_param);
                setter.set_parameter(delay_param, delay_param.default_plain_value());
                setter.end_set_parameter(delay_param);
            }

            // Editable value box with click-to-type
            draw_editable_value(
                ui,
                state,
                setter,
                delay_param,
                0.1,
                50.0,
                0.1,
                " ms",
                1,
                [70.0, 20.0],
            );
        });

        ui.add_space(3.0);

        // FEEDBACK
        ui.label(
            egui::RichText::new("Feedback")
                .color(egui::Color32::from_rgb(180, 190, 200))
                .size(10.0),
        );

        ui.horizontal(|ui| {
            let mut feedback = feedback_param.value();
            let initial_feedback = feedback;

            let response_feedback =
                ui.add(egui::Slider::new(&mut feedback, -0.95..=0.95).show_value(false));

            // Update from slider drag
            if (feedback - initial_feedback).abs() > 0.001 {
                setter.begin_set_parameter(feedback_param);
                setter.set_parameter(feedback_param, feedback);
                setter.end_set_parameter(feedback_param);
            }

            // Right-click slider to reset
            if response_feedback.secondary_clicked() {
                setter.begin_set_parameter(feedback_param);
                setter.set_parameter(feedback_param, feedback_param.default_plain_value());
                setter.end_set_parameter(feedback_param);
            }

            // Editable value box with click-to-type
            draw_editable_value(
                ui,
                state,
                setter,
                feedback_param,
                -0.95,
                0.95,
                0.01,
                "",
                2,
                [70.0, 20.0],
            );
        });

        ui.add_space(3.0);

        // MIX
        ui.label(
            egui::RichText::new("Mix")
                .color(egui::Color32::from_rgb(180, 190, 200))
                .size(10.0),
        );

        ui.horizontal(|ui| {
            let mut mix = mix_param.value();
            let initial_mix = mix;

            let response_mix = ui.add(egui::Slider::new(&mut mix, 0.0..=100.0).show_value(false));

            // Update from slider drag
            if (mix - initial_mix).abs() > 0.1 {
                setter.begin_set_parameter(mix_param);
                setter.set_parameter(mix_param, mix);
                setter.end_set_parameter(mix_param);
            }

            // Right-click slider to reset
            if response_mix.secondary_clicked() {
                setter.begin_set_parameter(mix_param);
                setter.set_parameter(mix_param, mix_param.default_plain_value());
                setter.end_set_parameter(mix_param);
            }

            // Editable value box with click-to-type
            draw_editable_value(
                ui,
                state,
                setter,
                mix_param,
                0.0,
                100.0,
                1.0,
                " %",
                0,
                [70.0, 20.0],
            );
        });
    });
}

// =============================================================================
// CUSTOM KNOB WIDGET
// =============================================================================

fn draw_knob(
    ui: &mut egui::Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    color: egui::Color32,
    size: f32,
) -> egui::Response {
    debug_assert!(min < max, "Invalid knob range");

    let (response, painter) =
        ui.allocate_painter(egui::Vec2::new(size, size), egui::Sense::click_and_drag());

    let rect = response.rect;
    let center = rect.center();
    let radius = size / 2.0 - 3.0;

    if response.dragged() {
        let drag_delta = response.drag_delta();
        let sensitivity = if ui.input(|i| i.modifiers.shift) {
            0.3
        } else {
            1.0
        };
        let delta = -drag_delta.y / (150.0 / sensitivity);
        *value = (*value + delta * (max - min)).clamp(min, max);
    }

    let normalized = (*value - min) / (max - min);

    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(2.5, egui::Color32::from_rgb(35, 40, 50)),
    );

    let start_angle = std::f32::consts::PI * 0.75;
    let end_angle = std::f32::consts::PI * 0.25;
    let angle_range = end_angle - start_angle + std::f32::consts::TAU;
    let current_angle = start_angle + angle_range * normalized;

    draw_arc(
        &painter,
        center,
        radius,
        start_angle,
        current_angle,
        color,
        4.0,
    );

    let inner_radius = radius - 10.0;
    painter.circle_filled(center, inner_radius, egui::Color32::from_rgb(22, 26, 33));
    painter.circle_stroke(
        center,
        inner_radius,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(15, 18, 24)),
    );

    let indicator_start = center
        + egui::Vec2::new(
            current_angle.cos() * (inner_radius * 0.2),
            current_angle.sin() * (inner_radius * 0.2),
        );
    let indicator_end = center
        + egui::Vec2::new(
            current_angle.cos() * (inner_radius * 0.85),
            current_angle.sin() * (inner_radius * 0.85),
        );

    painter.line_segment(
        [indicator_start, indicator_end],
        egui::Stroke::new(3.0, color),
    );

    if response.hovered() {
        painter.circle_stroke(
            center,
            radius + 2.0,
            egui::Stroke::new(1.5, color.linear_multiply(0.6)),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }

    response
}

fn draw_arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    color: egui::Color32,
    width: f32,
) {
    const SEGMENTS: usize = 48;
    let angle_diff = end_angle - start_angle;

    for i in 0..SEGMENTS {
        let t1 = i as f32 / SEGMENTS as f32;
        let t2 = (i + 1) as f32 / SEGMENTS as f32;

        let angle1 = start_angle + angle_diff * t1;
        let angle2 = start_angle + angle_diff * t2;

        let p1 = center + egui::Vec2::new(angle1.cos() * radius, angle1.sin() * radius);
        let p2 = center + egui::Vec2::new(angle2.cos() * radius, angle2.sin() * radius);

        painter.line_segment([p1, p2], egui::Stroke::new(width, color));
    }
}

// -----------------------------------------------------------------------------
// HELPER: Professional Styling
// -----------------------------------------------------------------------------
fn setup_custom_styles(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // 1. Text Styles
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(26.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(14.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(10.0, egui::FontFamily::Proportional),
        ),
    ]
    .into();

    // 2. Visuals & Interaction
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(25, 28, 35);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);

    // Better text selection colors for typing mode
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(80, 160, 220);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);

    ctx.set_style(style);
}

// =============================================================================
// EXPERT SECTION
// =============================================================================

fn draw_expert_section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    _state: &mut SpectrumState,
) {
    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(20, 20, 25))
        .corner_radius(10.0)
        .stroke(egui::Stroke::new(
            1.0,
            egui::Color32::from_rgb(255, 200, 50),
        ))
        .inner_margin(15.0)
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("⚙ EXPERT SETTINGS")
                        .color(egui::Color32::from_rgb(255, 200, 50))
                        .size(14.0)
                        .strong(),
                );
            });

            ui.add_space(12.0);

            ui.horizontal(|ui| {
                let safety = params.safety_clip.value();
                let safety_btn = egui::Button::new(
                    egui::RichText::new(if safety {
                        "🔒 SAFETY CLIP: ON"
                    } else {
                        "SAFETY CLIP: OFF"
                    })
                    .size(12.0)
                    .strong()
                    .color(if safety {
                        egui::Color32::from_rgb(10, 15, 20)
                    } else {
                        egui::Color32::from_rgb(170, 180, 190)
                    }),
                )
                .fill(if safety {
                    egui::Color32::from_rgb(255, 200, 50)
                } else {
                    egui::Color32::from_rgb(45, 50, 60)
                })
                .min_size(egui::vec2(120.0, 30.0));

                if ui.add(safety_btn).clicked() {
                    setter.begin_set_parameter(&params.safety_clip);
                    setter.set_parameter(&params.safety_clip, !safety);
                    setter.end_set_parameter(&params.safety_clip);
                }
            });
        });
}
