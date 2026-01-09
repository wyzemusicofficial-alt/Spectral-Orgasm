use crate::params::SpectralOrgasmParams;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui, EguiState};
use ringbuf::{Consumer, HeapRb};
use std::sync::{Arc, Mutex};

pub mod sections;
pub mod state;
pub mod style;
pub mod viz;
pub mod widgets;

pub use nih_plug_egui::EguiState as EditorState;
pub use state::{default_state, SpectrumState};

use sections::*;
use style::{setup_custom_styles, BG_PRIMARY, WINDOW_HEIGHT};
use viz::update_spectrum;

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

fn draw(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &Arc<SpectralOrgasmParams>,
    state: &mut SpectrumState,
) {
    // Apply professional styling (text styles, visuals, etc.)
    setup_custom_styles(ctx);

    // Process audio from ring buffer
    update_spectrum(state);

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
