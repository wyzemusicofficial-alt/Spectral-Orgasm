// src/gui/pbr.rs
//
// A tiny CPU renderer for the editor's chrome and gel: a studio environment, metal
// reflection, tone mapping and supersampled output. `sprites.rs` shades each part once with
// it and draws the result as a texture.
//
// Directions are x right, y up, z toward the viewer.

use std::ops::{Add, Mul, Sub};

use egui::{Color32, ColorImage};

#[derive(Clone, Copy)]
pub struct V3(pub f32, pub f32, pub f32);

impl V3 {
    pub const VIEW: Self = Self(0.0, 0.0, 1.0);

    pub const fn splat(v: f32) -> Self {
        Self(v, v, v)
    }

    pub fn dot(self, o: Self) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn normalize(self) -> Self {
        self * (1.0 / self.length().max(1e-6))
    }

    pub fn mix(self, o: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        self * (1.0 - t) + o * t
    }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}

impl Sub for V3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}

impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self(self.0 * s, self.1 * s, self.2 * s)
    }
}

impl Mul for V3 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self(self.0 * o.0, self.1 * o.1, self.2 * o.2)
    }
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ── Lighting ──────────────────────────────────────────────────────────────────

/// The studio's lamps: direction, colour, tightness. The first is the key light.
pub const LIGHTS: [(V3, V3, f32); 6] = [
    (V3(-0.50, 0.62, 0.60), V3(2.4, 2.4, 2.5), 48.0),
    (V3(0.30, 0.92, 0.25), V3(1.1, 1.15, 1.3), 18.0),
    (V3(0.84, -0.34, 0.42), V3(1.5, 0.30, 0.95), 7.0),
    (V3(-0.93, -0.10, 0.34), V3(0.10, 0.95, 1.35), 9.0),
    (V3(0.05, -0.86, 0.50), V3(0.55, 0.28, 1.25), 6.0),
    (V3(0.45, 0.45, 0.77), V3(0.35, 0.35, 0.45), 30.0),
];

/// What a surface sees in direction `dir`: a bright sky, a dark horizon, a deep floor and
/// the coloured lamps. `rough` 0 is a mirror.
pub fn studio(dir: V3, rough: f32) -> V3 {
    let y = dir.1;
    let sky = V3(0.40, 0.47, 0.85).mix(V3(1.05, 1.10, 1.30), smooth(0.0, 0.85, y));
    let floor = V3(0.20, 0.12, 0.42).mix(V3(0.02, 0.025, 0.09), smooth(0.05, 0.8, -y));
    let soft = 0.03 + rough * 0.6;
    let mut color = floor.mix(sky, smooth(-soft, soft, y + 0.04));
    let horizon = 1.0 - smooth(0.0, 0.11 + rough * 0.5, (y + 0.07).abs());
    let frontal = smooth(0.7, 1.0, dir.2);
    color = color.mix(V3(0.04, 0.04, 0.15), horizon * 0.85 * (1.0 - 0.7 * frontal));
    for (light, tint, tight) in LIGHTS {
        let facing = dir.dot(light.normalize()).max(0.0);
        let spread = tight / (1.0 + rough * 8.0);
        color = color + tint * (facing.powf(spread) / (1.0 + rough * 1.5));
    }
    color
}

/// A metal of reflectance `f0` with surface normal `n`, seen head on.
pub fn metal(n: V3, f0: V3, rough: f32) -> V3 {
    let facing = n.dot(V3::VIEW).max(0.0);
    let reflected = n * (2.0 * facing) - V3::VIEW;
    let fresnel = f0 + (V3::splat(1.0) - f0) * (1.0 - facing).powi(5);
    fresnel * studio(reflected, rough)
}

/// Thin-film colours: the rainbow on a disc or a soap bubble. `t` wraps every 1.0.
pub fn iridescence(t: f32) -> V3 {
    let wave = |phase: f32| 0.5 + 0.5 * (std::f32::consts::TAU * (t + phase)).cos();
    V3(wave(0.0), wave(0.67), wave(0.33))
}

// ── Output ────────────────────────────────────────────────────────────────────

/// One sample: display-space colour, premultiplied, and coverage. Colour with no coverage
/// adds light; coverage with no colour darkens.
#[derive(Clone, Copy)]
pub struct Texel {
    pub rgb: V3,
    pub a: f32,
}

impl Texel {
    pub const CLEAR: Self = Self {
        rgb: V3::splat(0.0),
        a: 0.0,
    };

    /// An opaque surface from scene-linear light (filmic curve, then gamma).
    pub fn lit(linear: V3) -> Self {
        let film = |x: f32| {
            let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
            mapped.clamp(0.0, 1.0).powf(1.0 / 2.2)
        };
        Self {
            rgb: V3(film(linear.0), film(linear.1), film(linear.2)),
            a: 1.0,
        }
    }

    pub fn shadow(alpha: f32) -> Self {
        Self {
            rgb: V3::splat(0.0),
            a: alpha.clamp(0.0, 1.0),
        }
    }
}

/// Render an image with 2x2 supersampling. `shade` takes a position in texels.
pub fn render(width: usize, height: usize, shade: impl Fn(f32, f32) -> Texel) -> ColorImage {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let mut sum = Texel::CLEAR;
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let sample = shade(x as f32 + dx, y as f32 + dy);
                sum.rgb = sum.rgb + sample.rgb * 0.25;
                sum.a += sample.a * 0.25;
            }
            pixels.push(Color32::from_rgba_premultiplied(
                byte(sum.rgb.0),
                byte(sum.rgb.1),
                byte(sum.rgb.2),
                byte(sum.a),
            ));
        }
    }
    ColorImage::new([width, height], pixels)
}
