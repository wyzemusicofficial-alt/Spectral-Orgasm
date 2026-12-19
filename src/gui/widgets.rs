// src/gui/widgets.rs
//
// Reusable control primitives: rotary knobs, horizontal sliders, value readouts, toggle
// buttons, accordion headers and the band card.
//
// Every widget draws into an explicitly allocated `Rect` instead of letting auto-layout
// decide widths. That keeps columns aligned and stops long labels from pushing cards
// off-screen, which is what broke the previous layout.

use std::f32::consts::PI;

use egui::{Color32, CornerRadius, Id, PointerButton, Pos2, Rect, Response, Sense, Ui, Vec2};

use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{BoolParam, FloatParam, Param};

use super::theme as th;
use crate::params::format_gain_db;

// ── Metrics ───────────────────────────────────────────────────────────────────

pub const KNOB_SIZE: f32 = 76.0;
const KNOB_PILL_W: f32 = 72.0;
const PILL_H: f32 = 18.0;

/// Pixels of vertical travel required for a knob to sweep its full range.
const KNOB_SPAN_PX: f32 = 170.0;

/// Row height used by every horizontal slider row.
pub const SLIDER_ROW_H: f32 = 22.0;

/// Height of an accordion disclosure row.
pub const HEADER_H: f32 = 30.0;

// ── Parameter write helpers ───────────────────────────────────────────────────

#[inline]
fn set_normalized(setter: &ParamSetter, param: &FloatParam, norm: f32) {
    setter.begin_set_parameter(param);
    setter.set_parameter_normalized(param, norm.clamp(0.0, 1.0));
    setter.end_set_parameter(param);
}

#[inline]
fn reset_to_default(setter: &ParamSetter, param: &FloatParam) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, param.default_plain_value());
    setter.end_set_parameter(param);
}

/// Format a FloatParam value for display with 2 decimal places.
fn format_param_value(param: &FloatParam) -> String {
    format!("{:.2}", param.value())
}

/// Slider value readout. Gain sliders share the host formatter's true-mute rule, so the
/// bottom of Input/Output reads `-inf` instead of `-24.00`.
fn format_slider_value(param: &FloatParam, gain_db: bool) -> String {
    if gain_db {
        format_gain_db(param.value(), 2)
    } else {
        format_param_value(param)
    }
}

// ── Frame-rate independent dragging ──────────────────────────────────────────

#[derive(Clone, Copy)]
struct DragStart {
    norm: f32,
    /// Pointer travel already spent when egui decided this gesture was a drag rather
    /// than a click.
    spent: Vec2,
}

/// Value shown while dragging a knob.
///
/// The drag is anchored to wherever it *started* and offset by total pointer travel, so a
/// knob sweeps the same distance at 60 Hz and at 144 Hz. Using the per-frame
/// `drag_delta()` instead makes controls feel much faster on high-refresh monitors.
/// Holding Shift quarters the sensitivity for fine adjustments.
fn drag_norm(ui: &Ui, response: &Response, current: f32) -> f32 {
    if response.drag_started() {
        let spent = response.total_drag_delta().unwrap_or(Vec2::ZERO);
        ui.data_mut(|d| {
            d.insert_temp(
                response.id,
                DragStart {
                    norm: current,
                    spent,
                },
            )
        });
    }

    if !response.dragged() {
        return current;
    }

    let (start_norm, start_spent) = ui
        .data(|d| d.get_temp::<DragStart>(response.id))
        .map(|s| (s.norm, s.spent))
        .unwrap_or((current, Vec2::ZERO));

    // Controls that also sense clicks only commit to "this is a drag" once the pointer
    // has moved a few pixels, so the travel already spent reaching that threshold is
    // subtracted. Without it the knob would jump the moment the drag engages.
    let Some(total) = response.total_drag_delta() else {
        return current;
    };
    let travel_px = -(total - start_spent).y;

    let fine = ui.input(|i| i.modifiers.shift);
    let span = if fine {
        KNOB_SPAN_PX * 4.0
    } else {
        KNOB_SPAN_PX
    };

    (start_norm + travel_px / span).clamp(0.0, 1.0)
}

// ── Arc helper ────────────────────────────────────────────────────────────────

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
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

    draw_knob_body(
        ui,
        rect,
        norm,
        accent,
        response.hovered() || response.dragged(),
    );
}

