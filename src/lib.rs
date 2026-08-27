#![allow(clippy::pedantic)]

pub mod dsp;
pub mod gui;
pub mod params;

use params::SpectralOrgasmParams;

use nice_plug::prelude::*;
use ringbuf::{HeapConsumer, HeapProducer, HeapRb};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};

const SCOPE_RING_BUFFER_SIZE: usize = 8192;

static SAMPLE_RATE_BITS: AtomicU32 = AtomicU32::new(44100.0f32.to_bits());

/// Current host sample rate, shared with the GUI thread for FFT bin mapping.
pub(crate) fn sample_rate() -> f32 {
    f32::from_bits(SAMPLE_RATE_BITS.load(Ordering::Relaxed))
}

fn set_sample_rate(sample_rate: f32) {
    SAMPLE_RATE_BITS.store(sample_rate.to_bits(), Ordering::Relaxed);
}

static SCOPE_CONSUMER_BRIDGE: OnceLock<Mutex<Option<HeapConsumer<f32>>>> = OnceLock::new();

/// Consumer half of the scope ring buffer, handed to the editor when it opens.
pub(crate) fn scope_consumer() -> &'static Mutex<Option<HeapConsumer<f32>>> {
    SCOPE_CONSUMER_BRIDGE.get_or_init(|| Mutex::new(None))
}

pub struct SpectralOrgasm {
    params: Arc<SpectralOrgasmParams>,
    processor: SpectralProcessor,
    sample_rate: f32,
    scope_producer: HeapProducer<f32>,
    scope_scratch: Vec<f32>,
}

impl Default for SpectralOrgasm {
    fn default() -> Self {
        let (scope_producer, consumer) = HeapRb::<f32>::new(SCOPE_RING_BUFFER_SIZE).split();
        // Single global scope consumer (last instance wins) — acceptable for a mono plugin.
        // Guard against poisoning.
        if let Ok(mut guard) = scope_consumer().lock() {
            *guard = Some(consumer);
        }
        set_sample_rate(44100.0);

        Self {
            params: Arc::new(SpectralOrgasmParams::default()),
            processor: SpectralProcessor::new(44100.0),
            sample_rate: 44100.0,
            scope_producer,
            scope_scratch: Vec::with_capacity(SCOPE_RING_BUFFER_SIZE),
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

    type Editor = gui::SpectralOrgasmEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        Some(gui::SpectralOrgasmEditor::new(self.params.clone()))
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        set_sample_rate(self.sample_rate);
        self.processor.update_sample_rate(self.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.processor.reset();
        self.scope_scratch.clear();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let vals = ProcessingValues {
            input_gain: 10.0_f32.powf(self.params.input_gain.value() / 20.0),
            output_gain: 10.0_f32.powf(self.params.output_gain.value() / 20.0),
            mix: self.params.mix.value() / 100.0,
            low_attack: self.params.low_attack.value(),
            low_sustain: self.params.low_sustain.value(),
            mid_attack: self.params.mid_attack.value(),
            mid_sustain: self.params.mid_sustain.value(),
            high_attack: self.params.high_attack.value(),
            high_sustain: self.params.high_sustain.value(),
            low_gain: 10.0_f32.powf(self.params.low_gain.value() / 20.0),
            mid_gain: 10.0_f32.powf(self.params.mid_gain.value() / 20.0),
            high_gain: 10.0_f32.powf(self.params.high_gain.value() / 20.0),
            low_freq: self.params.low_freq.value(),
            high_freq: self.params.high_freq.value(),
            env_attack_ms: self.params.attack_time.value(),
            env_release_ms: self.params.release_time.value(),
            web_low: CombParams {
                delay_ms: self.params.web_low_delay.value(),
                feedback: self.params.web_low_feedback.value(),
                mix: self.params.web_low_mix.value() / 100.0,
            },
            web_mid: CombParams {
                delay_ms: self.params.web_mid_delay.value(),
                feedback: self.params.web_mid_feedback.value(),
                mix: self.params.web_mid_mix.value() / 100.0,
            },
            web_high: CombParams {
                delay_ms: self.params.web_high_delay.value(),
                feedback: self.params.web_high_feedback.value(),
                mix: self.params.web_high_mix.value() / 100.0,
            },
            web_mode: self.params.web_mode.value(),
            delta: self.params.delta.value(),
            safety_clip: self.params.safety_clip.value(),
            dc_blocker: self.params.dc_blocker.value(),
        };

        self.processor.prepare_block(&vals);

        // Ensure scope scratch can hold the whole block without allocating on the audio thread.
        let block_frames = buffer.samples();
        if self.scope_scratch.capacity() < block_frames {
            // This should only happen on the first block with an unusually large size;
            // subsequent blocks are allocation-free.
            self.scope_scratch.reserve(block_frames - self.scope_scratch.capacity());
        }

        for mut channel_samples in buffer.iter_samples() {
            if channel_samples.len() >= 2 {
                let in_l = *channel_samples.get_mut(0).unwrap();
                let in_r = *channel_samples.get_mut(1).unwrap();
                let (out_l, out_r) = self.processor.process_stereo_sample(in_l, in_r, &vals);
                *channel_samples.get_mut(0).unwrap() = out_l;
                *channel_samples.get_mut(1).unwrap() = out_r;
                self.scope_scratch.push((out_l + out_r) * 0.5);
            } else if channel_samples.len() == 1 {
                let input = *channel_samples.get_mut(0).unwrap();
                let out = self.processor.process_mono_sample(input, &vals);
                *channel_samples.get_mut(0).unwrap() = out;
                self.scope_scratch.push(out);
            }
        }

        // Feed the GUI scope; push_slice never blocks and skips samples
        // when the ring buffer is full.
        self.scope_producer.push_slice(&self.scope_scratch);
        self.scope_scratch.clear();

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
