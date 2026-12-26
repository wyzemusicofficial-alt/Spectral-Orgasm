// src/gui/theme.rs
//
// The single source of truth for how Spectral Orgasm looks: Y2K glass windows over a deep
// indigo field with iridescent light. Palette, metrics, fonts and text helpers live here;
// the drawn parts live in `skin.rs`.

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontData, FontFamily, FontId, Pos2, Rect, Stroke, Ui};

// ── Backdrop ──────────────────────────────────────────────────────────────────

pub const SPACE: Color32 = Color32::from_rgb(0x06, 0x08, 0x1E);
pub const ELECTRIC: Color32 = Color32::from_rgb(0x24, 0x52, 0xFF);
pub const VIOLET: Color32 = Color32::from_rgb(0x6E, 0x3C, 0xF5);
pub const ORCHID: Color32 = Color32::from_rgb(0xC8, 0x4B, 0xD8);
pub const TEAL: Color32 = Color32::from_rgb(0x12, 0xA8, 0xE0);

// ── Surfaces ──────────────────────────────────────────────────────────────────

/// Window body: navy at 80 %, so the backdrop's light shows through. Premultiplied.
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(10, 13, 40, 204);
/// Screens, readouts and slots.
pub const WELL: Color32 = Color32::from_rgb(0x04, 0x06, 0x1A);
/// An unlit gel key.
pub const KEY: Color32 = Color32::from_rgb(0x1A, 0x20, 0x55);
pub const GRID: Color32 = Color32::from_rgb(0x17, 0x1F, 0x4E);
pub const GRID_STRONG: Color32 = Color32::from_rgb(0x39, 0x48, 0x90);

// ── Chrome ────────────────────────────────────────────────────────────────────

pub const CHROME_LIGHT: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xFF);
pub const CHROME_DARK: Color32 = Color32::from_rgb(0x56, 0x5F, 0x9C);

// ── Text ──────────────────────────────────────────────────────────────────────

pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xFF);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xC3, 0xCA, 0xF5);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x98, 0xA1, 0xD6);
/// Disabled controls only.
pub const TEXT_OFF: Color32 = Color32::from_rgb(0x62, 0x6A, 0x9C);
/// Text on chrome, lit keys and title bars.
pub const INK: Color32 = Color32::from_rgb(0x08, 0x0B, 0x24);

// ── Accents ───────────────────────────────────────────────────────────────────

pub const PINK: Color32 = Color32::from_rgb(0xFF, 0x73, 0xD0);
pub const LAVENDER: Color32 = Color32::from_rgb(0xB0, 0x9C, 0xFF);
pub const CYAN: Color32 = Color32::from_rgb(0x42, 0xE2, 0xFF);
/// Web mode only.
pub const MINT: Color32 = Color32::from_rgb(0x7D, 0xFF, 0xB8);
/// Controls that belong to no band.
pub const ICE: Color32 = Color32::from_rgb(0xA9, 0xC4, 0xFF);
/// Keyboard focus outline, unlike every other accent.
pub const FOCUS: Color32 = Color32::from_rgb(0xFF, 0xE7, 0x66);

/// Low, mid and high band, in that order.
pub const BAND_COLORS: [Color32; 3] = [PINK, LAVENDER, CYAN];
pub const BAND_NAMES: [&str; 3] = ["LOW", "MID", "HIGH"];

// ── Metrics ───────────────────────────────────────────────────────────────────

/// Gap between the window edge and the page content.
pub const MARGIN: f32 = 10.0;
/// Gap between neighbouring windows.
pub const GAP: f32 = 8.0;
/// Heights of the page's rows, top to bottom. The last row takes what is left.
pub const HEADER_H: f32 = 56.0;
pub const BANDS_H: f32 = 170.0;
pub const ANALYZER_H: f32 = 240.0;
pub const UTILITY_H: f32 = 112.0;

/// Height of a window's title bar.
pub const TITLE_H: f32 = 26.0;
/// Inner padding of a window body.
pub const PAD: f32 = 12.0;
pub const WINDOW_RADIUS: u8 = 8;
/// Corner radius of keys, readouts and screens.
pub const RADIUS: u8 = 5;

