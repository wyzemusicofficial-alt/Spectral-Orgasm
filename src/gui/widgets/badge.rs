// src/gui/widgets/badge.rs
//
// Recessed value readouts and the draggable pill under a knob.

use egui::{Color32, Id, PointerButton, Rect, Sense, Ui};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::super::{skin, theme as th};
use super::{drag_norm, reset_to_default, set_normalized, value_box, ValueBox};

/// Paint a recessed value readout with no interaction of its own.
pub(super) fn readout(ui: &Ui, rect: Rect, text: &str, edge: Color32, color: Color32) {
    let painter = ui.painter_at(rect);
    skin::well(&painter, rect, edge);
    th::paint_text(
        ui,
        &painter,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        th::text(text, th::FONT_LABEL, color),
    );
}

/// Value readout below a knob: click to type, and draggable and resettable like the knob.
pub fn value_pill(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    param: &FloatParam,
    setter: &ParamSetter,
    accent: Color32,
) {
    let config = ValueBox {
        param,
        setter,
        sense: Sense::click_and_drag(),
        enabled: true,
        reset_on_double_click: true,
        font_size: th::FONT_LABEL,
        limits: None,
    };
    let Some(response) = value_box(ui, rect, id, text, &config) else {
        return;
    };

    if response.secondary_clicked() || response.double_clicked() {
        reset_to_default(setter, param);
    }
    if response.dragged_by(PointerButton::Primary) {
        let current = param.range().normalize(param.value());
        set_normalized(setter, param, drag_norm(ui, &response, current));
    }

    let strength = if response.is_pointer_button_down_on() {
        1.0
    } else if response.hovered() || response.dragged() {
        0.75
    } else {
        0.4
    };
    readout(ui, rect, text, accent.gamma_multiply(strength), th::TEXT);
}
