// src/gui/mod.rs
//
// Editor layout for Spectral Orgasm.
//
// The UI is split into four layers:
//   theme.rs     palette, spacing, panel framing, text helpers
//   widgets.rs   knobs, sliders, toggles, accordion headers, band cards
//   analyzer.rs  spectrum plot + interactive crossover handles
//   this file    section order and the page-level layout
//
// Sections allocate fixed rectangles and paint into them rather than relying on nested
// auto-layout. That is deliberate: the previous implementation fought egui's auto-layout
// (`set_width` inside frames inside horizontal rows) and ended up squeezing two of the
// three band cards and the whole OUTPUT section off-screen.

mod analyzer;
pub mod settings;
mod theme;
mod widgets;

/// Logical size the layout is designed for at 100 % GUI scale.
pub const BASE_WIDTH: f32 = 1180.0;
pub const BASE_HEIGHT: f32 = 820.0;

use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use atomic_float::AtomicF32;
use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug::prelude::FloatParam;
use nice_plug_egui::baseview::{HandlerError, PlatformHandle};
use nice_plug_egui::{Frame, NiceEguiApp};

use self::analyzer::CrossoverHandle;
use self::settings::UiSettings;
use self::theme as th;
use self::widgets as w;
use crate::params::SpectralOrgasmParams;
use crate::presets::{Preset, PresetInfo, SharedPresetManager};
use crate::spectrum::SpectrumAnalyzer;

/// Height of the utility rack (envelope / output / modes).
const RACK_H: f32 = 116.0;

// ═══════════════════════════════════════════════════════════════════════════════
//  Editor
// ═══════════════════════════════════════════════════════════════════════════════

/// State for the editor window. Created once in `SpectralOrgasm::default()` and moved into
/// the editor the first time the host opens it.
pub struct SpectralOrgasmEditor {
    params: Arc<SpectralOrgasmParams>,
    analyzer: SpectrumAnalyzer,
    /// Shared with the plugin so the GUI axis knows the current sample rate.
    sample_rate: Arc<AtomicF32>,
    /// Captured in `build()`, used to issue parameter changes from widgets.
    gui_ctx: Option<GuiContext>,
    /// Preset manager for save/load/delete/import.
    preset_manager: Option<SharedPresetManager>,
    /// Cached preset list for the dropdown.
    preset_list: Vec<PresetInfo>,
    /// Whether the preset dropdown is open.
    preset_dropdown_open: bool,
    /// Filename of the currently selected preset (for DELETE).
    preset_selected: Option<String>,
    /// Text input for saving a new preset.
    preset_save_name: String,
    /// Whether the Web-mode comb section is expanded.
    web_open: bool,
    /// Whether the advanced (safety clip / DC blocker) section is expanded.
    advanced_open: bool,
    /// Crossover handle currently being dragged in the analyzer.
    dragging_crossover: Option<CrossoverHandle>,
    /// Whether the title's GUI-scale menu is open.
    gui_menu_open: bool,
    /// GUI scale persisted with "Set as default" (menu shows it for comparison).
    ui_scale_default: f32,
    /// Editor window handle, captured while the editor is open (used to parent native dialogs).
    window_handle: Option<PlatformHandle>,
    /// Receives the result of a background preset-import dialog, if one is pending.
    import_pending: Option<mpsc::Receiver<Option<std::path::PathBuf>>>,
}

impl SpectralOrgasmEditor {
    pub fn new(
        params: Arc<SpectralOrgasmParams>,
        analyzer: SpectrumAnalyzer,
        sample_rate: Arc<AtomicF32>,
        ui_scale: f32,
    ) -> Self {
        // Initialize preset manager (fail silently if unavailable)
        let preset_manager = SharedPresetManager::new().ok();
        let preset_list = preset_manager
            .as_ref()
            .and_then(|m| m.list_presets().ok())
            .unwrap_or_default();

        Self {
            params,
            analyzer,
            sample_rate,
            gui_ctx: None,
            preset_manager,
            preset_list,
            preset_dropdown_open: false,
            preset_selected: None,
            preset_save_name: String::new(),
            web_open: false,
            advanced_open: false,
            dragging_crossover: None,
            gui_menu_open: false,
            ui_scale_default: UiSettings::clamp_scale(ui_scale),
            window_handle: None,
            import_pending: None,
        }
    }
}