// ── Typography ────────────────────────────────────────────────────────────────

/// Axis ticks and captions. Nothing in the editor is smaller.
pub const FONT_CAPTION: f32 = 11.0;
/// Control labels, keys, readouts and menu rows.
pub const FONT_LABEL: f32 = 13.0;
/// Window titles.
pub const FONT_TITLE: f32 = 15.0;
/// Product wordmark only.
const FONT_WORDMARK: f32 = 23.0;

const SEMIBOLD: &str = "semibold";
const WORDMARK: &str = "wordmark";

/// Install the embedded faces: Barlow Semi Condensed for the panel, Michroma (a wide
/// Eurostile-style face) for the wordmark. egui's own fonts stay as fallbacks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    let faces: [(&str, FontFamily, &'static [u8]); 3] = [
        (
            "barlow-medium",
            FontFamily::Proportional,
            include_bytes!("../../resources/fonts/BarlowSemiCondensed-Medium.ttf"),
        ),
        (
            "barlow-semibold",
            FontFamily::Name(SEMIBOLD.into()),
            include_bytes!("../../resources/fonts/BarlowSemiCondensed-SemiBold.ttf"),
        ),
        (
            "michroma",
            FontFamily::Name(WORDMARK.into()),
            include_bytes!("../../resources/fonts/Michroma-Regular.ttf"),
        ),
    ];
    // Hinting swallows the gap under the dot of Barlow's i at label sizes.
    let tweak = egui::FontTweak {
        hinting: Some(false),
        ..Default::default()
    };
    for (name, family, bytes) in faces {
        let data = FontData::from_static(bytes).tweak(tweak.clone());
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        let mut chain = vec![name.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
}

/// A context with the editor's fonts, for headless widget tests.
#[cfg(test)]
pub fn test_context() -> egui::Context {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ctx
}

pub fn text(label: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(label).size(size).color(color)
}

pub fn bold(label: impl Into<String>, size: f32, color: Color32) -> egui::RichText {
    text(label, size, color).family(FontFamily::Name(SEMIBOLD.into()))
}

pub fn wordmark_font() -> FontId {
    FontId::new(FONT_WORDMARK, FontFamily::Name(WORDMARK.into()))
}

/// Paint `text` at `pos`, aligned by `align`. Returns the rectangle it occupies, so callers
/// can place adjacent glyphs against the real text.
pub fn paint_text(
    ui: &Ui,
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: impl Into<egui::WidgetText>,
) -> Rect {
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
    ui: &Ui,
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    max_width: f32,
    text: impl Into<egui::WidgetText>,
) -> Rect {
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
    pos: Pos2,
    align: Align2,
    galley: Arc<egui::Galley>,
) -> Rect {
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, TEXT);
    rect
}

/// Map egui's stock widgets (preset name field, list scroll bar, tooltips) onto the palette.
///
/// Called once from `SpectralOrgasmEditor::build()`. Both styles are patched so a host that
/// advertises a light system theme cannot flip the editor.
pub fn apply_visuals(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT);
        v.panel_fill = SPACE;
        v.window_fill = KEY;
        v.window_stroke = Stroke::new(1.0, ICE);
        v.window_corner_radius = CornerRadius::same(RADIUS);
        v.menu_corner_radius = CornerRadius::same(RADIUS);
        v.extreme_bg_color = WELL;
        v.faint_bg_color = KEY;

        v.selection.bg_fill = VIOLET;
        v.selection.stroke = Stroke::new(1.0, TEXT);
        v.text_cursor.stroke = Stroke::new(1.5, CYAN);

        for widget in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.bg_fill = KEY;
            widget.weak_bg_fill = KEY;
            widget.bg_stroke = Stroke::new(1.0, CHROME_DARK);
            widget.fg_stroke = Stroke::new(1.0, TEXT_SOFT);
            widget.corner_radius = CornerRadius::same(RADIUS);
        }

        let scroll = &mut s.spacing.scroll;
        scroll.floating = false;
        scroll.bar_width = 8.0;
        scroll.bar_inner_margin = 4.0;
        scroll.bar_outer_margin = 0.0;
        scroll.foreground_color = true;
    });
}
