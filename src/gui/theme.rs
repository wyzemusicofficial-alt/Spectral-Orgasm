// src/gui/theme.rs
//
// The single source of truth for how Spectral Orgasm looks: palette, spacing, panel
// framing and text helpers. Every other GUI module builds on these so panels, cards and
// widgets stay visually consistent instead of each one inventing its own margins.

use egui::{
    Color32, CornerRadius, Frame, Margin, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2,
};

// ── Surfaces ──────────────────────────────────────────────────────────────────

/// Standard panel body (rack, accordion contents, cards use their band tint).
pub const BG_PANEL: Color32 = Color32::from_rgb(0x0F, 0x13, 0x1D);
/// Slightly raised surface used for accordion headers.
pub const BG_HEADER: Color32 = Color32::from_rgb(0x0D, 0x10, 0x18);
/// Recessed surface: readout pills, value badges, graph canvas.
pub const BG_INSET: Color32 = Color32::from_rgb(0x0A, 0x0E, 0x16);
/// Hover fill for inset controls that sit on `BG_INSET` (preset dropdown, menu rows).
pub const BG_INSET_HOT: Color32 = Color32::from_rgb(0x1A, 0x1E, 0x2A);
/// Held (pointer-down) fill for inset controls: darker and more saturated than hover.
pub const BG_INSET_PRESSED: Color32 = Color32::from_rgb(0x10, 0x22, 0x32);
/// Graph plotting area, darker still so the spectrum reads clearly.
pub const BG_GRAPH: Color32 = Color32::from_rgb(0x06, 0x09, 0x0F);

/// Hover fill for accordion header rows.
pub const BG_HEADER_HOT: Color32 = Color32::from_rgb(0x12, 0x16, 0x21);
/// Held (pointer-down) fill for accordion header rows.
pub const BG_HEADER_PRESSED: Color32 = Color32::from_rgb(0x0E, 0x1E, 0x2D);

/// Fainter rule for internal dividers between rack columns.
pub const BORDER_DIVIDER: Color32 = Color32::from_rgb(0x16, 0x1B, 0x29);

// ── Sliders & toggles ─────────────────────────────────────────────────────────

/// Unfilled part of a horizontal parameter slider.
pub const SLIDER_TRACK: Color32 = Color32::from_rgb(0x1A, 0x1F, 0x2E);
/// Slider handle: neutral glass, slightly brighter while hovered/dragged.
pub const SLIDER_HANDLE: Color32 = Color32::from_rgb(0xD8, 0xDE, 0xE9);
pub const SLIDER_HANDLE_HOT: Color32 = Color32::from_rgb(0xE7, 0xEC, 0xF5);
/// Inner dot of the slider handle.
pub const SLIDER_HANDLE_CORE: Color32 = Color32::from_rgb(0x8A, 0x90, 0x9E);
/// Toggle in its off state (and its hover fill).
pub const TOGGLE_OFF: Color32 = Color32::from_rgb(0x14, 0x17, 0x20);

// ── Band identities ───────────────────────────────────────────────────────────

/// Visual identity of one crossover band: accent line, tinted card fill, card border.
pub struct BandTheme {
    pub name: &'static str,
    pub accent: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
}

pub const LOW_BAND: BandTheme = BandTheme {
    name: "LOW",
    accent: Color32::from_rgb(0x38, 0xBD, 0xF8),
    card_bg: Color32::from_rgb(0x0C, 0x19, 0x2A),
    card_border: Color32::from_rgb(0x18, 0x3C, 0x62),
};

pub const MID_BAND: BandTheme = BandTheme {
    name: "MID",
    accent: Color32::from_rgb(0xC0, 0x84, 0xFC),
    card_bg: Color32::from_rgb(0x1C, 0x12, 0x2E),
    card_border: Color32::from_rgb(0x4C, 0x2A, 0x70),
};

pub const HIGH_BAND: BandTheme = BandTheme {
    name: "HIGH",
    accent: Color32::from_rgb(0xF8, 0x71, 0x71),
    card_bg: Color32::from_rgb(0x28, 0x12, 0x16),
    card_border: Color32::from_rgb(0x62, 0x22, 0x2C),
};

