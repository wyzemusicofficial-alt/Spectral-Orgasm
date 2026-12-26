// src/gui/mod.rs
//
// Editor layout for Spectral Orgasm.
//
// The UI is split into four layers:
//   theme.rs, skin.rs  palette, metrics, fonts and the drawn parts
//   pbr.rs, sprites.rs the renderer and the chrome/gel parts it shades once
//   widgets/           knobs, sliders, toggles, selectors, band windows
//   analyzer.rs        spectrum plot + interactive crossover handles
//   this file          the page-level layout
//
// Page sections, top to bottom:
//   header.rs     wordmark and preset strip
//   analyzer.rs   (below the band windows)
//   rack.rs       timing, output and modes
//   panel.rs      tabbed envelope / web / advanced controls
//
// Section state modules:
//   preset_bar.rs  preset strip drawing
//   desktop.rs     file window and file manager
//   scale_menu.rs  GUI-scale menu (open flag, persisted default scale)
//   resize.rs      keeps GUI scale and window size in step
//
// Sections allocate fixed rectangles and paint into them rather than relying on nested
// auto-layout. That is deliberate: the previous implementation fought egui's auto-layout
// (`set_width` inside frames inside horizontal rows) and ended up squeezing two of the
// three band cards and the whole OUTPUT section off-screen.

mod analyzer;
mod desktop;
mod header;
mod host_focus;
mod panel;
mod pbr;
mod preset_bar;
mod rack;
mod resize;
mod scale_menu;
pub mod settings;
mod skin;
mod sprites;
mod theme;
mod widgets;

/// Logical size the layout is designed for at 100 % GUI scale.
pub const BASE_WIDTH: f32 = 1180.0;
pub const BASE_HEIGHT: f32 = 820.0;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use atomic_float::AtomicF32;
use egui::{Pos2, Rect, Vec2};
use nice_plug::context::gui::{GuiContext, ParamSetter};
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};

use self::analyzer::CrossoverHandle;
use self::preset_bar::PresetBarState;
use self::resize::ResizeState;
use self::scale_menu::ScaleMenuState;
use self::theme as th;
use self::widgets as w;
use crate::params::SpectralOrgasmParams;
use crate::spectrum::SpectrumAnalyzer;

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
    /// Preset strip state (library, open list, name field, import window).
    presets: PresetBarState,
    /// Selected tab of the bottom window.
    tab: usize,
    /// Crossover handle currently being dragged in the analyzer.
    dragging_crossover: Option<CrossoverHandle>,
    /// Title's GUI-scale menu state (open flag + persisted default scale).
    scale_menu: ScaleMenuState,
    /// Window size / GUI scale synchronisation and the corner-grip drag.
    resize: ResizeState,
}

