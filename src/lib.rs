#![allow(clippy::pedantic)]

pub mod dsp;
pub mod gui;
pub mod params;
pub mod presets;
mod snapshot;
pub mod spectrum;

use params::SpectralOrgasmParams;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use atomic_float::AtomicF32;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::editor::ResizeHint;
use nice_plug::prelude::*;
use nice_plug_egui::{
    create_egui_editor, EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier,
};
use rtrb::RingBuffer;

use dsp::chain::SpectralProcessor;

/// Initial logical window size for the editor (layout is designed for this at 100 %).
const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(gui::BASE_WIDTH, gui::BASE_HEIGHT);

/// Smallest window the host may set: the layout at the lowest supported GUI scale,
/// so zooming out is never blocked by the size constraints.
const MIN_WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(
    gui::BASE_WIDTH * gui::settings::MIN_UI_SCALE,
    gui::BASE_HEIGHT * gui::settings::MIN_UI_SCALE,
);

pub struct SpectralOrgasm {
    params: Arc<SpectralOrgasmParams>,
    processor: SpectralProcessor,
    sample_rate: f32,

    editor_state: Arc<EguiEditorState>,
    repaint_notifier: RepaintNotifier,

    /// Lock-free bridge: audio thread pushes, GUI thread's analyzer pops.
    sample_producer: rtrb::Producer<f32>,
    /// Shared so the GUI spectrum axis knows the current sample rate.
    sample_rate_shared: Arc<AtomicF32>,

    /// Last latency value reported to the host (host-rate samples).
    reported_latency: u32,

    initial_editor: Option<gui::SpectralOrgasmEditor>,
}

impl Default for SpectralOrgasm {
    fn default() -> Self {
        let params = Arc::new(SpectralOrgasmParams::default());

        // GUI scale is a per-installation preference, not host/project state.
        let ui_scale = gui::settings::UiSettings::load().scale;

        let (sample_producer, sample_consumer) = RingBuffer::new(8192);
        let sample_rate_shared = Arc::new(AtomicF32::new(44100.0));

        let initial_editor = gui::SpectralOrgasmEditor::new(
            params.clone(),
            spectrum::SpectrumAnalyzer::new(sample_consumer),
            sample_rate_shared.clone(),
            ui_scale,
        );

        Self {
            params: params.clone(),
            processor: SpectralProcessor::new(44100.0),
            sample_rate: 44100.0,
            editor_state: EguiEditorState::from_size(WINDOW_SIZE, ui_scale),
            repaint_notifier: RepaintNotifier::new(),
            sample_producer,
            sample_rate_shared,
            reported_latency: 0,
            initial_editor: Some(initial_editor),
        }
    }
}

impl Plugin for SpectralOrgasm {
    const NAME: &'static str = "Spectral Orgasm";
    const VENDOR: &'static str = "Wyz3Music";
    const URL: &'static str = "https://www.youtube.com/@wyzemusic_official";
    const EMAIL: &'static str = "wyzemusicofficial@gmail.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    type Editor = EguiEditor<gui::SpectralOrgasmEditor>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_egui_editor(
            self.editor_state.clone(),
            self.repaint_notifier.clone(),
            EguiNiceSettings::new()
                .with_tile("Spectral Orgasm")
                .with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_WINDOW_SIZE)),
            self.initial_editor.take().unwrap(),
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.sample_rate_shared
            .store(self.sample_rate, Ordering::Relaxed);
        self.processor.update_sample_rate(self.sample_rate)
    }

    fn reset(&mut self) {
        self.processor.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let vals = snapshot::read(&self.params);

        self.processor.prepare_block(&vals);
        // Report latency only when it actually changes: hosts restart processing
        // (CLAP/VST3) whenever the latency value changes, and never for the default
        // off path (latency 0).
        let latency = self.processor.latency_samples();
        if latency != self.reported_latency {
            context.set_latency_samples(latency);
            self.reported_latency = latency;
        }

        for mut channel_samples in buffer.iter_samples() {
            if channel_samples.len() >= 2 {
                // Never panic on the audio thread: the buffer config guarantees two channels,
                // but a hostile host is not allowed to turn that into an unwrap.
                let Some(in_l) = channel_samples.get_mut(0).map(|s| *s) else {
                    continue;
                };
                let Some(in_r) = channel_samples.get_mut(1).map(|s| *s) else {
                    continue;
                };
                let (out_l, out_r) = self.processor.process_stereo_sample(in_l, in_r, &vals);
                if let Some(sample) = channel_samples.get_mut(0) {
                    *sample = out_l;
                }
                if let Some(sample) = channel_samples.get_mut(1) {
                    *sample = out_r;
                }
                let _ = self.sample_producer.push((out_l + out_r) * 0.5);
            } else if channel_samples.len() == 1 {
                let Some(input) = channel_samples.get_mut(0).map(|s| *s) else {
                    continue;
                };
                let out = self.processor.process_mono_sample(input, &vals);
                if let Some(sample) = channel_samples.get_mut(0) {
                    *sample = out;
                }
                let _ = self.sample_producer.push(out);
            }
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for SpectralOrgasm {
    const CLAP_ID: &'static str = "com.wyz3music.spectral-orgasm";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A 3-band transient shaper");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
    ];
}

impl Vst3Plugin for SpectralOrgasm {
    const VST3_CLASS_ID: [u8; 16] = *b"SpecOrgasmPlugin";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx];
}

nice_export_clap!(SpectralOrgasm);
nice_export_vst3!(SpectralOrgasm);