// ── Accents & text ────────────────────────────────────────────────────────────

pub const ACCENT: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
pub const ACCENT_WEB: Color32 = Color32::from_rgb(0x2D, 0xD4, 0xBF);

/// Translucent wash under the spectrum trace: LOW cyan at ~9 % alpha (premultiplied).
pub const SPECTRUM_FILL: Color32 = Color32::from_rgba_premultiplied(0x05, 0x10, 0x15, 0x16);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);

// ── Typography ────────────────────────────────────────────────────────────────

/// Smallest tier: axis ticks, mode captions.
pub const FONT_MICRO: f32 = 8.5;
/// Footer, version, band subtitles.
pub const FONT_SMALL: f32 = 9.0;
/// Row labels, plot readouts, menu heading.
pub const FONT_LABEL: f32 = 9.5;
/// Buttons, value pills, column headings.
pub const FONT_BODY: f32 = 10.0;
/// Accordion titles and panel headings.
pub const FONT_HEADING: f32 = 11.0;
/// Band names in the card headers.
pub const FONT_BAND: f32 = 14.0;
/// Product wordmark only.
pub const FONT_WORDMARK: f32 = 21.0;

// ── Metrics ───────────────────────────────────────────────────────────────────

/// Inner padding of a standard panel.
pub const MARGIN: i8 = 12;
/// Horizontal gutter between side-by-side blocks.
pub const GAP: f32 = 10.0;
/// Vertical gap between major sections.
pub const SECTION_GAP: f32 = 10.0;
/// Breathing room between the window edge and the interface.
pub const ROOT_MARGIN: i8 = 14;

// ── Neon HUD ──────────────────────────────────────────────────────────────────

/// App background gradient: near-black at the top, faint navy at the bottom.
pub const BG_TOP: Color32 = Color32::from_rgb(0x05, 0x07, 0x0C);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(0x0A, 0x0E, 0x17);

/// Resting 1 px border of a HUD surface.
pub const NEON_BORDER: Color32 = Color32::from_rgb(0x1E, 0x3A, 0x4D);

/// HUD panels use sharper corners than the legacy cards.
pub const HUD_RADIUS: u8 = 4;
/// Inner-glow wash and lip, as multipliers of the surface accent.
pub const HUD_GLOW_WASH: f32 = 0.05;
pub const HUD_GLOW_LIP: f32 = 0.16;
pub const HUD_GLOW_INSET: f32 = 3.0;

/// Title bloom: offset copies of the wordmark at this alpha.
pub const TITLE_GLOW_ALPHA: f32 = 0.22;
pub const TITLE_GLOW_RADIUS: f32 = 1.5;

/// Fake bloom: each halo layer multiplies the accent's opacity by this much. Two halo
/// layers plus the core stroke is the budget — dense paths must not stack more.
pub const GLOW_WIDE_ALPHA: f32 = 0.10;
pub const GLOW_TIGHT_ALPHA: f32 = 0.28;
/// Extra width added to each halo layer, in points.
pub const GLOW_SPREAD: f32 = 4.0;

/// HUD corner brackets: short L-shaped ticks drawn just inside a surface's edge.
pub const BRACKET_LEN: f32 = 10.0;
pub const BRACKET_WIDTH: f32 = 1.0;
pub const BRACKET_INSET: f32 = 4.0;

/// Procedural scanline tint: white at ≈2.4 % alpha, safely under the 4 % ceiling.
pub const SCANLINE_TINT: Color32 = Color32::from_rgba_premultiplied(0x06, 0x06, 0x06, 0x06);
pub const SCANLINE_GAP: f32 = 4.0;

/// Footer: length of the accent tick overlaid on the hairline rule.
pub const FOOTER_TICK_LEN: f32 = 96.0;

// ── Analyzer plot ─────────────────────────────────────────────────────────────

