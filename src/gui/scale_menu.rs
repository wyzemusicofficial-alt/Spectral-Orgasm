// src/gui/scale_menu.rs
//
// GUI scale menu anchored under the wordmark, and the state it owns.

use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};

use super::settings::{self, UiSettings};
use super::theme as th;

/// State owned by the title's GUI-scale menu.
pub(super) struct ScaleMenuState {
    /// Whether the title's GUI-scale menu is open.
    open: bool,
    /// GUI scale persisted with "Set as default" (menu shows it for comparison).
    default_scale: f32,
}

impl ScaleMenuState {
    pub(super) fn new(ui_scale: f32) -> Self {
        Self {
            open: false,
            default_scale: UiSettings::clamp_scale(ui_scale),
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    pub(super) fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Fixed-scale menu drawn under the title.
    ///
    /// Lives in a foreground `Area` so its buttons win hit-testing against the band cards
    /// painted after the header. Mirrors Serum's logo menu: fixed steps plus "set default".
    pub(super) fn show(&mut self, ui: &mut egui::Ui, anchor: &Rect) {
        let current = ui.ctx().zoom_factor();

        let menu = egui::Area::new(ui.id().with("gui_scale_menu"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(Pos2::new(anchor.center().x - 92.0, anchor.bottom() + 4.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(th::BG_PANEL)
                    .stroke(egui::Stroke::new(1.0, th::NEON_BORDER))
                    .corner_radius(th::HUD_RADIUS)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(168.0);
                        ui.spacing_mut().item_spacing.y = 2.0;

                        let heading = ui.label(
                            th::caps("GUI SCALE", th::FONT_SMALL)
                                .strong()
                                .color(th::TEXT_DIM),
                        );
                        // Short accent tick under the heading, echoing the footer rule.
                        ui.painter().line_segment(
                            [
                                Pos2::new(heading.rect.left(), heading.rect.bottom() + 1.0),
                                Pos2::new(heading.rect.left() + 28.0, heading.rect.bottom() + 1.0),
                            ],
                            egui::Stroke::new(1.0, th::ACCENT.linear_multiply(0.6)),
                        );
                        ui.add_space(2.0);

                        for step in settings::UI_SCALE_STEPS {
                            let selected = (current - step).abs() < 0.005;
                            let label = format!("{:.0}%", step * 100.0);
                            if scale_menu_row(ui, label, selected, true).clicked() {
                                ui.ctx().set_zoom_factor(step);
                                self.open = false;
                            }
                        }

                        ui.add_space(4.0);
                        let (divider, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 5.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(divider.left(), divider.center().y),
                                Pos2::new(divider.right(), divider.center().y),
                            ],
                            egui::Stroke::new(1.0, th::BORDER_DIVIDER),
                        );

                        let is_default = (current - self.default_scale).abs() < 0.005;
                        let label = if is_default {
                            "Already the default".to_string()
                        } else {
                            format!("Set {:.0}% as default", current * 100.0)
                        };

                        if scale_menu_row(ui, label, false, !is_default).clicked() {
                            UiSettings::with_scale(current).save();
                            self.default_scale = UiSettings::clamp_scale(current);
                            self.open = false;
                        }
                    });
            });

        // Clicking anywhere else (or pressing Escape) dismisses the menu.
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        if ui.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if !menu.response.rect.contains(pos) && !anchor.contains(pos) {
                    self.open = false;
                }
            }
        }
    }
}

/// One 22 px menu row, painted instead of using a stock `Button` so the popup keeps the
/// HUD radius, border and typography (stock buttons use egui's theme padding/rounding).
fn scale_menu_row(
    ui: &mut egui::Ui,
    label: String,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 22.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hot = resp.hovered() && enabled;

    let fill = if selected {
        th::ACCENT.linear_multiply(0.12)
    } else if hot {
        th::BG_INSET_HOT
    } else {
        th::BG_INSET
    };
    let border = if selected {
        th::ACCENT.linear_multiply(0.45)
    } else {
        th::NEON_BORDER
    };
    let color = if !enabled {
        th::TEXT_DIM
    } else if selected {
        th::ACCENT
    } else if hot {
        th::TEXT_PRIMARY
    } else {
        th::TEXT_MUTED
    };

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    th::paint_text(
        ui,
        painter,
        Pos2::new(rect.left() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new(label).size(th::FONT_BODY).color(color),
    );

    if hot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
