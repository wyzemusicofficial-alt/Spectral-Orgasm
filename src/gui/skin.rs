// src/gui/skin.rs
//
// The drawn parts every section is built from: the iridescent backdrop, glass windows, gel
// keys, wells and the Y2K ornaments. Shaded parts come from `sprites.rs`.

use std::f32::consts::{FRAC_PI_2, PI};

use egui::epaint::{PathStroke, Shadow};
use egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use super::sprites;
use super::theme as th;

/// Linear blend from `a` to `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Added light: premultiplied colour with no coverage.
pub fn glow(color: Color32, strength: f32) -> Color32 {
    let c = color.gamma_multiply(strength);
    Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), 0)
}

/// The CD-like colour cycle used on edges. `t` wraps every 1.0.
fn holo(t: f32) -> Color32 {
    const STOPS: [Color32; 4] = [th::CYAN, th::ICE, th::PINK, th::LAVENDER];
    let scaled = t.rem_euclid(1.0) * STOPS.len() as f32;
    let i = scaled as usize % STOPS.len();
    mix(STOPS[i], STOPS[(i + 1) % STOPS.len()], scaled.fract())
}

// ── Geometry ──────────────────────────────────────────────────────────────────

/// Clockwise outline of a rounded rectangle (radii: nw, ne, se, sw), with extra points along
/// the straight edges so colours can vary along them.
fn outline(rect: Rect, radii: [f32; 4]) -> Vec<Pos2> {
    const ARC_STEPS: usize = 6;
    const EDGE_STEP: f32 = 24.0;
    let [nw, ne, se, sw] = radii;
    let corners = [
        (rect.left_top() + Vec2::new(nw, nw), nw, PI),
        (rect.right_top() + Vec2::new(-ne, ne), ne, PI + FRAC_PI_2),
        (rect.right_bottom() - Vec2::splat(se), se, 0.0),
        (rect.left_bottom() + Vec2::new(sw, -sw), sw, FRAC_PI_2),
    ];
    let arc = |(center, radius, start): (Pos2, f32, f32), step: usize| {
        let angle = start + FRAC_PI_2 * step as f32 / ARC_STEPS as f32;
        center + radius * Vec2::angled(angle)
    };

    let mut points = Vec::new();
    for (i, &corner) in corners.iter().enumerate() {
        points.extend((0..=ARC_STEPS).map(|step| arc(corner, step)));
        let from = arc(corner, ARC_STEPS);
        let to = arc(corners[(i + 1) % 4], 0);
        let pieces = (from.distance(to) / EDGE_STEP).ceil().max(1.0) as usize;
        points.extend((1..pieces).map(|p| from + (to - from) * (p as f32 / pieces as f32)));
    }
    points
}

/// Fill a rounded rectangle with a colour that depends linearly on the position inside it,
/// given as 0..1 on both axes.
pub fn shade(painter: &Painter, rect: Rect, radii: [f32; 4], color_at: impl Fn(Vec2) -> Color32) {
    let points = outline(rect, radii);
    let count = points.len() as u32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(Vec2::splat(0.5)));
    for &point in &points {
        mesh.colored_vertex(point, color_at((point - rect.min) / rect.size()));
    }
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    painter.add(Shape::mesh(mesh));
}

/// A 1 px edge that shifts colour along its length, like light on a disc.
fn holo_edge(painter: &Painter, rect: Rect, radius: f32, strength: f32) {
    let stroke = PathStroke::new_uv(1.0, move |bounds: Rect, pos: Pos2| {
        let uv = (pos - bounds.min) / bounds.size();
        holo((uv.x + uv.y) * 0.5).gamma_multiply(strength)
    });
    painter.add(Shape::closed_line(
        outline(rect.shrink(0.5), [radius; 4]),
        stroke,
    ));
}

// ── Backdrop ──────────────────────────────────────────────────────────────────

