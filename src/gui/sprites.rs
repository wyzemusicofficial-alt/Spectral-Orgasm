// src/gui/sprites.rs
//
// The pre-rendered parts: knob cap and groove, chrome bead, gel gloss, logo and chrome
// wordmark. Each is shaded once per process with `pbr.rs`, uploaded once per egui context,
// and then only drawn.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

use egui::{
    Color32, ColorImage, Context, FontId, Id, Mesh, Painter, Pos2, Rect, Shape, TextureHandle,
    TextureOptions, Vec2,
};

use super::pbr::{self, smooth, Texel, V3};
use super::skin::glow;
use super::theme as th;

/// A sprite's texture in this context. `image` runs only when it has to be uploaded.
fn texture(ctx: &Context, name: &'static str, image: impl FnOnce() -> ColorImage) -> TextureHandle {
    let id = Id::new(("sprite", name));
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return handle;
    }
    // Sprites are drawn well below their size, so mipmaps keep the edges clean.
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    let handle = ctx.load_texture(name, image(), options);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    handle
}

fn draw(painter: &Painter, texture: &TextureHandle, rect: Rect) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

// ── Knob cap ──────────────────────────────────────────────────────────────────

/// Room around the cap for its contact shadow, in cap radii.
const CAP_MARGIN: f32 = 1.34;

/// A spun-metal knob cap with an iridescent skirt. The lighting stays put while the pointer
/// turns, as it does on a real knob. `lift` brightens it.
pub fn cap(painter: &Painter, center: Pos2, radius: f32, lift: f32) {
    static CACHE: OnceLock<ColorImage> = OnceLock::new();
    let texture = texture(painter.ctx(), "cap", || {
        CACHE.get_or_init(render_cap).clone()
    });
    let side = radius * 2.0 * CAP_MARGIN;
    draw(
        painter,
        &texture,
        Rect::from_center_size(center, Vec2::splat(side)),
    );
    if lift > 0.0 {
        painter.circle_filled(center, radius, glow(Color32::WHITE, lift * 0.3));
    }
}

fn render_cap() -> ColorImage {
    const SIZE: usize = 224;
    let half = SIZE as f32 * 0.5;
    let unit = half / CAP_MARGIN;
    pbr::render(SIZE, SIZE, |x, y| {
        let (px, py) = ((x - half) / unit, (half - y) / unit);
        let r = (px * px + py * py).sqrt();
        if r > 1.0 {
            let below = (px * px + (py + 0.17) * (py + 0.17)).sqrt() - 1.0;
            let contact = 0.55 * (1.0 - smooth(0.0, 0.07, r - 1.0));
            return Texel::shadow((0.62 * (1.0 - smooth(-0.08, 0.26, below))).max(contact));
        }
        let (ux, uy) = (px / r.max(1e-4), py / r.max(1e-4));
        let around = uy.atan2(ux);
        // Surface normal leaning `tilt` radians away from the centre.
        let normal = |tilt: f32| V3(ux * tilt.sin(), uy * tilt.sin(), tilt.cos());

        let color = if r < 0.66 {
            spun_face(r, ux, uy, unit)
        } else if r < 0.72 {
            // The groove between face and skirt.
            let across = (r - 0.66) / 0.06;
            let wall = normal(0.9 * (PI * across).cos());
            pbr::metal(wall, V3(0.55, 0.57, 0.70), 0.1) * (1.0 - 0.6 * (PI * across).sin())
        } else if r < 0.87 {
            let n = normal(0.16 + (r - 0.72) * 1.6);
            let film = pbr::iridescence(around / PI + r * 3.0);
            let f0 = V3::splat(0.82).mix(film * 1.15, 0.6);
            pbr::metal(n, f0, 0.14)
        } else {
            // The rounded, mirror-polished rim.
            let edge = (r - 0.87) / 0.13;
            let n = normal(0.4 + 1.1 * edge * edge);
            pbr::metal(n, V3(0.90, 0.92, 0.98), 0.04)
        };
        Texel::lit(color)
    })
}

