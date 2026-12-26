// src/gui/widgets/value_box.rs
//
// The one editable number box: click it, type, Enter or click away to commit, Esc to cancel.
// Callers paint the idle look; this draws the text field while the box is being edited.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Align, Context, Id, Key, Margin, Rect, Response, Sense, Ui, UiBuilder, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{FloatParam, Param};

use super::super::{skin, theme as th};
use super::reset_to_default;

/// Narrowest text field, for boxes that are tight around their label.
const MIN_EDIT_W: f32 = 62.0;

/// A second click this soon after the one that opened the field is a double-click on the
/// box, not a word selection in the field.
const REOPEN_DOUBLE_CLICK_S: f64 = 0.4;

pub struct ValueBox<'a> {
    pub param: &'a FloatParam,
    pub setter: &'a ParamSetter<'a>,
    /// What the idle box responds to. Must include clicks.
    pub sense: Sense,
    pub enabled: bool,
    pub reset_on_double_click: bool,
    pub font_size: f32,
    /// Extra plain-value bounds, tighter than the parameter's own range.
    pub limits: Option<(f32, f32)>,
}

#[derive(Clone)]
struct Edit {
    id: Id,
    text: String,
    original: String,
    opened_at: f64,
    drawn_pass: u64,
    focused: bool,
}

fn edit_key() -> Id {
    Id::new("value_box_edit")
}

/// True while any value box is showing its text field.
pub fn is_editing(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Edit>(edit_key())).is_some()
}

/// Drop an edit whose box is no longer on screen. Call once after the page is drawn.
pub fn end_pass(ctx: &Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        if d.get_temp::<Edit>(edit_key())
            .is_some_and(|edit| edit.drawn_pass != pass)
        {
            d.remove::<Edit>(edit_key());
        }
    });
}

/// Parse typed text with the parameter's own parser into a normalized value, clamped to the
/// range. The unit is optional. `None` means the text is not a number.
pub fn parse_value(param: &FloatParam, text: &str) -> Option<f32> {
    let mut number = text.trim();
    let unit = param.unit().trim();
    if let Some(start) = number.len().checked_sub(unit.len()) {
        if number
            .get(start..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(unit))
        {
            number = number[..start].trim_end();
        }
    }

    // Comma-decimal keyboard layouts type `,` on the numpad. Three digits after it would be
    // a thousands separator, which is left alone and rejected.
    let number = match number.split_once(',') {
        Some((_, tail)) if !number.contains('.') && tail.len() != 3 => number.replacen(',', ".", 1),
        _ => number.to_string(),
    };
    if number.parse::<f32>().is_ok_and(f32::is_nan) {
        return None;
    }

    param
        .string_to_normalized_value(&number)
        .filter(|normalized| normalized.is_finite())
}

fn commit(edit: &Edit, config: &ValueBox<'_>) {
    // The field holds a rounded readout: writing it back untouched would move the value.
    if edit.text == edit.original {
        return;
    }
    let Some(normalized) = parse_value(config.param, &edit.text) else {
        return;
    };
    let mut plain = config.param.preview_plain(normalized);
    if let Some((min, max)) = config.limits {
        plain = plain.clamp(min, max);
    }
    config.setter.begin_set_parameter(config.param);
    config.setter.set_parameter(config.param, plain);
    config.setter.end_set_parameter(config.param);
}

