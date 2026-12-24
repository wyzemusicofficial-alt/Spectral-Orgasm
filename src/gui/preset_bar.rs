// src/gui/preset_bar.rs
//
// Preset save/load/delete/import strip and the state it owns.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use egui::{CornerRadius, Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::baseview::PlatformHandle;

use super::theme as th;
use crate::params::SpectralOrgasmParams;
use crate::presets::{Preset, PresetInfo, SharedPresetManager};

// ════════════════════════════════════════════════════════════════════════════════
//  Preset bar
// ════════════════════════════════════════════════════════════════════════════════

/// State owned by the preset strip (manager, cached list, selection, import dialog).
pub(super) struct PresetBarState {
    /// Preset manager for save/load/delete/import.
    manager: Option<SharedPresetManager>,
    /// Cached preset list for the dropdown.
    list: Vec<PresetInfo>,
    /// Whether the preset dropdown is open.
    dropdown_open: bool,
    /// Filename of the currently selected preset (for DELETE).
    selected: Option<String>,
    /// Text input for saving a new preset.
    save_name: String,
    /// Editor window handle, captured while the editor is open (used to parent native dialogs).
    window_handle: Option<PlatformHandle>,
    /// Receives the result of a background preset-import dialog, if one is pending.
    import_pending: Option<mpsc::Receiver<Option<PathBuf>>>,
}

impl PresetBarState {
    pub(super) fn new(window_handle: Option<PlatformHandle>) -> Self {
        // Initialize preset manager (fail silently if unavailable)
        let manager = SharedPresetManager::new().ok();
        let list = manager
            .as_ref()
            .and_then(|m| m.list_presets().ok())
            .unwrap_or_default();

        Self {
            manager,
            list,
            dropdown_open: false,
            selected: None,
            save_name: String::new(),
            window_handle,
            import_pending: None,
        }
    }

    /// Keep the editor window handle so native dialogs can be owned by the plugin window.
    pub(super) fn set_window_handle(&mut self, handle: Option<PlatformHandle>) {
        self.window_handle = handle;
    }

    /// Drop the dialog parent handle and any pending import receiver when the editor
    /// closes. The dialog thread (if any) owns a clone of the handle and exits when its
    /// mpsc sender drops after the dialog closes; clearing our side means we never hand
    /// out a stale handle. Dropping any pending receiver makes a late result ignored
    /// rather than applied after reopen.
    pub(super) fn on_editor_closed(&mut self) {
        self.window_handle = None;
        self.import_pending = None;
    }

