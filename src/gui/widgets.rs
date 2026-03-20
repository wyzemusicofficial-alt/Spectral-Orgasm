use nih_plug::prelude::*;
use nih_plug_egui::egui;

use super::state::SpectrumState;
use super::style::TEXT_PRIMARY;

// =============================================================================
// HELPER: Parameter State Caching
// =============================================================================

/// Gets the live parameter value, but caches it for a short duration after interaction
/// to prevent visual snapping while the DAW is processing the update.
pub fn get_live_param_value(ui: &mut egui::Ui, param: &FloatParam) -> f32 {
    let id = ui.make_persistent_id(param.name());
    let current = param.value();
    let cache: Option<(f32, f64)> = ui.data(|d| d.get_temp(id));
    
    if let Some((cached_val, timestamp)) = cache {
        let now = ui.input(|i| i.time);
        if (cached_val - current).abs() < 1e-4 || now > timestamp + 1.0 {
            ui.data_mut(|d| d.remove_temp::<(f32, f64)>(id));
            current
        } else {
            cached_val
        }
    } else {
        current
    }
}

/// Sends parameter updates optimally, using proper begin/end brackets for dragging,
/// and updating the anti-snapback cache.
pub fn send_param_update(
    ui: &mut egui::Ui,
    param: &FloatParam,
    setter: &ParamSetter,
    new_val: f32,
    response: &egui::Response,
) {
    let id = ui.make_persistent_id(param.name());
    let mut updated = false;

    if response.drag_started() {
        setter.begin_set_parameter(param);
    }

    if response.dragged() {
        setter.set_parameter(param, new_val);
        updated = true;
    }

    if response.drag_stopped() {
        setter.end_set_parameter(param);
    } else if response.changed() && !response.dragged() {
        // Atomic change (like typing and hitting enter without dragging)
        setter.begin_set_parameter(param);
        setter.set_parameter(param, new_val);
        setter.end_set_parameter(param);
        updated = true;
    }

    if updated {
        ui.data_mut(|d| d.insert_temp(id, (new_val, ui.input(|i| i.time))));
    }
}

pub fn draw_param_slider(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    range: std::ops::RangeInclusive<f32>,
    logarithmic: bool,
) -> egui::Response {
    let mut val = get_live_param_value(ui, param);
    let default_val = param.default_plain_value();

    let mut slider = egui::Slider::new(&mut val, range).show_value(false);
    if logarithmic {
        slider = slider.logarithmic(true);
    }
    let resp = ui.add(slider);

    send_param_update(ui, param, setter, val, &resp);

    if resp.secondary_clicked() || resp.double_clicked() {
        let id = ui.make_persistent_id(param.name());
        ui.data_mut(|d| d.insert_temp(id, (default_val, ui.input(|i| i.time))));
        setter.begin_set_parameter(param);
        setter.set_parameter(param, default_val);
        setter.end_set_parameter(param);
    }

    resp
}

// =============================================================================
// HELPER: Editable Value Box (Click to type)
// =============================================================================

#[allow(clippy::too_many_arguments)]
pub fn draw_editable_value(
    ui: &mut egui::Ui,
    _state: &mut SpectrumState,
    setter: &ParamSetter,
    param: &FloatParam,
    min: f32,
    max: f32,
    speed: f32,
    suffix: &str,
    decimals: usize,
    size: [f32; 2],
) -> egui::Response {
    let focus_key = ui.make_persistent_id(format!("editable_focus_{}", param.name()));
    let cache_id = ui.make_persistent_id(format!("editable_cache_{}", param.name()));

    let is_being_edited: bool = ui.data(|d| d.get_temp(focus_key)).unwrap_or(false);
    let current_value = get_live_param_value(ui, param);
    let default_value = param.default_plain_value();

    let mut display_value = if is_being_edited {
        ui.data(|d| d.get_temp::<f32>(cache_id)).unwrap_or(current_value)
    } else {
        current_value
    };

    let initial_display_value = display_value;

    let response = ui.add_sized(
        size,
        egui::DragValue::new(&mut display_value)
            .speed(speed)
            .range(min..=max)
            .suffix(suffix)
            .fixed_decimals(decimals),
    );

    let is_focused_now = response.has_focus() || response.dragged();
    ui.data_mut(|d| d.insert_temp(focus_key, is_focused_now));
    
    // Always keep cache warm while editing
    if is_focused_now {
        ui.data_mut(|d| d.insert_temp(cache_id, display_value));
    }

    if (display_value - initial_display_value).abs() > 1e-6 {
        let final_val = display_value.clamp(min, max);
        send_param_update(ui, param, setter, final_val, &response);
    }

    if !is_focused_now {
        ui.data_mut(|d| d.remove_temp::<f32>(cache_id));
    }

    if response.lost_focus() && (display_value - initial_display_value).abs() > 1e-6 {
        let final_val = display_value.clamp(min, max);
        setter.begin_set_parameter(param);
        setter.set_parameter(param, final_val);
        setter.end_set_parameter(param);
        let global_id = ui.make_persistent_id(param.name());
        ui.data_mut(|d| d.insert_temp(global_id, (final_val, ui.input(|i| i.time))));
    }

    if response.secondary_clicked() {
        let global_id = ui.make_persistent_id(param.name());
        ui.data_mut(|d| d.insert_temp(global_id, (default_value, ui.input(|i| i.time))));
        setter.begin_set_parameter(param);
        setter.set_parameter(param, default_value);
        setter.end_set_parameter(param);
    }

    response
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

        let mut value = get_live_param_value(ui, param);
        let default_value = param.default_plain_value();

        let response = draw_knob(ui, &mut value, min, max, accent_color, size);

        send_param_update(ui, param, setter, value, &response);

        if response.double_clicked() || response.secondary_clicked() {
            let id = ui.make_persistent_id(param.name());
            ui.data_mut(|d| d.insert_temp(id, (default_value, ui.input(|i| i.time))));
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
