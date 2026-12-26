// src/gui/preset_bar.rs
//
// The preset strip: draws it and passes clicks on to the preset library.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::baseview::PlatformHandle;

use super::desktop::{self, ImportDialog};
use super::skin::{self, Press};
use super::theme as th;
use crate::params::SpectralOrgasmParams;
use crate::presets::{Preset, PresetEntry, PresetLibrary};

/// Height of one row of the preset list.
const ITEM_H: f32 = 20.0;
/// Width of the preset dropdown and its list.
const DROPDOWN_W: f32 = 170.0;

/// State owned by the preset strip.
pub(super) struct PresetBarState {
    /// Absent if the preset folder could not be opened; the strip is then disabled.
    library: Option<PresetLibrary>,
    /// Whether the preset dropdown is open.
    dropdown_open: bool,
    /// Text input for saving a new preset.
    save_name: String,
    /// Editor window handle, captured while the editor is open (used to parent native dialogs).
    window_handle: Option<PlatformHandle>,
    import: ImportDialog,
}

impl PresetBarState {
    pub(super) fn new(window_handle: Option<PlatformHandle>) -> Self {
        Self {
            // Fail silently if unavailable.
            library: PresetLibrary::open().ok(),
            dropdown_open: false,
            save_name: String::new(),
            window_handle,
            import: ImportDialog::default(),
        }
    }

    /// A strip that never touches the user's preset folder.
    #[cfg(test)]
    pub(super) fn without_library() -> Self {
        Self {
            library: None,
            dropdown_open: false,
            save_name: String::new(),
            window_handle: None,
            import: ImportDialog::default(),
        }
    }

    /// Keep the editor window handle so native dialogs can be owned by the plugin window.
    pub(super) fn set_window_handle(&mut self, handle: Option<PlatformHandle>) {
        self.window_handle = handle;
    }

    /// Drop the dialog parent handle and any pending import when the editor closes. The
    /// dialog thread (if any) owns a clone of the handle and exits after the dialog
    /// closes; clearing our side means we never hand out a stale handle.
    pub(super) fn on_editor_closed(&mut self) {
        self.window_handle = None;
        self.import.forget();
    }

