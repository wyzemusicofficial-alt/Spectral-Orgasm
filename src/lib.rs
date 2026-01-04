pub mod dsp;
mod gui;

use nih_plug::prelude::*;
use std::sync::Arc;

use dsp::combfilter::CombFilter;
use dsp::crossover::ThreeBandCrossover;
use dsp::transientshaper::TransientProcessor;
use ringbuf::{Consumer, HeapRb, Producer};
use std::sync::Mutex;

// Type alias for complex Consumer type to reduce type complexity warnings
type SampleConsumerType = Arc<Mutex<Option<Consumer<f32, Arc<HeapRb<f32>>>>>>;

pub struct SpectralOrgasm {
    params: Arc<SpectralOrgasmParams>,
    sample_rate: f32,
    crossover_left: ThreeBandCrossover,
    crossover_right: ThreeBandCrossover,
    transient_low_left: TransientProcessor,
    transient_low_right: TransientProcessor,
    transient_mid_left: TransientProcessor,
    transient_mid_right: TransientProcessor,
    transient_high_left: TransientProcessor,
    transient_high_right: TransientProcessor,

    // Comb filters for Web Mode (one per band per channel)
    comb_low_left: CombFilter,
    comb_low_right: CombFilter,
    comb_mid_left: CombFilter,
    comb_mid_right: CombFilter,
    comb_high_left: CombFilter,
    comb_high_right: CombFilter,

    // DC Blocker State (x1, y1 for Left and Right)
    dc_l: (f32, f32),
    dc_r: (f32, f32),

    editor_state: Arc<gui::EditorState>,

    // Ring buffer for visualization
    sample_producer: Producer<f32, Arc<HeapRb<f32>>>,
    sample_consumer: SampleConsumerType,
}

#[derive(Params)]
pub struct SpectralOrgasmParams {
    // Crossover frequencies
    #[id = "low_freq"]
    pub low_freq: FloatParam,

    #[id = "high_freq"]
    pub high_freq: FloatParam,

    // Low band transient controls
    #[id = "low_attack"]
    pub low_attack: FloatParam,

    #[id = "low_sustain"]
    pub low_sustain: FloatParam,

    // Mid band transient controls
    #[id = "mid_attack"]
    pub mid_attack: FloatParam,

    #[id = "mid_sustain"]
    pub mid_sustain: FloatParam,

    // High band transient controls
    #[id = "high_attack"]
    pub high_attack: FloatParam,

    #[id = "high_sustain"]
    pub high_sustain: FloatParam,

    // Envelope follower settings
    #[id = "attack_time"]
    pub attack_time: FloatParam,

    #[id = "release_time"]
    pub release_time: FloatParam,

    // Output controls
    #[id = "input_gain"]
    pub input_gain: FloatParam,

    #[id = "output_gain"]
    pub output_gain: FloatParam,

    #[id = "mix"]
    pub mix: FloatParam,

    // Mode toggles
    #[id = "web_mode"]
    pub web_mode: BoolParam,

    #[id = "delta"]
    pub delta: BoolParam,

    #[id = "crossover_viz"]
    pub crossover_viz: BoolParam,

    // Low band comb filter
    #[id = "web_low_delay"]
    pub web_low_delay: FloatParam,

    #[id = "web_low_feedback"]
    pub web_low_feedback: FloatParam,

    #[id = "web_low_mix"]
    pub web_low_mix: FloatParam,

    // Mid band comb filter
    #[id = "web_mid_delay"]
    pub web_mid_delay: FloatParam,

    #[id = "web_mid_feedback"]
    pub web_mid_feedback: FloatParam,

    #[id = "web_mid_mix"]
    pub web_mid_mix: FloatParam,

    // High band comb filter
    #[id = "web_high_delay"]
    pub web_high_delay: FloatParam,

    #[id = "web_high_feedback"]
    pub web_high_feedback: FloatParam,

    #[id = "web_high_mix"]
    pub web_high_mix: FloatParam,

    // --- Expert / Hidden Parameters ---
    #[id = "safety_clip"]
    pub safety_clip: BoolParam,

    #[id = "dc_blocker"]
    pub dc_blocker: BoolParam,
}

