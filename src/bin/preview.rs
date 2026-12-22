//! Standalone GUI preview harness (development only).
//!
//! Opens the real `SpectralOrgasmEditor` in its own native window so the layout can be
//! inspected and screenshotted without loading the plugin into a DAW. Parameter edits are
//! written straight back into the `FloatParam`/`BoolParam` atomics, and a synthetic signal
//! is fed through the ring buffer so the spectrum analyzer has something to draw.
//!
//! Run with: `cargo run --release --bin preview`

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Duration;

use atomic_float::AtomicF32;
use nice_plug::context::gui::{GuiContext, GuiContextInner};
use nice_plug::context::PluginApi;
use nice_plug::params::internals::ParamPtr;
use nice_plug::plugin::PluginState;
use nice_plug_egui::baseview;
use nice_plug_egui::baseview::dpi::LogicalSize;
use nice_plug_egui::{EguiWindow, EguiWindowSettings, Frame, NiceEguiApp};

use spectral_orgasm::gui::SpectralOrgasmEditor;
use spectral_orgasm::params::SpectralOrgasmParams;
use spectral_orgasm::spectrum::SpectrumAnalyzer;

// ── Fake host ─────────────────────────────────────────────────────────────────

/// Writes GUI parameter edits directly into the parameter's own storage, standing in for
/// a real host's automation handling.
struct PreviewContext;

impl GuiContextInner for PreviewContext {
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

// ── Window app ────────────────────────────────────────────────────────────────

struct PreviewApp {
    editor: SpectralOrgasmEditor,
    gui_ctx: GuiContext,
}

impl nice_plug_egui::App for PreviewApp {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        frame: &mut Frame,
    ) -> Result<(), baseview::HandlerError> {
        self.editor.build(egui_ctx, self.gui_ctx.clone(), frame)
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame) {
        self.editor.ui(ui, frame);
    }
}

// ── Synthetic test signal ─────────────────────────────────────────────────────

/// Pushes a deterministic musical-ish signal (fundamentals + harmonics + noise) into the
/// ring buffer at roughly real-time rate so the analyzer renders a believable spectrum.
fn spawn_test_signal(mut producer: rtrb::Producer<f32>) {
    std::thread::spawn(move || {
        // 44.1 kHz, pushed in 10 ms chunks.
        const CHUNK: usize = 441;
        let mut phase = [0.0_f32; 6];
        let mut noise_state: u32 = 0x2545_F491;
        let freqs = [55.0, 110.0, 440.0, 1_760.0, 5_200.0, 9_800.0];
        let amps = [0.34, 0.26, 0.18, 0.12, 0.07, 0.04];

        loop {
            for _ in 0..CHUNK {
                let mut sample = 0.0_f32;
                for (i, freq) in freqs.iter().enumerate() {
                    sample += amps[i] * (phase[i]).sin();
                    phase[i] += 2.0 * PI * freq / 44_100.0;
                    if phase[i] > 2.0 * PI {
                        phase[i] -= 2.0 * PI;
                    }
                }
                // Small LCG noise floor.
                noise_state = noise_state
                    .wrapping_mul(1_664_525)
                    .wrapping_add(1_013_904_223);
                let noise = ((noise_state >> 8) as f32 / 16_777_216.0 - 0.5) * 0.05;
                let _ = producer.push(sample + noise);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}

fn main() {
    let params = Arc::new(SpectralOrgasmParams::default());
    let (producer, consumer) = rtrb::RingBuffer::new(8192);
    let sample_rate = Arc::new(AtomicF32::new(44_100.0));

    spawn_test_signal(producer);

    let ui_scale = spectral_orgasm::gui::settings::UiSettings::load().scale;

    let editor = SpectralOrgasmEditor::new(
        params,
        SpectrumAnalyzer::new(consumer),
        sample_rate,
        ui_scale,
    );

    let app = PreviewApp {
        editor,
        gui_ctx: GuiContext::new(Arc::new(PreviewContext)),
    };

    EguiWindow::create(
        EguiWindowSettings::new()
            .with_title("Spectral Orgasm - GUI Preview")
            .with_size(LogicalSize {
                width: spectral_orgasm::gui::BASE_WIDTH,
                height: spectral_orgasm::gui::BASE_HEIGHT,
            })
            .with_zoom_factor(ui_scale)
            .with_resizable(true),
        app,
    )
    .expect("failed to open preview window")
    .run_until_closed()
    .expect("preview window errored");
}