/// Returns the box's response while it is idle, so the caller can paint it and handle drags.
/// Returns `None` while the text field is showing in its place.
pub fn value_box(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    config: &ValueBox<'_>,
) -> Option<Response> {
    #[cfg(test)]
    registry::record(ui.ctx(), config.param, rect);

    let edit = ui
        .data(|d| d.get_temp::<Edit>(edit_key()))
        .filter(|edit| edit.id == id);
    if let Some(edit) = edit {
        if config.enabled {
            show_field(ui, rect, edit, config);
            return None;
        }
        ui.data_mut(|d| d.remove::<Edit>(edit_key()));
    }

    let sense = if config.enabled {
        config.sense
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    if response.clicked() && !response.double_clicked() {
        let edit = Edit {
            id,
            text: text.to_string(),
            original: text.to_string(),
            opened_at: ui.input(|i| i.time),
            drawn_pass: ui.ctx().cumulative_pass_nr(),
            focused: false,
        };
        ui.data_mut(|d| d.insert_temp(edit_key(), edit));
        ui.ctx().request_repaint();
    }
    Some(response)
}

fn show_field(ui: &Ui, rect: Rect, mut edit: Edit, config: &ValueBox<'_>) {
    let field_id = edit.id.with("field");
    let field = Rect::from_center_size(
        rect.center(),
        Vec2::new(rect.width().max(MIN_EDIT_W), rect.height()),
    );

    if !edit.focused {
        let mut state = TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(edit.text.chars().count()),
        )));
        state.store(ui.ctx(), field_id);
        ui.memory_mut(|m| m.request_focus(field_id));
    }

    let mut child = Ui::new(
        ui.ctx().clone(),
        edit.id.with("field_ui"),
        UiBuilder::new().layer_id(ui.layer_id()).max_rect(field),
    );
    child.set_clip_rect(ui.clip_rect());
    skin::well(child.painter(), field, th::CYAN);
    let response = child.put(
        field,
        egui::TextEdit::singleline(&mut edit.text)
            .id(field_id)
            .font(egui::FontId::proportional(config.font_size))
            .text_color(th::TEXT)
            .margin(Margin::symmetric(3, 0))
            .horizontal_align(Align::Center)
            .vertical_align(Align::Center)
            .char_limit(24),
    );

    let (cancelled, left, pressed_outside, now) = ui.input(|i| {
        (
            i.key_pressed(Key::Escape),
            i.events.contains(&egui::Event::WindowFocused(false)),
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pos| !field.contains(pos)),
            i.time,
        )
    });
    let reset = config.reset_on_double_click
        && response.double_clicked()
        && now - edit.opened_at < REOPEN_DOUBLE_CLICK_S;
    // Enter and Tab both show up as lost focus.
    let done = response.lost_focus() || left || pressed_outside;

    if cancelled || reset || done {
        if reset {
            reset_to_default(config.setter, config.param);
        } else if !cancelled {
            commit(&edit, config);
        }
        ui.memory_mut(|m| m.surrender_focus(field_id));
        ui.data_mut(|d| d.remove::<Edit>(edit_key()));
        ui.ctx().request_repaint();
    } else {
        edit.focused = true;
        edit.drawn_pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(edit_key(), edit));
    }
}

/// Which parameters drew a box, so a test can check that none is missing.
#[cfg(test)]
pub mod registry {
    use super::*;

    fn key() -> Id {
        Id::new("value_box_registry")
    }