impl NiceEguiApp for SpectralOrgasmEditor {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        gui_ctx: GuiContext,
        frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        // Stock egui widgets (text field, scroll bar, tooltips) use the same palette.
        th::apply_visuals(&egui_ctx);
        self.gui_ctx = Some(gui_ctx);
        // Keep the editor window handle so native dialogs can be owned by the plugin window.
        self.window_handle = Some(frame.baseview_window().platform_handle());
        Ok(())
    }

    fn editor_closed(&mut self) {
        // The dialog thread (if any) owns a clone of this handle and exits when its
        // mpsc sender drops after the dialog closes; clear our side so we never hand
        // out a stale handle. Drop any pending receiver so a late result is ignored
        // rather than applied after reopen.
        self.window_handle = None;
        self.import_pending = None;
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        // Drain the ring buffer and recompute the spectrum (GUI thread only).
        self.analyzer.process_fft();

        th::vertical_gradient(ui.painter(), ui.max_rect(), th::BG_TOP, th::BG_BOTTOM);
        // Very faint chassis texture. Panels paint over it, so it only shows in the gutters.
        th::scanlines(ui.painter(), ui.max_rect());

        // ~60 Hz updates keep the analyzer smooth without free-running the CPU.
        ui.ctx().request_repaint_after(Duration::from_millis(16));

        ui.spacing_mut().item_spacing = Vec2::new(th::GAP, 0.0);
        // Layout budget: the page must fit the default window without a scrollbar.
        // At 100 % the content viewport ends at y = 806 (BASE_HEIGHT minus window chrome
        // and ROOT_MARGIN), so the footer bottom must stay at or above that. Vertical
        // rhythm comes from explicit `add_space` calls because item_spacing.y is 0.

        // Clone so the parameter setter no longer borrows `self`; widgets then borrow
        // individual fields freely.
        let gui = self.gui_ctx.clone();

        egui::Frame::new()
            .inner_margin(egui::Margin::same(th::ROOT_MARGIN))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    header(ui, self);

                    let Some(gui) = gui else { return };
                    let setter = gui.param_setter();

                    let low_freq = self.params.low_freq.value();
                    let high_freq = self.params.high_freq.value();

                    // 1. Band cards.
                    ui.add_space(th::SECTION_GAP);
                    band_cards(ui, &self.params, &setter, low_freq, high_freq);

                    // 2. Integrated spectrum & crossover.
                    ui.add_space(th::SECTION_GAP);
                    let salt = ui.id().with("analyzer");
                    analyzer::show(
                        ui,
                        salt,
                        &mut self.dragging_crossover,
                        analyzer::AnalyzerInput {
                            db_bins: &self.analyzer.db_bins,
                            sample_rate: self.sample_rate.load(Ordering::Relaxed),
                            setter: &setter,
                            low: &self.params.low_freq,
                            high: &self.params.high_freq,
                            low_freq,
                            high_freq,
                        },
                    );

                    // 3. Utility rack.
                    ui.add_space(th::SECTION_GAP);
                    rack(ui, &self.params, &setter);

                    // 4. Web-mode comb controls.
                    ui.add_space(th::SECTION_GAP);
                    let salt = ui.id().with("acc_web");
                    let header_rect = w::accordion_header(
                        ui,
                        salt,
                        "WEB MODE CONTROLS",
                        self.web_open,
                        th::ACCENT_WEB,
                        &mut self.web_open,
                    );
                    if self.web_open {
                        let body_rect = web_body(ui, &self.params, &setter);
                        th::seam_blend(ui.painter(), header_rect, body_rect);
                    }

                    // 5. Advanced.
                    ui.add_space(6.0);
                    let salt = ui.id().with("acc_advanced");
                    let header_rect = w::accordion_header(
                        ui,
                        salt,
                        "ADVANCED",
                        self.advanced_open,
                        th::ACCENT,
                        &mut self.advanced_open,
                    );
                    if self.advanced_open {
                        let body_rect = advanced_body(ui, &self.params, &setter);
                        th::seam_blend(ui.painter(), header_rect, body_rect);
                    }

                    ui.add_space(th::SECTION_GAP);
                    footer(ui);
                });
            });

        // The grip lives outside the scroll area so it stays pinned to the window corner.
        ui_scale_grip(ui);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Header
// ═══════════════════════════════════════════════════════════════════════════════