/// Faint dB/frequency grid lines across the spectrum plot canvas.
pub const PLOT_GRID: Color32 = Color32::from_rgba_premultiplied(0x18, 0x1F, 0x30, 0x60);
/// The 0 dB reference line, tinted cyan so the eye can anchor on it.
pub const PLOT_ZERO: Color32 = Color32::from_rgba_premultiplied(0x2A, 0x60, 0x80, 0x90);
/// Translucent backing behind the crossover frequency readout pills.
/// Premultiplied form of sRGBA `(0x08, 0x0B, 0x14)` at 80 % — `from_rgba_unmultiplied`
/// is not `const`, so the product is written out here.
pub const FREQ_LABEL_BG: Color32 = Color32::from_rgba_premultiplied(0x06, 0x09, 0x10, 0xCC);

/// Crossover handle bloom: a faint, wider disc under the handle's halo disc, in the
/// band colour — the circle equivalent of the knob's stacked arc halos.
pub const HANDLE_BLOOM_R: f32 = 17.0;
pub const HANDLE_BLOOM_ALPHA: f32 = 0.04;

// ── Knobs ─────────────────────────────────────────────────────────────────────

/// Glass disc: slightly lighter at the centre, falling off to the chassis black.
pub const KNOB_FACE_CENTER: Color32 = Color32::from_rgb(0x15, 0x1C, 0x2A);
pub const KNOB_FACE_EDGE: Color32 = Color32::from_rgb(0x05, 0x07, 0x0C);
pub const KNOB_RIM: Color32 = Color32::from_rgb(0x24, 0x30, 0x44);
/// Unfilled part of the value arc.
pub const KNOB_TRACK: Color32 = Color32::from_rgb(0x16, 0x1D, 0x2B);
/// Tick ring: minor ticks, and the longer ticks at 0 / 25 / 50 / 75 / 100 %.
pub const KNOB_TICK: Color32 = Color32::from_rgb(0x2E, 0x3C, 0x51);
pub const KNOB_TICK_MAJOR: Color32 = Color32::from_rgb(0x55, 0x6C, 0x86);

/// Number of ticks around the 270° sweep (24 intervals).
pub const KNOB_TICK_COUNT: usize = 25;
/// Every Nth tick is long and bright.
pub const KNOB_TICK_MAJOR_EVERY: usize = 5;
pub const KNOB_TICK_INSET: f32 = 3.5;
pub const KNOB_TICK_LEN: f32 = 3.5;
pub const KNOB_TICK_LEN_MAJOR: f32 = 6.0;

/// Glass-disc mesh resolution.
pub const KNOB_GLASS_SEGMENTS: u32 = 48;

/// Arc: centre-line inset from the disc edge, stroke width, and the three halo alphas
/// (tight → wide). The core stroke is drawn last at full accent opacity.
pub const KNOB_ARC_INSET: f32 = 11.5;
pub const KNOB_ARC_W: f32 = 3.0;
pub const KNOB_ARC_GLOW_TIGHT: f32 = 0.30;
pub const KNOB_ARC_GLOW_MID: f32 = 0.16;
pub const KNOB_ARC_GLOW_WIDE: f32 = 0.07;
/// Halo layers add this much width each.
pub const KNOB_ARC_GLOW_STEP: f32 = 3.0;

/// Indicator line: starts at this fraction of the radius, ends just inside the arc.
pub const KNOB_INDICATOR_START: f32 = 0.20;
pub const KNOB_INDICATOR_GAP: f32 = 3.5;
pub const KNOB_INDICATOR_W: f32 = 2.0;
/// Hover / drag brightens the halo alphas by this factor; a held press pushes it further.
pub const KNOB_HOT_GAIN: f32 = 1.7;
pub const KNOB_PRESSED_GAIN: f32 = 2.1;

// ── Interaction states ────────────────────────────────────────────────────────

/// Paint colour for rest / hover / held: each step one shade brighter than the last.
///
/// Every painted control uses this instead of nesting the same three-way choice inline.
pub fn state_color(
    rest: Color32,
    hot: Color32,
    held: Color32,
    hovered: bool,
    down: bool,
) -> Color32 {
    if down {
        held
    } else if hovered {
        hot
    } else {
        rest
    }
}