/// Deep indigo field with soft iridescent light, as one vertex-coloured grid.
pub fn backdrop(painter: &Painter, rect: Rect) {
    const COLS: u32 = 48;
    const ROWS: u32 = 32;
    // Centre as fractions of the window, reach as a fraction of its width.
    const LIGHTS: [(f32, f32, f32, Color32); 6] = [
        (0.02, 0.02, 0.30, th::ELECTRIC),
        (0.50, 0.00, 0.18, th::ORCHID),
        (0.68, 0.00, 0.28, th::VIOLET),
        (1.02, 0.45, 0.26, th::TEAL),
        (0.00, 0.74, 0.28, th::ORCHID),
        (0.60, 1.00, 0.34, th::ELECTRIC),
    ];
    let mut mesh = Mesh::default();
    for row in 0..=ROWS {
        for col in 0..=COLS {
            let uv = Vec2::new(col as f32 / COLS as f32, row as f32 / ROWS as f32);
            let mut color = th::SPACE;
            for (x, y, reach, light) in LIGHTS {
                let offset = Vec2::new(uv.x - x, (uv.y - y) * rect.height() / rect.width());
                let distance = offset.length() / reach;
                color = mix(color, light, (-distance * distance * 1.6).exp() * 0.8);
            }
            mesh.colored_vertex(rect.min + uv * rect.size(), color);
        }
    }
    for row in 0..ROWS {
        for col in 0..COLS {
            let i = row * (COLS + 1) + col;
            mesh.add_triangle(i, i + 1, i + COLS + 2);
            mesh.add_triangle(i, i + COLS + 2, i + COLS + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

// ── Windows ───────────────────────────────────────────────────────────────────

/// The drop shadow of everything that floats above the backdrop: windows and menus.
pub const LIFT: Shadow = Shadow {
    offset: [0, 4],
    blur: 12,
    spread: 0,
    color: Color32::from_black_alpha(150),
};

/// A translucent glass pane with an iridescent edge.
pub fn glass(painter: &Painter, rect: Rect) {
    let radius = f32::from(th::WINDOW_RADIUS);
    let corners = CornerRadius::same(th::WINDOW_RADIUS);
    painter.add(LIFT.as_shape(rect, corners));
    painter.rect_filled(rect, corners, th::GLASS);
    shade(painter, rect, [radius; 4], |uv| {
        glow(th::ICE, 0.07 * (1.0 - uv.y).clamp(0.0, 1.0))
    });
    // The thickness of the pane: its lower edge turns away from the light.
    let foot = rect.shrink(1.0).with_min_y(rect.bottom() - 6.0);
    shade(painter, foot, [0.0, 0.0, radius, radius], |uv| {
        Color32::from_black_alpha((110.0 * uv.y.clamp(0.0, 1.0)) as u8)
    });
    holo_edge(painter, rect, radius, 0.75);
}

/// A window's title bar: a candy gradient fading into the glass, with `name` in ink on its
/// bright end. Returns the window body below it.
pub fn title_bar(
    ui: &Ui,
    painter: &Painter,
    window: Rect,
    name: &str,
    suffix: &str,
    tint: Color32,
) -> Rect {
    let (mut bar, body) = window.split_top_bottom_at_y(window.top() + th::TITLE_H);
    bar = bar.shrink2(Vec2::new(1.0, 0.0));
    bar.min.y += 1.0;
    let radius = f32::from(th::WINDOW_RADIUS) - 1.0;
    let radii = [radius, radius, 0.0, 0.0];
    shade(painter, bar, radii, |uv| {
        mix(tint, tint.gamma_multiply(0.14), uv.x)
    });
    let gloss = bar.with_max_y(bar.center().y);
    shade(painter, gloss, radii, |uv| {
        Color32::from_white_alpha((70.0 - 45.0 * uv.y.clamp(0.0, 1.0)) as u8)
    });
    painter.hline(
        bar.x_range().shrink(radius),
        bar.top() + 0.5,
        Stroke::new(1.0, glow(Color32::WHITE, 0.7)),
    );
    painter.hline(
        bar.x_range(),
        bar.bottom() + 0.5,
        Stroke::new(1.0, Color32::from_black_alpha(150)),
    );
    painter.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0, tint.gamma_multiply(0.6)),
    );

    let name = th::paint_text(
        ui,
        painter,
        Pos2::new(window.left() + 10.0, bar.center().y),
        Align2::LEFT_CENTER,
        th::bold(name, th::FONT_TITLE, th::INK),
    );
    th::paint_text(
        ui,
        painter,
        Pos2::new(name.right() + 1.0, name.bottom()),
        Align2::LEFT_BOTTOM,
        th::text(suffix, th::FONT_LABEL, th::INK.gamma_multiply(0.75)),
    );
    body
}

/// A dark window sunk into the pane: shaded under its upper edge, lit along its lower lip.
/// Used for screens, readouts and fields.
pub fn well(painter: &Painter, rect: Rect, edge: Color32) {
    let radius = CornerRadius::same(th::RADIUS);
    painter.hline(
        rect.x_range().shrink(3.0),
        rect.bottom() + 0.5,
        Stroke::new(1.0, glow(th::ICE, 0.35)),
    );
    painter.rect_filled(rect, radius, th::WELL);
    let r = f32::from(th::RADIUS);
    let under = rect.with_max_y(rect.top() + (rect.height() * 0.4).min(10.0));
    shade(painter, under, [r, r, 0.0, 0.0], |uv| {
        Color32::from_black_alpha((190.0 * (1.0 - uv.y).clamp(0.0, 1.0)) as u8)
    });
    painter.rect_stroke(rect, radius, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// A rounded channel cut for a slider track.
pub fn slot(painter: &Painter, rect: Rect) {
    let radius = CornerRadius::same((rect.height() * 0.5) as u8);
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 1.0)),
        radius,
        glow(th::ICE, 0.3),
    );
    painter.rect_filled(rect, radius, th::WELL);
    painter.hline(
        rect.x_range().shrink(2.0),
        rect.top() + 0.5,
        Stroke::new(1.0, Color32::BLACK),
    );
}

/// Two diagonal bands of reflection across a screen, drawn over its content.
pub fn glare(painter: &Painter, rect: Rect) {
    let painter = painter.with_clip_rect(rect);
    let slant = rect.height() * 0.6;
    for (start, width) in [(0.06, 90.0), (0.06 + 112.0 / rect.width(), 24.0)] {
        let x = rect.left() + rect.width() * start;
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(x + slant, rect.top()),
                Pos2::new(x + slant + width, rect.top()),
                Pos2::new(x + width, rect.bottom()),
                Pos2::new(x, rect.bottom()),
            ],
            Color32::from_white_alpha(6),
            Stroke::NONE,
        ));
    }
}