fn header(ui: &mut egui::Ui, editor: &mut SpectralOrgasmEditor) {
    const H: f32 = 48.0;
    let (rect, _response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), H), Sense::hover());
    let painter = ui.painter_at(rect);

    // Brand block, left aligned. The wordmark doubles as the GUI-scale menu button
    // (Serum's logo menu equivalent), so the click target hugs the drawn text.
    let text_rect = th::glow_text(
        ui,
        &painter,
        Pos2::new(rect.left() + 2.0, rect.center().y - 7.0),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new("SPECTRAL ORGASM")
            .size(th::FONT_WORDMARK)
            .strong()
            .color(th::ACCENT),
        th::ACCENT.linear_multiply(th::TITLE_GLOW_ALPHA),
    );
    let title_rect = text_rect.expand2(Vec2::new(10.0, 7.0));
    let title_resp = ui.interact(title_rect, ui.id().with("gui_scale_button"), Sense::click());
    if title_resp.clicked() {
        editor.gui_menu_open = !editor.gui_menu_open;
    }
    if title_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    th::chevron(
        &painter,
        Pos2::new(text_rect.right() + 10.0, text_rect.center().y),
        4.5,
        editor.gui_menu_open,
        if title_resp.hovered() {
            th::ACCENT
        } else {
            th::TEXT_DIM
        },
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left() + 2.0, rect.center().y + 12.0),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new("3-Band Transient Shaper • by J-HYE")
            .size(th::FONT_LABEL)
            .color(th::TEXT_MUTED),
    );

    // The preset strip shares the row with the brand, so the header costs one 48 px band
    // instead of a title band plus a separate bar.
    let preset_left = (text_rect.right() + 26.0)
        .max(rect.left() + 250.0)
        .min(rect.right() - 360.0);
    let preset_rect = Rect::from_min_max(
        Pos2::new(preset_left, rect.top() + (H - 36.0) * 0.5),
        Pos2::new(rect.right(), rect.top() + (H + 36.0) * 0.5),
    );
    preset_bar(ui, editor, preset_rect);

    if editor.gui_menu_open {
        gui_scale_menu(ui, &title_rect, editor);
    }
}

