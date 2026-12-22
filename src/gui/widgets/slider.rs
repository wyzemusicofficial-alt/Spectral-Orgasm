// src/gui/widgets/slider.rs
//
// Horizontal slider rows, their configuration and the three-column stack layout.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::super::theme as th;
use super::badge::paint_badge_colored;
use super::{format_slider_value, reset_to_default, set_normalized, PILL_H};

// ── Horizontal slider ─────────────────────────────────────────────────────────

/// Row height used by every horizontal slider row.
pub const SLIDER_ROW_H: f32 = 22.0;

/// Configuration for a slider row.
pub struct SliderConfig<'a> {
    pub label: &'a str,
    pub label_w: f32,
    pub param: &'a FloatParam,
    pub track_w: f32,
    pub badge_w: f32,
    /// True for the Input/Output gain sliders, whose range minimum is true silence and
    /// displays as `-inf`.
    pub gain_db: bool,
    /// False dims the row and ignores pointer input (dependent controls while their
    /// master toggle is off).
    pub enabled: bool,
}

/// Slider row laid out inside `row`: `[label][track][badge]`.
///
/// Clicking the track jumps to that position and dragging follows the pointer, which is
/// the convention users expect from plugin sliders.
pub fn slider(
    ui: &Ui,
    row: Rect,
    id: Id,
    config: &SliderConfig<'_>,
    setter: &ParamSetter,
    accent: Color32,
) {
    let painter = ui.painter_at(row);
    let cy = row.center().y;

    let label_right = row.left() + config.label_w;
    th::paint_text(
        ui,
        &painter,
        Pos2::new(row.left(), cy),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new(config.label)
            .size(th::FONT_LABEL)
            .color(if config.enabled {
                th::TEXT_MUTED
            } else {
                th::TEXT_DIM
            }),
    );

    let track = Rect::from_min_max(
        Pos2::new(label_right + 8.0, cy - 9.0),
        Pos2::new(label_right + 8.0 + config.track_w, cy + 9.0),
    );
    let badge = Rect::from_min_max(
        Pos2::new(row.right() - config.badge_w, cy - PILL_H * 0.5),
        Pos2::new(row.right(), cy + PILL_H * 0.5),
    );

    let response = ui.interact(
        track,
        id,
        if config.enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );

    // Take keyboard focus on pointer press so arrows/Home/End work immediately after a
    // click or drag, not only after Tab. egui 0.36 does not focus custom widgets on click.
    if config.enabled && (response.is_pointer_button_down_on() || response.clicked()) {
        response.request_focus();
    }

    if config.enabled {
        if response.double_clicked() {
            reset_to_default(setter, config.param);
        } else if response.clicked() || response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                set_normalized(setter, config.param, t);
            }
        }
    }

    // Keyboard adjustment when focused (Tab reaches the slider through `Sense::FOCUSABLE`).
    // Arrows step 1 % (Shift: 10 %); Home/End jump to the range ends.
    if config.enabled && response.has_focus() {
        // Claim the arrow keys so egui's directional focus navigation does not move focus
        // to a neighbouring control while the user is adjusting this slider.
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
        let current = config.param.range().normalize(config.param.value());
        let step = if ui.input(|i| i.modifiers.shift) {
            0.1
        } else {
            0.01
        };
        let target = ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                Some((current + step).clamp(0.0, 1.0))
            } else if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                Some((current - step).clamp(0.0, 1.0))
            } else if i.key_pressed(egui::Key::Home) {
                Some(0.0)
            } else if i.key_pressed(egui::Key::End) {
                Some(1.0)
            } else {
                None
            }
        });
        if let Some(t) = target {
            set_normalized(setter, config.param, t);
        }
    }

    let norm = config.param.range().normalize(config.param.value());

    // Visible focus outline for keyboard users.
    if config.enabled && response.has_focus() {
        painter.rect_stroke(
            track.expand(3.0),
            CornerRadius::same(th::HUD_RADIUS),
            egui::Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );
    }

    let pressed = config.enabled && response.is_pointer_button_down_on();

    // Track bed.
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 2.5),
            Pos2::new(track.right(), cy + 2.5),
        ),
        CornerRadius::same(th::HUD_RADIUS),
        if config.enabled {
            th::SLIDER_TRACK
        } else {
            th::BG_INSET
        },
    );

    let live_accent = if config.enabled { accent } else { th::TEXT_DIM };
    let handle_x = track.left() + norm * track.width();

    // Soft glow behind the active portion, then the active fill itself.
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 4.0),
            Pos2::new(handle_x, cy + 4.0),
        ),
        4.0,
        live_accent.linear_multiply(if pressed { 0.12 } else { 0.08 }),
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 2.5),
            Pos2::new(handle_x, cy + 2.5),
        ),
        CornerRadius::same(th::HUD_RADIUS),
        live_accent.linear_multiply(if pressed { 0.75 } else { 0.55 }),
    );

    // Handle.
    let handle = Pos2::new(handle_x, cy);
    let hot = config.enabled && (response.hovered() || response.dragged());
    painter.circle_filled(
        handle,
        7.0,
        th::state_color(
            live_accent.linear_multiply(0.1),
            live_accent.linear_multiply(0.25),
            live_accent.linear_multiply(0.36),
            hot,
            pressed,
        ),
    );
    painter.circle_filled(
        handle,
        5.0,
        if !config.enabled {
            th::TEXT_DIM
        } else if hot {
            th::SLIDER_HANDLE_HOT
        } else {
            th::SLIDER_HANDLE
        },
    );
    painter.circle_filled(
        handle,
        2.0,
        if config.enabled {
            th::SLIDER_HANDLE_CORE
        } else {
            th::BG_INSET
        },
    );

    paint_badge_colored(
        ui,
        badge,
        &format_slider_value(config.param, config.gain_db),
        if config.enabled {
            th::NEON_BORDER
        } else {
            th::BORDER_DIVIDER
        },
        if config.enabled {
            th::TEXT_PRIMARY
        } else {
            th::TEXT_DIM
        },
    );
}