/// Lathe-turned metal: fine rings that stretch each lamp into a bow-tie highlight.
fn spun_face(r: f32, ux: f32, uy: f32, unit: f32) -> V3 {
    let dome = r / 0.66 * 0.12;
    let n = V3(ux * dome, uy * dome + 0.16, 1.0).normalize();
    let mut color = pbr::metal(n, V3(0.62, 0.65, 0.78), 0.65) * 0.46;

    let tangent = V3(-uy, ux, 0.0);
    let fade = smooth(0.0, 0.22, r);
    for (light, tint, _) in [pbr::LIGHTS[0], pbr::LIGHTS[2], pbr::LIGHTS[3]] {
        let halfway = (light.normalize() + V3::VIEW).normalize();
        let along = tangent.dot(halfway);
        let streak = (1.0 - along * along).max(0.0).powf(22.0);
        color = color + tint * (streak * 0.36 * fade);
    }

    let ring = r * unit * 0.55;
    let hash = |i: f32| (i * 12.9898).sin().mul_add(43_758.547, 0.0).fract().abs();
    let grain = hash(ring.floor()) * (1.0 - ring.fract()) + hash(ring.floor() + 1.0) * ring.fract();
    color * (0.84 + 0.32 * grain)
}

// ── Knob groove ───────────────────────────────────────────────────────────────

/// Where the value arc runs, as a fraction of the knob's radius.
pub const ARC_RADIUS: f32 = 0.88;
/// Half the width of the groove cut around the knob, as a fraction of its radius.
const GROOVE: f32 = 0.10;

/// The 270 degree groove the value arc lights up. `radius` is the knob's.
pub fn groove(painter: &Painter, center: Pos2, radius: f32) {
    static CACHE: OnceLock<ColorImage> = OnceLock::new();
    let image = || CACHE.get_or_init(render_groove).clone();
    let texture = texture(painter.ctx(), "groove", image);
    draw(
        painter,
        &texture,
        Rect::from_center_size(center, Vec2::splat(radius * 2.0 * 1.04)),
    );
}

fn render_groove() -> ColorImage {
    const SIZE: usize = 224;
    let half = SIZE as f32 * 0.5;
    let unit = half / 1.04;
    pbr::render(SIZE, SIZE, |x, y| {
        // Screen coordinates (y down), to share egui's angles.
        let p = Vec2::new(x - half, y - half) / unit;
        let angle = (p.angle() - PI * 0.75).rem_euclid(TAU);
        let nearest = if angle <= PI * 1.5 {
            p.normalized() * ARC_RADIUS
        } else {
            let end = if angle < PI * 1.75 { 0.25 } else { 0.75 };
            Vec2::angled(PI * end) * ARC_RADIUS
        };
        let off = p - nearest;
        let distance = off.length();
        // +1 on the side of the groove that faces the lamp at the upper left.
        let toward = off.normalized().dot(Vec2::new(-0.6, -0.8));
        if distance < GROOVE {
            let wall = smooth(0.3, 1.0, distance / GROOVE);
            let depth = V3(0.015, 0.022, 0.085);
            let lip = V3(0.20, 0.24, 0.52) * (wall * (-toward).max(0.0));
            Texel {
                rgb: (depth * (1.0 - 0.7 * wall * toward.max(0.0)) + lip) * 0.96,
                a: 0.96,
            }
        } else if distance < GROOVE + 0.045 {
            let fade = 1.0 - (distance - GROOVE) / 0.045;
            Texel {
                rgb: V3(0.55, 0.62, 0.95) * (fade * (-toward).max(0.0) * 0.5),
                a: fade * toward.max(0.0) * 0.45,
            }
        } else {
            Texel::CLEAR
        }
    })
}

// ── Chrome bead ───────────────────────────────────────────────────────────────

const BEAD_MARGIN: f32 = 1.4;

/// A polished chrome ball, for slider and crossover handles. `lift` brightens it.
pub fn bead(painter: &Painter, center: Pos2, radius: f32, lift: f32) {
    static CACHE: OnceLock<ColorImage> = OnceLock::new();
    let texture = texture(painter.ctx(), "bead", || {
        CACHE.get_or_init(render_bead).clone()
    });
    let side = radius * 2.0 * BEAD_MARGIN;
    draw(
        painter,
        &texture,
        Rect::from_center_size(center, Vec2::splat(side)),
    );
    if lift > 0.0 {
        painter.circle_filled(center, radius, glow(Color32::WHITE, lift * 0.4));
    }
}

