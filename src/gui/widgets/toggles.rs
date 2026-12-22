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
    if response.is_pointer_button_down_on() || response.clicked() {
        response.request_focus();
    }

    if response.clicked() || keyboard_activated(ui, &response) {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, !active);
        setter.end_set_parameter(param);
    }

    let painter = ui.painter_at(rect);
    if response.has_focus() {
        paint_focus_ring(&painter, rect.expand(2.0), accent);
    }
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
    if enabled && (response.is_pointer_button_down_on() || response.clicked()) {
        response.request_focus();
    }

    if enabled && (response.clicked() || keyboard_activated(ui, &response)) {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, !active);
        setter.end_set_parameter(param);
    }

    let painter = ui.painter_at(rect);
    if enabled && response.has_focus() {
        paint_focus_ring(&painter, rect.expand(2.0), accent);
    }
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
    if response.is_pointer_button_down_on() || response.clicked() {
        response.request_focus();
    }
    if response.clicked() || keyboard_activated(ui, &response) {
        *open_state = !*open_state;
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(rect);
    if response.has_focus() {
        paint_focus_ring(&painter, rect.expand(1.0), accent);
    }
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

/// Space/Enter activates a focused toggle or disclosure header.
fn keyboard_activated(ui: &Ui, response: &egui::Response) -> bool {
    response.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter))
}

/// Visible focus outline for keyboard users on toggles and accordion headers.
fn paint_focus_ring(painter: &egui::Painter, rect: Rect, accent: Color32) {
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, accent),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;

    use egui::{Event, Id, Pos2, RawInput, Rect, Vec2};
    use nice_plug::context::gui::GuiContext;
    use nice_plug::prelude::BoolParam;

    use super::super::test_support::{button_event, TestHost};
    use super::{accordion_header, toggle_in};
    use crate::gui::theme as th;

    fn space_event() -> Event {
        Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn run_frame<F: FnMut(&mut egui::Ui)>(
        ctx: &egui::Context,
        events: Vec<Event>,
        time: f64,
        mut f: F,
    ) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| f(ui));
        out.textures_delta.clear();
    }

    fn run_key_frame<F: FnMut(&mut egui::Ui)>(ctx: &egui::Context, events: Vec<Event>, f: F) {
        run_frame(ctx, events, 10.0, f);
    }

    #[test]
    fn focused_toggle_and_accordion_activate_with_space() {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = BoolParam::new("Test", false);
        let mut open = false;
        let toggle_id = Id::new("toggle-under-test");
        let header_id = Id::new("header-under-test");

        let mut panel = |ui: &mut egui::Ui| {
            let setter = host.param_setter();
            let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(120.0, 24.0));
            toggle_in(
                ui,
                rect,
                toggle_id,
                "TEST",
                &param,
                &setter,
                th::ACCENT,
                true,
            );
            // Keep the accordion rect disjoint from the toggle.
            ui.add_space(40.0);
            let is_open = open;
            accordion_header(ui, header_id, "HEADER", is_open, th::ACCENT, &mut open);
        };

        run_key_frame(&ctx, vec![], |ui| panel(ui));
        ctx.memory_mut(|m| m.request_focus(toggle_id));
        run_key_frame(&ctx, vec![space_event()], |ui| panel(ui));
        assert!(param.value(), "Space should toggle the focused toggle");

        ctx.memory_mut(|m| m.request_focus(header_id));
        run_key_frame(&ctx, vec![space_event()], |ui| panel(ui));
        assert!(open, "Space should open the focused accordion header");
    }

    #[test]
    fn pointer_click_focuses_toggle_and_header_for_keyboard() {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = BoolParam::new("Test", false);
        let open = Cell::new(false);
        let header_pos = Cell::new(Pos2::ZERO);
        let toggle_id = Id::new("toggle-click-focus");
        let header_id = Id::new("header-click-focus");
        let toggle_rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(120.0, 24.0));

        let panel = |ui: &mut egui::Ui| {
            let setter = host.param_setter();
            toggle_in(
                ui,
                toggle_rect,
                toggle_id,
                "TEST",
                &param,
                &setter,
                th::ACCENT,
                true,
            );
            ui.add_space(40.0);
            let mut is_open = open.get();
            let rect = accordion_header(ui, header_id, "HEADER", is_open, th::ACCENT, &mut is_open);
            open.set(is_open);
            header_pos.set(rect.center());
        };

        run_frame(&ctx, vec![], 10.0, |ui| panel(ui));

        // Click the toggle: press focuses it, release activates it.
        let tpos = toggle_rect.center();
        run_frame(
            &ctx,
            vec![
                Event::PointerMoved(tpos),
                button_event(tpos, egui::PointerButton::Primary, true),
            ],
            10.1,
            |ui| panel(ui),
        );
        assert!(
            ctx.memory(|m| m.has_focus(toggle_id)),
            "pointer press should focus the toggle"
        );
        run_frame(
            &ctx,
            vec![button_event(tpos, egui::PointerButton::Primary, false)],
            10.12,
            |ui| panel(ui),
        );
        assert!(param.value(), "click should turn the toggle on");
        assert!(
            ctx.memory(|m| m.has_focus(toggle_id)),
            "toggle should keep focus after release"
        );
        run_frame(&ctx, vec![space_event()], 11.0, |ui| panel(ui));
        assert!(
            !param.value(),
            "Space should toggle the click-focused control without manual focus"
        );

        // Click the accordion header, then close it with Space.
        let hpos = header_pos.get();
        run_frame(
            &ctx,
            vec![
                Event::PointerMoved(hpos),
                button_event(hpos, egui::PointerButton::Primary, true),
            ],
            11.2,
            |ui| panel(ui),
        );
        run_frame(
            &ctx,
            vec![button_event(hpos, egui::PointerButton::Primary, false)],
            11.22,
            |ui| panel(ui),
        );
        assert!(open.get(), "click should open the accordion");
        assert!(
            ctx.memory(|m| m.has_focus(header_id)),
            "header should keep focus after click"
        );
        run_frame(&ctx, vec![space_event()], 12.0, |ui| panel(ui));
        assert!(
            !open.get(),
            "Space should close the click-focused accordion header"
        );
    }
}
