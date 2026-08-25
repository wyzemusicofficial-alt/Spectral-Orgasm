#![allow(clippy::pedantic)]

pub mod dsp;
pub mod params;
pub use params::SpectralOrgasmParams;

use truce::prelude::*;
use std::sync::Arc;

use dsp::chain::{CombParams, ProcessingValues, SpectralProcessor};
use ringbuf::HeapRb;

mod gui;

pub struct SpectralOrgasm;

pub struct SpectralOrgasmDsp {
    processor: SpectralProcessor,
    ring_buffer: HeapRb<f32>,
}

impl Default for SpectralOrgasmDsp {
    fn default() -> Self {
        Self {
            processor: SpectralProcessor::new(44100.0),
            ring_buffer: HeapRb::<f32>::new(8192),
        }
    }
}

impl PluginLogic for SpectralOrgasm {
    type Params = SpectralOrgasmParams;
    type DspState = SpectralOrgasmDsp;

    fn init(_params: &SpectralOrgasmParams, _cx: &InitContext) -> SpectralOrgasmDsp {
        SpectralOrgasmDsp::default()
    }

    fn bus_layouts() -> Vec<BusLayout> {
        vec![BusLayout::new()
            .with_input("Main", ChannelConfig::Stereo)
            .with_output("Main", ChannelConfig::Stereo)]
    }

    fn reset(state: &mut SpectralOrgasmDsp, _params: &SpectralOrgasmParams, config: &AudioConfig) {
        state.processor.update_sample_rate(config.sample_rate as f32);
        state.processor.reset();
    }

    fn process(
        state: &mut SpectralOrgasmDsp,
        params: &SpectralOrgasmParams,
        buffer: &mut AudioBuffer,
        _events: &EventList,
        _context: &mut ProcessContext,
    ) -> ProcessStatus {
        let vals = ProcessingValues {
            input_gain: 10.0_f32.powf(params.input_gain.read() / 20.0),
            output_gain: 10.0_f32.powf(params.output_gain.read() / 20.0),
            mix: params.mix.read() / 100.0,
            low_attack: params.low_attack.read(),
            low_sustain: params.low_sustain.read(),
            mid_attack: params.mid_attack.read(),
            mid_sustain: params.mid_sustain.read(),
            high_attack: params.high_attack.read(),
            high_sustain: params.high_sustain.read(),
            low_freq: params.low_freq.read(),
            high_freq: params.high_freq.read(),
            env_attack_ms: params.attack_time.read(),
            env_release_ms: params.release_time.read(),
            web_low: CombParams {
                delay_ms: params.web_low_delay.read(),
                feedback: params.web_low_feedback.read(),
                mix: params.web_low_mix.read() / 100.0,
            },
            web_mid: CombParams {
                delay_ms: params.web_mid_delay.read(),
                feedback: params.web_mid_feedback.read(),
                mix: params.web_mid_mix.read() / 100.0,
            },
            web_high: CombParams {
                delay_ms: params.web_high_delay.read(),
                feedback: params.web_high_feedback.read(),
                mix: params.web_high_mix.read() / 100.0,
            },
            web_mode: params.web_mode.value(),
            delta: params.delta.value(),
            safety_clip: params.safety_clip.value(),
            dc_blocker: params.dc_blocker.value(),
        };

        state.processor.prepare_block(&vals);

        let num_samples = buffer.num_samples();
        let num_channels = buffer.channels();

        for i in 0..num_samples {
            if num_channels >= 2 {
                let left = buffer.input(0)[i];
                let right = buffer.input(1)[i];
                let (out_l, out_r) = state.processor.process_stereo_sample(left, right, &vals);
                buffer.output(0)[i] = out_l;
                buffer.output(1)[i] = out_r;
            } else if num_channels == 1 {
                let input = buffer.input(0)[i];
                let out = state.processor.process_mono_sample(input, &vals);
                buffer.output(0)[i] = out;
            }
        }

        ProcessStatus::Normal
    }

    fn editor(params: Arc<SpectralOrgasmParams>) -> Box<dyn Editor> {
        gui::create_editor(params)
    }
}

truce::plugin! {
    logic: SpectralOrgasm,
    params: SpectralOrgasmParams,
}