fn draw_knob_body(ui: &Ui, rect: Rect, norm: f32, accent: Color32, hovered: bool) {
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

    // 2. Rim. Hover / drag lights it in the band colour instead of adding a second box.
    painter.circle_stroke(
        center,
        radius,
        egui::Stroke::new(
            1.0,
            if hovered {
                accent.linear_multiply(0.55)
            } else {
                th::KNOB_RIM
            },
        ),
    );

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
        let gain = if hovered { th::KNOB_HOT_GAIN } else { 1.0 };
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

// ── Value readouts ────────────────────────────────────────────────────────────

/// Paint a recessed value badge with no interaction of its own.
pub fn paint_badge(ui: &Ui, rect: Rect, text: &str, border: Color32) {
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
            .color(th::TEXT_PRIMARY),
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

    let border = if response.hovered() || response.dragged() {
        accent.linear_multiply(0.55)
    } else {
        accent.linear_multiply(0.25)
    };
    paint_badge(ui, rect, text, border);
}

// ── Horizontal slider ─────────────────────────────────────────────────────────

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
            .color(th::TEXT_MUTED),
    );

    let track = Rect::from_min_max(
        Pos2::new(label_right + 8.0, cy - 9.0),
        Pos2::new(label_right + 8.0 + config.track_w, cy + 9.0),
    );
    let badge = Rect::from_min_max(
        Pos2::new(row.right() - config.badge_w, cy - PILL_H * 0.5),
        Pos2::new(row.right(), cy + PILL_H * 0.5),
    );

    let response = ui.interact(track, id, Sense::click_and_drag());

    if response.double_clicked() {
        reset_to_default(setter, config.param);
    } else if response.clicked() || response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            set_normalized(setter, config.param, t);
        }
    }

    let norm = config.param.range().normalize(config.param.value());

    // Track bed.
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 2.5),
            Pos2::new(track.right(), cy + 2.5),
        ),
        CornerRadius::same(th::HUD_RADIUS),
        th::SLIDER_TRACK,
    );

    let handle_x = track.left() + norm * track.width();

    // Soft glow behind the active portion, then the active fill itself.
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 4.0),
            Pos2::new(handle_x, cy + 4.0),
        ),
        4.0,
        accent.linear_multiply(0.08),
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(track.left(), cy - 2.5),
            Pos2::new(handle_x, cy + 2.5),
        ),
        CornerRadius::same(th::HUD_RADIUS),
        accent.linear_multiply(0.55),
    );

    // Handle.
    let handle = Pos2::new(handle_x, cy);
    let hot = response.hovered() || response.dragged();
    painter.circle_filled(
        handle,
        7.0,
        accent.linear_multiply(if hot { 0.25 } else { 0.1 }),
    );
    painter.circle_filled(
        handle,
        5.0,
        if hot {
            th::SLIDER_HANDLE_HOT
        } else {
            th::SLIDER_HANDLE
        },
    );
    painter.circle_filled(handle, 2.0, th::SLIDER_HANDLE_CORE);

    paint_badge(
        ui,
        badge,
        &format_slider_value(config.param, config.gain_db),
        th::NEON_BORDER,
    );
}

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
    let bg = if active {
        accent.linear_multiply(if hot { 0.30 } else { 0.22 })
    } else if hot {
        th::BG_INSET_HOT
    } else {
        th::TOGGLE_OFF
    };
    let border = if active { accent } else { th::NEON_BORDER };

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
            .color(if active { accent } else { th::TEXT_MUTED }),
    );

    response.on_hover_text(tooltip);
}

/// Rectangular on/off toggle, painted directly so it lines up with the slider columns.
pub fn toggle_in(
    ui: &Ui,
    rect: Rect,
    id: Id,
    label: &str,
    param: &BoolParam,
    setter: &ParamSetter,
    accent: Color32,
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

    let bg = if active {
        accent.linear_multiply(if hot { 0.26 } else { 0.18 })
    } else if hot {
        th::BG_INSET_HOT
    } else {
        th::TOGGLE_OFF
    };
    let border = if active {
        accent.linear_multiply(if hot { 0.75 } else { 0.5 })
    } else {
        th::NEON_BORDER
    };
    let text_col = if active { accent } else { th::TEXT_MUTED };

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
        };
        slider(ui, rect, salt.with(i), &config, setter, accent);
    }
}

// ── Accordion header ──────────────────────────────────────────────────────────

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

    let fill = if response.hovered() {
        th::BG_HEADER_HOT
    } else {
        th::BG_HEADER
    };
    painter.rect_filled(rect, rounding, fill);
    th::hud_surface_with_radius(&painter, rect, rounding, th::NEON_BORDER, accent);
    if !open {
        th::corner_brackets(&painter, rect, accent.linear_multiply(0.35));
    }

    let cy = rect.center().y;
    let text_color = if open { accent } else { th::TEXT_MUTED };
    th::chevron(
        &painter,
        Pos2::new(rect.left() + 15.0, cy),
        5.0,
        open,
        if open { accent } else { th::TEXT_DIM },
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left() + 30.0, cy),
        egui::Align2::LEFT_CENTER,
        th::caps(title, th::FONT_HEADING).strong().color(text_color),
    );

    rect
}

// ── Band card ─────────────────────────────────────────────────────────────────

/// Height of a band card: header (name, crossover range, rule) plus one row of knobs.
pub const BAND_CARD_H: f32 = 168.0;

