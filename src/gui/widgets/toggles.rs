// src/gui/widgets/toggles.rs
//
// On/off keys and the segmented selector.

use egui::{Color32, Id, Pos2, Rect, Sense, Ui};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{BoolParam, IntParam};

use super::super::skin::{self, Press};
use super::super::theme as th;

// ── Toggle keys ───────────────────────────────────────────────────────────────

/// Compact on/off key for title bars (a band's S / B).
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
    let response = ui.interact(rect, id, Sense::click());
    flip_on_activate(ui, &response, param, setter);
    paint_key(
        ui,
        &response,
        rect,
        param.value().then_some(accent),
        Press::of(&response, true),
        th::bold(label, th::FONT_LABEL, th::TEXT),
    );
    response.on_hover_text(tooltip);
}

/// A wide on/off key that spells out its state.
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
    let response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled {
        flip_on_activate(ui, &response, param, setter);
    }

    let active = param.value();
    let state = if active { "ON" } else { "OFF" };
    paint_key(
        ui,
        &response,
        rect,
        active.then_some(accent),
        Press::of(&response, enabled),
        th::bold(format!("{label}: {state}"), th::FONT_LABEL, th::TEXT),
    );
}

/// Take focus on press, and flip the parameter on a click or on Space/Enter.
fn flip_on_activate(ui: &Ui, response: &egui::Response, param: &BoolParam, setter: &ParamSetter) {
    if response.is_pointer_button_down_on() || response.clicked() {
        response.request_focus();
    }
    let keyed = response.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
    if response.clicked() || keyed {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, !param.value());
        setter.end_set_parameter(param);
    }
}

fn paint_key(
    ui: &Ui,
    response: &egui::Response,
    rect: Rect,
    lit: Option<Color32>,
    press: Press,
    label: egui::RichText,
) {
    let painter = ui.painter_at(rect.expand(3.0));
    let (face, ink) = skin::key(&painter, rect, lit, press);
    th::paint_text(
        ui,
        &painter,
        face.center(),
        egui::Align2::CENTER_CENTER,
        label.color(ink),
    );
    if press != Press::Disabled && response.has_focus() {
        skin::focus_ring(&painter, rect);
    }
}

// ── Segmented selector ────────────────────────────────────────────────────────

/// A row of choices, one of them lit. Click a segment or use the arrow keys / Home / End
/// while focused. Returns the newly chosen index.
pub fn segmented(
    ui: &Ui,
    rect: Rect,
    id: Id,
    labels: &[&str],
    current: usize,
    accent: Color32,
) -> Option<usize> {
    let response = ui.interact(rect, id, Sense::click());
    if response.is_pointer_button_down_on() || response.clicked() {
        response.request_focus();
    }

    let last = labels.len().saturating_sub(1);
    let seg_w = rect.width() / labels.len().max(1) as f32;
    let segment_at = |pos: Pos2| (((pos.x - rect.left()) / seg_w).max(0.0) as usize).min(last);

    let mut selected = current;
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            selected = segment_at(pos);
        }
    }
    if response.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                selected = current.saturating_sub(1);
            } else if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                selected = (current + 1).min(last);
            } else if i.key_pressed(egui::Key::Home) {
                selected = 0;
            } else if i.key_pressed(egui::Key::End) {
                selected = last;
            }
        });
    }

    let painter = ui.painter_at(rect.expand(3.0));
    skin::well(&painter, rect, th::ICE.gamma_multiply(0.4));
    let hovered = response.hover_pos().map(segment_at);
    for (i, label) in labels.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * seg_w, rect.top()),
            egui::Vec2::new(seg_w, rect.height()),
        )
        .shrink(2.0);
        let color = if i == current {
            skin::key(&painter, seg, Some(accent), Press::of(&response, true)).1
        } else if hovered == Some(i) {
            painter.rect_filled(seg, f32::from(th::RADIUS), th::KEY);
            th::TEXT
        } else {
            th::TEXT_SOFT
        };
        th::paint_text(
            ui,
            &painter,
            seg.center(),
            egui::Align2::CENTER_CENTER,
            th::bold(*label, th::FONT_LABEL, color),
        );
    }
    if response.has_focus() {
        skin::focus_ring(&painter, rect);
    }

    (selected != current).then_some(selected)
}