    /// Preset save/load/delete/import strip drawn into the panel reserved by `header`.
    ///
    /// Layout (left to right): preset dropdown → save name input → SAVE → DELETE, then
    /// RESCAN, FOLDER and IMPORT on the right.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        params: &SpectralOrgasmParams,
        gui_ctx: Option<&GuiContext>,
    ) {
        let painter = ui.painter_at(rect);
        skin::glass(&painter, rect);

        // Clicking the bar background closes an open dropdown.
        if ui
            .interact(rect, ui.id().with("preset_bar"), Sense::click())
            .clicked()
        {
            self.dropdown_open = false;
        }

        let margin = 8.0;
        let inner_top = rect.top() + (rect.height() - 24.0) * 0.5;
        let slot = |left: f32, width: f32| {
            Rect::from_min_size(Pos2::new(left, inner_top), Vec2::new(width, 24.0))
        };
        let dropdown_rect = slot(rect.left() + margin, DROPDOWN_W);
        let input_rect = slot(dropdown_rect.right() + margin, 140.0);
        let save_rect = slot(input_rect.right() + margin, 52.0);
        let delete_rect = slot(save_rect.right() + margin, 56.0);
        let import_rect = slot(rect.right() - margin - 64.0, 64.0);
        let folder_rect = slot(import_rect.left() - margin - 64.0, 64.0);
        let rescan_rect = slot(folder_rect.left() - margin - 64.0, 64.0);
        let ready = self.library.is_some();

        self.dropdown(ui, &painter, dropdown_rect, rect, params, gui_ctx);
        self.save_controls(ui, &painter, input_rect, save_rect, params);

        let can_delete = self
            .library
            .as_ref()
            .is_some_and(|l| l.selected().is_some());
        if button(
            ui,
            &painter,
            delete_rect,
            "preset_delete",
            Face::Text("DELETE"),
            ButtonState::enabled_if(can_delete),
            None,
        ) {
            if let Some(library) = self.library.as_mut() {
                library.delete_selected();
            }
        }

        // Collect the result of the import window (non-blocking).
        if let (Some(path), Some(library)) = (self.import.poll(), self.library.as_mut()) {
            library.import(&path);
        }

        if button(
            ui,
            &painter,
            rescan_rect,
            "preset_rescan",
            Face::Rescan,
            ButtonState::enabled_if(ready),
            None,
        ) {
            if let Some(library) = self.library.as_mut() {
                library.rescan();
            }
        }

        if button(
            ui,
            &painter,
            folder_rect,
            "preset_folder",
            Face::Folder,
            ButtonState::enabled_if(ready),
            None,
        ) {
            if let Some(library) = self.library.as_ref() {
                desktop::open_folder(library.dir());
            }
        }

        let (face, state) = if self.import.is_open() {
            (Face::Text("..."), ButtonState::Busy)
        } else {
            (Face::Text("IMPORT"), ButtonState::enabled_if(ready))
        };
        if button(
            ui,
            &painter,
            import_rect,
            "preset_import",
            face,
            state,
            None,
        ) && ui.rect_contains_pointer(import_rect)
        {
            if let Some(library) = self.library.as_ref() {
                self.import.open(
                    self.window_handle.clone(),
                    library.dir().to_path_buf(),
                    ui.ctx().clone(),
                );
            }
        }
    }

    /// The dropdown field and, while open, the list below it.
    fn dropdown(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        field: Rect,
        bar: Rect,
        params: &SpectralOrgasmParams,
        gui_ctx: Option<&GuiContext>,
    ) {
        let response = ui.interact(field, ui.id().with("preset_dropdown"), Sense::click());
        if response.clicked() {
            self.dropdown_open = !self.dropdown_open;
        }

        let ready = self.library.is_some();
        let edge = if !ready {
            th::TEXT_OFF
        } else if self.dropdown_open {
            th::CYAN
        } else if response.hovered() {
            th::ICE
        } else {
            th::ICE.gamma_multiply(0.4)
        };
        skin::well(painter, field, edge);
        let color = if ready { th::TEXT } else { th::TEXT_OFF };
        skin::chevron(
            painter,
            Pos2::new(field.right() - 12.0, field.center().y),
            self.dropdown_open,
            color,
        );
        let selected = self.library.as_ref().and_then(PresetLibrary::selected_name);
        th::paint_text_truncated(
            ui,
            painter,
            Pos2::new(field.left() + 10.0, field.center().y),
            egui::Align2::LEFT_CENTER,
            DROPDOWN_W - 34.0,
            th::text(selected.unwrap_or("Select preset"), th::FONT_LABEL, color),
        );

        // The list hangs below the field, as many whole rows as fit in the viewport. The
        // rest are reached by scrolling.
        let count = self.library.as_ref().map_or(0, |l| l.entries().len());
        let list_top = field.bottom() + 2.0;
        let fitting_rows = ((ui.clip_rect().bottom() - list_top - 8.0) / ITEM_H).floor();
        let list_rect = Rect::from_min_size(
            Pos2::new(field.left(), list_top),
            Vec2::new(
                DROPDOWN_W,
                (count as f32).min(fitting_rows.max(1.0)) * ITEM_H,
            ),
        );

        // A press outside the bar and its open list dismisses the dropdown.
        if self.dropdown_open
            && ui.input(|i| i.pointer.any_pressed())
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !bar.contains(p) && !list_rect.contains(p))
        {
            self.dropdown_open = false;
        }

        if !self.dropdown_open {
            return;
        }
        let Some(library) = self.library.as_mut() else {
            return;
        };
        if let Some(index) = preset_list(ui, list_rect, library.entries()) {
            if let (Some(preset), Some(gui)) = (library.load(index), gui_ctx) {
                preset.apply(params, &gui.param_setter());
            }
            self.dropdown_open = false;
        }
    }

    /// The name field and SAVE.
    fn save_controls(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        input_rect: Rect,
        save_rect: Rect,
        params: &SpectralOrgasmParams,
    ) {
        // Paint the field background first: `TextEdit` only draws its glyphs (its default
        // frame is transparent), so a fill painted afterwards would bury the text.
        skin::well(painter, input_rect, th::ICE.gamma_multiply(0.4));
        let input = ui.put(
            input_rect,
            egui::TextEdit::singleline(&mut self.save_name)
                .hint_text(th::text("preset name", th::FONT_LABEL, th::TEXT_DIM))
                .font(egui::FontId::proportional(th::FONT_LABEL))
                .text_color(th::TEXT)
                .vertical_align(egui::Align::Center),
        );
        // The focus edge goes on after the widget so it can react to it; a stroke stays on
        // the edge and never covers the inset text.
        if input.has_focus() {
            painter.rect_stroke(
                input_rect,
                CornerRadius::same(th::RADIUS),
                egui::Stroke::new(1.0, th::CYAN),
                egui::StrokeKind::Inside,
            );
        }

        let clicked = button(
            ui,
            painter,
            save_rect,
            "preset_save",
            Face::Text("SAVE"),
            ButtonState::enabled_if(self.library.is_some()),
            Some(th::ICE),
        );
        // A single-line field gives up focus on Enter, so test for the loss, not the focus.
        let entered = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let name = self.save_name.trim();
        if (clicked || entered) && !name.is_empty() {
            if let Some(library) = self.library.as_mut() {
                if library.save(&Preset::from_params(name.to_string(), params)) {
                    self.save_name.clear();
                }
            }
        }
    }
}

