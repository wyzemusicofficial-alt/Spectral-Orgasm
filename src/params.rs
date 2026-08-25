use truce::prelude::*;

#[derive(Params)]
pub struct SpectralOrgasmParams {
    // Crossover frequencies
    #[param(name = "Low Crossover", range = "skewed(20, 500, 0.5)", default = 200, unit = "Hz", smooth = "exp(5)")]
    pub low_freq: FloatParam,

    #[param(name = "High Crossover", range = "skewed(1000, 16000, 0.5)", default = 4000, unit = "Hz", smooth = "exp(5)")]
    pub high_freq: FloatParam,

    // Low band transient controls
    #[param(name = "Low Attack", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub low_attack: FloatParam,

    #[param(name = "Low Sustain", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub low_sustain: FloatParam,

    // Mid band transient controls
    #[param(name = "Mid Attack", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub mid_attack: FloatParam,

    #[param(name = "Mid Sustain", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub mid_sustain: FloatParam,

    // High band transient controls
    #[param(name = "High Attack", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub high_attack: FloatParam,

    #[param(name = "High Sustain", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub high_sustain: FloatParam,

    // Envelope follower settings
    #[param(name = "Attack Time", range = "skewed(0.1, 100, 0.25)", default = 5, unit = "ms", smooth = "exp(5)")]
    pub attack_time: FloatParam,

    #[param(name = "Release Time", range = "skewed(10, 500, 0.25)", default = 50, unit = "ms", smooth = "exp(5)")]
    pub release_time: FloatParam,

    // Output controls
    #[param(name = "Input Gain", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub input_gain: FloatParam,

    #[param(name = "Output Gain", range = "linear(-24, 24)", default = 0, unit = "dB", smooth = "exp(5)")]
    pub output_gain: FloatParam,

    #[param(name = "Mix", range = "linear(0, 100)", default = 100, unit = "%", smooth = "linear(20)")]
    pub mix: FloatParam,

    // Mode toggles
    #[param(name = "Web Mode")]
    pub web_mode: BoolParam,

    #[param(name = "Delta")]
    pub delta: BoolParam,

    // Low band comb filter
    #[param(name = "Web Low Delay", range = "skewed(0.1, 50, 0.25)", default = 5, unit = "ms", smooth = "exp(5)")]
    pub web_low_delay: FloatParam,

    #[param(name = "Web Low Feedback", range = "linear(-0.95, 0.95)", default = 0.5, smooth = "exp(5)")]
    pub web_low_feedback: FloatParam,

    #[param(name = "Web Low Mix", range = "linear(0, 100)", default = 50, unit = "%", smooth = "linear(20)")]
    pub web_low_mix: FloatParam,

    // Mid band comb filter
    #[param(name = "Web Mid Delay", range = "skewed(0.1, 50, 0.25)", default = 3, unit = "ms", smooth = "exp(5)")]
    pub web_mid_delay: FloatParam,

    #[param(name = "Web Mid Feedback", range = "linear(-0.95, 0.95)", default = 0.5, smooth = "exp(5)")]
    pub web_mid_feedback: FloatParam,

    #[param(name = "Web Mid Mix", range = "linear(0, 100)", default = 50, unit = "%", smooth = "linear(20)")]
    pub web_mid_mix: FloatParam,

    // High band comb filter
    #[param(name = "Web High Delay", range = "skewed(0.1, 50, 0.25)", default = 1.5, unit = "ms", smooth = "exp(5)")]
    pub web_high_delay: FloatParam,

    #[param(name = "Web High Feedback", range = "linear(-0.95, 0.95)", default = 0.5, smooth = "exp(5)")]
    pub web_high_feedback: FloatParam,

    #[param(name = "Web High Mix", range = "linear(0, 100)", default = 50, unit = "%", smooth = "linear(20)")]
    pub web_high_mix: FloatParam,

    // Expert parameters
    #[param(name = "Safety Clip")]
    pub safety_clip: BoolParam,

    #[param(name = "DC Blocker")]
    pub dc_blocker: BoolParam,
}