// ── Frames ────────────────────────────────────────────────────────────────────

/// Frame whose bottom corners are squared off: the body of an opened accordion.
///
/// Uses the HUD border (`NEON_BORDER`, `HUD_RADIUS`) so it joins the header bar above
/// it: both square off the seam and share the same edge colour. The seam itself is
/// hidden afterwards by [`seam_blend`].
pub fn attached_bottom() -> Frame {
    Frame::new()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, NEON_BORDER))
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: HUD_RADIUS,
            se: HUD_RADIUS,
        })
        .inner_margin(Margin::same(MARGIN))
}

// ── Text helpers ──────────────────────────────────────────────────────────────

/// All-caps label with the small amount of tracking the HUD headings use.
///
/// egui applies no tracking by default, which makes 8–10 pt capitals read as a solid
/// block; half a point per glyph is enough to open them up without changing layout math.
pub fn caps(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text)
        .size(size)
        .extra_letter_spacing(0.5)
}

/// Paint text at `pos` with the styling (size, weight, colour) carried by the text itself.
///
/// `Painter::text` only accepts plain `ToString` values, so styled text has to be laid out
/// into a galley first. The galley is then positioned manually, which gives the same
/// control as a `Label` but at an exact rectangle.
/// Returns the rectangle the text actually occupies, so callers can align adjacent
/// glyphs (chevrons, badges) to the text instead of to a guessed box.
pub fn paint_text(
    ui: &egui::Ui,
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    text: impl Into<egui::WidgetText>,
) -> egui::Rect {
    let galley = text
        .into()
        .into_galley(ui, None, f32::INFINITY, egui::FontSelection::Default);
    paint_galley(painter, pos, align, galley)
}

/// Like [`paint_text`], but truncates a single line with an ellipsis to `max_width`.
///
/// Used for user-provided strings (preset names) that must not spill over neighbouring
/// controls.
pub fn paint_text_truncated(
    ui: &egui::Ui,
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    max_width: f32,
    text: impl Into<egui::WidgetText>,
) -> egui::Rect {
    let galley = text.into().into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        max_width.max(0.0),
        egui::FontSelection::Default,
    );
    paint_galley(painter, pos, align, galley)
}

fn paint_galley(
    painter: &egui::Painter,
    pos: egui::Pos2,
    align: egui::Align2,
    galley: std::sync::Arc<egui::Galley>,
) -> egui::Rect {
    let size = galley.size();
    let [ax, ay] = align.0;
    let x = match ax {
        egui::Align::Min => pos.x,
        egui::Align::Center => pos.x - size.x * 0.5,
        egui::Align::Max => pos.x - size.x,
    };
    let y = match ay {
        egui::Align::Min => pos.y,
        egui::Align::Center => pos.y - size.y * 0.5,
        egui::Align::Max => pos.y - size.y,
    };

    painter.galley(egui::Pos2::new(x, y), galley, TEXT_MUTED);
    egui::Rect::from_min_size(egui::Pos2::new(x, y), size)
}

/// Painted chevron for accordion headers.
///
/// Drawn as a vector triangle rather than a text glyph: `▸`/`▾` are missing from egui's
/// default font set and show up as tofu boxes.
pub fn chevron(painter: &egui::Painter, center: egui::Pos2, size: f32, open: bool, color: Color32) {
    let points = if open {
        vec![
            egui::pos2(center.x - size, center.y - size * 0.55),
            egui::pos2(center.x + size, center.y - size * 0.55),
            egui::pos2(center.x, center.y + size * 0.7),
        ]
    } else {
        vec![
            egui::pos2(center.x - size * 0.45, center.y - size),
            egui::pos2(center.x - size * 0.45, center.y + size),
            egui::pos2(center.x + size * 0.75, center.y),
        ]
    };

    painter.add(egui::epaint::PathShape {
        points,
        closed: true,
        fill: color,
        stroke: egui::Stroke::NONE.into(),
    });
}

