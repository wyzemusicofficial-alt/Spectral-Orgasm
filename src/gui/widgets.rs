// src/gui/widgets.rs
//
// Reusable control primitives: rotary knobs, horizontal sliders, value readouts, toggle
// buttons, accordion headers and the band card.
//
// Every widget draws into an explicitly allocated `Rect` instead of letting auto-layout
// decide widths. That keeps columns aligned and stops long labels from pushing cards
// off-screen, which is what broke the previous layout.

use std::f32::consts::PI;

use egui::{Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Ui, Vec2};

use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{BoolParam, FloatParam, Param};

use super::theme as th;

// ── Metrics ───────────────────────────────────────────────────────────────────

pub const KNOB_SIZE: f32 = 52.0;
const KNOB_PILL_W: f32 = 64.0;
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

// ── Frame-rate independent dragging ──────────────────────────────────────────

#[derive(Clone, Copy)]
struct DragStart {
    norm: f32,
}

/// Value shown while dragging a knob.
///
/// The drag is anchored to wherever it *started* and offset by total pointer travel, so a
/// knob sweeps the same distance at 60 Hz and at 144 Hz. Using the per-frame
/// `drag_delta()` instead makes controls feel much faster on high-refresh monitors.
/// Holding Shift quarters the sensitivity for fine adjustments.
fn drag_norm(ui: &Ui, response: &Response, current: f32) -> f32 {
    if response.drag_started() {
        ui.data_mut(|d| d.insert_temp(response.id, DragStart { norm: current }));
    }

    if !response.dragged() {
        return current;
    }

    let start = ui
        .data(|d| d.get_temp::<DragStart>(response.id))
        .map(|s| s.norm)
        .unwrap_or(current);

    let total = response.total_drag_delta().unwrap_or(Vec2::ZERO);
    let travel_px = -total.y;

    let fine = ui.input(|i| i.modifiers.shift);
    let span = if fine {
        KNOB_SPAN_PX * 4.0
    } else {
        KNOB_SPAN_PX
    };

    (start + travel_px / span).clamp(0.0, 1.0)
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

/// Draw a rotary knob inside `rect`: drag to change, double-click to reset.
pub fn knob(ui: &Ui, rect: Rect, id: Id, param: &FloatParam, setter: &ParamSetter, accent: Color32) {
    let response = ui.interact(rect, id, Sense::drag());
    let mut norm = param.range().normalize(param.value());

    if response.double_clicked() {
        reset_to_default(setter, param);
        norm = param.range().normalize(param.value());
    }

    if response.dragged() {
        let next = drag_norm(ui, &response, norm);
        set_normalized(setter, param, next);
        // Draw the anchored value immediately, even if the host round-trips the write.
        norm = next;
    }

    draw_knob_body(ui, rect, norm, accent, response.hovered() || response.dragged());
}

fn draw_knob_body(ui: &Ui, rect: Rect, norm: f32, accent: Color32, hovered: bool) {
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) * 0.5 - 2.0).max(6.0);

    let a_min = PI * 0.75;
    let a_max = PI * 2.25;
    let angle = a_min + norm.clamp(0.0, 1.0) * (a_max - a_min);

    // Depth: shadow, bevel ring, face.
    painter.circle_filled(center, radius + 3.0, egui::Color32::from_rgb(0x05, 0x07, 0x0C));
    painter.circle_filled(center, radius + 1.5, egui::Color32::from_rgb(0x17, 0x1B, 0x27));
    painter.circle_filled(center, radius - 1.0, egui::Color32::from_rgb(0x0C, 0x0F, 0x18));

    if hovered {
        painter.circle_stroke(
            center,
            radius + 3.0,
            egui::Stroke::new(1.0, accent.linear_multiply(0.45)),
        );
    }

    // Track, then glow, then the value arc.
    draw_arc(
        &painter,
        center,
        radius - 2.0,
        a_min,
        a_max,
        egui::Stroke::new(3.5, egui::Color32::from_rgb(0x1C, 0x21, 0x30)),
    );

    if (angle - a_min).abs() > 0.01 {
        draw_arc(
            &painter,
            center,
            radius - 2.0,
            a_min,
            angle,
            egui::Stroke::new(9.0, accent.linear_multiply(0.12)),
        );
        draw_arc(
            &painter,
            center,
            radius - 2.0,
            a_min,
            angle,
            egui::Stroke::new(3.5, accent),
        );
    }

    // Indicator dot.
    let tip = center + (radius - 6.0) * Vec2::new(angle.cos(), angle.sin());
    painter.circle_filled(tip, 5.0, accent.linear_multiply(0.18));
    painter.circle_filled(tip, 2.75, accent);
}

// ── Value readouts ────────────────────────────────────────────────────────────

/// Paint a recessed value badge with no interaction of its own.
pub fn paint_badge(ui: &Ui, rect: Rect, text: &str, border: Color32) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::RADIUS_SM), th::BG_INSET);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::RADIUS_SM),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Middle,
    );
    th::paint_text(
        ui,
        &painter,
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(text).size(9.5).color(th::TEXT_PRIMARY),
    );
}