// ── Column layout ─────────────────────────────────────────────────────────────

/// Pitch between stacked slider rows inside a column.
pub const ROW_PITCH: f32 = 26.0;
/// Height reserved for a column heading.
pub const HEADING_H: f32 = 18.0;
/// Gutter left between columns, where the divider line is drawn.
pub const COLUMN_GAP: f32 = 26.0;

/// One slider row: label and badge widths are fixed so columns stay aligned; the track
/// fills whatever width is left over.
pub struct Row<'a> {
    pub label: &'a str,
    pub label_w: f32,
    pub param: &'a FloatParam,
    pub badge_w: f32,
    pub gain_db: bool,
}

/// Reserve a full-width strip and split it into three equal column rects, drawing a
/// divider line in each gutter.
pub fn three_columns(ui: &mut Ui, height: f32) -> [Rect; 3] {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    let col_w = (width - COLUMN_GAP * 2.0) / 3.0;
    let columns = [
        Rect::from_min_size(Pos2::new(rect.left(), rect.top()), Vec2::new(col_w, height)),
        Rect::from_min_size(
            Pos2::new(rect.left() + col_w + COLUMN_GAP, rect.top()),
            Vec2::new(col_w, height),
        ),
        Rect::from_min_size(
            Pos2::new(rect.left() + (col_w + COLUMN_GAP) * 2.0, rect.top()),
            Vec2::new(col_w, height),
        ),
    ];

    let painter = ui.painter_at(rect);
    for i in 1..3 {
        let x = rect.left() + i as f32 * (col_w + COLUMN_GAP) - COLUMN_GAP * 0.5;
        painter.line_segment(
            [
                Pos2::new(x, rect.top() + 2.0),
                Pos2::new(x, rect.bottom() - 2.0),
            ],
            egui::Stroke::new(1.0, th::BORDER_DIVIDER),
        );
    }

    columns
}