impl SpectralOrgasmEditor {
    pub fn new(
        params: Arc<SpectralOrgasmParams>,
        analyzer: SpectrumAnalyzer,
        sample_rate: Arc<AtomicF32>,
        ui_scale: f32,
    ) -> Self {
        Self {
            params,
            analyzer,
            sample_rate,
            gui_ctx: None,
            presets: PresetBarState::new(None),
            tab: 0,
            dragging_crossover: None,
            scale_menu: ScaleMenuState::new(ui_scale),
            resize: ResizeState::default(),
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
        // Here, not in `editor_closed`: nice-plug-egui 0.4 never calls that.
        self.resize = ResizeState::default();
        self.gui_ctx = Some(gui_ctx);
        // Keep the editor window handle so native dialogs can be owned by the plugin window.
        self.presets
            .set_window_handle(Some(frame.baseview_window().platform_handle()));
        Ok(())
    }

    fn editor_closed(&mut self) {
        // Drop the modal parent handle and any pending import receiver so a late result
        // is ignored rather than applied after reopen.
        self.presets.on_editor_closed();
        self.gui_ctx = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        // Drain the ring buffer and recompute the spectrum (GUI thread only).
        self.analyzer.process_fft();

        // The real window size: egui's screen rect is a pass behind while the zoom changes.
        let size = frame.baseview_window().size();
        let physical = Vec2::new(size.physical.width as f32, size.physical.height as f32);
        let window = self
            .resize
            .begin_pass(ui.ctx(), physical / size.scale_factor as f32);
        ui.set_clip_rect(window);

        skin::backdrop(ui.painter(), window);

        // ~60 Hz updates keep the analyzer smooth without free-running the CPU.
        ui.ctx().request_repaint_after(Duration::from_millis(16));

        // Fixed-size page: a window of another shape gets background around it, not reflow.
        let page_rect = resize::page_rect(window);
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(page_rect));
        let handle = frame.baseview_window().platform_handle();
        host_focus::begin_pass(ui.ctx(), &handle);
        self.page(&mut page, page_rect.shrink(th::MARGIN));

        self.resize.grip(ui, window);
        host_focus::end_pass(ui.ctx(), &handle);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Page
// ═══════════════════════════════════════════════════════════════════════════════

impl SpectralOrgasmEditor {
    /// Stack the sections inside `content`.
    fn page(&mut self, ui: &mut egui::Ui, content: Rect) {
        let mut top = content.top();
        let mut row = |height: f32| {
            let size = Vec2::new(content.width(), height);
            let rect = Rect::from_min_size(Pos2::new(content.left(), top), size);
            top += height + th::GAP;
            rect
        };
        let header_rect = row(th::HEADER_H);
        let bands_rect = row(th::BANDS_H);
        let analyzer_rect = row(th::ANALYZER_H);
        let rack_rect = row(th::UTILITY_H);
        let panel_rect = content.with_min_y(top);

        header::show(ui, header_rect, self);

        // Clone so the parameter setter no longer borrows `self`; widgets then borrow
        // individual fields freely.
        let Some(gui) = self.gui_ctx.clone() else {
            return;
        };
        let setter = gui.param_setter();
        let low_freq = self.params.low_freq.value();
        let high_freq = self.params.high_freq.value();
        let sample_rate = self.sample_rate.load(Ordering::Relaxed);

        band_cards(ui, bands_rect, &self.params, &setter, low_freq, high_freq);

        let salt = ui.id().with("analyzer");
        analyzer::show(
            ui,
            analyzer_rect,
            salt,
            &mut self.dragging_crossover,
            analyzer::AnalyzerInput {
                db_bins: &self.analyzer.db_bins,
                sample_rate,
                setter: &setter,
                low: &self.params.low_freq,
                high: &self.params.high_freq,
                low_freq,
                high_freq,
            },
        );

        rack::show(ui, rack_rect, &self.params, &setter);
        panel::show(
            ui,
            panel_rect,
            &mut self.tab,
            &self.params,
            &setter,
            sample_rate,
        );
    }
}

fn band_cards(
    ui: &egui::Ui,
    rect: Rect,
    params: &SpectralOrgasmParams,
    setter: &ParamSetter,
    low_freq: f32,
    high_freq: f32,
) {
    let card_w = (rect.width() - th::GAP * 2.0) / 3.0;
    let cards = [
        ("low", format!("20 – {low_freq:.0} Hz")),
        ("mid", format!("{low_freq:.0} – {high_freq:.0} Hz")),
        ("high", format!("{high_freq:.0} – 20k Hz")),
    ];
    for (i, (band, (key, range))) in params.bands().into_iter().zip(cards).enumerate() {
        let card = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * (card_w + th::GAP), rect.top()),
            Vec2::new(card_w, rect.height()),
        );
        w::band_card(ui, card, ui.id().with(key), i, &range, band, setter);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
//  Value boxes on the real page
// ═══════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use egui::{Event, Key, Modifiers, PointerButton, RawInput};
    use nice_plug::context::gui::{GuiContextInner, ParamSetter};
    use nice_plug::context::PluginApi;
    use nice_plug::params::internals::ParamPtr;
    use nice_plug::plugin::PluginState;
    use nice_plug::prelude::{FloatParam, Param, Params};

    use super::widgets::value_box::{self, registry};
    use super::*;

    struct Host;

    impl GuiContextInner for Host {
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
                params: Default::default(),
                fields: Default::default(),
            }
        }
        fn set_state(&self, _state: PluginState) {}
    }

    struct Page {
        editor: SpectralOrgasmEditor,
        ctx: egui::Context,
        time: f64,
    }

    impl Page {
        fn new() -> Self {
            let params = Arc::new(SpectralOrgasmParams::default());
            let (_, consumer) = rtrb::RingBuffer::new(16);
            let mut editor = SpectralOrgasmEditor {
                params: params.clone(),
                analyzer: SpectrumAnalyzer::new(consumer),
                sample_rate: Arc::new(AtomicF32::new(48_000.0)),
                gui_ctx: None,
                presets: PresetBarState::without_library(),
                tab: 0,
                dragging_crossover: None,
                scale_menu: ScaleMenuState::new(1.0),
                resize: ResizeState::default(),
            };
            let gui = GuiContext::new(Arc::new(Host));
            // Enable the controls that are dimmed by default.
            let setter: ParamSetter = gui.param_setter();
            setter.set_parameter(&params.safety_clip, true);
            setter.set_parameter(&params.stereo_mode, 1);
            editor.gui_ctx = Some(gui);
            Self {
                editor,
                ctx: theme::test_context(),
                time: 10.0,
            }
        }

        /// One frame; returns the boxes drawn in it.
        fn frame(&mut self, events: Vec<Event>) -> Vec<(usize, Rect)> {
            self.time += 0.05;
            let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(BASE_WIDTH, BASE_HEIGHT));
            let input = RawInput {
                screen_rect: Some(window),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let editor = &mut self.editor;
            let mut output = self.ctx.run_ui(input, |ui| {
                registry::take(ui.ctx());
                editor.page(ui, window.shrink(th::MARGIN));
                value_box::end_pass(ui.ctx());
            });
            output.textures_delta.clear();
            registry::take(&self.ctx)
        }

        fn button(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }

        fn type_and_enter(&mut self, rect: Rect, text: &str) {
            self.time += 1.0;
            self.button(rect.center(), true);
            self.button(rect.center(), false);
            self.frame(vec![]);
            assert!(value_box::is_editing(&self.ctx), "no field at {rect:?}");
            self.frame(vec![Event::Text(text.to_string())]);
            self.frame(vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            assert!(!value_box::is_editing(&self.ctx));
        }
    }

    #[test]
    fn every_value_box_on_every_tab_takes_typed_input() {
        let mut page = Page::new();
        let params = page.editor.params.clone();
        let floats: Vec<*const FloatParam> = params
            .param_map()
            .into_iter()
            .filter_map(|(_, ptr, _)| match ptr {
                ParamPtr::FloatParam(ptr) => Some(ptr),
                _ => None,
            })
            .collect();
        let mut seen = BTreeSet::new();

        for tab in 0..3 {
            page.editor.tab = tab;
            page.frame(vec![]);
            for (address, rect) in page.frame(vec![]) {
                if !seen.insert(address) {
                    continue;
                }
                let param = floats
                    .iter()
                    // Safety: `params` owns every pointee and outlives the test.
                    .map(|ptr| unsafe { &**ptr })
                    .find(|p| *p as *const FloatParam as usize == address)
                    .expect("a box for an unknown parameter");
                let before = param.value();
                page.type_and_enter(rect, "-1e9");
                let low = param.modulated_normalized_value();
                // The crossover labels move with their value, so find the box again.
                let rect = page
                    .frame(vec![])
                    .into_iter()
                    .find(|(a, _)| *a == address)
                    .expect("box vanished")
                    .1;
                page.type_and_enter(rect, "1e9");
                let high = param.modulated_normalized_value();
                assert!(
                    low < high,
                    "{} did not follow typing: {low} then {high}",
                    param.name()
                );
                let gui = page.editor.gui_ctx.clone().unwrap();
                gui.param_setter().set_parameter(param, before);
            }
        }

        assert_eq!(seen.len(), floats.len());
        assert_eq!(seen.len(), 47);
    }

    #[test]
    fn a_drag_starting_on_a_crossover_label_still_moves_the_crossover() {
        let mut page = Page::new();
        let params = page.editor.params.clone();
        let address = &params.low_freq as *const FloatParam as usize;
        page.frame(vec![]);
        let rect = page
            .frame(vec![])
            .into_iter()
            .find(|(a, _)| *a == address)
            .unwrap()
            .1;
        let before = params.low_freq.value();

        page.button(rect.center(), true);
        for dx in [20.0, 60.0] {
            page.frame(vec![Event::PointerMoved(
                rect.center() + Vec2::new(dx, 0.0),
            )]);
        }
        page.button(rect.center() + Vec2::new(60.0, 0.0), false);

        assert!(!value_box::is_editing(&page.ctx));
        assert!(params.low_freq.value() > before);
    }
}