    /// Preset save/load/delete/import strip drawn into the panel reserved by `header`.
    ///
    /// Layout (left to right): preset dropdown → save name input → SAVE → DELETE, then FOLDER and IMPORT on the right.
    /// The dropdown list is painted on an egui popup layer so it renders above the band
    /// cards and analyzer that follow later in the UI pass.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        params: &SpectralOrgasmParams,
        gui_ctx: Option<&GuiContext>,
    ) {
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
        let manager = self.manager.as_ref();

        // Clicking the bar background closes an open dropdown.
        if bar_resp.clicked() {
            self.dropdown_open = false;
        }

        let margin = 8.0;
        let inner_top = rect.top() + (rect.height() - 24.0) * 0.5;
        let mut x = rect.left() + margin;

        // ── Dropdown: load a preset ──────────────────────────────────────────────
        let dropdown_w = 170.0;
        let dropdown_rect =
            Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(dropdown_w, 24.0));
        x += dropdown_w + margin;

        let selected_name = self
            .selected
            .as_ref()
            .and_then(|filename| {
                self.list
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
            self.dropdown_open = !self.dropdown_open;
        }

        let dropdown_bg = if manager.is_none() {
            th::BG_INSET
        } else if self.dropdown_open {
            th::ACCENT.linear_multiply(0.2)
        } else if dropdown_resp.hovered() {
            th::BG_INSET_HOT
        } else {
            th::BG_INSET
        };
        let dropdown_border = if manager.is_none() {
            th::TEXT_DIM
        } else if self.dropdown_open {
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
        th::paint_text_truncated(
            ui,
            &painter,
            dropdown_rect.center(),
            egui::Align2::CENTER_CENTER,
            dropdown_w - 12.0,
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
                (self.list.len() as f32 * item_h).min(max_list_h),
            ),
        );

        // A press outside the bar and its open list dismisses the dropdown.
        if self.dropdown_open
            && ui.input(|i| i.pointer.any_pressed())
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !rect.contains(p) && !list_rect.contains(p))
        {
            self.dropdown_open = false;
        }

        // Dropdown list, in a foreground `Area` so its rows win hit-testing against the
        // controls drawn after the header. Painting on a foreground layer alone is not enough.
        if self.dropdown_open && manager.is_some() {
            egui::Area::new(ui.id().with("preset_dropdown_list"))
                .order(egui::Order::Foreground)
                .movable(false)
                .constrain(false)
                .fade_in(false)
                .fixed_pos(list_rect.min)
                .show(ui.ctx(), |ui| {
                    ui.allocate_exact_size(list_rect.size(), Sense::hover());
                    let list_painter = ui.painter().clone();
                    list_painter.rect_filled(
                        list_rect,
                        CornerRadius::same(th::HUD_RADIUS),
                        th::BG_PANEL,
                    );

                    // Rows are opaque, so the border is painted *after* them (and the
                    // first/last row keep the rounded corners) instead of being covered by
                    // square fills.
                    let visible_rows = ((list_rect.height() / item_h).floor() as usize).max(1);
                    let last_row = visible_rows.min(self.list.len()).saturating_sub(1);
                    for (i, info) in self.list.iter().enumerate() {
                        if i >= visible_rows {
                            break; // no full row left for this entry
                        }
                        let item_rect = Rect::from_min_size(
                            Pos2::new(list_rect.left(), list_rect.top() + i as f32 * item_h),
                            Vec2::new(dropdown_w, item_h),
                        );
                        let item_resp = ui.interact(
                            item_rect,
                            ui.id().with(("preset_item", i)),
                            Sense::click(),
                        );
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
                            if let Some(m) = self.manager.as_ref() {
                                let _ = m.load_preset(&info.filename).map(|preset| {
                                    if let Some(gui) = gui_ctx {
                                        let setter = gui.param_setter();
                                        preset.apply(params, &setter);
                                    }
                                });
                                self.selected = Some(info.filename.clone());
                                self.dropdown_open = false;
                            }
                        }
                        th::paint_text_truncated(
                            ui,
                            &list_painter,
                            Pos2::new(item_rect.left() + 6.0, item_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            dropdown_w - 12.0,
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
                });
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
            egui::TextEdit::singleline(&mut self.save_name)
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
            let name = self.save_name.trim();
            if !name.is_empty() {
                let preset = Preset::from_params(name.to_string(), params);
                if let Some(m) = self.manager.as_ref() {
                    if m.save_preset(&preset).is_ok() {
                        self.save_name.clear();
                        self.selected = None;
                        if let Ok(list) = m.list_presets() {
                            self.list = list;
                        }
                    }
                }
            }
        }

        // ── DELETE button ────────────────────────────────────────────────────────
        let del_w = 56.0;
        let del_rect = Rect::from_min_size(Pos2::new(x, inner_top), Vec2::new(del_w, 24.0));

        let del_enabled = self.selected.is_some() && manager.is_some();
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
            if let (Some(m), Some(filename)) = (self.manager.as_ref(), self.selected.as_ref()) {
                if m.delete_preset(filename).is_ok() {
                    self.selected = None;
                    if let Ok(list) = m.list_presets() {
                        self.list = list;
                    }
                }
            }
        }

        // Collect the result of a background import dialog (non-blocking).
        if let Some(rx) = self.import_pending.as_ref() {
            match rx.try_recv() {
                Ok(Some(path)) => {
                    if let Some(m) = self.manager.as_ref() {
                        if m.import_preset(&path).is_ok() {
                            if let Ok(list) = m.list_presets() {
                                self.list = list;
                            }
                        }
                    }
                    self.import_pending = None;
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.import_pending = None;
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

        // ── FOLDER button: show the preset directory in the file manager ─────────
        let folder_w = 64.0;
        let folder_rect = Rect::from_min_size(
            Pos2::new(import_rect.left() - margin - folder_w, inner_top),
            Vec2::new(folder_w, 24.0),
        );
        let folder_enabled = manager.is_some();
        let folder_resp = ui.interact(folder_rect, ui.id().with("preset_folder"), Sense::click());
        let folder_bg = if folder_resp.hovered() && folder_enabled {
            th::ACCENT.linear_multiply(0.25)
        } else if folder_enabled {
            th::ACCENT.linear_multiply(0.1)
        } else {
            th::BG_INSET
        };
        let folder_border = if folder_enabled {
            th::NEON_BORDER
        } else {
            th::TEXT_DIM
        };
        painter.rect_filled(folder_rect, CornerRadius::same(th::HUD_RADIUS), folder_bg);
        painter.rect_stroke(
            folder_rect,
            CornerRadius::same(th::HUD_RADIUS),
            egui::Stroke::new(1.0, folder_border),
            egui::StrokeKind::Middle,
        );
        th::paint_text(
            ui,
            &painter,
            folder_rect.center(),
            egui::Align2::CENTER_CENTER,
            egui::RichText::new("FOLDER")
                .size(th::FONT_BODY)
                .strong()
                .color(if folder_enabled {
                    th::TEXT_PRIMARY
                } else {
                    th::TEXT_DIM
                }),
        );
        if folder_resp.clicked() {
            if let Some(m) = self.manager.as_ref() {
                open_folder(&m.preset_dir());
            }
        }
        let import_busy = self.import_pending.is_some();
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
            && self.import_pending.is_none()
            && self.manager.is_some()
        {
            let (tx, rx) = mpsc::channel();
            self.import_pending = Some(rx);
            let parent = self.window_handle.clone();
            let egui_ctx = ui.ctx().clone();
            let start_dir = self.manager.as_ref().map(|m| m.preset_dir());
            std::thread::spawn(move || {
                // Run the native dialog off the editor/UI thread. Opening it inside the
                // egui frame deadlocks (the baseview message loop re-enters ui() while
                // nice-plug-egui holds the editor mutex) and can crash the host.
                let mut dialog = rfd::FileDialog::new().add_filter("JSON preset", &["json"]);
                if let Some(parent) = parent.as_ref() {
                    dialog = dialog.set_parent(parent);
                }
                if let Some(dir) = start_dir {
                    dialog = dialog.set_directory(dir);
                }
                let result = dialog.pick_file();
                let _ = tx.send(result);
                egui_ctx.request_repaint();
            });
        }
    }
}

/// Show `dir` in the platform's file manager. Best effort: a failure does nothing.
fn open_folder(dir: &Path) {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // Not waited on: the editor must not block on another program.
    let _ = Command::new(program).arg(dir).spawn();
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::presets::{scratch_dir, PresetManager};

    const SAVE: Pos2 = Pos2::new(360.0, 18.0);
    const DELETE: Pos2 = Pos2::new(422.0, 18.0);
    const NAME_FIELD: Pos2 = Pos2::new(256.0, 18.0);
    const DROPDOWN: Pos2 = Pos2::new(90.0, 18.0);
    const BAR_BACKGROUND: Pos2 = Pos2::new(600.0, 18.0);
    const OUTSIDE: Pos2 = Pos2::new(600.0, 500.0);

    /// Rows are 20 px tall and start at y = 32.
    fn row(index: usize) -> Pos2 {
        Pos2::new(40.0, 42.0 + index as f32 * 20.0)
    }

    /// The preset bar in a headless egui window, over a scratch preset directory.
    struct Harness {
        ctx: egui::Context,
        params: SpectralOrgasmParams,
        bar: PresetBarState,
        dir: PathBuf,
        clicked_beneath: bool,
    }

    impl Harness {
        fn new(tag: &str, names: &[&str]) -> Self {
            let dir = scratch_dir(tag);
            for name in names {
                Preset::from_params(name.to_string(), &SpectralOrgasmParams::default())
                    .save_to_file(&dir.join(format!("{name}.json")))
                    .unwrap();
            }
            let manager = SharedPresetManager(Arc::new(Mutex::new(PresetManager::at(dir.clone()))));
            let list = manager.list_presets().unwrap();
            Self {
                ctx: egui::Context::default(),
                params: SpectralOrgasmParams::default(),
                bar: PresetBarState {
                    manager: Some(manager),
                    list,
                    dropdown_open: false,
                    selected: None,
                    save_name: String::new(),
                    window_handle: None,
                    import_pending: None,
                },
                dir,
                clicked_beneath: false,
            }
        }

        fn selected(&self) -> Option<&str> {
            self.bar.selected.as_deref()
        }

        fn listed(&self) -> Vec<&str> {
            self.bar.list.iter().map(|p| p.name.as_str()).collect()
        }

        fn files(&self) -> Vec<String> {
            let mut files: Vec<String> = fs::read_dir(&self.dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            files.sort();
            files
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0));
            let bar_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 36.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| {
                self.bar.show(ui, bar_rect, &self.params, None);
                // Stands in for the controls drawn after the header.
                let id = ui.id().with("beneath");
                self.clicked_beneath |= ui
                    .interact(screen.with_min_y(40.0), id, Sense::click_and_drag())
                    .clicked();
            });
            // Nothing is rendered; egui requires the textures to be dealt with.
            output.textures_delta.clear();
        }

        fn click(&mut self, pos: Pos2) {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)]);
            self.frame(Vec::new());
        }

        fn press_enter(&mut self) {
            self.frame(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            }]);
        }
    }

    impl Drop for Harness {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    /// The open list hangs over the band cards, which are drawn after the header.
    #[test]
    fn a_list_row_wins_over_the_controls_beneath_it() {
        let mut h = Harness::new("bar_rows", &["A", "B", "C"]);
        h.click(DROPDOWN);
        h.click(row(2));
        assert!(
            !h.clicked_beneath,
            "the control under the list took the click"
        );
        assert_eq!(h.selected(), Some("C.json"));
        assert!(!h.bar.dropdown_open);
    }

    #[test]
    fn a_failed_load_still_selects_the_row() {
        let mut h = Harness::new("bar_failed_load", &["A", "B"]);
        fs::remove_file(h.dir.join("B.json")).unwrap();
        h.click(DROPDOWN);
        h.click(row(1));
        assert_eq!(h.selected(), Some("B.json"));
        assert!(!h.bar.dropdown_open);
    }

    #[test]
    fn save_writes_the_trimmed_name_and_resets_the_strip() {
        let mut h = Harness::new("bar_save", &["A"]);
        h.click(DROPDOWN);
        h.click(row(0));
        h.bar.save_name = "  Mine  ".to_string();
        h.click(SAVE);
        assert_eq!(h.files(), ["A.json", "Mine.json"]);
        assert_eq!(h.listed(), ["A", "Mine"]);
        assert_eq!(h.bar.save_name, "");
        assert_eq!(h.selected(), None);
    }

    #[test]
    fn a_blank_name_saves_nothing() {
        let mut h = Harness::new("bar_blank", &["A"]);
        h.bar.save_name = "   ".to_string();
        h.click(SAVE);
        assert_eq!(h.files(), ["A.json"]);
        assert_eq!(h.bar.save_name, "   ");
    }

    /// Known bug 25: the field gives up focus on Enter before the strip looks for it.
    #[test]
    fn enter_in_the_name_field_does_not_save() {
        let mut h = Harness::new("bar_enter", &[]);
        h.click(NAME_FIELD);
        h.bar.save_name = "Typed".to_string();
        h.press_enter();
        assert!(h.files().is_empty());
    }

    #[test]
    fn delete_removes_only_the_selected_preset() {
        let mut h = Harness::new("bar_delete", &["A", "B"]);
        h.click(DELETE);
        assert_eq!(h.files(), ["A.json", "B.json"], "nothing is selected yet");
        h.click(DROPDOWN);
        h.click(row(0));
        h.click(DELETE);
        assert_eq!(h.files(), ["B.json"]);
        assert_eq!(h.listed(), ["B"]);
        assert_eq!(h.selected(), None);
    }

    #[test]
    fn an_import_result_is_applied_once_it_arrives() {
        let mut h = Harness::new("bar_import", &["A"]);
        let downloads = scratch_dir("bar_downloads");
        let source = downloads.join("B.json");
        Preset::from_params("B".to_string(), &h.params)
            .save_to_file(&source)
            .unwrap();

        let (tx, rx) = mpsc::channel();
        h.bar.import_pending = Some(rx);
        h.frame(Vec::new());
        assert!(h.bar.import_pending.is_some(), "no result yet");
        tx.send(Some(source)).unwrap();
        h.frame(Vec::new());
        assert!(h.bar.import_pending.is_none());
        assert_eq!(h.listed(), ["A", "B"]);
        assert_eq!(h.selected(), None, "importing does not load");
        let _ = fs::remove_dir_all(&downloads);
    }

    #[test]
    fn a_cancelled_or_lost_import_is_forgotten() {
        let mut h = Harness::new("bar_cancel", &["A"]);
        let (tx, rx) = mpsc::channel();
        h.bar.import_pending = Some(rx);
        tx.send(None).unwrap();
        h.frame(Vec::new());
        assert!(h.bar.import_pending.is_none());

        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        h.bar.import_pending = Some(rx);
        drop(tx);
        h.frame(Vec::new());
        assert!(h.bar.import_pending.is_none());

        let (_tx, rx) = mpsc::channel();
        h.bar.import_pending = Some(rx);
        h.bar.on_editor_closed();
        assert!(h.bar.import_pending.is_none());
        assert_eq!(h.files(), ["A.json"]);
    }

    #[test]
    fn a_press_elsewhere_closes_the_list() {
        let mut h = Harness::new("bar_close", &["A"]);
        for elsewhere in [OUTSIDE, BAR_BACKGROUND, DROPDOWN] {
            h.click(DROPDOWN);
            assert!(h.bar.dropdown_open);
            h.click(elsewhere);
            assert!(!h.bar.dropdown_open, "{elsewhere:?}");
        }
    }
}