/// Three knobs side by side under a colored band header.
///
/// `subtitle` is the band's crossover range and updates live as the user drags the
/// crossover handles in the analyzer above.
#[allow(clippy::too_many_arguments)]
pub fn band_card(
    ui: &Ui,
    rect: Rect,
    id: Id,
    theme: &th::BandTheme,
    subtitle: &str,
    solo: &BoolParam,
    bypass: &BoolParam,
    setter: &ParamSetter,
    knobs: [(&str, &FloatParam); 3],
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), theme.card_bg);
    th::hud_surface(
        &painter,
        rect,
        theme.card_border,
        theme.accent,
        theme.accent.linear_multiply(0.55),
    );

    let cx = rect.center().x;

    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 13.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(theme.name)
            .size(th::FONT_BAND)
            .extra_letter_spacing(0.8)
            .strong()
            .color(th::TEXT_PRIMARY),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 27.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(subtitle)
            .size(th::FONT_SMALL)
            .color(th::TEXT_DIM),
    );
    painter.rect_filled(
        Rect::from_center_size(
            Pos2::new(cx, rect.top() + 37.0),
            Vec2::new(rect.width() * 0.34, 1.0),
        ),
        0.0,
        theme.accent.linear_multiply(0.25),
    );

    // Compact audition chips in the top-right corner: S = solo, B = bypass.
    let chip_w = 18.0;
    let chip_h = 15.0;
    let chip_gap = 3.0;
    let chip_y = rect.top() + 6.0;
    let bypass_rect = Rect::from_min_size(
        Pos2::new(rect.right() - th::MARGIN as f32 - chip_w, chip_y),
        Vec2::new(chip_w, chip_h),
    );
    let solo_rect = Rect::from_min_size(
        Pos2::new(bypass_rect.left() - chip_gap - chip_w, chip_y),
        Vec2::new(chip_w, chip_h),
    );
    mini_toggle(
        ui,
        solo_rect,
        id.with("solo"),
        "S",
        solo,
        setter,
        theme.accent,
        "Solo this band (non-exclusive)",
    );
    mini_toggle(
        ui,
        bypass_rect,
        id.with("bypass"),
        "B",
        bypass,
        setter,
        theme.accent,
        "Bypass shaping: hear this band raw at unity gain",
    );

    // Knob columns.
    let margin = th::MARGIN as f32;
    let col_w = (rect.width() - margin * 2.0) / 3.0;
    let knobs_top = rect.top() + 46.0;

    for (i, (label, param)) in knobs.iter().enumerate() {
        let col_cx = rect.left() + margin + col_w * (i as f32 + 0.5);

        th::paint_text(
            ui,
            &painter,
            Pos2::new(col_cx, knobs_top + 5.0),
            egui::Align2::CENTER_CENTER,
            egui::RichText::new(*label)
                .size(th::FONT_LABEL)
                .color(th::TEXT_MUTED),
        );

        let knob_rect = Rect::from_center_size(
            Pos2::new(col_cx, knobs_top + 14.0 + KNOB_SIZE * 0.5),
            Vec2::splat(KNOB_SIZE),
        );
        knob(
            ui,
            knob_rect,
            id.with(("knob", i)),
            param,
            setter,
            theme.accent,
        );

        let pill_rect = Rect::from_center_size(
            Pos2::new(col_cx, knob_rect.bottom() + 7.0 + PILL_H * 0.5),
            Vec2::new(KNOB_PILL_W.min(col_w - 6.0), PILL_H),
        );
        value_pill(
            ui,
            pill_rect,
            id.with(("pill", i)),
            &format_param_value(param),
            param,
            setter,
            theme.accent,
        );
    }
}

// ── Interaction tests ────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use egui::{Color32, Event, Id, Modifiers, Pos2, RawInput, Rect, Vec2};
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use nice_plug::context::PluginApi;
    use nice_plug::params::internals::ParamPtr;
    use nice_plug::plugin::PluginState;
    use nice_plug::prelude::{FloatParam, FloatRange};

    use super::{
        format_slider_value, knob, set_normalized, slider, SliderConfig, KNOB_SIZE, KNOB_SPAN_PX,
    };
    use crate::params::GAIN_MIN_DB;

    /// Stand-in host that writes parameter edits straight into the parameter's own
    /// storage, exactly like the `preview` harness does.
    struct TestHost;

    impl GuiContextInner for TestHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }

        unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            unsafe {
                param._internal_set_normalized_value(normalized);
            }
        }

        unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

        fn get_state(&self) -> PluginState {
            PluginState {
                version: String::new(),
                params: BTreeMap::new(),
                fields: BTreeMap::new(),
            }
        }

        fn set_state(&self, _state: PluginState) {}
    }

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

    fn button_event(pos: Pos2, button: egui::PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }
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

    // ── Slider interaction ──────────────────────────────────────────────────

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
    fn run_slider_frame(
        ctx: &egui::Context,
        host: &GuiContext,
        param: &FloatParam,
        gain_db: bool,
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
