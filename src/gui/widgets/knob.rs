// src/gui/widgets/knob.rs
//
// Rotary knob and its arc helper.

use std::f32::consts::PI;

use egui::{Color32, Id, PointerButton, Rect, Sense, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::super::theme as th;
use super::{drag_norm, reset_to_default, set_normalized};

// ── Arc helper ────────────────────────────────────────────────────────────────

fn draw_arc(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    start: f32,
    end: f32,
    stroke: egui::Stroke,
) {
    let span = (end - start).abs();
    let steps = ((span * 32.0 / PI) as usize + 1).clamp(1, 64);
    let mut prev = center + radius * Vec2::new(start.cos(), start.sin());
    for i in 1..=steps {
        let a = start + (end - start) * (i as f32 / steps as f32);
        let p = center + radius * Vec2::new(a.cos(), a.sin());
        painter.line_segment([prev, p], stroke);
        prev = p;
    }
}

// ── Rotary knob ───────────────────────────────────────────────────────────────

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
    let mut norm = param.range().normalize(param.value());

    if response.secondary_clicked() || response.double_clicked() {
        reset_to_default(setter, param);
        norm = param.range().normalize(param.value());
    }

    if response.dragged_by(PointerButton::Primary) {
        let next = drag_norm(ui, &response, norm);
        set_normalized(setter, param, next);
        // Draw the anchored value immediately, even if the host round-trips the write.
        norm = next;
    }

    let hot = response.hovered() || response.dragged();
    draw_knob_body(
        ui,
        rect,
        norm,
        accent,
        hot,
        response.is_pointer_button_down_on(),
    );
}

fn draw_knob_body(ui: &Ui, rect: Rect, norm: f32, accent: Color32, hovered: bool, pressed: bool) {
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.5 - 2.0).max(6.0);

    let a_min = PI * 0.75;
    let a_max = PI * 2.25;
    let angle = a_min + norm.clamp(0.0, 1.0) * (a_max - a_min);

    // 1. Dark glass disc: one radial-gradient mesh, lighter in the middle and falling to
    //    chassis black at the rim. The fan is smooth at every GUI scale.
    let mut glass = egui::Mesh::default();
    glass.colored_vertex(center, th::KNOB_FACE_CENTER);
    for i in 0..=th::KNOB_GLASS_SEGMENTS {
        let a = i as f32 / th::KNOB_GLASS_SEGMENTS as f32 * std::f32::consts::TAU;
        glass.colored_vertex(
            center + radius * Vec2::new(a.cos(), a.sin()),
            th::KNOB_FACE_EDGE,
        );
    }
    for i in 0..th::KNOB_GLASS_SEGMENTS {
        glass.add_triangle(0, 1 + i, 2 + i);
    }
    painter.add(egui::Shape::mesh(glass));

    // 2. Rim. Hover / drag lights it in the band colour; a held press brightens it further.
    let rim = th::state_color(
        th::KNOB_RIM,
        accent.linear_multiply(0.55),
        accent.linear_multiply(0.8),
        hovered,
        pressed,
    );
    painter.circle_stroke(center, radius, egui::Stroke::new(1.0, rim));

    // 3. Fine tick ring. Every fifth tick is longer and brighter (0 / 25 / 50 / 75 / 100 %).
    let tick_outer = radius - th::KNOB_TICK_INSET;
    let tick_steps = th::KNOB_TICK_COUNT.max(2) - 1;
    for i in 0..th::KNOB_TICK_COUNT {
        let t = i as f32 / tick_steps as f32;
        let a = a_min + t * (a_max - a_min);
        let major = i % th::KNOB_TICK_MAJOR_EVERY == 0;
        let len = if major {
            th::KNOB_TICK_LEN_MAJOR
        } else {
            th::KNOB_TICK_LEN
        };
        let dir = Vec2::new(a.cos(), a.sin());
        painter.line_segment(
            [center + (tick_outer - len) * dir, center + tick_outer * dir],
            egui::Stroke::new(
                if major { 1.4 } else { 1.0 },
                if major {
                    th::KNOB_TICK_MAJOR
                } else {
                    th::KNOB_TICK
                },
            ),
        );
    }

    // 4. Value arc: unfilled track, three bloom layers (wide → tight), then the core.
    let arc_r = radius - th::KNOB_ARC_INSET;
    draw_arc(
        &painter,
        center,
        arc_r,
        a_min,
        a_max,
        egui::Stroke::new(th::KNOB_ARC_W, th::KNOB_TRACK),
    );

    if (angle - a_min).abs() > 0.01 {
        let gain = if pressed {
            th::KNOB_PRESSED_GAIN
        } else if hovered {
            th::KNOB_HOT_GAIN
        } else {
            1.0
        };
        for (alpha, step) in [
            (th::KNOB_ARC_GLOW_WIDE, th::KNOB_ARC_GLOW_STEP * 2.0),
            (th::KNOB_ARC_GLOW_MID, th::KNOB_ARC_GLOW_STEP),
            (th::KNOB_ARC_GLOW_TIGHT, 0.0),
        ] {
            draw_arc(
                &painter,
                center,
                arc_r,
                a_min,
                angle,
                egui::Stroke::new(
                    th::KNOB_ARC_W + step,
                    accent.linear_multiply((alpha * gain).min(1.0)),
                ),
            );
        }
        draw_arc(
            &painter,
            center,
            arc_r,
            a_min,
            angle,
            egui::Stroke::new(th::KNOB_ARC_W, accent),
        );
    }

    // 5. Glowing indicator line from the hub to just inside the arc.
    let dir = Vec2::new(angle.cos(), angle.sin());
    let start = center + radius * th::KNOB_INDICATOR_START * dir;
    let end_r = (arc_r - th::KNOB_INDICATOR_GAP).max(radius * 0.4);
    th::glow_stroke(
        &painter,
        &[start, center + end_r * dir],
        accent,
        th::KNOB_INDICATOR_W,
    );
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
    use super::knob;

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
