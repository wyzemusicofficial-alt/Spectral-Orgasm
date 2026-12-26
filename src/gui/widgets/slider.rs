// src/gui/widgets/slider.rs
//
// Horizontal slider rows, their configuration and the column layout.

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::FloatParam;

use super::super::skin::{self, glow};
use super::super::{sprites, theme as th};
use super::badge::readout;
use super::{
    format_slider_value, keyboard_adjust, reset_to_default, set_normalized, value_box, ValueBox,
    PILL_H,
};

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
        th::text(
            config.label,
            th::FONT_LABEL,
            if config.enabled {
                th::TEXT_SOFT
            } else {
                th::TEXT_OFF
            },
        ),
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
    if config.enabled {
        keyboard_adjust(ui, &response, config.param, setter);
    }

    let norm = config.param.range().normalize(config.param.value());

    // Visible focus outline for keyboard users.
    if config.enabled && response.has_focus() {
        skin::focus_ring(&painter, track.shrink2(Vec2::new(0.0, 2.0)));
    }

    let handle = Pos2::new(track.left() + norm * track.width(), cy);
    let bed = Rect::from_x_y_ranges(track.x_range(), cy - 3.5..=cy + 3.5);
    skin::slot(&painter, bed);
    let filled = bed.shrink(1.0).with_max_x(handle.x);
    let fill = if config.enabled { accent } else { th::TEXT_OFF };
    if config.enabled {
        painter.rect_filled(
            filled.expand(2.0),
            CornerRadius::same(5),
            glow(accent, 0.22),
        );
    }
    painter.rect_filled(filled, CornerRadius::same(3), fill);
    painter.hline(
        filled.x_range(),
        filled.top() + 1.0,
        egui::Stroke::new(1.0, glow(Color32::WHITE, 0.55)),
    );

    if config.enabled {
        let lift = if response.is_pointer_button_down_on() {
            0.6
        } else if response.hovered() || response.dragged() {
            0.35
        } else {
            0.0
        };
        sprites::bead(&painter, handle, 8.0, lift);
    } else {
        painter.circle_filled(handle, 6.0, th::TEXT_OFF);
    }

    let (edge, color) = if config.enabled {
        (th::ICE.gamma_multiply(0.4), th::TEXT)
    } else {
        (th::GRID_STRONG.gamma_multiply(0.6), th::TEXT_OFF)
    };
    let value = format_slider_value(config.param, config.gain_db);
    let value_config = ValueBox {
        param: config.param,
        setter,
        // Not `Sense::click()`: a focusable badge would catch the slider's arrow keys.
        sense: Sense::CLICK,
        enabled: config.enabled,
        reset_on_double_click: false,
        font_size: th::FONT_LABEL,
        limits: None,
    };
    if value_box(ui, badge, id.with("value"), &value, &value_config).is_some() {
        readout(ui, badge, &value, edge, color);
    }
}
// ── Column layout ─────────────────────────────────────────────────────────────

/// Pitch between stacked slider rows inside a column.
pub const ROW_PITCH: f32 = 24.0;
/// Height reserved for a column heading.
pub const HEADING_H: f32 = 18.0;
/// Gutter left between columns, where the divider line is drawn.
const COLUMN_GAP: f32 = 26.0;

/// One slider row: label and badge widths are fixed so columns stay aligned; the track
/// fills whatever width is left over.
pub struct Row<'a> {
    pub label: &'a str,
    pub label_w: f32,
    pub param: &'a FloatParam,
    pub badge_w: f32,
    pub gain_db: bool,
}

/// Split `rect` into `N` equal columns, drawing a divider line in each gutter.
pub fn split_columns<const N: usize>(painter: &egui::Painter, rect: Rect) -> [Rect; N] {
    let col_w = (rect.width() - COLUMN_GAP * (N - 1) as f32) / N as f32;
    std::array::from_fn(|i| {
        let left = rect.left() + i as f32 * (col_w + COLUMN_GAP);
        if i > 0 {
            painter.vline(
                left - COLUMN_GAP * 0.5,
                rect.top() + 2.0..=rect.bottom() - 2.0,
                egui::Stroke::new(1.0, th::GRID_STRONG),
            );
        }
        Rect::from_min_size(Pos2::new(left, rect.top()), Vec2::new(col_w, rect.height()))
    })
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
    use crate::gui::theme::test_context;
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
        let ctx = test_context();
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
        let ctx = test_context();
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
        let ctx = test_context();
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
