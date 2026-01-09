use nih_plug::prelude::*;
use nih_plug_egui::egui;

use super::state::SpectrumState;
use super::style::*;
use super::viz::draw_eq_style_crossover;
use super::widgets::*;
use crate::params::SpectralOrgasmParams;

use std::sync::Arc;

pub fn draw_title_section(ui: &mut egui::Ui) {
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

pub fn draw_three_band_controls(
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

pub fn draw_bottom_control_sections(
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
                draw_crossover_section_container(ui, setter, params, spectrum_slice);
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

fn draw_crossover_section_container(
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
                    // Simple focus loss check omitted for brevity since egui handles it reasonably well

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

            // ATTACK TIME
            ui.label(
                egui::RichText::new("Attack Time")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );
            ui.horizontal(|ui| {
                let mut val = params.attack_time.value();
                let initial = val;
                let resp = ui.add(
                    egui::Slider::new(&mut val, 0.1..=100.0)
                        .logarithmic(true)
                        .show_value(false),
                );

                if (val - initial).abs() > 0.01 {
                    setter.begin_set_parameter(&params.attack_time);
                    setter.set_parameter(&params.attack_time, val);
                    setter.end_set_parameter(&params.attack_time);
                }
                if resp.secondary_clicked() {
                    setter.begin_set_parameter(&params.attack_time);
                    setter.set_parameter(
                        &params.attack_time,
                        params.attack_time.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.attack_time);
                }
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

            // RELEASE TIME
            ui.label(
                egui::RichText::new("Release Time")
                    .color(TEXT_SECONDARY)
                    .size(10.0),
            );
            ui.horizontal(|ui| {
                let mut val = params.release_time.value();
                let initial = val;
                let resp = ui.add(
                    egui::Slider::new(&mut val, 10.0..=500.0)
                        .logarithmic(true)
                        .show_value(false),
                );

                if (val - initial).abs() > 0.01 {
                    setter.begin_set_parameter(&params.release_time);
                    setter.set_parameter(&params.release_time, val);
                    setter.end_set_parameter(&params.release_time);
                }
                if resp.secondary_clicked() {
                    setter.begin_set_parameter(&params.release_time);
                    setter.set_parameter(
                        &params.release_time,
                        params.release_time.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.release_time);
                }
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
                let mut val = params.input_gain.value();
                let initial = val;
                let resp = ui.add(egui::Slider::new(&mut val, -24.0..=24.0).show_value(false));
                if (val - initial).abs() > 0.001 {
                    setter.begin_set_parameter(&params.input_gain);
                    setter.set_parameter(&params.input_gain, val);
                    setter.end_set_parameter(&params.input_gain);
                }
                if resp.secondary_clicked() {
                    setter.begin_set_parameter(&params.input_gain);
                    setter
                        .set_parameter(&params.input_gain, params.input_gain.default_plain_value());
                    setter.end_set_parameter(&params.input_gain);
                }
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
                let mut val = params.output_gain.value();
                let initial = val;
                let resp = ui.add(egui::Slider::new(&mut val, -24.0..=24.0).show_value(false));
                if (val - initial).abs() > 0.001 {
                    setter.begin_set_parameter(&params.output_gain);
                    setter.set_parameter(&params.output_gain, val);
                    setter.end_set_parameter(&params.output_gain);
                }
                if resp.secondary_clicked() {
                    setter.begin_set_parameter(&params.output_gain);
                    setter.set_parameter(
                        &params.output_gain,
                        params.output_gain.default_plain_value(),
                    );
                    setter.end_set_parameter(&params.output_gain);
                }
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
                let mut val = params.mix.value();
                let initial = val;
                let resp = ui.add(egui::Slider::new(&mut val, 0.0..=100.0).show_value(false));
                if (val - initial).abs() > 0.1 {
                    setter.begin_set_parameter(&params.mix);
                    setter.set_parameter(&params.mix, val);
                    setter.end_set_parameter(&params.mix);
                }
                if resp.secondary_clicked() {
                    setter.begin_set_parameter(&params.mix);
                    setter.set_parameter(&params.mix, params.mix.default_plain_value());
                    setter.end_set_parameter(&params.mix);
                }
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

pub fn draw_footer_and_toggles(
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

pub fn draw_web_mode_section(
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
            let mut val = delay_param.value();
            let initial = val;
            let resp = ui.add(
                egui::Slider::new(&mut val, 0.1..=50.0)
                    .logarithmic(true)
                    .show_value(false),
            );
            if (val - initial).abs() > 0.01 {
                setter.begin_set_parameter(delay_param);
                setter.set_parameter(delay_param, val);
                setter.end_set_parameter(delay_param);
            }
            if resp.secondary_clicked() {
                setter.begin_set_parameter(delay_param);
                setter.set_parameter(delay_param, delay_param.default_plain_value());
                setter.end_set_parameter(delay_param);
            }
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
            let mut val = feedback_param.value();
            let initial = val;
            let resp = ui.add(egui::Slider::new(&mut val, -0.95..=0.95).show_value(false));
            if (val - initial).abs() > 0.001 {
                setter.begin_set_parameter(feedback_param);
                setter.set_parameter(feedback_param, val);
                setter.end_set_parameter(feedback_param);
            }
            if resp.secondary_clicked() {
                setter.begin_set_parameter(feedback_param);
                setter.set_parameter(feedback_param, feedback_param.default_plain_value());
                setter.end_set_parameter(feedback_param);
            }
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
            let mut val = mix_param.value();
            let initial = val;
            let resp = ui.add(egui::Slider::new(&mut val, 0.0..=100.0).show_value(false));
            if (val - initial).abs() > 0.1 {
                setter.begin_set_parameter(mix_param);
                setter.set_parameter(mix_param, val);
                setter.end_set_parameter(mix_param);
            }
            if resp.secondary_clicked() {
                setter.begin_set_parameter(mix_param);
                setter.set_parameter(mix_param, mix_param.default_plain_value());
                setter.end_set_parameter(mix_param);
            }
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

pub fn draw_expert_section(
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