/// Fixed-scale menu drawn under the title.
///
/// Lives in a foreground `Area` so its buttons win hit-testing against the band cards
/// painted after the header. Mirrors Serum's logo menu: fixed steps plus "set default".
fn gui_scale_menu(ui: &mut egui::Ui, anchor: &Rect, editor: &mut SpectralOrgasmEditor) {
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
                            editor.gui_menu_open = false;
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

                    let is_default = (current - editor.ui_scale_default).abs() < 0.005;
                    let label = if is_default {
                        "Already the default".to_string()
                    } else {
                        format!("Set {:.0}% as default", current * 100.0)
                    };

                    if scale_menu_row(ui, label, false, !is_default).clicked() {
                        UiSettings::with_scale(current).save();
                        editor.ui_scale_default = UiSettings::clamp_scale(current);
                        editor.gui_menu_open = false;
                    }
                });
        });

    // Clicking anywhere else (or pressing Escape) dismisses the menu.
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        editor.gui_menu_open = false;
    }
    if ui.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            if !menu.response.rect.contains(pos) && !anchor.contains(pos) {
                editor.gui_menu_open = false;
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

/// Serum-style corner grip: drag it to change the GUI scale.
///
/// Deliberately *not* a window resize. The page is built from fixed rectangles, so a
/// taller/wider window only adds canvas — changing the zoom factor scales the whole
/// layout, which is what Serum's corner drag does. `BASE_WIDTH` is the logical width the
/// window keeps at every scale, so `drag_delta / BASE_WIDTH` is the exact physical
/// growth ratio.
fn ui_scale_grip(ui: &mut egui::Ui) {
    const SIZE: f32 = 20.0;

    let rect = Rect::from_min_size(
        ui.max_rect().right_bottom() - Vec2::splat(SIZE + 2.0),
        Vec2::splat(SIZE),
    );
    let resp = ui.interact(rect, ui.id().with("ui_scale_grip"), Sense::drag());

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
    }

    if resp.dragged() {
        let current = ui.ctx().zoom_factor();
        let target = UiSettings::clamp_scale(current * (1.0 + resp.drag_delta().x / BASE_WIDTH));
        // 1 % steps keep the value stable against pointer jitter.
        let target = (target * 100.0).round() / 100.0;
        if (target - current).abs() > 0.004 {
            ui.ctx().set_zoom_factor(target);
        }
        ui.ctx().request_repaint();
    }

    let hot = resp.hovered() || resp.dragged();
    let color = if hot { th::ACCENT } else { th::TEXT_MUTED };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_INSET);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(
            1.0,
            if hot {
                th::ACCENT.linear_multiply(0.6)
            } else {
                th::NEON_BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    let corner = rect.right_bottom() - Vec2::splat(3.0);
    let mut w = 4.0;
    while w <= SIZE - 4.0 {
        painter.line_segment(
            [
                Pos2::new(corner.x - w, corner.y),
                Pos2::new(corner.x, corner.y - w),
            ],
            egui::Stroke::new(1.2, color),
        );
        w += 4.0;
    }
}

// ════════════════════════════════════════════════════════════════════════════════
//  Preset bar
// ════════════════════════════════════════════════════════════════════════════════

/// Preset save/load/delete/import strip drawn into the panel reserved by `header`.
///
/// Layout (left to right): preset dropdown → save name input → SAVE → DELETE → IMPORT.
/// The dropdown list is painted on an egui popup layer so it renders above the band
/// cards and analyzer that follow later in the UI pass.
fn preset_bar(ui: &mut egui::Ui, editor: &mut SpectralOrgasmEditor, rect: Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_PANEL);
    // Brackets are skipped here: the strip is only 36 px tall and the dropdown starts at
    // an 8 px margin, so corner ticks would collide with the controls. The neutral edge
    // plus the accent lip is enough to tie it to the other HUD surfaces.
    th::hud_surface_with_radius(
        &painter,
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        th::NEON_BORDER,
        th::ACCENT,
    );

    let bar_resp = ui.interact(rect, ui.id().with("preset_bar"), Sense::click());
    let manager = editor.preset_manager.as_ref();

    // Clicking the bar background closes an open dropdown.
    if bar_resp.clicked() {
        editor.preset_dropdown_open = false;
    }

    let margin = 8.0;
    let inner_top = rect.top() + (rect.height() - 24.0) * 0.5;
    let mut x = rect.left() + margin;

    // ── Dropdown: load a preset ──────────────────────────────────────────────
    let dropdown_w = 170.0;
    let dropdown_rect = Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(dropdown_w, 24.0));
    x += dropdown_w + margin;

    let selected_name = editor
        .preset_selected
        .as_ref()
        .and_then(|filename| {
            editor
                .preset_list
                .iter()
                .find(|p| p.filename == *filename)
                .map(|p| p.name.clone())
        })
        .unwrap_or_else(|| "Select preset".to_string());

    let dropdown_resp = ui.interact(
        dropdown_rect,
        ui.id().with("preset_dropdown"),
        Sense::click(),
    );
    if dropdown_resp.clicked() {
        editor.preset_dropdown_open = !editor.preset_dropdown_open;
    }

    let dropdown_bg = if manager.is_none() {
        th::BG_INSET
    } else if editor.preset_dropdown_open {
        th::ACCENT.linear_multiply(0.2)
    } else if dropdown_resp.hovered() {
        th::BG_INSET_HOT
    } else {
        th::BG_INSET
    };
    let dropdown_border = if manager.is_none() {
        th::TEXT_DIM
    } else if editor.preset_dropdown_open {
        th::ACCENT.linear_multiply(0.6)
    } else {
        th::NEON_BORDER
    };
    painter.rect_filled(
        dropdown_rect,
        CornerRadius::same(th::HUD_RADIUS),
        dropdown_bg,
    );
    painter.rect_stroke(
        dropdown_rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, dropdown_border),
        egui::StrokeKind::Middle,
    );
    th::paint_text(
        ui,
        &painter,
        dropdown_rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(&selected_name)
            .size(th::FONT_BODY)
            .color(if manager.is_none() {
                th::TEXT_DIM
            } else {
                th::TEXT_PRIMARY
            }),
    );

    // The list hangs below the field. Its height is trimmed to whatever room is left
    // in the viewport so a long preset list can never run off the bottom of the panel.
    let item_h = 20.0;
    let list_top = dropdown_rect.bottom() + 2.0;
    let max_list_h = (ui.clip_rect().bottom() - list_top - 8.0).max(item_h);
    let list_rect = Rect::from_min_size(
        Pos2::new(dropdown_rect.left(), list_top),
        Vec2::new(
            dropdown_w,
            (editor.preset_list.len() as f32 * item_h).min(max_list_h),
        ),
    );

    // A press outside the bar and its open list dismisses the dropdown.
    if editor.preset_dropdown_open
        && ui.input(|i| i.pointer.any_pressed())
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|p| !rect.contains(p) && !list_rect.contains(p))
    {
        editor.preset_dropdown_open = false;
    }

    // Dropdown list (painted on a popup layer so it renders above later sections).
    if editor.preset_dropdown_open && manager.is_some() {
        let layer_id = egui::LayerId::new(
            egui::Order::Foreground,
            ui.id().with("preset_dropdown_list"),
        );
        let list_painter = ui.ctx().layer_painter(layer_id);
        list_painter.rect_filled(list_rect, CornerRadius::same(th::HUD_RADIUS), th::BG_PANEL);

        // Rows are opaque, so the border is painted *after* them (and the first/last
        // row keep the rounded corners) instead of being covered by square fills.
        let visible_rows = ((list_rect.height() / item_h).floor() as usize).max(1);
        let last_row = visible_rows.min(editor.preset_list.len()).saturating_sub(1);
        for (i, info) in editor.preset_list.iter().enumerate() {
            if i >= visible_rows {
                break; // no full row left for this entry
            }
            let item_rect = Rect::from_min_size(
                Pos2::new(list_rect.left(), list_rect.top() + i as f32 * item_h),
                Vec2::new(dropdown_w, item_h),
            );
            let item_resp =
                ui.interact(item_rect, ui.id().with(("preset_item", i)), Sense::click());
            let item_bg = if item_resp.hovered() {
                th::ACCENT.linear_multiply(0.15)
            } else {
                th::BG_INSET
            };
            let item_radius = CornerRadius {
                nw: if i == 0 { th::HUD_RADIUS } else { 0 },
                ne: if i == 0 { th::HUD_RADIUS } else { 0 },
                sw: if i == last_row { th::HUD_RADIUS } else { 0 },
                se: if i == last_row { th::HUD_RADIUS } else { 0 },
            };
            list_painter.rect_filled(item_rect, item_radius, item_bg);
            if item_resp.clicked() {
                if let Some(m) = editor.preset_manager.as_ref() {
                    let _ = m.load_preset(&info.filename).map(|preset| {
                        if let Some(gui) = editor.gui_ctx.as_ref() {
                            let setter = gui.param_setter();
                            preset.apply(&editor.params, &setter);
                        }
                    });
                    editor.preset_selected = Some(info.filename.clone());
                    editor.preset_dropdown_open = false;
                }
            }
            th::paint_text(
                ui,
                &list_painter,
                Pos2::new(item_rect.left() + 6.0, item_rect.center().y),
                egui::Align2::LEFT_CENTER,
                egui::RichText::new(&info.name)
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_PRIMARY),
            );
        }

        list_painter.rect_stroke(
            list_rect,
            CornerRadius::same(th::HUD_RADIUS),
            egui::Stroke::new(1.0, th::ACCENT.linear_multiply(0.45)),
            egui::StrokeKind::Inside,
        );
    }

    // ── Save: name input + SAVE button ───────────────────────────────────────
    let input_w = 140.0;
    let input_rect = Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(input_w, 24.0));
    x += input_w + margin;

    // Paint the field background first: `TextEdit` only draws its glyphs (its default
    // frame is transparent), so a fill painted afterwards would bury the text.
    painter.rect_filled(input_rect, CornerRadius::same(th::HUD_RADIUS), th::BG_INSET);
    let input_resp = ui.put(
        input_rect,
        egui::TextEdit::singleline(&mut editor.preset_save_name)
            .hint_text("preset name")
            .font(egui::FontId::proportional(th::FONT_BODY))
            .text_color(th::TEXT_PRIMARY),
    );
    // The border goes on after the widget so it can react to focus; a stroke stays on
    // the edge and never covers the inset text.
    let input_border = if input_resp.has_focus() {
        th::ACCENT
    } else {
        th::NEON_BORDER
    };
    painter.rect_stroke(
        input_rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, input_border),
        egui::StrokeKind::Middle,
    );

    let save_w = 52.0;
    let save_rect = Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(save_w, 24.0));
    x += save_w + margin;

    let save_resp = ui.interact(save_rect, ui.id().with("preset_save"), Sense::click());
    let save_hot = save_resp.hovered() && manager.is_some();
    let save_bg = if save_hot {
        th::ACCENT.linear_multiply(0.25)
    } else if manager.is_some() {
        th::ACCENT.linear_multiply(0.1)
    } else {
        th::BG_INSET
    };
    let save_border = if manager.is_some() {
        th::ACCENT
    } else {
        th::TEXT_DIM
    };
    painter.rect_filled(save_rect, CornerRadius::same(th::HUD_RADIUS), save_bg);
    painter.rect_stroke(
        save_rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, save_border),
        egui::StrokeKind::Middle,
    );
    th::paint_text(
        ui,
        &painter,
        save_rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new("SAVE")
            .size(th::FONT_BODY)
            .strong()
            .color(if manager.is_some() {
                th::TEXT_PRIMARY
            } else {
                th::TEXT_DIM
            }),
    );

    let save_triggered = save_resp.clicked()
        || (input_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    if save_triggered && manager.is_some() {
        let name = editor.preset_save_name.trim();
        if !name.is_empty() {
            let preset = Preset::from_params(name.to_string(), &editor.params);
            if let Some(m) = editor.preset_manager.as_ref() {
                if m.save_preset(&preset).is_ok() {
                    editor.preset_save_name.clear();
                    editor.preset_selected = None;
                    if let Ok(list) = m.list_presets() {
                        editor.preset_list = list;
                    }
                }
            }
        }
    }

    // ── DELETE button ────────────────────────────────────────────────────────
    let del_w = 56.0;
    let del_rect = Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(del_w, 24.0));

    let del_enabled = editor.preset_selected.is_some() && manager.is_some();
    let del_resp = ui.interact(del_rect, ui.id().with("preset_delete"), Sense::click());
    let del_hot = del_resp.hovered() && del_enabled;
    let del_bg = if del_hot {
        th::ACCENT.linear_multiply(0.25)
    } else if del_enabled {
        th::ACCENT.linear_multiply(0.1)
    } else {
        th::BG_INSET
    };
    let del_border = if del_enabled {
        th::NEON_BORDER
    } else {
        th::TEXT_DIM
    };
    painter.rect_filled(del_rect, CornerRadius::same(th::HUD_RADIUS), del_bg);
    painter.rect_stroke(
        del_rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, del_border),
        egui::StrokeKind::Middle,
    );
    th::paint_text(
        ui,
        &painter,
        del_rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new("DELETE")
            .size(th::FONT_BODY)
            .strong()
            .color(if del_enabled {
                th::TEXT_PRIMARY
            } else {
                th::TEXT_DIM
            }),
    );

    if del_enabled && del_resp.clicked() {
        if let (Some(m), Some(filename)) = (
            editor.preset_manager.as_ref(),
            editor.preset_selected.as_ref(),
        ) {
            if m.delete_preset(filename).is_ok() {
                editor.preset_selected = None;
                if let Ok(list) = m.list_presets() {
                    editor.preset_list = list;
                }
            }
        }
    }

    // Collect the result of a background import dialog (non-blocking).
    if let Some(rx) = editor.import_pending.as_ref() {
        match rx.try_recv() {
            Ok(Some(path)) => {
                if let Some(m) = editor.preset_manager.as_ref() {
                    if m.import_preset(&path).is_ok() {
                        if let Ok(list) = m.list_presets() {
                            editor.preset_list = list;
                        }
                    }
                }
                editor.import_pending = None;
            }
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                editor.import_pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    // ── IMPORT button (right-aligned) ────────────────────────────────────────
    let import_w = 64.0;
    let import_rect = Rect::from_min_size(
        Pos2::new(rect.right() - margin - import_w, inner_top),
        Vec2::new(import_w, 24.0),
    );
    let import_busy = editor.import_pending.is_some();
    let import_enabled = manager.is_some() && !import_busy;
    let import_resp = ui.interact(import_rect, ui.id().with("preset_import"), Sense::click());
    let import_hot = import_resp.hovered() && import_enabled;
    let import_bg = if import_busy {
        th::ACCENT.linear_multiply(0.06)
    } else if import_hot {
        th::ACCENT.linear_multiply(0.25)
    } else if import_enabled {
        th::ACCENT.linear_multiply(0.1)
    } else {
        th::BG_INSET
    };
    let import_border = if import_enabled || import_busy {
        th::NEON_BORDER
    } else {
        th::TEXT_DIM
    };
    painter.rect_filled(import_rect, CornerRadius::same(th::HUD_RADIUS), import_bg);
    painter.rect_stroke(
        import_rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(1.0, import_border),
        egui::StrokeKind::Middle,
    );
    th::paint_text(
        ui,
        &painter,
        import_rect.center(),
        egui::Align2::CENTER_CENTER,
        egui::RichText::new(if import_busy { "..." } else { "IMPORT" })
            .size(th::FONT_BODY)
            .strong()
            .color(if import_enabled || import_busy {
                th::TEXT_PRIMARY
            } else {
                th::TEXT_DIM
            }),
    );

    if import_hot
        && import_resp.clicked()
        && editor.import_pending.is_none()
        && editor.preset_manager.is_some()
    {
        let (tx, rx) = mpsc::channel();
        editor.import_pending = Some(rx);
        let parent = editor.window_handle.clone();
        let egui_ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            // Run the native dialog off the editor/UI thread. Opening it inside the
            // egui frame deadlocks (the baseview message loop re-enters ui() while
            // nice-plug-egui holds the editor mutex) and can crash the host.
            let mut dialog = rfd::FileDialog::new().add_filter("JSON preset", &["json"]);
            if let Some(parent) = parent.as_ref() {
                dialog = dialog.set_parent(parent);
            }
            let result = dialog.pick_file();
            let _ = tx.send(result);
            egui_ctx.request_repaint();
        });
    }
}

