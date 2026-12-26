// src/gui/header.rs
//
// Top row: logo and wordmark (which opens the GUI-scale menu), then the preset strip.

use egui::epaint::PathStroke;
use egui::{Pos2, Rect, Sense, Shape, Vec2};

use super::{skin, sprites, theme as th, SpectralOrgasmEditor};

/// Height of the preset strip.
const PRESET_H: f32 = 36.0;

pub(super) fn show(ui: &mut egui::Ui, rect: Rect, editor: &mut SpectralOrgasmEditor) {
    let painter = ui.painter_at(rect.expand(8.0));

    let logo = Vec2::splat(54.0);
    sprites::logo(
        &painter,
        Rect::from_center_size(Pos2::new(rect.left() + 25.0, rect.center().y), logo),
    );

    // The wordmark doubles as the GUI-scale menu button (Serum's logo menu equivalent), so
    // the click target hugs the drawn text.
    let text_rect = sprites::wordmark(&painter, Pos2::new(rect.left() + 58.0, rect.top() + 18.0));
    swoosh(&painter, text_rect);

    let title_rect = text_rect.expand2(Vec2::new(10.0, 10.0));
    let title_resp = ui.interact(title_rect, ui.id().with("gui_scale_button"), Sense::click());
    if title_resp.clicked() {
        editor.scale_menu.toggle();
    }
    if title_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    skin::chevron(
        &painter,
        Pos2::new(text_rect.right() + 24.0, text_rect.center().y + 1.0),
        editor.scale_menu.is_open(),
        if title_resp.hovered() {
            th::CYAN
        } else {
            th::TEXT_SOFT
        },
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(text_rect.left(), rect.top() + 45.0),
        egui::Align2::LEFT_CENTER,
        th::text(
            concat!(
                "3-Band Transient Shaper • by J-HYE • v",
                env!("CARGO_PKG_VERSION")
            ),
            th::FONT_LABEL,
            th::TEXT_SOFT,
        ),
    );

    // The preset strip shares the row with the brand.
    let left = (text_rect.right() + 40.0)
        .max(rect.left() + 320.0)
        .min(rect.right() - 360.0);
    let preset_rect = Rect::from_min_max(
        Pos2::new(left, rect.center().y - PRESET_H * 0.5),
        Pos2::new(rect.right(), rect.center().y + PRESET_H * 0.5),
    );
    editor
        .presets
        .show(ui, preset_rect, &editor.params, editor.gui_ctx.as_ref());

    if editor.scale_menu.is_open() {
        editor.scale_menu.show(ui, &title_rect);
    }
}

/// The tapering orbit stroke under the wordmark, and a star off its last letter.
fn swoosh(painter: &egui::Painter, word: Rect) {
    const STEPS: usize = 40;
    let start = Pos2::new(word.left() - 6.0, word.bottom() + 5.0);
    let bend = Pos2::new(word.center().x + 40.0, word.bottom() + 13.0);
    let end = Pos2::new(word.right() + 12.0, word.bottom() - 4.0);
    let points = (0..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            start.lerp(bend, t).lerp(bend.lerp(end, t), t)
        })
        .collect();
    let stroke = PathStroke::new_uv(1.4, move |bounds: Rect, p: Pos2| {
        let t = (p.x - bounds.left()) / bounds.width();
        skin::mix(th::PINK, th::CYAN, t).gamma_multiply((t * 3.0).min(1.0))
    });
    painter.add(Shape::line(points, stroke));
    let star = Pos2::new(word.right() + 8.0, word.top() - 2.0);
    skin::sparkle(painter, star, 9.0, th::CHROME_LIGHT);
}