fn render_bead() -> ColorImage {
    const SIZE: usize = 96;
    let half = SIZE as f32 * 0.5;
    let unit = half / BEAD_MARGIN;
    pbr::render(SIZE, SIZE, |x, y| {
        let (px, py) = ((x - half) / unit, (half - y) / unit);
        let r2 = px * px + py * py;
        if r2 > 1.0 {
            let below = (px * px + (py + 0.25) * (py + 0.25)).sqrt() - 1.0;
            return Texel::shadow(0.6 * (1.0 - smooth(-0.1, 0.32, below)));
        }
        let n = V3(px, py, (1.0 - r2).sqrt());
        let film = pbr::iridescence(n.2 * 1.6 + py * 0.4);
        let f0 = V3::splat(0.90).mix(film, 0.35 * r2);
        Texel::lit(pbr::metal(n, f0, 0.03) * 1.1)
    })
}

// ── Gel gloss ─────────────────────────────────────────────────────────────────

const GEL_W: usize = 256;
const GEL_H: usize = 64;

/// The bevel and reflections of a gel key, laid over whatever colour is under it. The ends
/// keep their shape; only the middle stretches.
pub fn gel(painter: &Painter, rect: Rect) {
    static CACHE: OnceLock<ColorImage> = OnceLock::new();
    let texture = texture(painter.ctx(), "gel", || {
        CACHE.get_or_init(render_gel).clone()
    });
    let end = (rect.height() * 0.5).min(rect.width() * 0.5);
    let end_u = end / rect.height() * GEL_H as f32 / GEL_W as f32;
    let columns = [
        (rect.left(), 0.0),
        (rect.left() + end, end_u),
        (rect.right() - end, 1.0 - end_u),
        (rect.right(), 1.0),
    ];
    let mut mesh = Mesh::with_texture(texture.id());
    for (x, u) in columns {
        for (y, v) in [(rect.top(), 0.0), (rect.bottom(), 1.0)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: Pos2::new(x, y),
                uv: Pos2::new(u, v),
                color: Color32::WHITE,
            });
        }
    }
    for i in [0, 2, 4] {
        mesh.add_triangle(i, i + 2, i + 3);
        mesh.add_triangle(i, i + 3, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

fn render_gel() -> ColorImage {
    let (w, h) = (GEL_W as f32, GEL_H as f32);
    let corner = h * 0.24;
    let bevel = h * 0.22;
    pbr::render(GEL_W, GEL_H, |x, y| {
        // Signed distance to the rounded rectangle, and its outward direction.
        let p = Vec2::new(x - w * 0.5, y - h * 0.5);
        let q = Vec2::new(
            p.x.abs() - (w * 0.5 - corner),
            p.y.abs() - (h * 0.5 - corner),
        );
        let outside = Vec2::new(q.x.max(0.0), q.y.max(0.0));
        let distance = outside.length() + q.x.max(q.y).min(0.0) - corner;
        if distance > 0.0 {
            return Texel::CLEAR;
        }
        let out = if q.x > 0.0 || q.y > 0.0 {
            outside.normalized()
        } else if q.x > q.y {
            Vec2::X
        } else {
            Vec2::Y
        };
        let out = Vec2::new(out.x * p.x.signum(), out.y * p.y.signum());

        let inset = -distance;
        let lean = (1.0 - inset / bevel).max(0.0).powi(2) * 1.25;
        let v = y / h;
        let n = V3(
            out.x * lean.sin(),
            -out.y * lean.sin() + (0.5 - v) * 0.35,
            lean.cos(),
        )
        .normalize();
        let reflected = n * (2.0 * n.2) - V3::VIEW;

        let lamp = |i: usize, tight: f32| {
            let dir = pbr::LIGHTS[i].0.normalize();
            reflected.dot(dir).max(0.0).powf(tight)
        };
        let sparkle = lamp(0, 24.0) * 0.55 + lamp(1, 10.0) * 0.20;
        // The softbox seen in the upper half of the gel.
        let window = smooth(0.03, 0.10, v) * (1.0 - smooth(0.42, 0.50, v));
        let softbox = window * (0.46 - 0.5 * v).max(0.0) * smooth(1.0, bevel * 0.8, inset);
        // Light gathered back out of the lower edge.
        let caustic = smooth(0.62, 0.92, v) * (1.0 - smooth(0.92, 1.0, v)) * 0.20;
        let rim = (1.0 - n.2).powf(1.5);
        let light = sparkle + softbox + caustic + rim * smooth(-0.2, 0.8, n.1) * 0.6;
        Texel {
            rgb: V3(0.96, 0.98, 1.0) * light.min(1.0),
            a: (rim * smooth(-0.2, 0.9, -n.1) * 0.75).min(0.6),
        }
    })
}

// ── Logo ──────────────────────────────────────────────────────────────────────

/// Half the width of the logo's view, in sphere units.
const LOGO_VIEW: f32 = 1.22;

/// A chrome globe inside a tilted orbit ring.
pub fn logo(painter: &Painter, rect: Rect) {
    static CACHE: OnceLock<ColorImage> = OnceLock::new();
    let texture = texture(painter.ctx(), "logo", || {
        CACHE.get_or_init(render_logo).clone()
    });
    draw(painter, &texture, rect);
}

fn render_logo() -> ColorImage {
    const SIZE: usize = 176;
    const BALL: f32 = 0.70;
    // Ring frame: tipped back, then rolled in the picture plane.
    let (tip_sin, tip_cos) = 1.18_f32.sin_cos();
    let (roll_sin, roll_cos) = 0.40_f32.sin_cos();
    let into_ring = move |p: V3| {
        let x = p.0 * roll_cos + p.1 * roll_sin;
        let y = -p.0 * roll_sin + p.1 * roll_cos;
        V3(x, y * tip_cos + p.2 * tip_sin, -y * tip_sin + p.2 * tip_cos)
    };
    let ball = |p: V3| p.length() - BALL;
    let ring = move |p: V3| {
        let q = into_ring(p);
        let planar = (q.0 * q.0 + q.1 * q.1).sqrt() - 1.08;
        (planar * planar + q.2 * q.2).sqrt() - 0.075
    };
    let scene = move |p: V3| ball(p).min(ring(p));

    pbr::render(SIZE, SIZE, move |x, y| {
        let to_scene = |v: f32| (v / SIZE as f32 * 2.0 - 1.0) * LOGO_VIEW;
        let mut p = V3(to_scene(x), -to_scene(y), 2.0);
        let mut hit = false;
        for _ in 0..80 {
            let distance = scene(p);
            if distance < 0.002 {
                hit = true;
                break;
            }
            p.2 -= distance;
            if p.2 < -2.0 {
                break;
            }
        }
        if !hit {
            return Texel::CLEAR;
        }
        let slope = |axis: V3| scene(p + axis * 0.002) - scene(p - axis * 0.002);
        let n = V3(
            slope(V3(1.0, 0.0, 0.0)),
            slope(V3(0.0, 1.0, 0.0)),
            slope(V3(0.0, 0.0, 1.0)),
        )
        .normalize();

        let color = if ball(p) < ring(p) {
            // Engraved meridians and parallels, tipped with the ring.
            let q = into_ring(p) * (1.0 / BALL);
            let longitude = q.1.atan2(q.0) / PI * 6.0;
            let latitude = q.2.clamp(-1.0, 1.0).asin() / PI * 6.0;
            let line = |t: f32, w: f32| 1.0 - smooth(0.0, w, (t - t.round()).abs());
            let etched = line(longitude, 0.07).max(line(latitude, 0.07));
            pbr::metal(n, V3(0.90, 0.92, 0.98), 0.02) * (1.0 - 0.65 * etched)
        } else {
            let film = pbr::iridescence(n.2 * 1.3 + p.0 * 0.45);
            pbr::metal(n, V3::splat(0.85).mix(film * 1.2, 0.7), 0.05) * 1.15
        };
        Texel::lit(color)
    })
}

// ── Chrome wordmark ───────────────────────────────────────────────────────────

/// The wordmark is set this many times larger than shown, then shaded.
const WORD_SCALE: f32 = 5.0;
/// Room around the letters for their depth and shadow, in texels.
const WORD_PAD: usize = 24;

struct Word {
    image: ColorImage,
    /// Size of the whole image and of the letters alone, in points.
    size: Vec2,
    letters: Vec2,
}

/// The product name in bevelled liquid chrome, its capitals' middle at `left_center`.
/// Returns the rectangle of the letters.
pub fn wordmark(painter: &Painter, left_center: Pos2) -> Rect {
    static WORD: OnceLock<Word> = OnceLock::new();
    let word = WORD.get_or_init(|| render_word(painter.ctx()));
    let texture = texture(painter.ctx(), "wordmark", || word.image.clone());
    let letters = Rect::from_min_size(
        Pos2::new(left_center.x, left_center.y - word.letters.y * 0.5),
        word.letters,
    );
    let pad = (word.size - word.letters) * 0.5;
    draw(painter, &texture, letters.expand2(pad));
    letters
}

fn render_word(ctx: &Context) -> Word {
    let font = th::wordmark_font();
    let large = FontId::new(font.size * WORD_SCALE, font.family);
    let name = "SPECTRAL ORGASM".to_owned();
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(name, large, Color32::WHITE));
    let atlas = ctx.fonts(|f| f.image());

    // Glyph rectangles in texels, taken from egui's own rasterisation.
    let mut glyphs = Vec::new();
    for row in &galley.rows {
        for glyph in &row.glyphs {
            let uv = glyph.uv_rect;
            if uv.size.x > 0.0 {
                let scale = f32::from(uv.max[0] - uv.min[0]) / uv.size.x;
                let at = (row.pos.to_vec2() + glyph.pos.to_vec2() + uv.offset) * scale;
                glyphs.push((at.x.round() as isize, at.y.round() as isize, uv, scale));
            }
        }
    }
    let scale = glyphs.first().map_or(WORD_SCALE, |g| g.3 * WORD_SCALE);
    let left = glyphs.iter().map(|g| g.0).min().unwrap_or(0);
    let top = glyphs.iter().map(|g| g.1).min().unwrap_or(0);
    let right = glyphs
        .iter()
        .map(|g| g.0 + (g.2.max[0] - g.2.min[0]) as isize)
        .max()
        .unwrap_or(1);
    let bottom = glyphs
        .iter()
        .map(|g| g.1 + (g.2.max[1] - g.2.min[1]) as isize)
        .max()
        .unwrap_or(1);
    let (letters_w, letters_h) = ((right - left) as usize, (bottom - top) as usize);
    let (width, height) = (letters_w + WORD_PAD * 2, letters_h + WORD_PAD * 2);

    let mut inside = vec![false; width * height];
    for (gx, gy, uv, _) in glyphs {
        for y in 0..usize::from(uv.max[1] - uv.min[1]) {
            for x in 0..usize::from(uv.max[0] - uv.min[0]) {
                let source = atlas[(usize::from(uv.min[0]) + x, usize::from(uv.min[1]) + y)];
                if source.a() >= 110 {
                    let px = (gx - left) as usize + x + WORD_PAD;
                    let py = (gy - top) as usize + y + WORD_PAD;
                    inside[py * width + px] = true;
                }
            }
        }
    }

    // Signed distance to the letter edge (positive inside), slightly emboldened.
    let to_outside = distance_to(&inside, width, false);
    let to_inside = distance_to(&inside, width, true);
    let depth: Vec<f32> = to_outside
        .iter()
        .zip(&to_inside)
        .map(|(o, i)| o - i + 1.6)
        .collect();
    let at = move |depth: &[f32], x: f32, y: f32| {
        let x = (x.max(0.0) as usize).min(width - 1);
        let y = (y.max(0.0) as usize).min(height - 1);
        depth[y * width + x]
    };

    let bevel = 7.0_f32;
    let rise = move |d: f32| {
        let t = 1.0 - (d / bevel).clamp(0.0, 1.0);
        (1.0 - t * t).sqrt() * bevel
    };
    let image = pbr::render(width, height, |x, y| {
        let d = at(&depth, x, y);
        if d <= 0.0 {
            // Extruded sides below the face, then a soft shadow further down.
            for step in 1..=9 {
                if at(&depth, x, y - step as f32) > 0.0 {
                    let shade = 1.0 - step as f32 / 14.0;
                    return Texel {
                        rgb: V3(0.24, 0.15, 0.62) * shade,
                        a: 1.0,
                    };
                }
            }
            let soft = (at(&depth, x - 3.0, y - 15.0) + 7.0) / 10.0;
            return Texel::shadow(soft.clamp(0.0, 1.0) * 0.55);
        }
        let h = |x: f32, y: f32| rise(at(&depth, x, y));
        let slope_x = (h(x + 2.0, y) - h(x - 2.0, y)) / 4.0;
        let slope_y = (h(x, y + 2.0) - h(x, y - 2.0)) / 4.0;
        let v = ((y - WORD_PAD as f32) / letters_h as f32).clamp(0.0, 1.0);
        let n = V3(-slope_x, slope_y, 1.0).normalize();
        // The face takes the classic chrome-lettering sweep; the bevel catches the lamps.
        let reflected = n * (2.0 * n.2) - V3::VIEW;
        let glint = pbr::studio(reflected, 0.05) * ((1.0 - n.2).powi(2) * 1.6);
        Texel::lit(chrome_sweep(v) + glint)
    });

    Word {
        image,
        size: Vec2::new(width as f32, height as f32) / scale,
        letters: Vec2::new(letters_w as f32, letters_h as f32) / scale,
    }
}

/// Light across a chrome letter from its top (0) to its foot (1): sky, a sharp horizon, then
/// a floor that warms toward pink.
fn chrome_sweep(v: f32) -> V3 {
    const STOPS: [(f32, V3); 6] = [
        (0.00, V3(0.55, 0.75, 1.50)),
        (0.28, V3(2.20, 2.25, 2.40)),
        (0.50, V3(0.24, 0.34, 1.05)),
        (0.58, V3(0.025, 0.015, 0.13)),
        (0.72, V3(0.34, 0.09, 0.58)),
        (1.00, V3(2.40, 0.95, 1.70)),
    ];
    let next = STOPS
        .iter()
        .position(|&(at, _)| at >= v)
        .unwrap_or(5)
        .max(1);
    let ((from, a), (to, b)) = (STOPS[next - 1], STOPS[next]);
    a.mix(b, (v - from) / (to - from))
}

/// Euclidean distance from every texel to the nearest one whose mask equals `target`
/// (Felzenszwalb and Huttenlocher, one pass per axis).
fn distance_to(mask: &[bool], width: usize, target: bool) -> Vec<f32> {
    const FAR: f32 = 1e12;
    let height = mask.len() / width;
    let mut grid: Vec<f32> = mask
        .iter()
        .map(|&m| if m == target { 0.0 } else { FAR })
        .collect();
    let mut line = Vec::new();
    for x in 0..width {
        line.clear();
        line.extend((0..height).map(|y| grid[y * width + x]));
        for (y, d) in squared_distances(&line).into_iter().enumerate() {
            grid[y * width + x] = d;
        }
    }
    for row in grid.chunks_mut(width) {
        let distances = squared_distances(row);
        for (out, d) in row.iter_mut().zip(distances) {
            *out = d.sqrt();
        }
    }
    grid
}

/// Lower envelope of the parabolas `f[q] + (p - q)^2`.
fn squared_distances(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let mut apex = vec![0_usize; n];
    let mut from = vec![0.0_f32; n + 1];
    let mut k = 0;
    from[0] = f32::NEG_INFINITY;
    from[1] = f32::INFINITY;
    for q in 1..n {
        let meet = |p: usize| {
            ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32))
        };
        let mut s = meet(apex[k]);
        while s <= from[k] {
            k -= 1;
            s = meet(apex[k]);
        }
        k += 1;
        apex[k] = q;
        from[k] = s;
        from[k + 1] = f32::INFINITY;
    }
    k = 0;
    (0..n)
        .map(|p| {
            while from[k + 1] < p as f32 {
                k += 1;
            }
            let q = apex[k];
            let gap = p as f32 - q as f32;
            gap * gap + f[q]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::distance_to;

    #[test]
    fn distance_transform_is_euclidean() {
        let mut mask = vec![false; 5 * 4];
        mask[5 + 1] = true;

        let distance = distance_to(&mask, 5, true);

        assert_eq!(distance[5 + 1], 0.0);
        assert_eq!(distance[5 + 4], 3.0);
        assert!((distance[3 * 5 + 3] - 8.0_f32.sqrt()).abs() < 1e-5);
    }
}