fn band_cards(
    ui: &mut egui::Ui,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    low_freq: f32,
    high_freq: f32,
) {
    let card_w = ((ui.available_width() - th::GAP * 2.0) / 3.0).floor();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = th::GAP;

        let rows: [(&str, &FloatParam); 3] = [
            ("Attack", &params.low_attack),
            ("Sustain", &params.low_sustain),
            ("Gain", &params.low_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("low");
        w::band_card(
            ui,
            rect,
            salt,
            &th::LOW_BAND,
            &format!("20 - {low_freq:.0} Hz"),
            &params.low_solo,
            &params.low_bypass,
            setter,
            rows,
        );

        let rows = [
            ("Attack", &params.mid_attack),
            ("Sustain", &params.mid_sustain),
            ("Gain", &params.mid_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("mid");
        w::band_card(
            ui,
            rect,
            salt,
            &th::MID_BAND,
            &format!("{low_freq:.0} - {high_freq:.0} Hz"),
            &params.mid_solo,
            &params.mid_bypass,
            setter,
            rows,
        );

        let rows = [
            ("Attack", &params.high_attack),
            ("Sustain", &params.high_sustain),
            ("Gain", &params.high_gain),
        ];
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, w::BAND_CARD_H), Sense::hover());
        let salt = ui.id().with("high");
        w::band_card(
            ui,
            rect,
            salt,
            &th::HIGH_BAND,
            &format!("{high_freq:.0} - 20k Hz"),
            &params.high_solo,
            &params.high_bypass,
            setter,
            rows,
        );
    });
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Utility rack
// ═══════════════════════════════════════════════════════════════════════════════

/// Envelope, output and mode toggles in one framed, three-column strip.
fn rack(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, RACK_H), Sense::hover());

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_PANEL);
    th::hud_surface(
        &painter,
        rect,
        th::NEON_BORDER,
        th::ACCENT,
        th::ACCENT.linear_multiply(0.4),
    );

    let margin = th::MARGIN as f32;
    let inner_top = rect.top() + margin;
    let inner_w = rect.width() - margin * 2.0;
    let col_w = (inner_w - w::COLUMN_GAP * 2.0) / 3.0;
    let col_h = RACK_H - margin * 2.0;

    let columns = [0usize, 1, 2].map(|i| {
        Rect::from_min_size(
            Pos2::new(
                rect.left() + margin + i as f32 * (col_w + w::COLUMN_GAP),
                inner_top,
            ),
            Vec2::new(col_w, col_h),
        )
    });

    // Dividers between columns.
    for i in 1..3 {
        let x = rect.left() + margin + i as f32 * (col_w + w::COLUMN_GAP) - w::COLUMN_GAP * 0.5;
        painter.line_segment(
            [
                Pos2::new(x, inner_top + 2.0),
                Pos2::new(x, rect.bottom() - margin - 2.0),
            ],
            egui::Stroke::new(1.0, th::BORDER_DIVIDER),
        );
    }

    w::slider_column(
        ui,
        columns[0],
        ui.id().with("env"),
        Some(heading("ENVELOPE")),
        &[
            w::Row {
                label: "Attack",
                label_w: 56.0,
                param: &params.attack_time,
                badge_w: 62.0,
                gain_db: false,
            },
            w::Row {
                label: "Release",
                label_w: 56.0,
                param: &params.release_time,
                badge_w: 62.0,
                gain_db: false,
            },
        ],
        setter,
        th::ACCENT,
    );

    w::slider_column(
        ui,
        columns[1],
        ui.id().with("out"),
        Some(heading("OUTPUT")),
        &[
            w::Row {
                label: "In",
                label_w: 56.0,
                param: &params.input_gain,
                badge_w: 62.0,
                gain_db: true,
            },
            w::Row {
                label: "Out",
                label_w: 56.0,
                param: &params.output_gain,
                badge_w: 62.0,
                gain_db: true,
            },
            w::Row {
                label: "Mix",
                label_w: 56.0,
                param: &params.mix,
                badge_w: 62.0,
                gain_db: false,
            },
        ],
        setter,
        th::ACCENT,
    );

    // Modes column: two toggles side by side.
    let col = columns[2];
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), col.top() + 7.0),
        egui::Align2::LEFT_CENTER,
        heading("MODES"),
    );

    let btn_y = col.top() + w::HEADING_H;
    let btn_w = (col.width() - 8.0) * 0.5;
    w::toggle_in(
        ui,
        Rect::from_min_size(Pos2::new(col.left(), btn_y), Vec2::new(btn_w, 24.0)),
        ui.id().with("web_toggle"),
        "WEB",
        &params.web_mode,
        setter,
        th::ACCENT_WEB,
    );
    w::toggle_in(
        ui,
        Rect::from_min_size(
            Pos2::new(col.left() + btn_w + 8.0, btn_y),
            Vec2::new(btn_w, 24.0),
        ),
        ui.id().with("delta_toggle"),
        "Δ",
        &params.delta,
        setter,
        th::ACCENT,
    );

    // Faint captions: fills the column's empty lower half and says what the modes do.
    let caption_y = btn_y + 32.0;
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("WEB - 3-band comb network")
            .size(th::FONT_MICRO)
            .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(col.left(), caption_y + 12.0),
        egui::Align2::LEFT_TOP,
        egui::RichText::new("Δ - outputs wet - dry only")
            .size(th::FONT_MICRO)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Collapsible sections
