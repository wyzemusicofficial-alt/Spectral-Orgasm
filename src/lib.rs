#![allow(clippy::pedantic)]

pub mod dsp;
mod gui;
pub mod params;
pub use params::SpectralOrgasmParams;

use nih_plug::prelude::*;
use std::sync::Arc;
use std::sync::Mutex;

use dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};
use ringbuf::{Consumer, HeapRb, Producer};

// Type alias for complex Consumer type to reduce type complexity warnings
type SampleConsumerType = Arc<Mutex<Option<Consumer<f32, Arc<HeapRb<f32>>>>>>;

pub struct SpectralOrgasm {
    params: Arc<SpectralOrgasmParams>,

    // The main audio engine
    processor: SpectralProcessor,

    editor_state: Arc<gui::EditorState>,

    // Ring buffer for visualization
    sample_producer: Producer<f32, Arc<HeapRb<f32>>>,
    sample_consumer: SampleConsumerType,
}

impl Default for SpectralOrgasm {
    fn default() -> Self {
        let sr = 44100.0;
        let ring_buffer = HeapRb::<f32>::new(8192);
        let (producer, consumer) = ring_buffer.split();
        Self {
            params: Arc::new(SpectralOrgasmParams::default()),
            processor: SpectralProcessor::new(sr),
            editor_state: gui::default_state(),
            sample_producer: producer,
            sample_consumer: Arc::new(Mutex::new(Some(consumer))),
        }
    }
}

impl Plugin for SpectralOrgasm {
    const NAME: &'static str = "Spectral Orgasm";
    const VENDOR: &'static str = "Wyz3Music";
    const URL: &'static str = "https://www.youtube.com/@wyzemusic_official";
    const EMAIL: &'static str = "wyzemusicofficial@gmail.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.processor.update_sample_rate(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.processor.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // prepare block level params
        let vals = ProcessingValues {
            // Gains
            input_gain: util::db_to_gain(self.params.input_gain.value()), // Smoothed in loop?
            output_gain: util::db_to_gain(self.params.output_gain.value()),
            mix: self.params.mix.value() / 100.0,

            // Transient (Base values for block update if needed, but we smooth samples)
            low_attack: self.params.low_attack.value(),
            low_sustain: self.params.low_sustain.value(),
            mid_attack: self.params.mid_attack.value(),
            mid_sustain: self.params.mid_sustain.value(),
            high_attack: self.params.high_attack.value(),
            high_sustain: self.params.high_sustain.value(),

            // Crossover
            low_freq: self.params.low_freq.value(),
            high_freq: self.params.high_freq.value(),

            // Env
            env_attack_ms: self.params.attack_time.value(),
            env_release_ms: self.params.release_time.value(),

            // Comb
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

            // Flags
            web_mode: self.params.web_mode.value(),
            delta: self.params.delta.value(),
            safety_clip: self.params.safety_clip.value(),
            dc_blocker: self.params.dc_blocker.value(),
        };

        // Update processor state (Crossover freqs, etc which are block-level)
        self.processor.prepare_block(&vals);

        // Per-sample loop
        for mut channel_samples in buffer.iter_samples() {
            // Push sample to visualization (Mono Sum)
            if self.sample_producer.free_len() > 0 {
                let input_sample = if channel_samples.len() >= 2 {
                    let l = *channel_samples.get_mut(0).unwrap();
                    let r = *channel_samples.get_mut(1).unwrap();
                    (l + r) / 2.0
                } else if channel_samples.len() == 1 {
                    *channel_samples.get_mut(0).unwrap()
                } else {
                    0.0
                };
                let _ = self.sample_producer.push(input_sample);
            }

            // Per-sample Smoothing
            // We reconstruct a ProcessingValues for the sample with smoothed values.
            // This is slightly expensive to construct struct every sample, but it's on stack, so typically fine.
            // Optimization: Only update fields that are smoothed.
            // Let's create a mutable copy of vals.
            let sample_vals = ProcessingValues {
                // Update smoothed params
                input_gain: util::db_to_gain(self.params.input_gain.smoothed.next()),
                output_gain: util::db_to_gain(self.params.output_gain.smoothed.next()),
                mix: self.params.mix.smoothed.next() / 100.0,

                low_attack: self.params.low_attack.smoothed.next(),
                low_sustain: self.params.low_sustain.smoothed.next(),
                mid_attack: self.params.mid_attack.smoothed.next(),
                mid_sustain: self.params.mid_sustain.smoothed.next(),
                high_attack: self.params.high_attack.smoothed.next(),
                high_sustain: self.params.high_sustain.smoothed.next(),

                // Others copy (Copy trait would be nice on ProcessingValues, but it's large struct)
                // Actually we can clone if we derive Clone. Or just manually copy.
                // Since we defined ProcessingValues in logic, let's just use `vals` as base?
                // Struct update syntax `ProcessingValues { input_gain: ..., ..vals }` requires vals to be moved or implemented Copy.
                // Let's implement Clone for ProcessingValues or manually copy fields.
                // Manual copy of block-constant fields:
                low_freq: vals.low_freq,
                high_freq: vals.high_freq,
                env_attack_ms: vals.env_attack_ms,
                env_release_ms: vals.env_release_ms,
                web_low: vals.web_low,
                web_mid: vals.web_mid,
                web_high: vals.web_high,
                web_mode: vals.web_mode,
                delta: vals.delta,
                safety_clip: vals.safety_clip,
                dc_blocker: vals.dc_blocker,
            };

            let num_channels = channel_samples.len();

            if num_channels >= 2 {
                let left = *channel_samples.get_mut(0).unwrap();
                let right = *channel_samples.get_mut(1).unwrap();

                let (out_l, out_r) =
                    self.processor
                        .process_stereo_sample(left, right, &sample_vals);

                *channel_samples.get_mut(0).unwrap() = out_l;
                *channel_samples.get_mut(1).unwrap() = out_r;
            } else if num_channels == 1 {
                let input = *channel_samples.get_mut(0).unwrap();

                let out = self.processor.process_mono_sample(input, &sample_vals);

                *channel_samples.get_mut(0).unwrap() = out;
            }
        }

        ProcessStatus::Normal
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        gui::create(
            self.params.clone(),
            self.editor_state.clone(),
            self.sample_consumer.clone(),
        )
    }
}

impl Vst3Plugin for SpectralOrgasm {
    const VST3_CLASS_ID: [u8; 16] = *b"SpectralOrgasm00";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Dynamics,
        Vst3SubCategory::Filter,
    ];
}

impl ClapPlugin for SpectralOrgasm {
    const CLAP_ID: &'static str = "com.wyze.spectral-orgasm";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("An advanced transient shaper and comb filter plugin");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::TransientShaper,
        ClapFeature::Stereo,
    ];
}

nih_export_clap!(SpectralOrgasm);
nih_export_vst3!(SpectralOrgasm);
