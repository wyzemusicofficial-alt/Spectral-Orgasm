// src/gui/widgets/knob.rs
//
// Rotary knobs: a PBR chrome cap in a lit groove.

use std::f32::consts::PI;

use egui::{Color32, Id, PointerButton, Pos2, Rect, Response, Sense, Shape, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{FloatParam, Param};

use super::super::skin::glow;
use super::super::{sprites, theme as th};
use super::{drag_norm, keyboard_adjust, reset_to_default, set_normalized};

// ── Arc helper ────────────────────────────────────────────────────────────────

/// An arc as one path, so translucent glow strokes do not bead at the joints.
fn arc(center: Pos2, radius: f32, start: f32, end: f32, width: f32, color: Color32) -> Shape {
    let steps = (((end - start).abs() * 32.0 / PI) as usize + 1).clamp(1, 64);
    let points = (0..=steps)
        .map(|i| {
            let angle = start + (end - start) * (i as f32 / steps as f32);
            center + radius * Vec2::angled(angle)
        })
        .collect();
    Shape::line(points, egui::Stroke::new(width, color))
}

// ── Rotary knobs ──────────────────────────────────────────────────────────────

/// Draw a rotary knob inside `rect`: drag to change, right-click or double-click to
/// reset to the parameter's default value.
///
/// Only the primary button drags — the secondary button is reserved for resetting, so a
/// right-drag leaves the parameter untouched.
pub fn knob(
    ui: &Ui,
    rect: Rect,
    id: Id,
    param: &FloatParam,
    setter: &ParamSetter,
    accent: Color32,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let norm = pointer_input(ui, &response, param, setter);
    draw_knob(ui, rect, param, norm, accent, &response);
}

/// A [`knob`] that also takes keyboard focus, for the controls that belong to no band.
pub fn utility_knob(
    ui: &Ui,
    rect: Rect,
    id: Id,
    param: &FloatParam,
    setter: &ParamSetter,
    accent: Color32,
) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if response.is_pointer_button_down_on() || response.clicked() {
        response.request_focus();
    }
    keyboard_adjust(ui, &response, param, setter);
    let norm = pointer_input(ui, &response, param, setter);
    draw_knob(ui, rect, param, norm, accent, &response);
    if response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            rect.width() * 0.5 + 2.0,
            egui::Stroke::new(2.0, th::FOCUS),
        );
    }
}

/// Apply reset and drag, and return the position to draw.
fn pointer_input(ui: &Ui, response: &Response, param: &FloatParam, setter: &ParamSetter) -> f32 {
    let mut norm = param.range().normalize(param.value());

    if response.secondary_clicked() || response.double_clicked() {
        reset_to_default(setter, param);
        norm = param.range().normalize(param.value());
    }

    if response.dragged_by(PointerButton::Primary) {
        let next = drag_norm(ui, response, norm);
        set_normalized(setter, param, next);
        // Draw the anchored value immediately, even if the host round-trips the write.
        norm = next;
    }
    norm
}