// ═══════════════════════════════════════════════════════════════════════════════

fn web_body(ui: &mut egui::Ui, params: &SpectralOrgasmParams, setter: &ParamSetter) -> egui::Rect {
    th::attached_bottom()
        .show(ui, |ui| {
            let height = w::HEADING_H + w::ROW_PITCH * 2.0 + w::SLIDER_ROW_H;
            let columns = w::three_columns(ui, height);

            for (i, (title, accent)) in [
                ("LOW COMB", th::LOW_BAND.accent),
                ("MID COMB", th::MID_BAND.accent),
                ("HIGH COMB", th::HIGH_BAND.accent),
            ]
            .into_iter()
            .enumerate()
            {
                let (delay, feedback, mix) = match i {
                    0 => (
                        &params.web_low_delay,
                        &params.web_low_feedback,
                        &params.web_low_mix,
                    ),
                    1 => (
                        &params.web_mid_delay,
                        &params.web_mid_feedback,
                        &params.web_mid_mix,
                    ),
                    _ => (
                        &params.web_high_delay,
                        &params.web_high_feedback,
                        &params.web_high_mix,
                    ),
                };

                let salt = ui.id().with(("comb", i));
                w::slider_column(
                    ui,
                    columns[i],
                    salt,
                    Some(heading_colored(title, accent)),
                    &[
                        w::Row {
                            label: "Delay",
                            label_w: 56.0,
                            param: delay,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Feedback",
                            label_w: 56.0,
                            param: feedback,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                        w::Row {
                            label: "Mix",
                            label_w: 56.0,
                            param: mix,
                            badge_w: 62.0,
                            gain_db: false,
                        },
                    ],
                    setter,
                    accent,
                );
            }
        })
        .response
        .rect
}

fn advanced_body(
    ui: &mut egui::Ui,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
) -> egui::Rect {
    th::attached_bottom()
        .show(ui, |ui| {
            let width = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());

            let btn_w = 140.0;
            w::toggle_in(
                ui,
                Rect::from_min_size(rect.left_top(), Vec2::new(btn_w, 24.0)),
                ui.id().with("safety"),
                "SAFETY CLIP",
                &params.safety_clip,
                setter,
                th::ACCENT,
            );
            w::toggle_in(
                ui,
                Rect::from_min_size(
                    Pos2::new(rect.left() + btn_w + 8.0, rect.top()),
                    Vec2::new(btn_w, 24.0),
                ),
                ui.id().with("dc"),
                "DC BLOCKER",
                &params.dc_blocker,
                setter,
                th::ACCENT,
            );

            th::paint_text(
                ui,
                &ui.painter_at(rect),
                Pos2::new(rect.right(), rect.center().y),
                egui::Align2::RIGHT_CENTER,
                egui::RichText::new("DC blocker at input  •  safety clip at output.")
                    .size(th::FONT_LABEL)
                    .color(th::TEXT_DIM),
            );
        })
        .response
        .rect
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Footer
// ═══════════════════════════════════════════════════════════════════════════════

fn footer(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let painter = ui.painter_at(rect);

    // Neon finish: a hairline rule along the top edge, with a short accent tick at the
    // start. Both live inside the footer's own 20 px band; the text is untouched.
    // Half-pixel offset: a 1 px stroke centred on the clip edge would be cut in half.
    let rule_y = rect.top() + 0.5;
    painter.line_segment(
        [
            Pos2::new(rect.left(), rule_y),
            Pos2::new(rect.right(), rule_y),
        ],
        egui::Stroke::new(1.0, th::NEON_BORDER),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left(), rule_y),
            Pos2::new(rect.left() + th::FOOTER_TICK_LEN, rule_y),
        ],
        egui::Stroke::new(1.0, th::ACCENT.linear_multiply(0.4)),
    );

    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        egui::RichText::new(
            "DRAG TO ADJUST   •   DOUBLE-CLICK TO RESET   •   SHIFT FOR FINE TUNE   •   DRAG CORNER TO SCALE",
        )
        .size(th::FONT_SMALL)
        .color(th::TEXT_DIM),
    );
    th::paint_text(
        ui,
        &painter,
        Pos2::new(rect.right(), rect.center().y),
        egui::Align2::RIGHT_CENTER,
        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
            .size(th::FONT_SMALL)
            .color(th::TEXT_DIM),
    );
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Small helpers
// ═══════════════════════════════════════════════════════════════════════════════

fn heading(text: &str) -> egui::RichText {
    th::caps(text, th::FONT_BODY).strong().color(th::TEXT_MUTED)
}

fn heading_colored(text: &str, color: egui::Color32) -> egui::RichText {
    th::caps(text, th::FONT_BODY).strong().color(color)
}