/// How a strip button looks and whether it can be clicked.
#[derive(Clone, Copy, PartialEq)]
enum ButtonState {
    Ready,
    Disabled,
    Busy,
}

impl ButtonState {
    fn enabled_if(enabled: bool) -> Self {
        if enabled {
            Self::Ready
        } else {
            Self::Disabled
        }
    }
}

/// What a strip button shows.
enum Face {
    Text(&'static str),
    /// A folder icon, explained by a tooltip.
    Folder,
    /// A circular arrow, explained by a tooltip.
    Rescan,
}

/// Draw one strip button and report a click on it while it is ready. `lit` fills the key,
/// marking the strip's main action.
fn button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    id: &str,
    face: Face,
    state: ButtonState,
    lit: Option<Color32>,
) -> bool {
    let response = ui.interact(rect, ui.id().with(id), Sense::click());
    let press = match state {
        ButtonState::Ready => Press::of(&response, true),
        ButtonState::Busy => Press::Rest,
        ButtonState::Disabled => Press::Disabled,
    };
    let (body, ink) = skin::key(painter, rect, lit, press);
    let clicked = state == ButtonState::Ready && response.clicked();
    match face {
        Face::Text(label) => {
            th::paint_text(
                ui,
                painter,
                body.center(),
                egui::Align2::CENTER_CENTER,
                th::bold(label, th::FONT_LABEL, ink),
            );
        }
        Face::Folder => {
            folder_icon(painter, body.center(), ink);
            response.on_hover_text("Open preset folder");
        }
        Face::Rescan => {
            rescan_icon(painter, body.center(), ink);
            response.on_hover_text("Rescan preset folder");
        }
    }
    clicked
}

/// A folder outline, 15 x 13 px: Lucide's "folder" shape (ISC licence) on its 24 px grid.
fn folder_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    const OUTLINE: [(f32, f32); 16] = [
        (4.0, 20.0),
        (2.6, 19.4),
        (2.0, 18.0),
        (2.0, 5.0),
        (2.6, 3.6),
        (4.0, 3.0),
        (7.9, 3.0),
        (9.6, 3.9),
        (10.4, 5.1),
        (12.1, 6.0),
        (20.0, 6.0),
        (21.4, 6.6),
        (22.0, 8.0),
        (22.0, 18.0),
        (21.4, 19.4),
        (20.0, 20.0),
    ];
    const SCALE: f32 = 0.75;
    let points = OUTLINE
        .iter()
        .map(|&(x, y)| center + Vec2::new(x - 12.0, y - 11.5) * SCALE)
        .collect();
    painter.add(egui::Shape::closed_line(
        points,
        egui::Stroke::new(1.5, color),
    ));
}