fn draw_knob(
    ui: &Ui,
    rect: Rect,
    param: &FloatParam,
    norm: f32,
    accent: Color32,
    response: &Response,
) {
    let painter = ui.painter_at(rect.expand(8.0));
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.5;
    sprites::groove(&painter, center, radius);

    let angle_of = |t: f32| PI * 0.75 + t.clamp(0.0, 1.0) * PI * 1.5;
    // Cut-and-boost controls fill from their centre; the rest from the minimum.
    let origin = if param.preview_plain(0.0) == -param.preview_plain(1.0) {
        0.5
    } else {
        0.0
    };
    let (from, to) = (angle_of(origin), angle_of(norm));

    // The value arc is a lit strip in the groove: halo, colour, white-hot core.
    let arc_r = radius * sprites::ARC_RADIUS;
    let arc_w = radius * 0.11;
    if (to - from).abs() > 0.01 {
        for (width, color) in [
            (arc_w * 2.8, glow(accent, 0.16)),
            (arc_w * 1.8, glow(accent, 0.24)),
            (arc_w, accent),
            (arc_w * 0.35, glow(Color32::WHITE, 0.45)),
        ] {
            painter.add(arc(center, arc_r, from, to, width, color));
        }
    }
    let zero = center + arc_r * Vec2::angled(from);
    painter.circle_filled(zero, arc_w * 1.2, glow(accent, 0.22));
    painter.circle_filled(zero, arc_w * 0.6, accent);

    let lift = if response.is_pointer_button_down_on() {
        0.6
    } else if response.hovered() || response.dragged() {
        0.35
    } else {
        0.0
    };
    let cap_r = radius * 0.72;
    sprites::cap(&painter, center, cap_r, lift);

    // The pointer: a groove cut in the metal, with a lit lip and a colour inlay.
    let dir = Vec2::angled(to);
    let ends = [center + cap_r * 0.32 * dir, center + cap_r * 0.84 * dir];
    let width = (cap_r * 0.13).max(2.6);
    let lip = Vec2::new(0.6, 1.0);
    painter.line_segment(
        [ends[0] + lip, ends[1] + lip],
        egui::Stroke::new(width, glow(Color32::WHITE, 0.7)),
    );
    painter.line_segment(ends, egui::Stroke::new(width, th::INK));
    for end in ends {
        painter.circle_filled(end, width * 0.5, th::INK);
    }
    painter.circle_filled(ends[1], width * 0.34, accent);
}

