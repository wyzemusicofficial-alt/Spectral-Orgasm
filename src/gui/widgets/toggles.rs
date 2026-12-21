// src/gui/widgets/toggles.rs
//
// On/off toggle buttons and the accordion disclosure header.

use egui::{Color32, CornerRadius, Id, Rect, Sense, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::BoolParam;

use super::super::theme as th;

// ── Toggle button ─────────────────────────────────────────────────────────────

/// Compact square on/off chip for tight headers (band-card S / B buttons).
#[allow(clippy::too_many_arguments)]
pub fn mini_toggle(
    ui: &Ui,
    rect: Rect,
    id: Id,
    label: &str,
    param: &BoolParam,
    setter: &ParamSetter,
    accent: Color32,
    tooltip: &str,
) {
    let active = param.value();
    let response = ui.interact(rect, id, Sense::click());

    if response.clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, !active);
        setter.end_set_parameter(param);
    }

    let painter = ui.painter_at(rect);
    let hot = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let bg = if active {
        th::state_color(
            accent.linear_multiply(0.22),
            accent.linear_multiply(0.30),
            accent.linear_multiply(0.38),
            hot,
            pressed,
        )
    } else {
        th::state_color(
            th::TOGGLE_OFF,
            th::BG_INSET_HOT,
            th::BG_INSET_PRESSED,
            hot,
            pressed,
        )
    };
    let border = if active {
        accent
    } else {
        th::state_color(
            th::NEON_BORDER,
            th::NEON_BORDER,
            accent.linear_multiply(0.6),
            hot,
            pressed,
        )
    };
    let text_col = if active {
        accent
    } else {
        th::state_color(
            th::TEXT_MUTED,
            th::TEXT_MUTED,
            th::TEXT_PRIMARY,
            hot,
            pressed,
        )
    };

    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), bg);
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
        egui::RichText::new(label)
            .size(th::FONT_SMALL)
            .strong()
            .color(text_col),
    );

    response.on_hover_text(tooltip);
}

/// Rectangular on/off toggle, painted directly so it lines up with the slider columns.
/// `enabled == false` dims the control and ignores pointer input.
#[allow(clippy::too_many_arguments)]
pub fn toggle_in(
    ui: &Ui,
    rect: Rect,
    id: Id,
    label: &str,
    param: &BoolParam,
    setter: &ParamSetter,
    accent: Color32,
    enabled: bool,
) {
    let active = param.value();
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    if enabled && response.clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, !active);
        setter.end_set_parameter(param);
    }

    let painter = ui.painter_at(rect);
    let hot = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();

    let bg = if !enabled {
        th::TOGGLE_OFF
    } else if active {
        th::state_color(
            accent.linear_multiply(0.18),
            accent.linear_multiply(0.26),
            accent.linear_multiply(0.34),
            hot,
            pressed,
        )
    } else {
        th::state_color(
            th::TOGGLE_OFF,
            th::BG_INSET_HOT,
            th::BG_INSET_PRESSED,
            hot,
            pressed,
        )
    };
    let border = if !enabled {
        th::BORDER_DIVIDER
    } else if active {
        th::state_color(
            accent.linear_multiply(0.5),
            accent.linear_multiply(0.75),
            accent.linear_multiply(0.95),
            hot,
            pressed,
        )
    } else {
        th::state_color(
            th::NEON_BORDER,
            th::NEON_BORDER,
            accent.linear_multiply(0.6),
            hot,
            pressed,
        )
    };
    let text_col = if !enabled {
        th::TEXT_DIM
    } else if active {
        accent
    } else {
        th::state_color(
            th::TEXT_MUTED,
            th::TEXT_MUTED,
            th::TEXT_PRIMARY,
            hot,
            pressed,
        )
    };

    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let text = if active {
        format!("{label}: ON")
    } else {
        format!("{label}: OFF")
    };
    th::paint_text(
        ui,
        &painter,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(text)
            .size(th::FONT_BODY)
            .strong()
            .color(text_col),
    );
}

// ── Accordion header ──────────────────────────────────────────────────────────

/// Height of an accordion disclosure row.
pub const HEADER_H: f32 = 30.0;

/// Full-width clickable disclosure row. Returns the header rect so the body can attach
/// directly beneath it with matching corners.
pub fn accordion_header(
    ui: &mut Ui,
    id: Id,
    title: &str,
    open: bool,
    accent: Color32,
    open_state: &mut bool,
) -> Rect {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, HEADER_H), Sense::hover());

    let response = ui.interact(rect, id, Sense::click());
    if response.clicked() {
        *open_state = !*open_state;
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(rect);
    let rounding = if open {
        CornerRadius {
            nw: th::HUD_RADIUS,
            ne: th::HUD_RADIUS,
            sw: 0,
            se: 0,
        }
    } else {
        CornerRadius::same(th::HUD_RADIUS)
    };

    let pressed = response.is_pointer_button_down_on();
    let fill = th::state_color(
        th::BG_HEADER,
        th::BG_HEADER_HOT,
        th::BG_HEADER_PRESSED,
        response.hovered(),
        pressed,
    );
    painter.rect_filled(rect, rounding, fill);
    th::hud_surface_with_radius(&painter, rect, rounding, th::NEON_BORDER, accent);
    if !open {
        th::corner_brackets(&painter, rect, accent.linear_multiply(0.35));
    }

    let cy = rect.center().y;
    let text_color = if open {
        accent
    } else {
        th::state_color(
            th::TEXT_MUTED,
            th::TEXT_MUTED,
            th::TEXT_PRIMARY,
            response.hovered(),
            pressed,
        )
    };
    th::chevron(
        &painter,
        egui::Pos2::new(rect.left() + 15.0, cy),
        5.0,
        open,
        if open { accent } else { th::TEXT_DIM },
    );
    th::paint_text(
        ui,
        &painter,
        egui::Pos2::new(rect.left() + 30.0, cy),
        egui::Align2::LEFT_CENTER,
        th::caps(title, th::FONT_HEADING).strong().color(text_color),
    );

    rect
}