// ── Neon drawing helpers ─────────────────────────────────────────────────────

/// Draw a polyline with two stacked low-alpha halo strokes under the solid core.
///
/// egui has no blur or additive blending, so bloom is faked by widening and fading
/// copies. Two halo layers is the documented budget; keep dense paths (analyzer curves)
/// to this limit for CPU.
pub fn glow_stroke(painter: &Painter, points: &[Pos2], color: Color32, width: f32) {
    if points.len() < 2 {
        return;
    }
    painter.add(Shape::line(
        points.to_vec(),
        Stroke::new(
            width + GLOW_SPREAD * 2.0,
            color.linear_multiply(GLOW_WIDE_ALPHA),
        ),
    ));
    painter.add(Shape::line(
        points.to_vec(),
        Stroke::new(width + GLOW_SPREAD, color.linear_multiply(GLOW_TIGHT_ALPHA)),
    ));
    painter.add(Shape::line(points.to_vec(), Stroke::new(width, color)));
}

/// Fill `rect` with a vertical two-stop gradient as one quad mesh.
///
/// egui has no gradient brush; a four-vertex mesh with per-vertex colours is exact and
/// costs one draw call.
pub fn vertical_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Four short L-shaped ticks just inside the corners of `rect`, in place of a heavy box.
pub fn corner_brackets(painter: &Painter, rect: Rect, color: Color32) {
    let r = rect.shrink(BRACKET_INSET);
    let len = BRACKET_LEN.min(r.width() * 0.25).min(r.height() * 0.25);
    let stroke = Stroke::new(BRACKET_WIDTH, color);
    for (corner, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([corner, Pos2::new(corner.x + dx * len, corner.y)], stroke);
        painter.line_segment([corner, Pos2::new(corner.x, corner.y + dy * len)], stroke);
    }
}

/// Faint procedural scanlines across `rect`. Optional chassis texture, kept sub-4 %.
pub fn scanlines(painter: &Painter, rect: Rect) {
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, SCANLINE_TINT),
        );
        y += SCANLINE_GAP;
    }
}

/// 1 px HUD border, faint inner glow and accent lip around an already-filled surface,
/// with an explicit corner radius, for surfaces that butt against another one (an open
/// accordion header squares its bottom corners off against the body below).
pub fn hud_surface_with_radius(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    border: Color32,
    accent: Color32,
) {
    let wash_radius = CornerRadius {
        nw: radius.nw.saturating_sub(HUD_GLOW_INSET as u8),
        ne: radius.ne.saturating_sub(HUD_GLOW_INSET as u8),
        sw: radius.sw.saturating_sub(HUD_GLOW_INSET as u8),
        se: radius.se.saturating_sub(HUD_GLOW_INSET as u8),
    };
    // `Inside`: the border must not be half-clipped by the surface's own `painter_at`
    // rect (which made every outer edge render at roughly half opacity).
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(HUD_GLOW_INSET),
        wash_radius,
        Stroke::new(3.0, accent.linear_multiply(HUD_GLOW_WASH)),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect.shrink(1.5),
        radius,
        Stroke::new(1.0, accent.linear_multiply(HUD_GLOW_LIP)),
        egui::StrokeKind::Inside,
    );
}

/// [`hud_surface_with_radius`] at the standard `HUD_RADIUS`, plus corner brackets.
///
/// `border` is the neutral edge; `accent` tints the glow and (via `bracket`) the ticks.
pub fn hud_surface(
    painter: &Painter,
    rect: Rect,
    border: Color32,
    accent: Color32,
    bracket: Color32,
) {
    hud_surface_with_radius(
        painter,
        rect,
        CornerRadius::same(HUD_RADIUS),
        border,
        accent,
    );
    corner_brackets(painter, rect, bracket);
}