// ── Controls ──────────────────────────────────────────────────────────────────

/// How a key is being touched.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Rest,
    Hover,
    Down,
    /// Dead: flat, with no gloss.
    Disabled,
}

impl Press {
    pub fn of(response: &egui::Response, enabled: bool) -> Self {
        if !enabled {
            Self::Disabled
        } else if response.is_pointer_button_down_on() {
            Self::Down
        } else if response.hovered() {
            Self::Hover
        } else {
            Self::Rest
        }
    }
}

/// A gel key. `lit` fills it with that colour and lets it glow; an unlit key is smoked
/// glass. Returns the face, which drops 1 px while held, and the colour its label should use.
pub fn key(painter: &Painter, rect: Rect, lit: Option<Color32>, press: Press) -> (Rect, Color32) {
    let radius = CornerRadius::same(th::RADIUS);
    if press == Press::Disabled {
        painter.rect_filled(rect, radius, th::KEY.gamma_multiply(0.45));
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, th::TEXT_OFF.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
        return (rect, th::TEXT_OFF);
    }

    let face = if press == Press::Down {
        rect.translate(Vec2::new(0.0, 1.0))
    } else {
        painter.rect_filled(
            rect.translate(Vec2::new(0.0, 2.0)),
            radius,
            Color32::from_black_alpha(130),
        );
        rect
    };
    let base = lit.unwrap_or(th::KEY);
    let body = match press {
        Press::Hover => mix(base, Color32::WHITE, 0.14),
        Press::Down => mix(base, th::SPACE, 0.2),
        _ => base,
    };
    if let Some(color) = lit {
        painter.rect_filled(face.expand(2.0), radius, glow(color, 0.22));
    }
    painter.rect_filled(face, radius, body);
    sprites::gel(painter, face);
    let edge = match lit {
        Some(color) => mix(color, th::INK, 0.45),
        None => th::ICE.gamma_multiply(0.45),
    };
    painter.rect_stroke(face, radius, Stroke::new(1.0, edge), StrokeKind::Inside);

    let ink = if lit.is_some() { th::INK } else { th::TEXT };
    (face, ink)
}

/// Keyboard focus outline, 2 px outside the control.
pub fn focus_ring(painter: &Painter, rect: Rect) {
    painter.rect_stroke(
        rect.expand(2.0),
        CornerRadius::same(th::RADIUS),
        Stroke::new(2.0, th::FOCUS),
        StrokeKind::Inside,
    );
}

// ── Ornaments ─────────────────────────────────────────────────────────────────

/// Disclosure triangle for menus: down when closed, up when open.
pub fn chevron(painter: &Painter, center: Pos2, open: bool, color: Color32) {
    let flip = if open { -1.0 } else { 1.0 };
    painter.add(Shape::convex_polygon(
        vec![
            center + Vec2::new(-4.5, -2.5 * flip),
            center + Vec2::new(4.5, -2.5 * flip),
            center + Vec2::new(0.0, 3.0 * flip),
        ],
        color,
        Stroke::NONE,
    ));
}

/// The Y2K four-point star. Two convex diamonds, because egui cannot fill concave shapes.
pub fn sparkle(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let waist = radius * 0.16;
    for (long, short) in [(Vec2::X, Vec2::Y), (Vec2::Y, Vec2::X)] {
        painter.add(Shape::convex_polygon(
            vec![
                center - long * radius,
                center - short * waist,
                center + long * radius,
                center + short * waist,
            ],
            color,
            Stroke::NONE,
        ));
    }
}
