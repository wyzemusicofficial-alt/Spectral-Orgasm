// src/gui/widgets/mod.rs
//
// Reusable control primitives: rotary knobs, horizontal sliders, value readouts, toggle
// keys, segmented selectors and the band window.
//
// Every widget draws into an explicitly allocated `Rect` instead of letting auto-layout
// decide widths. That keeps columns aligned and stops long labels from pushing cards
// off-screen, which is what broke the previous layout.

mod badge;
mod band_card;
mod knob;
mod slider;
mod toggles;
pub mod value_box;

pub use badge::value_pill;
pub use band_card::band_card;
pub use knob::{knob, utility_knob};
pub use slider::{slider, slider_column, split_columns, Row, SliderConfig};
pub use toggles::{int_selector, mini_toggle, segmented, toggle_in};
pub use value_box::{value_box, ValueBox};

use egui::{Response, Ui, Vec2};
use nice_plug::context::gui::ParamSetter;
use nice_plug::prelude::{FloatParam, Param};

use crate::params::format_gain_db;

// ── Metrics ───────────────────────────────────────────────────────────────────

/// The band knobs.
pub const KNOB_SIZE: f32 = 76.0;
/// Knobs of the controls that belong to no band.
pub const UTILITY_KNOB_SIZE: f32 = 58.0;
pub(super) const KNOB_PILL_W: f32 = 76.0;
pub(super) const PILL_H: f32 = 19.0;

/// Pixels of vertical travel required for a knob to sweep its full range.
pub(super) const KNOB_SPAN_PX: f32 = 170.0;

// ── Parameter write helpers ───────────────────────────────────────────────────

#[inline]
pub(super) fn set_normalized(setter: &ParamSetter, param: &FloatParam, norm: f32) {
    setter.begin_set_parameter(param);
    setter.set_parameter_normalized(param, norm.clamp(0.0, 1.0));
    setter.end_set_parameter(param);
}

#[inline]
pub(super) fn reset_to_default(setter: &ParamSetter, param: &FloatParam) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, param.default_plain_value());
    setter.end_set_parameter(param);
}

/// A FloatParam value with 2 decimal places and its unit.
pub(super) fn format_param_value(param: &FloatParam) -> String {
    format!("{:.2}{}", param.value(), param.unit())
}

/// Readout for controls that may be gains. Those share the host formatter's true-mute rule,
/// so the bottom of Input/Output reads `-inf` instead of `-24.00`.
pub fn format_slider_value(param: &FloatParam, gain_db: bool) -> String {
    if gain_db {
        format!("{}{}", format_gain_db(param.value(), 2), param.unit())
    } else {
        format_param_value(param)
    }
}

// ── Keyboard ──────────────────────────────────────────────────────────────────

/// Adjust a focused control: arrows step 1 % (Shift: 10 %), Home/End jump to the range ends.
pub(super) fn keyboard_adjust(
    ui: &Ui,
    response: &Response,
    param: &FloatParam,
    setter: &ParamSetter,
) {
    if !response.has_focus() {
        return;
    }
    // Claim the arrow keys so egui's directional focus navigation does not move focus to a
    // neighbouring control while the user is adjusting this one.
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            response.id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    let current = param.range().normalize(param.value());
    let target = ui.input(|i| {
        let step = if i.modifiers.shift { 0.1 } else { 0.01 };
        if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
            Some(current + step)
        } else if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
            Some(current - step)
        } else if i.key_pressed(egui::Key::Home) {
            Some(0.0)
        } else if i.key_pressed(egui::Key::End) {
            Some(1.0)
        } else {
            None
        }
    });
    if let Some(target) = target {
        set_normalized(setter, param, target);
    }
}

// ── Frame-rate independent dragging ──────────────────────────────────────────

#[derive(Clone, Copy)]
struct DragStart {
    norm: f32,
    /// Pointer travel already spent when egui decided this gesture was a drag rather
    /// than a click.
    spent: Vec2,
}

/// Value shown while dragging a knob.
///
/// The drag is anchored to wherever it *started* and offset by total pointer travel, so a
/// knob sweeps the same distance at 60 Hz and at 144 Hz. Using the per-frame
/// `drag_delta()` instead makes controls feel much faster on high-refresh monitors.
/// Holding Shift quarters the sensitivity for fine adjustments.
pub(super) fn drag_norm(ui: &Ui, response: &Response, current: f32) -> f32 {
    if response.drag_started() {
        let spent = response.total_drag_delta().unwrap_or(Vec2::ZERO);
        ui.data_mut(|d| {
            d.insert_temp(
                response.id,
                DragStart {
                    norm: current,
                    spent,
                },
            )
        });
    }

    if !response.dragged() {
        return current;
    }

    let (start_norm, start_spent) = ui
        .data(|d| d.get_temp::<DragStart>(response.id))
        .map(|s| (s.norm, s.spent))
        .unwrap_or((current, Vec2::ZERO));

    // Controls that also sense clicks only commit to "this is a drag" once the pointer
    // has moved a few pixels, so the travel already spent reaching that threshold is
    // subtracted. Without it the knob would jump the moment the drag engages.
    let Some(total) = response.total_drag_delta() else {
        return current;
    };
    let travel_px = -(total - start_spent).y;

    let fine = ui.input(|i| i.modifiers.shift);
    let span = if fine {
        KNOB_SPAN_PX * 4.0
    } else {
        KNOB_SPAN_PX
    };

    (start_norm + travel_px / span).clamp(0.0, 1.0)
}

// ── Test support shared by knob and slider interaction tests ─────────────────

#[cfg(test)]
pub(super) mod test_support {
    use std::collections::BTreeMap;

    use egui::{Event, Modifiers, Pos2};
    use nice_plug::context::gui::GuiContextInner;
    use nice_plug::context::PluginApi;
    use nice_plug::params::internals::ParamPtr;
    use nice_plug::plugin::PluginState;

    /// Stand-in host that writes parameter edits straight into the parameter's own
    /// storage, exactly like the `preview` harness does.
    pub(super) struct TestHost;

    impl GuiContextInner for TestHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }

        unsafe fn raw_begin_set_parameter(&self, _param: ParamPtr) {}

        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            unsafe {
                param._internal_set_normalized_value(normalized);
            }
        }

        unsafe fn raw_end_set_parameter(&self, _param: ParamPtr) {}

        fn get_state(&self) -> PluginState {
            PluginState {
                version: String::new(),
                params: BTreeMap::new(),
                fields: BTreeMap::new(),
            }
        }

        fn set_state(&self, _state: PluginState) {}
    }

    pub(super) fn button_event(pos: Pos2, button: egui::PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }
}
