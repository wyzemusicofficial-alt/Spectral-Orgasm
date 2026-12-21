// src/gui/widgets/badge.rs
//
// Recessed value badges and the draggable pill under a knob.

use egui::{Color32, CornerRadius, Id, PointerButton, Rect, Sense, Ui};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::super::theme as th;
use super::{drag_norm, reset_to_default, set_normalized};

// ── Value readouts ────────────────────────────────────────────────────────────

/// Paint a recessed value badge with no interaction of its own.
pub fn paint_badge(ui: &Ui, rect: Rect, text: &str, border: Color32) {
    paint_badge_colored(ui, rect, text, border, th::TEXT_PRIMARY);
}

/// Paint a recessed value badge with an explicit text colour (disabled readouts).
pub(super) fn paint_badge_colored(
    ui: &Ui,
    rect: Rect,
    text: &str,
    border: Color32,
    text_color: Color32,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_INSET);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    th::paint_text(
        ui,
        &painter,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(text)
            .size(th::FONT_LABEL)
            .color(text_color),
    );
}

/// Value badge below a knob: also draggable and resettable, like the knob above it.
pub fn value_pill(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    param: &FloatParam,
    setter: &ParamSetter,
    accent: Color32,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());

    if response.secondary_clicked() || response.double_clicked() {
        reset_to_default(setter, param);
    }
    if response.dragged_by(PointerButton::Primary) {
        let current = param.range().normalize(param.value());
        set_normalized(setter, param, drag_norm(ui, &response, current));
    }

    let border = th::state_color(
        accent.linear_multiply(0.25),
        accent.linear_multiply(0.55),
        accent.linear_multiply(0.8),
        response.hovered() || response.dragged(),
        response.is_pointer_button_down_on(),
    );
    paint_badge(ui, rect, text, border);
}