/// A circular arrow, 13 px across: Lucide's "rotate-cw" shape (ISC licence) on its 24 px grid.
fn rescan_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    const SCALE: f32 = 0.7;
    let at = |x: f32, y: f32| center + Vec2::new(x - 12.0, y - 12.0) * SCALE;
    let stroke = egui::Stroke::new(1.5, color);

    // Three quarters of a circle clockwise from 3 o'clock, then in to the arrow head.
    let mut arc: Vec<Pos2> = (0..=18)
        .map(|step| {
            let angle = (step as f32 * 15.0).to_radians();
            at(12.0 + 9.0 * angle.cos(), 12.0 + 9.0 * angle.sin())
        })
        .collect();
    arc.extend([at(14.5, 3.4), at(16.8, 4.3), at(18.7, 5.7), at(21.0, 8.0)]);
    painter.add(egui::Shape::line(arc, stroke));
    painter.add(egui::Shape::line(
        vec![at(21.0, 3.0), at(21.0, 8.0), at(16.0, 8.0)],
        stroke,
    ));
}

/// The open preset list. Returns the clicked row.
///
/// It lives in a foreground `Area` so its rows win hit-testing against the controls drawn
/// after the header. Painting on a foreground layer alone is not enough.
fn preset_list(ui: &mut egui::Ui, list_rect: Rect, entries: &[PresetEntry]) -> Option<usize> {
    let mut clicked = None;
    egui::Area::new(ui.id().with("preset_dropdown_list"))
        .order(egui::Order::Foreground)
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .fixed_pos(list_rect.min)
        .show(ui.ctx(), |ui| {
            ui.allocate_exact_size(list_rect.size(), Sense::hover());
            let painter = ui.painter().clone();
            let corners = CornerRadius::same(th::RADIUS);
            painter.add(skin::LIFT.as_shape(list_rect, corners));
            painter.rect_filled(list_rect, corners, th::WELL);

            // Rows are opaque, so the border is painted *after* them (and the first/last
            // row keep the rounded corners) instead of being covered by square fills.
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // Edge rows are read and clicked like any other, so no fade over them.
                ui.spacing_mut().scroll.fade.strength = 0.0;
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .min_scrolled_height(0.0)
                    .show_rows(ui, ITEM_H, entries.len(), |ui, rows| {
                        for i in rows {
                            let last = i + 1 == entries.len();
                            if preset_row(ui, &entries[i].name, i, i == 0, last) {
                                clicked = Some(i);
                            }
                        }
                    });
            });
            painter.rect_stroke(
                list_rect,
                CornerRadius::same(th::RADIUS),
                egui::Stroke::new(1.0, th::ICE),
                egui::StrokeKind::Inside,
            );
        });
    clicked
}