/// Hide the boundary between an open accordion header and the body below it.
///
/// Both surfaces stroke their own seam (the header its bottom border and accent lip, the
/// body its top border), so a 3 px band of `BG_PANEL` is painted over the join after the
/// body has been drawn. Horizontally inset so the rounded outer corners survive.
pub fn seam_blend(painter: &Painter, header: Rect, body: Rect) {
    let y = header.bottom().min(body.top());
    let band = Rect::from_min_max(
        Pos2::new(header.left() + 2.0, y - 2.0),
        Pos2::new(header.right() - 2.0, y + 1.5),
    );
    painter.rect_filled(band, 0.0, BG_PANEL);
}

/// Map egui's stock widget, scrollbar and selection visuals onto the palette.
///
/// Almost every control is hand-painted, but a few built-ins remain: the preset name
/// `TextEdit`, the scroll bar (shown when the window is shorter than the page, e.g. at
/// 200 % zoom on a 1440p screen) and tooltips. Without this they would use egui's default
/// grey theme inside an otherwise neon chassis.
///
/// Called once from `SpectralOrgasmEditor::build()`. Both the dark and light styles are
/// patched so a host that advertises a light system theme cannot flip the editor.
pub fn apply_visuals(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT_PRIMARY);
        v.panel_fill = BG_TOP;
        v.window_fill = BG_PANEL;
        v.window_stroke = Stroke::new(1.0, NEON_BORDER);
        v.window_corner_radius = CornerRadius::same(HUD_RADIUS);
        v.menu_corner_radius = CornerRadius::same(HUD_RADIUS);
        v.extreme_bg_color = BG_INSET;
        v.faint_bg_color = BG_HEADER;

        v.selection.bg_fill = ACCENT.linear_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, TEXT_PRIMARY);

        v.widgets.noninteractive.bg_fill = BG_PANEL;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, NEON_BORDER);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(HUD_RADIUS);

        v.widgets.inactive.bg_fill = BG_INSET;
        v.widgets.inactive.weak_bg_fill = BG_INSET;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, NEON_BORDER);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_MUTED);
        v.widgets.inactive.corner_radius = CornerRadius::same(HUD_RADIUS);

        v.widgets.hovered.bg_fill = BG_INSET_HOT;
        v.widgets.hovered.weak_bg_fill = BG_INSET_HOT;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.linear_multiply(0.6));
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.hovered.corner_radius = CornerRadius::same(HUD_RADIUS);

        v.widgets.active.bg_fill = BG_INSET_HOT;
        v.widgets.active.weak_bg_fill = BG_INSET_HOT;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.corner_radius = CornerRadius::same(HUD_RADIUS);

        v.widgets.open.bg_fill = BG_INSET_HOT;
        v.widgets.open.weak_bg_fill = BG_INSET_HOT;
        v.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT.linear_multiply(0.6));
        v.widgets.open.fg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.open.corner_radius = CornerRadius::same(HUD_RADIUS);

        // Solid (space-taking) rather than floating: a floating bar overlaps the right
        // edge of the footer version and the preset bar's IMPORT button when the host
        // clamps the window height. With no bar shown the layout is unchanged.
        let scroll = &mut s.spacing.scroll;
        scroll.floating = false;
        scroll.bar_width = 8.0;
        scroll.bar_inner_margin = 4.0;
        scroll.bar_outer_margin = 0.0;
        scroll.foreground_color = true;
    });
}

/// Paint a wordmark with a soft bloom: four low-alpha offset copies, then the text.
pub fn glow_text(
    ui: &Ui,
    painter: &Painter,
    pos: Pos2,
    align: egui::Align2,
    text: egui::RichText,
    glow: Color32,
) -> Rect {
    for offset in [
        Vec2::new(-TITLE_GLOW_RADIUS, 0.0),
        Vec2::new(TITLE_GLOW_RADIUS, 0.0),
        Vec2::new(0.0, -TITLE_GLOW_RADIUS),
        Vec2::new(0.0, TITLE_GLOW_RADIUS),
    ] {
        paint_text(ui, painter, pos + offset, align, text.clone().color(glow));
    }
    paint_text(ui, painter, pos, align, text)
}