// ── Interaction tests ────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Color32, Event, Id, Pos2, RawInput, Rect, Vec2};
    use nice_plug::context::gui::GuiContext;
    use nice_plug::prelude::{FloatParam, FloatRange};

    use super::super::test_support::{button_event, TestHost};
    use super::super::{set_normalized, KNOB_SIZE, KNOB_SPAN_PX};
    use super::{knob, utility_knob};

    /// The knob rect never moves: egui hit-tests the rects of the *previous* frame, so a
    /// rect that drifted between frames would break the simulated clicks.
    fn knob_rect() -> Rect {
        Rect::from_min_size(Pos2::new(74.0, 174.0), Vec2::splat(KNOB_SIZE))
    }

    /// Run one frame of a 400×400 window containing nothing but the knob under test.
    fn run_frame(
        ctx: &egui::Context,
        host: &GuiContext,
        param: &FloatParam,
        events: Vec<Event>,
        time: f64,
    ) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };

        // egui hands the caller font/atlas textures to upload; nothing to upload here, so
        // drop them explicitly (dropping a non-empty delta panics).
        let mut output = ctx.run_ui(input, |ui| {
            let setter = host.param_setter();
            knob(
                ui,
                knob_rect(),
                Id::new("test-knob"),
                param,
                &setter,
                Color32::WHITE,
            );
        });
        output.textures_delta.clear();
    }

    fn setup() -> (egui::Context, GuiContext, FloatParam) {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = FloatParam::new("Test", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 });

        // First frame registers the knob with egui's hit tester. Time starts well above
        // zero so the initial click isn't mistaken for the second half of a double-click.
        run_frame(&ctx, &host, &param, vec![], 10.0);
        set_normalized(&host.param_setter(), &param, 0.9);
        assert!(
            (param.value() - 0.9).abs() < 1e-4,
            "setup: move off default"
        );

        (ctx, host, param)
    }

    #[test]
    fn a_clicked_utility_knob_takes_arrow_keys_without_jumping() {
        let (ctx, host, param) = setup();
        let pos = knob_rect().center();
        let frame = |events: Vec<Event>, time: f64| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let setter = host.param_setter();
                let id = Id::new("utility");
                utility_knob(ui, knob_rect(), id, &param, &setter, Color32::WHITE);
            });
            output.textures_delta.clear();
        };

        frame(vec![], 20.0);
        frame(
            vec![
                Event::PointerMoved(pos),
                button_event(pos, egui::PointerButton::Primary, true),
            ],
            20.1,
        );
        frame(
            vec![button_event(pos, egui::PointerButton::Primary, false)],
            20.12,
        );
        assert!(
            (param.value() - 0.9).abs() < 1e-4,
            "a click must not move it"
        );

        frame(
            vec![Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            21.0,
        );
        assert!((param.value() - 0.91).abs() < 1e-3, "got {}", param.value());
    }

    #[test]
    fn right_click_resets_knob_to_default() {
        let (ctx, host, param) = setup();
        let center = knob_rect().center();

        // Press the right button over the knob …
        run_frame(
            &ctx,
            &host,
            &param,
            vec![
                Event::PointerMoved(center),
                button_event(center, egui::PointerButton::Secondary, true),
            ],
            10.016,
        );

        // … and release it without moving: egui reports the secondary click here.
        run_frame(
            &ctx,
            &host,
            &param,
            vec![button_event(center, egui::PointerButton::Secondary, false)],
            10.032,
        );

        assert!(
            (param.value() - 0.5).abs() < 1e-4,
            "right-click should reset the knob to its default, got {}",
            param.value()
        );
    }

    #[test]
    fn right_drag_does_not_move_the_knob() {
        let (ctx, host, param) = setup();
        let center = knob_rect().center();

        run_frame(
            &ctx,
            &host,
            &param,
            vec![
                Event::PointerMoved(center),
                button_event(center, egui::PointerButton::Secondary, true),
            ],
            10.016,
        );

        // Far more travel than egui's click/drag threshold.
        for (i, dy) in [-16.0_f32, -32.0].into_iter().enumerate() {
            run_frame(
                &ctx,
                &host,
                &param,
                vec![Event::PointerMoved(Pos2::new(center.x, center.y + dy))],
                10.032 + 0.016 * (i + 1) as f64,
            );
        }

        run_frame(
            &ctx,
            &host,
            &param,
            vec![button_event(center, egui::PointerButton::Secondary, false)],
            10.1,
        );

        assert!(
            (param.value() - 0.9).abs() < 1e-4,
            "the secondary button is reserved for resetting, got {}",
            param.value()
        );
    }

    #[test]
    fn primary_drag_still_changes_the_knob() {
        let (ctx, host, param) = setup();
        let center = knob_rect().center();

        // Press the primary button on the knob.
        run_frame(
            &ctx,
            &host,
            &param,
            vec![
                Event::PointerMoved(center),
                button_event(center, egui::PointerButton::Primary, true),
            ],
            10.016,
        );

        // 10 px of travel is past egui's 6 px click/drag threshold, so this frame starts
        // the drag. The travel spent crossing that threshold is discounted: no jump.
        run_frame(
            &ctx,
            &host,
            &param,
            vec![Event::PointerMoved(Pos2::new(center.x, center.y - 10.0))],
            10.032,
        );
        assert!(
            (param.value() - 0.9).abs() < 1e-4,
            "the drag should not jump when it engages, got {}",
            param.value()
        );

        // Another 10 px of travel moves the knob up by 10/KNOB_SPAN_PX of its range.
        run_frame(
            &ctx,
            &host,
            &param,
            vec![Event::PointerMoved(Pos2::new(center.x, center.y - 20.0))],
            10.048,
        );

        let expected = 0.9 + 10.0 / KNOB_SPAN_PX;
        assert!(
            (param.value() - expected).abs() < 1e-3,
            "expected {}, got {}",
            expected,
            param.value()
        );
    }

    #[test]
    fn double_click_resets_knob_to_default() {
        let (ctx, host, param) = setup();
        let center = knob_rect().center();

        // First press/release …
        run_frame(
            &ctx,
            &host,
            &param,
            vec![
                Event::PointerMoved(center),
                button_event(center, egui::PointerButton::Primary, true),
            ],
            10.016,
        );
        run_frame(
            &ctx,
            &host,
            &param,
            vec![button_event(center, egui::PointerButton::Primary, false)],
            10.032,
        );

        // … then the second one, well inside egui's double-click delay.
        run_frame(
            &ctx,
            &host,
            &param,
            vec![button_event(center, egui::PointerButton::Primary, true)],
            10.1,
        );
        run_frame(
            &ctx,
            &host,
            &param,
            vec![button_event(center, egui::PointerButton::Primary, false)],
            10.12,
        );

        assert!(
            (param.value() - 0.5).abs() < 1e-4,
            "double-click should reset the knob to its default, got {}",
            param.value()
        );
    }
}
