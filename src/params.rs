use nice_plug::prelude::*;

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

    // Per-band gain (vector knobs per gui_redesign2.md:19 - Gain)
    #[id = "low_gain"]
    pub low_gain: FloatParam,

    #[id = "mid_gain"]
    pub mid_gain: FloatParam,

    #[id = "high_gain"]
    pub high_gain: FloatParam,

    // Envelope follower settings (shared base times)
    #[id = "attack_time"]
    pub attack_time: FloatParam,

    #[id = "release_time"]
    pub release_time: FloatParam,

    // Per-band envelope follower overrides (multiply base times)
    // Low band
    #[id = "low_fast_attack_mult"]
    pub low_fast_attack_mult: FloatParam,
    #[id = "low_fast_release_mult"]
    pub low_fast_release_mult: FloatParam,
    #[id = "low_slow_attack_mult"]
    pub low_slow_attack_mult: FloatParam,
    #[id = "low_slow_release_mult"]
    pub low_slow_release_mult: FloatParam,

    // Mid band
    #[id = "mid_fast_attack_mult"]
    pub mid_fast_attack_mult: FloatParam,
    #[id = "mid_fast_release_mult"]
    pub mid_fast_release_mult: FloatParam,
    #[id = "mid_slow_attack_mult"]
    pub mid_slow_attack_mult: FloatParam,
    #[id = "mid_slow_release_mult"]
    pub mid_slow_release_mult: FloatParam,

    // High band
    #[id = "high_fast_attack_mult"]
    pub high_fast_attack_mult: FloatParam,
    #[id = "high_fast_release_mult"]
    pub high_fast_release_mult: FloatParam,
    #[id = "high_slow_attack_mult"]
    pub high_slow_attack_mult: FloatParam,
    #[id = "high_slow_release_mult"]
    pub high_slow_release_mult: FloatParam,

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

    // Expert parameters
    #[id = "safety_clip"]
    pub safety_clip: BoolParam,

    #[id = "dc_blocker"]
    pub dc_blocker: BoolParam,
}

impl Default for SpectralOrgasmParams {
    fn default() -> Self {
        Self {
            low_freq: FloatParam::new(
                "Low Crossover",
                200.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(0.5),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(5.0))
            .with_unit(" Hz"),
            high_freq: FloatParam::new(
                "High Crossover",
                4000.0,
                FloatRange::Skewed {
                    min: 1000.0,
                    max: 16000.0,
                    factor: FloatRange::skew_factor(0.5),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(5.0))
            .with_unit(" Hz"),
            low_attack: db_param("Low Attack", 0.0, 5.0),
            low_sustain: db_param("Low Sustain", 0.0, 5.0),
            low_gain: db_param("Low Gain", 0.0, 5.0),
            mid_attack: db_param("Mid Attack", 0.0, 5.0),
            mid_sustain: db_param("Mid Sustain", 0.0, 5.0),
            mid_gain: db_param("Mid Gain", 0.0, 5.0),
            high_attack: db_param("High Attack", 0.0, 5.0),
            high_sustain: db_param("High Sustain", 0.0, 5.0),
            high_gain: db_param("High Gain", 0.0, 5.0),
            attack_time: FloatParam::new(
                "Attack Time",
                5.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 100.0,
                    factor: FloatRange::skew_factor(0.25),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(5.0))
            .with_unit(" ms"),
            release_time: FloatParam::new(
                "Release Time",
                50.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(0.25),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(5.0))
            .with_unit(" ms"),
            // Per-band envelope multipliers (default 1.0 = use base times)
            // Low band: slower detection for low frequencies
            low_fast_attack_mult: envelope_mult_param("Low Fast Attack Mult", 1.0),
            low_fast_release_mult: envelope_mult_param("Low Fast Release Mult", 1.0),
            low_slow_attack_mult: envelope_mult_param("Low Slow Attack Mult", 4.0),
            low_slow_release_mult: envelope_mult_param("Low Slow Release Mult", 4.0),
            // Mid band: medium detection
            mid_fast_attack_mult: envelope_mult_param("Mid Fast Attack Mult", 1.0),
            mid_fast_release_mult: envelope_mult_param("Mid Fast Release Mult", 1.0),
            mid_slow_attack_mult: envelope_mult_param("Mid Slow Attack Mult", 4.0),
            mid_slow_release_mult: envelope_mult_param("Mid Slow Release Mult", 4.0),
            // High band: faster detection for high frequencies
            high_fast_attack_mult: envelope_mult_param("High Fast Attack Mult", 1.0),
            high_fast_release_mult: envelope_mult_param("High Fast Release Mult", 1.0),
            high_slow_attack_mult: envelope_mult_param("High Slow Attack Mult", 4.0),
            high_slow_release_mult: envelope_mult_param("High Slow Release Mult", 4.0),
            input_gain: db_param("Input Gain", 0.0, 5.0),
            output_gain: db_param("Output Gain", 0.0, 5.0),
            mix: FloatParam::new(
                "Mix",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %"),
            web_mode: BoolParam::new("Web Mode", false),
            delta: BoolParam::new("Delta", false),
            web_low_delay: delay_param("Web Low Delay", 5.0),
            web_low_feedback: feedback_param("Web Low Feedback", 0.5),
            web_low_mix: mix_percent_param("Web Low Mix", 50.0),
            web_mid_delay: delay_param("Web Mid Delay", 3.0),
            web_mid_feedback: feedback_param("Web Mid Feedback", 0.5),
            web_mid_mix: mix_percent_param("Web Mid Mix", 50.0),
            web_high_delay: delay_param("Web High Delay", 1.5),
            web_high_feedback: feedback_param("Web High Feedback", 0.5),
            web_high_mix: mix_percent_param("Web High Mix", 50.0),
            safety_clip: BoolParam::new("Safety Clip", false),
            dc_blocker: BoolParam::new("DC Blocker", false),
        }
    }
}

/// A decibel parameter ranging from -24 dB to +24 dB.
fn db_param(name: &str, default: f32, smooth_ms: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: -24.0,
            max: 24.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(smooth_ms))
    .with_unit(" dB")
}

/// A delay time parameter in milliseconds (strictly positive, so it can be
/// smoothed logarithmically).
fn delay_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min: 0.1,
            max: 50.0,
            factor: FloatRange::skew_factor(0.25),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(5.0))
    .with_unit(" ms")
}

/// A comb filter feedback parameter ranging from -0.95 to +0.95.
fn feedback_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: -0.95,
            max: 0.95,
        },
    )
    .with_smoother(SmoothingStyle::Linear(5.0))
}

/// A wet/dry percentage parameter.
fn mix_percent_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.0,
            max: 100.0,
        },
    )
    .with_smoother(SmoothingStyle::Linear(20.0))
    .with_unit(" %")
}

/// An envelope time multiplier parameter (0.1x to 10x).
fn envelope_mult_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min: 0.1,
            max: 10.0,
            factor: FloatRange::skew_factor(0.5),
        },
    )
    .with_smoother(SmoothingStyle::Logarithmic(5.0))
    .with_unit(" x")
}
