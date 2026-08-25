use std::sync::Arc;
use truce::prelude::*;
use truce_slint::{PluginContext, SlintEditor, SyncFn};
use crate::params::{SpectralOrgasmParams, SpectralOrgasmParamsParamId as P};

slint::include_modules!();

pub fn create_editor(params: Arc<SpectralOrgasmParams>) -> Box<dyn Editor> {
    SlintEditor::new(
        params,
        (750, 500),
        |state: PluginContext<SpectralOrgasmParams>| -> SyncFn<SpectralOrgasmParams> {
            let ui = Main::new().unwrap();

            let s = state.clone();
            ui.on_low_freq_changed(move |v| s.automate(P::LowFreq, f64::from(v)));
            let s = state.clone();
            ui.on_high_freq_changed(move |v| s.automate(P::HighFreq, f64::from(v)));
            let s = state.clone();
            ui.on_low_attack_changed(move |v| s.automate(P::LowAttack, f64::from(v)));
            let s = state.clone();
            ui.on_low_sustain_changed(move |v| s.automate(P::LowSustain, f64::from(v)));
            let s = state.clone();
            ui.on_mid_attack_changed(move |v| s.automate(P::MidAttack, f64::from(v)));
            let s = state.clone();
            ui.on_mid_sustain_changed(move |v| s.automate(P::MidSustain, f64::from(v)));
            let s = state.clone();
            ui.on_high_attack_changed(move |v| s.automate(P::HighAttack, f64::from(v)));
            let s = state.clone();
            ui.on_high_sustain_changed(move |v| s.automate(P::HighSustain, f64::from(v)));
            let s = state.clone();
            ui.on_attack_time_changed(move |v| s.automate(P::AttackTime, f64::from(v)));
            let s = state.clone();
            ui.on_release_time_changed(move |v| s.automate(P::ReleaseTime, f64::from(v)));
            let s = state.clone();
            ui.on_input_gain_changed(move |v| s.automate(P::InputGain, f64::from(v)));
            let s = state.clone();
            ui.on_output_gain_changed(move |v| s.automate(P::OutputGain, f64::from(v)));
            let s = state.clone();
            ui.on_mix_changed(move |v| s.automate(P::Mix, f64::from(v)));
            let s = state.clone();
            ui.on_web_low_delay_changed(move |v| s.automate(P::WebLowDelay, f64::from(v)));
            let s = state.clone();
            ui.on_web_low_feedback_changed(move |v| s.automate(P::WebLowFeedback, f64::from(v)));
            let s = state.clone();
            ui.on_web_low_mix_changed(move |v| s.automate(P::WebLowMix, f64::from(v)));
            let s = state.clone();
            ui.on_web_mid_delay_changed(move |v| s.automate(P::WebMidDelay, f64::from(v)));
            let s = state.clone();
            ui.on_web_mid_feedback_changed(move |v| s.automate(P::WebMidFeedback, f64::from(v)));
            let s = state.clone();
            ui.on_web_mid_mix_changed(move |v| s.automate(P::WebMidMix, f64::from(v)));
            let s = state.clone();
            ui.on_web_high_delay_changed(move |v| s.automate(P::WebHighDelay, f64::from(v)));
            let s = state.clone();
            ui.on_web_high_feedback_changed(move |v| s.automate(P::WebHighFeedback, f64::from(v)));
            let s = state.clone();
            ui.on_web_high_mix_changed(move |v| s.automate(P::WebHighMix, f64::from(v)));

            Box::new(move |state: &PluginContext<SpectralOrgasmParams>| {
                ui.set_low_freq_value(state.get_param_plain(P::LowFreq) as f32);
                ui.set_high_freq_value(state.get_param_plain(P::HighFreq) as f32);
                ui.set_low_attack_value(state.get_param_plain(P::LowAttack) as f32);
                ui.set_low_sustain_value(state.get_param_plain(P::LowSustain) as f32);
                ui.set_mid_attack_value(state.get_param_plain(P::MidAttack) as f32);
                ui.set_mid_sustain_value(state.get_param_plain(P::MidSustain) as f32);
                ui.set_high_attack_value(state.get_param_plain(P::HighAttack) as f32);
                ui.set_high_sustain_value(state.get_param_plain(P::HighSustain) as f32);
                ui.set_attack_time_value(state.get_param_plain(P::AttackTime) as f32);
                ui.set_release_time_value(state.get_param_plain(P::ReleaseTime) as f32);
                ui.set_input_gain_value(state.get_param_plain(P::InputGain) as f32);
                ui.set_output_gain_value(state.get_param_plain(P::OutputGain) as f32);
                ui.set_mix_value(state.get_param_plain(P::Mix) as f32);
                ui.set_web_low_delay_value(state.get_param_plain(P::WebLowDelay) as f32);
                ui.set_web_low_feedback_value(state.get_param_plain(P::WebLowFeedback) as f32);
                ui.set_web_low_mix_value(state.get_param_plain(P::WebLowMix) as f32);
                ui.set_web_mid_delay_value(state.get_param_plain(P::WebMidDelay) as f32);
                ui.set_web_mid_feedback_value(state.get_param_plain(P::WebMidFeedback) as f32);
                ui.set_web_mid_mix_value(state.get_param_plain(P::WebMidMix) as f32);
                ui.set_web_high_delay_value(state.get_param_plain(P::WebHighDelay) as f32);
                ui.set_web_high_feedback_value(state.get_param_plain(P::WebHighFeedback) as f32);
                ui.set_web_high_mix_value(state.get_param_plain(P::WebHighMix) as f32);
            })
        },
    )
    .into_editor()
}