    pub(super) fn record(ctx: &Context, param: &FloatParam, rect: Rect) {
        let entry = (param as *const FloatParam as usize, rect);
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Vec<(usize, Rect)>>(key())
                .push(entry)
        });
    }

    pub fn take(ctx: &Context) -> Vec<(usize, Rect)> {
        ctx.data_mut(|d| d.remove_temp(key()).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use nice_plug::context::PluginApi;
    use nice_plug::params::internals::ParamPtr;
    use nice_plug::plugin::PluginState;
    use nice_plug::prelude::Params;

    use super::super::test_support::button_event;
    use super::super::value_pill;
    use super::*;
    use crate::gui::theme::test_context;
    use crate::params::{SpectralOrgasmParams, GAIN_MIN_DB};

    #[derive(Default)]
    struct RecordingHost(Mutex<Vec<&'static str>>);

    impl GuiContextInner for RecordingHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }
        unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {
            self.0.lock().unwrap().push("begin");
        }
        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            self.0.lock().unwrap().push("set");
            unsafe {
                param._internal_set_normalized_value(normalized);
            }
        }
        unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {
            self.0.lock().unwrap().push("end");
        }
        fn get_state(&self) -> PluginState {
            PluginState {
                version: String::new(),
                params: Default::default(),
                fields: Default::default(),
            }
        }
        fn set_state(&self, _state: PluginState) {}
    }

    const RECT: Rect = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(180.0, 120.0));

    struct Harness {
        ctx: Context,
        host: Arc<RecordingHost>,
        gui: GuiContext,
        params: SpectralOrgasmParams,
        time: f64,
    }

    impl Harness {
        fn new() -> Self {
            let host = Arc::new(RecordingHost::default());
            let mut harness = Self {
                ctx: test_context(),
                gui: GuiContext::new(host.clone()),
                host,
                params: SpectralOrgasmParams::default(),
                time: 10.0,
            };
            harness.frame(vec![]);
            harness
        }

        /// One frame holding the pill for Input gain.
        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(400.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (gui, param) = (&self.gui, &self.params.input_gain);
            let mut output = self.ctx.run_ui(input, |ui| {
                let setter = gui.param_setter();
                let text = super::super::format_slider_value(param, true);
                value_pill(ui, RECT, Id::new("pill"), &text, param, &setter, th::ICE);
                end_pass(ui.ctx());
            });
            output.textures_delta.clear();
        }

        fn click(&mut self, pos: Pos2) {
            self.frame(vec![
                Event::PointerMoved(pos),
                button_event(pos, PointerButton::Primary, true),
            ]);
            self.frame(vec![button_event(pos, PointerButton::Primary, false)]);
        }

        /// Click the box and let the field appear and take focus.
        fn open(&mut self) {
            self.time += 1.0;
            // The idle box must have been drawn for the press to land on it.
            self.frame(vec![]);
            self.click(RECT.center());
            self.frame(vec![]);
            assert!(is_editing(&self.ctx));
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]);
        }

        fn type_text(&mut self, text: &str) {
            self.frame(vec![Event::Text(text.to_string())]);
        }

        fn enter(&mut self, text: &str) {
            self.open();
            self.type_text(text);
            self.key(Key::Enter, Modifiers::NONE);
            assert!(!is_editing(&self.ctx));
        }

        fn value(&self) -> f32 {
            self.params.input_gain.value()
        }

        fn gestures(&self) -> Vec<&'static str> {
            std::mem::take(&mut *self.host.0.lock().unwrap())
        }
    }

    #[test]
    fn click_type_enter_commits_one_gesture_over_selected_text() {
        let mut h = Harness::new();
        h.enter("-3 dB");
        assert!((h.value() + 3.0).abs() < 1e-3, "got {}", h.value());
        assert_eq!(h.gestures(), ["begin", "set", "end"]);
    }

    #[test]
    fn click_away_commits() {
        let mut h = Harness::new();
        h.open();
        h.type_text("5");
        h.click(Pos2::new(10.0, 10.0));
        assert!(!is_editing(&h.ctx));
        assert!((h.value() - 5.0).abs() < 1e-3, "got {}", h.value());
    }

    #[test]
    fn losing_the_window_commits() {
        let mut h = Harness::new();
        h.open();
        h.type_text("5");
        h.frame(vec![Event::WindowFocused(false)]);
        assert!(!is_editing(&h.ctx));
        assert!((h.value() - 5.0).abs() < 1e-3);
    }

    #[test]
    fn escape_cancels() {
        let mut h = Harness::new();
        h.open();
        h.type_text("5");
        h.key(Key::Escape, Modifiers::NONE);
        assert!(!is_editing(&h.ctx));
        assert_eq!(h.value(), 0.0);
        assert!(h.gestures().is_empty());
    }

    #[test]
    fn garbage_and_untouched_text_write_nothing() {
        let mut h = Harness::new();
        for text in ["abc", "nan", "5\u{20ac}"] {
            h.enter(text);
        }
        h.open();
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.value(), 0.0);
        assert!(h.gestures().is_empty());
    }

    #[test]
    fn out_of_range_clamps() {
        let mut h = Harness::new();
        h.enter("999");
        assert_eq!(h.value(), 24.0);
        h.enter("-999");
        assert_eq!(h.value(), GAIN_MIN_DB);
    }

    #[test]
    fn editing_keys_work_inside_the_field() {
        let mut h = Harness::new();
        h.open();
        h.type_text("123");
        h.key(Key::Backspace, Modifiers::NONE);
        h.key(Key::ArrowLeft, Modifiers::NONE);
        h.key(Key::Delete, Modifiers::NONE);
        h.type_text(".5");
        h.key(Key::Enter, Modifiers::NONE);
        assert!((h.value() - 1.5).abs() < 1e-3, "got {}", h.value());

        h.open();
        h.key(Key::End, Modifiers::NONE);
        h.key(Key::A, Modifiers::COMMAND);
        h.type_text("7");
        h.key(Key::Enter, Modifiers::NONE);
        assert!((h.value() - 7.0).abs() < 1e-3, "got {}", h.value());
    }

    #[test]
    fn double_click_still_resets_the_pill() {
        let mut h = Harness::new();
        h.enter("5");
        h.time += 1.0;
        h.frame(vec![]);
        h.click(RECT.center());
        h.frame(vec![]);
        h.click(RECT.center());
        assert!(!is_editing(&h.ctx));
        assert_eq!(h.value(), 0.0);
    }

    #[test]
    fn dragging_the_pill_changes_the_value_without_opening_the_field() {
        let mut h = Harness::new();
        let start = RECT.center();
        h.frame(vec![
            Event::PointerMoved(start),
            button_event(start, PointerButton::Primary, true),
        ]);
        for dy in [10.0, 30.0] {
            h.frame(vec![Event::PointerMoved(start - Vec2::new(0.0, dy))]);
        }
        h.frame(vec![button_event(
            start - Vec2::new(0.0, 30.0),
            PointerButton::Primary,
            false,
        )]);
        assert!(!is_editing(&h.ctx));
        assert!(h.value() > 0.0);
    }

    #[test]
    fn parses_units_with_or_without_a_space() {
        let p = SpectralOrgasmParams::default();
        let plain = |param: &FloatParam, text: &str| {
            parse_value(param, text).map(|n| param.preview_plain(n))
        };
        let near = |param: &FloatParam, text: &str, expected: f32| {
            let got = plain(param, text).unwrap_or_else(|| panic!("{text:?} was rejected"));
            assert!((got - expected).abs() < 1e-2, "{text:?} gave {got}");
        };

        near(&p.input_gain, "-3", -3.0);
        near(&p.input_gain, "-3 dB", -3.0);
        near(&p.input_gain, "-3db", -3.0);
        near(&p.input_gain, "-inf dB", GAIN_MIN_DB);
        near(&p.attack_time, "50ms", 50.0);
        near(&p.attack_time, " 50 MS ", 50.0);
        near(&p.env_time_scale, "1.5x", 1.5);
        near(&p.env_time_scale, "1,5", 1.5);
        near(&p.mix, "50%", 50.0);
        near(&p.low_freq, "300hz", 300.0);

        for text in [
            "", "-", ".", "abc", "nan", "NaN ms", "1,000", "5 dB", "\u{e9}1",
        ] {
            assert_eq!(plain(&p.attack_time, text), None, "{text:?}");
        }
        for text in ["nan", "5\u{20ac}", "\u{e9}1"] {
            assert_eq!(plain(&p.input_gain, text), None, "{text:?}");
        }
    }

    #[test]
    fn every_parameter_round_trips_its_own_readout_and_clamps() {
        let params = SpectralOrgasmParams::default();
        let mut floats = 0;
        for (id, ptr, _) in params.param_map() {
            let ParamPtr::FloatParam(ptr) = ptr else {
                continue;
            };
            floats += 1;
            // Safety: `params` outlives the loop.
            let param = unsafe { &*ptr };
            let readout = super::super::format_param_value(param);
            assert!(parse_value(param, &readout).is_some(), "{id}: {readout}");
            assert_eq!(parse_value(param, "1e9"), Some(1.0), "{id}");
            assert_eq!(parse_value(param, "-1e9"), Some(0.0), "{id}");
            assert_eq!(parse_value(param, "junk"), None, "{id}");
        }
        assert_eq!(floats, 47);
    }
}