/// Value badge below a knob: also draggable and double-clickable, like the knob above it.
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

    if response.double_clicked() {
        reset_to_default(setter, param);
    }
    if response.dragged() {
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

/// Slider row laid out inside `row`: `[label][track][badge]`.
///
/// Clicking the track jumps to that position and dragging follows the pointer, which is
/// the convention users expect from plugin sliders.
pub fn slider(
    ui: &Ui,
    row: Rect,
    id: Id,
    label: &str,
    label_w: f32,
    param: &FloatParam,
    setter: &ParamSetter,
    accent: Color32,
    track_w: f32,
    badge_w: f32,
) {
    let painter = ui.painter_at(row);
    let cy = row.center().y;

    let label_right = row.left() + label_w;
    th::paint_text(
        ui,
        &painter,
        Pos2::new(row.left(), cy),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new(label).size(10.0).color(th::TEXT_MUTED),
    );

    let track = Rect::from_min_max(
        Pos2::new(label_right + 8.0, cy - 9.0),
        Pos2::new(label_right + 8.0 + track_w, cy + 9.0),
    );
    let badge = Rect::from_min_max(
        Pos2::new(row.right() - badge_w, cy - PILL_H * 0.5),
        Pos2::new(row.right(), cy + PILL_H * 0.5),
    );

    let response = ui.interact(track, id, Sense::click_and_drag());

    if response.double_clicked() {
        reset_to_default(setter, param);
    }
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            set_normalized(setter, param, t);
        }
    }

    let norm = param.range().normalize(param.value());

    // Track bed.
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(track.left(), cy - 2.5), Pos2::new(track.right(), cy + 2.5)),
        2.5,
        egui::Color32::from_rgb(0x1A, 0x1F, 0x2E),
    );

    let handle_x = track.left() + norm * track.width();

    // Soft glow behind the active portion, then the active fill itself.
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(track.left(), cy - 4.0), Pos2::new(handle_x, cy + 4.0)),
        4.0,
        accent.linear_multiply(0.08),
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(track.left(), cy - 2.5), Pos2::new(handle_x, cy + 2.5)),
        2.5,
        accent.linear_multiply(0.55),
    );

    // Handle.
    let handle = Pos2::new(handle_x, cy);
    let hot = response.hovered() || response.dragged();
    painter.circle_filled(handle, 7.0, accent.linear_multiply(if hot { 0.25 } else { 0.1 }));
    painter.circle_filled(
        handle,
        5.0,
        if hot {
            egui::Color32::from_rgb(0xE7, 0xEC, 0xF5)
        } else {
            egui::Color32::from_rgb(0xD8, 0xDE, 0xE9)
        },
    );
    painter.circle_filled(handle, 2.0, egui::Color32::from_rgb(0x8A, 0x90, 0x9E));

    paint_badge(ui, badge, &param.to_string(), th::BORDER);
}

// ── Toggle button ─────────────────────────────────────────────────────────────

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
        egui::Color32::from_rgb(0x1A, 0x1E, 0x2A)
    } else {
        egui::Color32::from_rgb(0x14, 0x17, 0x20)
    };
    let border = if active {
        accent.linear_multiply(if hot { 0.75 } else { 0.5 })
    } else {
        th::BORDER
    };
    let text_col = if active { accent } else { th::TEXT_MUTED };

    painter.rect_filled(rect, CornerRadius::same(th::RADIUS_SM), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::RADIUS_SM),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Middle,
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
        egui::RichText::new(text).size(10.0).strong().color(text_col),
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
        slider(
            ui,
            rect,
            salt.with(i),
            row.label,
            row.label_w,
            row.param,
            setter,
            accent,
            track_w,
            row.badge_w,
        );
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
            nw: th::RADIUS,
            ne: th::RADIUS,
            sw: 0,
            se: 0,
        }
    } else {
        CornerRadius::same(th::RADIUS)
    };

    let fill = if response.hovered() {
        egui::Color32::from_rgb(0x12, 0x16, 0x21)
    } else {
        th::BG_HEADER
    };
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(
        rect,
        rounding,
        egui::Stroke::new(1.0, th::BORDER),
        egui::StrokeKind::Middle,
    );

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
        egui::RichText::new(title).size(11.0).strong().color(text_color),
    );

    rect
}

// ── Band card ─────────────────────────────────────────────────────────────────

/// Height of a band card: header (name, crossover range, rule) plus one row of knobs.
pub const BAND_CARD_H: f32 = 146.0;

/// Three knobs side by side under a colored band header.
///
/// `subtitle` is the band's crossover range and updates live as the user drags the
/// crossover handles in the analyzer above.
pub fn band_card(
    ui: &Ui,
    rect: Rect,
    id: Id,
    theme: &th::BandTheme,
    subtitle: &str,
    setter: &ParamSetter,
    knobs: [(&str, &FloatParam); 3],
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::RADIUS), theme.card_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::RADIUS),
        egui::Stroke::new(1.5, theme.card_border),
        egui::StrokeKind::Middle,
    );

    let cx = rect.center().x;

    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 13.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(theme.name)
            .size(14.0)
            .strong()
            .color(Color32::WHITE),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(cx, rect.top() + 27.0),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(subtitle).size(9.0).color(th::TEXT_DIM),
    );
    painter.rect_filled(
        Rect::from_center_size(
            Pos2::new(cx, rect.top() + 37.0),
            Vec2::new(rect.width() * 0.34, 1.0),
        ),
        0.0,
        theme.accent.linear_multiply(0.25),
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
            egui::RichText::new(*label).size(9.5).color(th::TEXT_MUTED),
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
            &param.to_string(),
            param,
            setter,
            theme.accent,
        );
    }
}
