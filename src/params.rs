use nih_plug::prelude::*;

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