impl Default for SpectralOrgasmParams {
    fn default() -> Self {
        Self {
            // Crossover frequencies
            low_freq: FloatParam::new(
                "Low Crossover",
                200.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(0))
            .with_string_to_value(formatters::s2v_f32_hz_then_khz())
            .with_smoother(SmoothingStyle::Linear(50.0)),

            high_freq: FloatParam::new(
                "High Crossover",
                4000.0,
                FloatRange::Skewed {
                    min: 1000.0,
                    max: 16000.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
            .with_string_to_value(formatters::s2v_f32_hz_then_khz())
            .with_smoother(SmoothingStyle::Linear(50.0)),

            // Low band transient controls
            low_attack: FloatParam::new(
                "Low Attack",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            low_sustain: FloatParam::new(
                "Low Sustain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            // Mid band transient controls
            mid_attack: FloatParam::new(
                "Mid Attack",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            mid_sustain: FloatParam::new(
                "Mid Sustain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            // High band transient controls
            high_attack: FloatParam::new(
                "High Attack",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            high_sustain: FloatParam::new(
                "High Sustain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            // Envelope follower settings
            attack_time: FloatParam::new(
                "Attack Time",
                5.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 100.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms")
            .with_smoother(SmoothingStyle::Linear(50.0)),

            release_time: FloatParam::new(
                "Release Time",
                50.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms")
            .with_smoother(SmoothingStyle::Linear(50.0)),

            // Output controls
            input_gain: FloatParam::new(
                "Input Gain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(50.0)),

            output_gain: FloatParam::new(
                "Output Gain",
                0.0,
                FloatRange::Linear {
                    min: -24.0,
                    max: 24.0,
                },
            )
            .with_unit(" dB")
            .with_smoother(SmoothingStyle::Linear(50.0)),

            mix: FloatParam::new(
                "Mix",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_unit(" %")
            .with_smoother(SmoothingStyle::Linear(20.0)),

            // Mode toggles
            web_mode: BoolParam::new("Web Mode", false),
            delta: BoolParam::new("Delta Mode", false),
            crossover_viz: BoolParam::new("Crossover Viz", false),

            // Low band comb filter
            web_low_delay: FloatParam::new(
                "Web Low Delay",
                5.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 50.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_low_feedback: FloatParam::new(
                "Web Low Feedback",
                0.5,
                FloatRange::Linear {
                    min: -0.95,
                    max: 0.95,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_low_mix: FloatParam::new(
                "Web Low Mix",
                50.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_unit(" %")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            // Mid band comb filter
            web_mid_delay: FloatParam::new(
                "Web Mid Delay",
                3.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 50.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_mid_feedback: FloatParam::new(
                "Web Mid Feedback",
                0.5,
                FloatRange::Linear {
                    min: -0.95,
                    max: 0.95,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_mid_mix: FloatParam::new(
                "Web Mid Mix",
                50.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_unit(" %")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            // High band comb filter
            web_high_delay: FloatParam::new(
                "Web High Delay",
                1.5,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 50.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_unit(" ms")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_high_feedback: FloatParam::new(
                "Web High Feedback",
                0.5,
                FloatRange::Linear {
                    min: -0.95,
                    max: 0.95,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0)),

            web_high_mix: FloatParam::new(
                "Web High Mix",
                50.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_unit(" %")
            .with_smoother(SmoothingStyle::Linear(10.0)),

            // Expert Defaults
            safety_clip: BoolParam::new("Safety Clip", true),
            dc_blocker: BoolParam::new("DC Blocker", false),
        }
    }
}

impl Default for SpectralOrgasm {
    fn default() -> Self {
        let sr = 44100.0;
        let ring_buffer = HeapRb::<f32>::new(8192);
        let (producer, consumer) = ring_buffer.split();
        Self {
            params: Arc::new(SpectralOrgasmParams::default()),
            sample_rate: sr,
            crossover_left: ThreeBandCrossover::new(sr, 200.0, 4000.0),
            crossover_right: ThreeBandCrossover::new(sr, 200.0, 4000.0),
            transient_low_left: TransientProcessor::new(sr),
            transient_low_right: TransientProcessor::new(sr),
            transient_mid_left: TransientProcessor::new(sr),
            transient_mid_right: TransientProcessor::new(sr),
            transient_high_left: TransientProcessor::new(sr),
            transient_high_right: TransientProcessor::new(sr),

            // Initialize comb filters
            comb_low_left: CombFilter::new(sr),
            comb_low_right: CombFilter::new(sr),
            comb_mid_left: CombFilter::new(sr),
            comb_mid_right: CombFilter::new(sr),
            comb_high_left: CombFilter::new(sr),
            comb_high_right: CombFilter::new(sr),

            dc_l: (0.0, 0.0),
            dc_r: (0.0, 0.0),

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
        self.sample_rate = buffer_config.sample_rate;

        let low_freq = self.params.low_freq.value();
        let high_freq = self.params.high_freq.value();

        self.crossover_left = ThreeBandCrossover::new(self.sample_rate, low_freq, high_freq);
        self.crossover_right = ThreeBandCrossover::new(self.sample_rate, low_freq, high_freq);

        self.transient_low_left = TransientProcessor::new(self.sample_rate);
        self.transient_low_right = TransientProcessor::new(self.sample_rate);
        self.transient_mid_left = TransientProcessor::new(self.sample_rate);
        self.transient_mid_right = TransientProcessor::new(self.sample_rate);
        self.transient_high_left = TransientProcessor::new(self.sample_rate);
        self.transient_high_right = TransientProcessor::new(self.sample_rate);

        // Update comb filter sample rates
        self.comb_low_left.update_sample_rate(self.sample_rate);
        self.comb_low_right.update_sample_rate(self.sample_rate);
        self.comb_mid_left.update_sample_rate(self.sample_rate);
        self.comb_mid_right.update_sample_rate(self.sample_rate);
        self.comb_high_left.update_sample_rate(self.sample_rate);
        self.comb_high_right.update_sample_rate(self.sample_rate);

        true
    }

    fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        self.transient_low_left.reset();
        self.transient_low_right.reset();
        self.transient_mid_left.reset();
        self.transient_mid_right.reset();
        self.transient_high_left.reset();
        self.transient_high_right.reset();

        // Reset comb filters
        self.comb_low_left.reset();
        self.comb_low_right.reset();
        self.comb_mid_left.reset();
        self.comb_mid_right.reset();
        self.comb_high_left.reset();
        self.comb_high_right.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Update crossover frequencies per block
        let low_freq = self.params.low_freq.value();
        let high_freq = self.params.high_freq.value();
        self.crossover_left.set_frequencies(low_freq, high_freq);
        self.crossover_right.set_frequencies(low_freq, high_freq);

        // Update envelope follower times per block
        let attack_time = self.params.attack_time.value();
        let release_time = self.params.release_time.value();

        self.transient_low_left.set_times(attack_time, release_time);
        self.transient_low_right
            .set_times(attack_time, release_time);
        self.transient_mid_left.set_times(attack_time, release_time);
        self.transient_mid_right
            .set_times(attack_time, release_time);
        self.transient_high_left
            .set_times(attack_time, release_time);
        self.transient_high_right
            .set_times(attack_time, release_time);

        let safety_clip = self.params.safety_clip.value();
        let dc_blocker = self.params.dc_blocker.value();
        let dc_r_coeff = 0.997; // Approx 20Hz HPF at 44.1kHz

        // Check mode flags
        let web_mode_enabled = self.params.web_mode.value();
        let delta_enabled = self.params.delta.value();

        // Initialize Comb Filter Parameters (Once per block)
        // Values are constant per block anyway since we are not modulating them at sample rate here.
        let low_delay = self.params.web_low_delay.value();
        let low_fb = self.params.web_low_feedback.value();
        let low_mix = self.params.web_low_mix.value() / 100.0;

        self.comb_low_left.set_delay_ms(low_delay);
        self.comb_low_left.set_feedback(low_fb);
        self.comb_low_left.set_mix(low_mix);
        self.comb_low_right.set_delay_ms(low_delay);
        self.comb_low_right.set_feedback(low_fb);
        self.comb_low_right.set_mix(low_mix);

        let mid_delay = self.params.web_mid_delay.value();
        let mid_fb = self.params.web_mid_feedback.value();
        let mid_mix = self.params.web_mid_mix.value() / 100.0;

        self.comb_mid_left.set_delay_ms(mid_delay);
        self.comb_mid_left.set_feedback(mid_fb);
        self.comb_mid_left.set_mix(mid_mix);
        self.comb_mid_right.set_delay_ms(mid_delay);
        self.comb_mid_right.set_feedback(mid_fb);
        self.comb_mid_right.set_mix(mid_mix);

        let high_delay = self.params.web_high_delay.value();
        let high_fb = self.params.web_high_feedback.value();
        let high_mix = self.params.web_high_mix.value() / 100.0;

        self.comb_high_left.set_delay_ms(high_delay);
        self.comb_high_left.set_feedback(high_fb);
        self.comb_high_left.set_mix(high_mix);
        self.comb_high_right.set_delay_ms(high_delay);
        self.comb_high_right.set_feedback(high_fb);
        self.comb_high_right.set_mix(high_mix);

        // Process audio samples
        for mut channel_samples in buffer.iter_samples() {
            // Push sample to visualization buffer (Mono Sum of Input)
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

            // Get smoothed parameters (per-sample)
            let input_gain = util::db_to_gain(self.params.input_gain.smoothed.next());
            let output_gain = util::db_to_gain(self.params.output_gain.smoothed.next());
            let mix = self.params.mix.smoothed.next() / 100.0;

            let low_attack_db = self.params.low_attack.smoothed.next();
            let low_sustain_db = self.params.low_sustain.smoothed.next();
            let mid_attack_db = self.params.mid_attack.smoothed.next();
            let mid_sustain_db = self.params.mid_sustain.smoothed.next();
            let high_attack_db = self.params.high_attack.smoothed.next();
            let high_sustain_db = self.params.high_sustain.smoothed.next();

            let num_channels = channel_samples.len();

            if num_channels >= 2 {
                // Stereo processing
                let left = *channel_samples.get_mut(0).unwrap();
                let right = *channel_samples.get_mut(1).unwrap();

                // Apply input gain
                let mut left_gained = left * input_gain;
                let mut right_gained = right * input_gain;

                if dc_blocker {
                    // DC Blocker Left
                    let x0 = left_gained;
                    let (x1, y1) = self.dc_l;
                    // Standard one-pole highpass: y[n] = x[n] - x[n-1] + R * y[n-1]
                    // But to avoid undernormals, we might want to add a tiny offset, but standard is fine here.
                    let y0 = x0 - x1 + dc_r_coeff * y1;
                    // Denormal protection
                    let y0 = if y0.abs() < 1e-20 { 0.0 } else { y0 };
                    self.dc_l = (x0, y0);
                    left_gained = y0;

                    // DC Blocker Right
                    let x0_r = right_gained;
                    let (x1_r, y1_r) = self.dc_r;
                    let y0_r = x0_r - x1_r + dc_r_coeff * y1_r;
                    let y0_r = if y0_r.abs() < 1e-20 { 0.0 } else { y0_r };
                    self.dc_r = (x0_r, y0_r);
                    right_gained = y0_r;
                }

                // Split into frequency bands
                let (low_l, mid_l, high_l) = self.crossover_left.process(left_gained);
                let (low_r, mid_r, high_r) = self.crossover_right.process(right_gained);

                // Process each band with transient shaping
                let mut processed_low_l =
                    self.transient_low_left
                        .process(low_l, low_attack_db, low_sustain_db);
                let mut processed_low_r =
                    self.transient_low_right
                        .process(low_r, low_attack_db, low_sustain_db);
                let mut processed_mid_l =
                    self.transient_mid_left
                        .process(mid_l, mid_attack_db, mid_sustain_db);
                let mut processed_mid_r =
                    self.transient_mid_right
                        .process(mid_r, mid_attack_db, mid_sustain_db);
                let mut processed_high_l =
                    self.transient_high_left
                        .process(high_l, high_attack_db, high_sustain_db);
                let mut processed_high_r =
                    self.transient_high_right
                        .process(high_r, high_attack_db, high_sustain_db);

                // Apply comb filtering if Web Mode is enabled
                if web_mode_enabled {
                    processed_low_l = self.comb_low_left.process(processed_low_l);
                    processed_low_r = self.comb_low_right.process(processed_low_r);
                    processed_mid_l = self.comb_mid_left.process(processed_mid_l);
                    processed_mid_r = self.comb_mid_right.process(processed_mid_r);
                    processed_high_l = self.comb_high_left.process(processed_high_l);
                    processed_high_r = self.comb_high_right.process(processed_high_r);
                }

                // Sum bands back together
                let wet_l = processed_low_l + processed_mid_l + processed_high_l;
                let wet_r = processed_low_r + processed_mid_r + processed_high_r;

                // Calculate final output based on mode
                let (output_l, output_r) = if delta_enabled {
                    // Delta mode: Output only the difference (what was added/changed)
                    // Compare wet (processed with input gain) to dry (with input gain)
                    // Note: dry signal doesn't have DC blocker applied, but wet does.
                    // This might cause low freq delta content. This is acceptable or we should apply DC block to dry reference too.
                    // For now, standard delta behavior is wet - dry input.
                    let delta_l = wet_l - left_gained;
                    let delta_r = wet_r - right_gained;
                    (delta_l * output_gain, delta_r * output_gain)
                } else {
                    // Normal mode: Blend dry and wet with mix control
                    // Dry signal usually should be time-aligned, but we don't have lookahead so latency is 0 (IIR).
                    // Use left_gained (DC blocked) as dry? Or original input?
                    // Usually Mix is between Processed and Dry Input.
                    // If we use left_gained, we mix DC blocked dry with DC blocked wet.
                    let final_l = (left_gained * (1.0 - mix) + wet_l * mix) * output_gain;
                    let final_r = (right_gained * (1.0 - mix) + wet_r * mix) * output_gain;
                    (final_l, final_r)
                };

                let (final_l, final_r) = if safety_clip {
                    (output_l.clamp(-1.0, 1.0), output_r.clamp(-1.0, 1.0))
                } else {
                    (output_l, output_r)
                };

                // Write output with safety clamping (always clamp to avoid blowing speakers if bug)
                *channel_samples.get_mut(0).unwrap() = final_l.clamp(-2.0, 2.0);
                *channel_samples.get_mut(1).unwrap() = final_r.clamp(-2.0, 2.0);
            } else if num_channels == 1 {
                // Mono processing
                let input = *channel_samples.get_mut(0).unwrap();
                let mut input_gained = input * input_gain;

                if dc_blocker {
                    // DC Blocker Mono
                    let x0 = input_gained;
                    let (x1, y1) = self.dc_l; // Reuse left state for mono
                    let y0 = x0 - x1 + dc_r_coeff * y1;
                    let y0 = if y0.abs() < 1e-20 { 0.0 } else { y0 };
                    self.dc_l = (x0, y0);
                    input_gained = y0;
                }

                // Split into frequency bands
                let (low, mid, high) = self.crossover_left.process(input_gained);

                // Process each band with transient shaping
                let mut processed_low =
                    self.transient_low_left
                        .process(low, low_attack_db, low_sustain_db);
                let mut processed_mid =
                    self.transient_mid_left
                        .process(mid, mid_attack_db, mid_sustain_db);
                let mut processed_high =
                    self.transient_high_left
                        .process(high, high_attack_db, high_sustain_db);

                // Apply comb filtering if Web Mode is enabled
                if web_mode_enabled {
                    processed_low = self.comb_low_left.process(processed_low);
                    processed_mid = self.comb_mid_left.process(processed_mid);
                    processed_high = self.comb_high_left.process(processed_high);
                }

                // Sum bands back together
                let wet = processed_low + processed_mid + processed_high;

                // Calculate final output based on mode
                let output = if delta_enabled {
                    // Delta mode: Output only the difference
                    let delta = wet - input_gained;
                    delta * output_gain
                } else {
                    // Normal mode: Blend dry and wet with mix control
                    // Use input_gained (DC blocked) as dry?
                    (input_gained * (1.0 - mix) + wet * mix) * output_gain
                };

                let output = if safety_clip {
                    output.clamp(-1.0, 1.0)
                } else {
                    output
                };

                // Write output with safety clamping
                *channel_samples.get_mut(0).unwrap() = output.clamp(-2.0, 2.0);
            }
        }

        ProcessStatus::Normal
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        gui::create(
            self.params.clone(),
            self.editor_state.clone(),
            self.sample_consumer.clone(),
            self.sample_rate,
        )
    }
}

impl ClapPlugin for SpectralOrgasm {
    const CLAP_ID: &'static str = "com.wyz3music.spectral-orgasm";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("3-band transient shaper with spectral precision");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Stereo];
}

impl Vst3Plugin for SpectralOrgasm {
    const VST3_CLASS_ID: [u8; 16] = *b"SpectralOrgasm!!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Dynamics];
}

nih_export_clap!(SpectralOrgasm);
nih_export_vst3!(SpectralOrgasm);
