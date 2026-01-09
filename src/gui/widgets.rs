use nih_plug::prelude::*;
use nih_plug_egui::egui;

use super::state::SpectrumState;
use super::style::TEXT_PRIMARY;

// =============================================================================
// HELPER: Editable Value Box (Click to type)
// =============================================================================

/// Draws an editable value box that allows clicking to type a value directly.
#[allow(clippy::too_many_arguments)]
pub fn draw_editable_value(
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
        // TEXT EDIT MODE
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
            state.editing_id = None;
            state.editing_text.clear();
        }

        response
    } else {
        // DISPLAY MODE
        let mut display_value = current_value;
        let initial_value = display_value;

        let response = ui.add_sized(
            size,
            egui::DragValue::new(&mut display_value)
                .speed(speed)
                .range(min..=max)
                .suffix(suffix)
                .fixed_decimals(decimals)
                .update_while_editing(false),
        );

        // Update parameter if dragged
        if (display_value - initial_value).abs() > 0.0001 {
            setter.begin_set_parameter(param);
            setter.set_parameter(param, display_value);
            setter.end_set_parameter(param);
        }

        // Click or double-click to enter text edit mode
        if response.clicked() || response.double_clicked() || response.gained_focus() {
            state.editing_id = Some(id);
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
// HELPER: Knob with Label and Editable Value
// =============================================================================
#[allow(clippy::too_many_arguments)]
pub fn draw_parameter_knob(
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

        // Editable value box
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
// CUSTOM KNOB WIDGET LOW-LEVEL
// =============================================================================

pub fn draw_knob(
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

pub fn draw_arc(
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