/// Paint a column heading plus a stack of slider rows into `col`.
pub fn slider_column(
    ui: &Ui,
    col: Rect,
    salt: Id,
    heading: Option<egui::RichText>,
    rows: &[Row<'_>],
    setter: &ParamSetter,
    accent: Color32,
) {
    let painter = ui.painter_at(col);
    let mut y = col.top();

    if let Some(text) = heading {
        th::paint_text(
            ui,
            &painter,
            Pos2::new(col.left(), y + 7.0),
            egui::Align2::LEFT_CENTER,
            text,
        );
        y += HEADING_H;
    }

    for (i, row) in rows.iter().enumerate() {
        let rect = Rect::from_min_size(
            Pos2::new(col.left(), y + i as f32 * ROW_PITCH),
            Vec2::new(col.width(), SLIDER_ROW_H),
        );
        // The track claims everything the label and badge leave unused.
        let track_w = (col.width() - row.label_w - row.badge_w - 16.0).max(40.0);
        let config = SliderConfig {
            label: row.label,
            label_w: row.label_w,
            param: row.param,
            track_w,
            badge_w: row.badge_w,
            gain_db: row.gain_db,
            enabled: true,
        };
        slider(ui, rect, salt.with(i), &config, setter, accent);
    }
}

// ── Slider interaction tests ──────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Color32, Event, Id, Pos2, RawInput, Rect, Vec2};
    use nice_plug::context::gui::GuiContext;
    use nice_plug::prelude::{FloatParam, FloatRange};

    use super::super::test_support::{button_event, TestHost};
    use super::super::{format_slider_value, set_normalized};
    use super::{slider, SliderConfig};
    use crate::params::GAIN_MIN_DB;

    const SLIDER_LABEL_W: f32 = 56.0;
    const SLIDER_TRACK_W: f32 = 200.0;
    const SLIDER_BADGE_W: f32 = 62.0;

    fn slider_row_rect() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(360.0, 22.0))
    }

    fn slider_track_x(norm: f32) -> f32 {
        let row = slider_row_rect();
        row.left() + SLIDER_LABEL_W + 8.0 + norm * SLIDER_TRACK_W
    }

    /// Run one frame of a window containing only the slider under test.
    fn run_slider_frame_with(
        ctx: &egui::Context,
        host: &GuiContext,
        param: &FloatParam,
        gain_db: bool,
        enabled: bool,
        events: Vec<Event>,
        time: f64,
    ) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let setter = host.param_setter();
            let config = SliderConfig {
                label: "Test",
                label_w: SLIDER_LABEL_W,
                param,
                track_w: SLIDER_TRACK_W,
                badge_w: SLIDER_BADGE_W,
                gain_db,
                enabled,
            };
            slider(
                ui,
                slider_row_rect(),
                Id::new("test-slider"),
                &config,
                &setter,
                Color32::WHITE,
            );
        });
        output.textures_delta.clear();
    }

    fn run_slider_frame(
        ctx: &egui::Context,
        host: &GuiContext,
        param: &FloatParam,
        gain_db: bool,
        events: Vec<Event>,
        time: f64,
    ) {
        run_slider_frame_with(ctx, host, param, gain_db, true, events, time);
    }

    fn setup_slider() -> (egui::Context, GuiContext, FloatParam) {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = FloatParam::new("Test", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 });

        // First frame registers the slider rect with egui's hit tester.
        run_slider_frame(&ctx, &host, &param, false, vec![], 10.0);
        set_normalized(&host.param_setter(), &param, 0.9);
        assert!(
            (param.value() - 0.9).abs() < 1e-4,
            "setup: move off default"
        );

        (ctx, host, param)
    }

    fn slider_click(
        ctx: &egui::Context,
        host: &GuiContext,
        param: &FloatParam,
        pos: Pos2,
        press_time: f64,
    ) {
        run_slider_frame(
            ctx,
            host,
            param,
            false,
            vec![
                Event::PointerMoved(pos),
                button_event(pos, egui::PointerButton::Primary, true),
            ],
            press_time,
        );
        run_slider_frame(
            ctx,
            host,
            param,
            false,
            vec![button_event(pos, egui::PointerButton::Primary, false)],
            press_time + 0.016,
        );
    }

    #[test]
    fn slider_click_jumps_to_pointer_position() {
        let (ctx, host, param) = setup_slider();
        let pos = Pos2::new(slider_track_x(0.25), slider_row_rect().center().y);

        slider_click(&ctx, &host, &param, pos, 10.016);

        assert!(
            (param.value() - 0.25).abs() < 1e-3,
            "click on the track should jump to the clicked position, got {}",
            param.value()
        );
    }

    #[test]
    fn slider_drag_follows_pointer() {
        let (ctx, host, param) = setup_slider();
        let cy = slider_row_rect().center().y;
        let start = Pos2::new(slider_track_x(0.25), cy);
        let end = Pos2::new(slider_track_x(0.75), cy);

        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![
                Event::PointerMoved(start),
                button_event(start, egui::PointerButton::Primary, true),
            ],
            10.016,
        );
        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![Event::PointerMoved(end)],
            10.032,
        );
        assert!(
            (param.value() - 0.75).abs() < 1e-3,
            "dragging should follow the pointer, got {}",
            param.value()
        );

        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![button_event(end, egui::PointerButton::Primary, false)],
            10.048,
        );
        assert!(
            (param.value() - 0.75).abs() < 1e-3,
            "releasing a drag should not jump, got {}",
            param.value()
        );
    }

    #[test]
    fn slider_double_click_resets_to_default() {
        let (ctx, host, param) = setup_slider();
        let pos = Pos2::new(slider_track_x(0.25), slider_row_rect().center().y);

        // First click jumps to the pointer (0.25), then a quick second click resets.
        slider_click(&ctx, &host, &param, pos, 10.016);
        slider_click(&ctx, &host, &param, pos, 10.1);

        assert!(
            (param.value() - 0.5).abs() < 1e-4,
            "double-click should reset the slider to its default, got {}",
            param.value()
        );
    }

    fn key_event(key: egui::Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn slider_keyboard_adjusts_when_focused() {
        let (ctx, host, param) = setup_slider();
        ctx.memory_mut(|m| m.request_focus(Id::new("test-slider")));

        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![key_event(egui::Key::ArrowRight)],
            10.1,
        );
        assert!(
            (param.value() - 0.91).abs() < 1e-3,
            "ArrowRight should raise by 1 %, got {}",
            param.value()
        );
        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![key_event(egui::Key::ArrowLeft)],
            10.2,
        );
        assert!(
            (param.value() - 0.9).abs() < 1e-3,
            "ArrowLeft should lower by 1 %, got {}",
            param.value()
        );
        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![key_event(egui::Key::Home)],
            10.3,
        );
        assert_eq!(param.value(), 0.0);
    }

    #[test]
    fn slider_click_focuses_and_arrow_keys_adjust() {
        let (ctx, host, param) = setup_slider();
        let pos = Pos2::new(slider_track_x(0.25), slider_row_rect().center().y);

        slider_click(&ctx, &host, &param, pos, 10.016);

        assert!(
            ctx.memory(|m| m.has_focus(Id::new("test-slider"))),
            "clicking the slider should give it keyboard focus"
        );
        assert!(
            (param.value() - 0.25).abs() < 1e-3,
            "click should still jump to pointer, got {}",
            param.value()
        );

        run_slider_frame(
            &ctx,
            &host,
            &param,
            false,
            vec![key_event(egui::Key::ArrowRight)],
            10.2,
        );
        assert!(
            (param.value() - 0.26).abs() < 1e-3,
            "ArrowRight after click should raise by 1 %, got {}",
            param.value()
        );
    }

    #[test]
    fn slider_arrows_keep_focus_among_neighbors() {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let a = FloatParam::new("A", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 });
        let b = FloatParam::new("B", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 });
        let id_a = Id::new("slider-a");
        let id_b = Id::new("slider-b");
        let row_a = Rect::from_min_size(Pos2::new(10.0, 100.0), Vec2::new(360.0, 22.0));
        let row_b = Rect::from_min_size(Pos2::new(400.0, 100.0), Vec2::new(360.0, 22.0));

        let frame = |events: Vec<Event>, time: f64| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let setter = host.param_setter();
                for (row, id, param) in [(row_a, id_a, &a), (row_b, id_b, &b)] {
                    let config = SliderConfig {
                        label: "Test",
                        label_w: SLIDER_LABEL_W,
                        param,
                        track_w: SLIDER_TRACK_W,
                        badge_w: SLIDER_BADGE_W,
                        gain_db: false,
                        enabled: true,
                    };
                    slider(ui, row, id, &config, &setter, Color32::WHITE);
                }
            });
            out.textures_delta.clear();
        };

        frame(vec![], 10.0);
        ctx.memory_mut(|m| m.request_focus(id_a));
        // Register the focus lock filter while the slider is focused.
        frame(vec![], 10.1);
        frame(vec![key_event(egui::Key::ArrowRight)], 10.2);

        assert!(
            (a.value() - 0.51).abs() < 1e-3,
            "focused slider should adjust by 1 %, got {}",
            a.value()
        );
        assert!(
            ctx.memory(|m| m.has_focus(id_a)),
            "arrow keys must not move focus to the neighbouring slider"
        );
        assert!(
            (b.value() - 0.5).abs() < 1e-4,
            "neighbouring slider must not change"
        );
    }

    #[test]
    fn slider_disabled_ignores_pointer() {
        let ctx = egui::Context::default();
        let host = GuiContext::new(Arc::new(TestHost));
        let param = FloatParam::new("Test", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 });
        let cy = slider_row_rect().center().y;
        let pos = Pos2::new(slider_track_x(0.25), cy);

        // Register the disabled slider, then try a full press/release on the track.
        run_slider_frame_with(&ctx, &host, &param, false, false, vec![], 10.0);
        run_slider_frame_with(
            &ctx,
            &host,
            &param,
            false,
            false,
            vec![
                Event::PointerMoved(pos),
                button_event(pos, egui::PointerButton::Primary, true),
            ],
            10.016,
        );
        run_slider_frame_with(
            &ctx,
            &host,
            &param,
            false,
            false,
            vec![button_event(pos, egui::PointerButton::Primary, false)],
            10.032,
        );
        assert_eq!(
            param.value(),
            0.5,
            "disabled slider must not respond to clicks"
        );
    }

    #[test]
    fn slider_gain_badge_uses_inf_at_minimum() {
        let host = GuiContext::new(Arc::new(TestHost));
        let param = FloatParam::new(
            "Gain",
            0.0,
            FloatRange::Linear {
                min: GAIN_MIN_DB,
                max: 24.0,
            },
        );

        assert_eq!(format_slider_value(&param, true), "0.00");
        set_normalized(&host.param_setter(), &param, 0.0);
        assert!(param.value() == GAIN_MIN_DB);
        assert_eq!(format_slider_value(&param, true), "-inf");
        assert_eq!(format_slider_value(&param, false), "-24.00");
    }
}