/// One row of the preset list. Returns whether it was clicked.
fn preset_row(ui: &mut egui::Ui, name: &str, index: usize, first: bool, last: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(DROPDOWN_W, ITEM_H), Sense::hover());
    let response = ui.interact(rect, ui.id().with(("preset_item", index)), Sense::click());
    let fill = if response.hovered() {
        skin::mix(th::WELL, th::VIOLET, 0.55)
    } else {
        th::WELL
    };
    let top = if first { th::RADIUS } else { 0 };
    let bottom = if last { th::RADIUS } else { 0 };
    let radius = CornerRadius {
        nw: top,
        ne: top,
        sw: bottom,
        se: bottom,
    };
    ui.painter().rect_filled(rect, radius, fill);
    let painter = ui.painter().clone();
    th::paint_text_truncated(
        ui,
        &painter,
        Pos2::new(rect.left() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        DROPDOWN_W - 12.0,
        th::text(name, th::FONT_LABEL, th::TEXT),
    );
    response.clicked()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc;

    use super::*;
    use crate::presets::scratch_dir;

    const SAVE: Pos2 = Pos2::new(360.0, 18.0);
    const DELETE: Pos2 = Pos2::new(422.0, 18.0);
    const RESCAN: Pos2 = Pos2::new(716.0, 18.0);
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
                    .save_to_file(&dir.join(format!("{name}.sopreset")))
                    .unwrap();
            }
            Self {
                ctx: th::test_context(),
                params: SpectralOrgasmParams::default(),
                bar: PresetBarState {
                    library: Some(PresetLibrary::at(dir.clone())),
                    dropdown_open: false,
                    save_name: String::new(),
                    window_handle: None,
                    import: ImportDialog::default(),
                },
                dir,
                clicked_beneath: false,
            }
        }

        fn selected(&self) -> Option<&str> {
            self.bar.library.as_ref().unwrap().selected()
        }

        fn listed(&self) -> Vec<&str> {
            let library = self.bar.library.as_ref().unwrap();
            library.entries().iter().map(|p| p.name.as_str()).collect()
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
        assert_eq!(h.selected(), Some("C.sopreset"));
        assert!(!h.bar.dropdown_open);
    }

    #[test]
    fn the_wheel_reaches_presets_below_the_window() {
        let mut h = sixty_presets("bar_scroll");
        h.click(DROPDOWN);
        h.frame(vec![egui::Event::PointerMoved(row(3))]);
        h.frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -5000.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::default(),
        }]);
        for _ in 0..60 {
            h.frame(Vec::new());
        }
        // The 600 px window holds 28 whole rows, so the last one is now the 60th preset.
        h.click(row(27));
        assert_eq!(h.selected(), Some("P59.sopreset"));
        assert!(!h.clicked_beneath);
        assert!(!h.bar.dropdown_open);
    }
    fn sixty_presets(tag: &str) -> Harness {
        let names: Vec<String> = (0..60).map(|i| format!("P{i:02}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        Harness::new(tag, &names)
    }

    #[test]
    fn pressing_the_scrollbar_scrolls_and_keeps_the_list_open() {
        let mut h = sixty_presets("bar_scrollbar");
        h.click(DROPDOWN);
        // The bottom of the track, just inside the list's right edge.
        h.click(Pos2::new(174.0, 586.0));
        for _ in 0..60 {
            h.frame(Vec::new());
        }
        assert!(h.bar.dropdown_open, "the press closed the list");
        h.click(row(27));
        assert_eq!(h.selected(), Some("P59.sopreset"));
    }

    #[test]
    fn a_short_list_blocks_nothing_below_it() {
        let mut h = Harness::new("bar_short", &["A"]);
        h.click(DROPDOWN);
        h.click(row(1));
        assert!(h.clicked_beneath);
    }

    #[test]
    fn a_failed_load_still_selects_the_row() {
        let mut h = Harness::new("bar_failed_load", &["A", "B"]);
        fs::remove_file(h.dir.join("B.sopreset")).unwrap();
        h.click(DROPDOWN);
        h.click(row(1));
        assert_eq!(h.selected(), Some("B.sopreset"));
        assert!(!h.bar.dropdown_open);
    }

    #[test]
    fn save_writes_the_trimmed_name_and_resets_the_strip() {
        let mut h = Harness::new("bar_save", &["A"]);
        h.click(DROPDOWN);
        h.click(row(0));
        h.bar.save_name = "  Mine  ".to_string();
        h.click(SAVE);
        assert_eq!(h.files(), ["A.sopreset", "Mine.sopreset"]);
        assert_eq!(h.listed(), ["A", "Mine"]);
        assert_eq!(h.bar.save_name, "");
        assert_eq!(h.selected(), None);
    }

    #[test]
    fn a_blank_name_saves_nothing() {
        let mut h = Harness::new("bar_blank", &["A"]);
        h.bar.save_name = "   ".to_string();
        h.click(SAVE);
        assert_eq!(h.files(), ["A.sopreset"]);
        assert_eq!(h.bar.save_name, "   ");
    }

    #[test]
    fn enter_in_the_name_field_saves() {
        let mut h = Harness::new("bar_enter", &[]);
        h.click(NAME_FIELD);
        h.frame(vec![egui::Event::Text("Typed".to_string())]);
        assert_eq!(h.bar.save_name, "Typed", "the field has the focus");
        h.press_enter();
        assert_eq!(h.files(), ["Typed.sopreset"]);
        assert_eq!(h.bar.save_name, "");
    }

    #[test]
    fn delete_removes_only_the_selected_preset() {
        let mut h = Harness::new("bar_delete", &["A", "B"]);
        h.click(DELETE);
        assert_eq!(
            h.files(),
            ["A.sopreset", "B.sopreset"],
            "nothing is selected yet"
        );
        h.click(DROPDOWN);
        h.click(row(0));
        h.click(DELETE);
        assert_eq!(h.files(), ["B.sopreset"]);
        assert_eq!(h.listed(), ["B"]);
        assert_eq!(h.selected(), None);
    }

    #[test]
    fn rescan_shows_what_the_folder_holds_now() {
        let mut h = Harness::new("bar_rescan", &["A", "B"]);
        h.click(DROPDOWN);
        h.click(row(1));
        fs::remove_file(h.dir.join("B.sopreset")).unwrap();
        Preset::from_params("C".to_string(), &h.params)
            .save_to_file(&h.dir.join("C.sopreset"))
            .unwrap();
        assert_eq!(h.listed(), ["A", "B"], "nothing has read the folder again");

        h.click(RESCAN);
        assert_eq!(h.listed(), ["A", "C"]);
        assert_eq!(h.selected(), None, "the selected file is gone");

        h.click(DROPDOWN);
        h.click(row(0));
        h.click(RESCAN);
        assert_eq!(h.selected(), Some("A.sopreset"), "its file is still there");

        fs::remove_dir_all(&h.dir).unwrap();
        h.click(RESCAN);
        assert_eq!(h.listed(), [""; 0]);
        assert_eq!(h.selected(), None);
    }

    #[test]
    fn an_import_result_is_applied_once_it_arrives() {
        let mut h = Harness::new("bar_import", &["A"]);
        let downloads = scratch_dir("bar_downloads");
        let source = downloads.join("B.sopreset");
        Preset::from_params("B".to_string(), &h.params)
            .save_to_file(&source)
            .unwrap();

        let (tx, rx) = mpsc::channel();
        h.bar.import.pending = Some(rx);
        h.frame(Vec::new());
        assert!(h.bar.import.is_open(), "no result yet");
        tx.send(Some(source)).unwrap();
        h.frame(Vec::new());
        assert!(!h.bar.import.is_open());
        assert_eq!(h.listed(), ["A", "B"]);
        assert_eq!(h.selected(), None, "importing does not load");
        let _ = fs::remove_dir_all(&downloads);
    }

    #[test]
    fn a_cancelled_or_lost_import_is_forgotten() {
        let mut h = Harness::new("bar_cancel", &["A"]);
        let (tx, rx) = mpsc::channel();
        h.bar.import.pending = Some(rx);
        tx.send(None).unwrap();
        h.frame(Vec::new());
        assert!(!h.bar.import.is_open());

        let (tx, rx) = mpsc::channel::<Option<PathBuf>>();
        h.bar.import.pending = Some(rx);
        drop(tx);
        h.frame(Vec::new());
        assert!(!h.bar.import.is_open());

        let (_tx, rx) = mpsc::channel();
        h.bar.import.pending = Some(rx);
        h.bar.on_editor_closed();
        assert!(!h.bar.import.is_open());
        assert_eq!(h.files(), ["A.sopreset"]);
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