/// [`segmented`] bound to an integer parameter whose values count up from 0.
pub fn int_selector(
    ui: &Ui,
    rect: Rect,
    id: Id,
    labels: &[&str],
    param: &IntParam,
    setter: &ParamSetter,
    accent: Color32,
) {
    let current = param.value().max(0) as usize;
    if let Some(next) = segmented(ui, rect, id, labels, current, accent) {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, next as i32);
        setter.end_set_parameter(param);
    }
}
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Event, Id, Pos2, RawInput, Rect, Vec2};
    use nice_plug::context::gui::GuiContext;
    use nice_plug::prelude::BoolParam;

    use super::super::test_support::{button_event, TestHost};
    use super::{int_selector, toggle_in};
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
    fn focused_toggle_activates_with_space() {
        let ctx = th::test_context();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = BoolParam::new("Test", false);
        let toggle_id = Id::new("toggle-under-test");

        let panel = |ui: &mut egui::Ui| {
            let setter = host.param_setter();
            let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(120.0, 24.0));
            toggle_in(ui, rect, toggle_id, "TEST", &param, &setter, th::ICE, true);
        };

        run_key_frame(&ctx, vec![], |ui| panel(ui));
        ctx.memory_mut(|m| m.request_focus(toggle_id));
        run_key_frame(&ctx, vec![space_event()], |ui| panel(ui));
        assert!(param.value(), "Space should toggle the focused toggle");
    }

    #[test]
    fn segmented_selects_by_click_and_arrow_keys() {
        use nice_plug::prelude::{IntParam, IntRange};

        let ctx = th::test_context();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = IntParam::new("Mode", 0, IntRange::Linear { min: 0, max: 2 });
        let id = Id::new("segmented-under-test");
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(240.0, 24.0));
        let labels = ["INDEPENDENT", "LINKED", "MID/SIDE"];

        let panel = |ui: &mut egui::Ui| {
            let setter = host.param_setter();
            int_selector(ui, rect, id, &labels, &param, &setter, th::ICE);
        };

        run_frame(&ctx, vec![], 10.0, |ui| panel(ui));

        // Click the middle third: selects Linked (1) and takes focus.
        let link_pos = Pos2::new(rect.left() + rect.width() * 0.5, rect.center().y);
        run_frame(
            &ctx,
            vec![
                Event::PointerMoved(link_pos),
                button_event(link_pos, egui::PointerButton::Primary, true),
            ],
            10.1,
            |ui| panel(ui),
        );
        assert!(ctx.memory(|m| m.has_focus(id)));
        run_frame(
            &ctx,
            vec![button_event(link_pos, egui::PointerButton::Primary, false)],
            10.12,
            |ui| panel(ui),
        );
        assert_eq!(
            param.value(),
            1,
            "clicking the middle segment selects Linked"
        );

        // ArrowRight moves to Mid/Side; End stays clamped at the last option.
        let arrow = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        run_frame(&ctx, vec![arrow(egui::Key::ArrowRight)], 11.0, |ui| {
            panel(ui)
        });
        assert_eq!(param.value(), 2);
        run_frame(&ctx, vec![arrow(egui::Key::ArrowRight)], 12.0, |ui| {
            panel(ui)
        });
        assert_eq!(param.value(), 2, "selection must clamp at Mid/Side");

        // Home jumps back to Independent.
        run_frame(&ctx, vec![arrow(egui::Key::Home)], 13.0, |ui| panel(ui));
        assert_eq!(param.value(), 0);
        run_frame(&ctx, vec![arrow(egui::Key::ArrowLeft)], 14.0, |ui| {
            panel(ui)
        });
        assert_eq!(param.value(), 0, "selection must clamp at Independent");
    }

    #[test]
    fn pointer_click_focuses_toggle_for_keyboard() {
        let ctx = th::test_context();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = BoolParam::new("Test", false);
        let toggle_id = Id::new("toggle-click-focus");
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
                th::ICE,
                true,
            );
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
    }
}
