use nice_plug::prelude::*;
use std::sync::Arc;

/// Fixed-decimal formatter for parameter values.
///
/// The default `f32` `Display` output is not stable across a text round-trip for skewed ranges:
/// `normalize(parse(format(value)))` can differ in the last digit, so a host's
/// value→text→value→text cycle can oscillate (CLAP `param-conversions`). Formatting to a fixed
/// number of decimals that is coarser than `f32` noise makes the cycle idempotent while keeping
/// the display readable.
fn value_formatter(decimals: usize) -> Arc<dyn Fn(f32) -> String + Send + Sync> {
    Arc::new(move |value| format!("{value:.decimals$}"))
}

/// Minimum of the input/output gain ranges, in dB. The bottom position is a true
/// mute (linear gain 0.0), not a finite attenuation.
pub const GAIN_MIN_DB: f32 = -24.0;

/// Maximum of the input/output gain ranges, in dB.
pub const GAIN_MAX_DB: f32 = 24.0;

/// Convert a gain in dB to linear gain for the audio path. The exact range minimum
/// is true silence; every other value keeps the original `10^(dB/20)` conversion.
#[inline]
pub fn gain_db_to_linear(db: f32) -> f32 {
    if db == GAIN_MIN_DB {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

/// Format a gain in dB for display. The range minimum is the true mute (`-inf`) in both
/// the host value formatter and the plugin editor's value badges; other values keep a
/// fixed-decimal readout.
pub fn format_gain_db(value: f32, decimals: usize) -> String {
    if value == GAIN_MIN_DB {
        "-inf".to_string()
    } else {
        format!("{value:.decimals$}")
    }
}

fn gain_db_formatter() -> Arc<dyn Fn(f32) -> String + Send + Sync> {
    Arc::new(|value| format_gain_db(value, 1))
}

type GainDbParser = Arc<dyn Fn(&str) -> Option<f32> + Send + Sync>;

fn gain_db_parser() -> GainDbParser {
    Arc::new(|text| {
        let trimmed = text.trim();
        // The host may or may not append the unit.
        // `get`, not a byte slice: typed text may end in a multi-byte character.
        let without_unit = match trimmed.len().checked_sub(2) {
            Some(end)
                if trimmed
                    .get(end..)
                    .is_some_and(|unit| unit.eq_ignore_ascii_case("db")) =>
            {
                trimmed[..end].trim()
            }
            _ => trimmed,
        };
        let lower = without_unit.to_ascii_lowercase();
        if matches!(lower.as_str(), "-inf" | "-infinity" | "mute" | "off") {
            return Some(GAIN_MIN_DB);
        }
        without_unit.parse::<f32>().ok()
    })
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

    // Per-band audition routing (additive; all false = unchanged output)
    #[id = "low_solo"]
    pub low_solo: BoolParam,

    #[id = "mid_solo"]
    pub mid_solo: BoolParam,

    #[id = "high_solo"]
    pub high_solo: BoolParam,

    #[id = "low_bypass"]
    pub low_bypass: BoolParam,

    #[id = "mid_bypass"]
    pub mid_bypass: BoolParam,

    #[id = "high_bypass"]
    pub high_bypass: BoolParam,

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

    // Safety-clip curve (read only while `safety_clip` is on; defaults = hard clamp at 0 dBFS)
    #[id = "clip_soft"]
    pub clip_soft: BoolParam,

    #[id = "clip_threshold"]
    pub clip_threshold: FloatParam,

    #[id = "clip_knee"]
    pub clip_knee: FloatParam,

    #[id = "clip_ceiling"]
    pub clip_ceiling: FloatParam,

    // Global envelope shaping (scales the per-band base times; curve shapes the follower)
    #[id = "env_time_scale"]
    pub env_time_scale: FloatParam,

    #[id = "env_slow_scale"]
    pub env_slow_scale: FloatParam,

    #[id = "env_curve"]
    pub env_curve: FloatParam,

    // Stereo detection routing (additive; independent + link 0 = bit-exact default)
    #[id = "stereo_mode"]
    pub stereo_mode: IntParam,

    #[id = "stereo_link"]
    pub stereo_link: FloatParam,

    // Optional oversampling before the per-channel chain (0 off, 1 = 2x, 2 = 4x).
    // Non-automatable: a factor change alters reported latency and needs a host restart.
    #[id = "oversample"]
    pub oversample: IntParam,

    // Per-band dip just after a transient (0 % = off, unchanged output)
    #[id = "low_pump"]
    pub low_pump: FloatParam,

    #[id = "mid_pump"]
    pub mid_pump: FloatParam,

    #[id = "high_pump"]
    pub high_pump: FloatParam,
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
            .with_unit(" Hz")
            .with_value_to_string(value_formatter(1)),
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
            .with_unit(" Hz")
            .with_value_to_string(value_formatter(1)),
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
            .with_unit(" ms")
            .with_value_to_string(value_formatter(2)),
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
            .with_unit(" ms")
            .with_value_to_string(value_formatter(2)),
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
            input_gain: gain_db_param("Input Gain", 0.0),
            output_gain: gain_db_param("Output Gain", 0.0),
            mix: FloatParam::new(
                "Mix",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(value_formatter(1)),
            web_mode: BoolParam::new("Web Mode", false),
            delta: BoolParam::new("Delta", false),
            low_solo: BoolParam::new("Low Solo", false),
            mid_solo: BoolParam::new("Mid Solo", false),
            high_solo: BoolParam::new("High Solo", false),
            low_bypass: BoolParam::new("Low Bypass", false),
            mid_bypass: BoolParam::new("Mid Bypass", false),
            high_bypass: BoolParam::new("High Bypass", false),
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
            clip_soft: BoolParam::new("Soft Clip", false),
            clip_threshold: clip_db_param("Clip Threshold", 0.0, -36.0, 0.0),
            clip_knee: clip_db_param("Clip Knee", 0.0, 0.0, 12.0),
            clip_ceiling: clip_db_param("Clip Ceiling", 0.0, -36.0, 0.0),
            env_time_scale: env_scale_param("Env Time Scale", 1.0, 0.25, 4.0),
            env_slow_scale: env_scale_param("Env Slow Scale", 1.0, 0.5, 4.0),
            env_curve: env_curve_param("Env Curve", 0.0),
            stereo_mode: stereo_mode_param(),
            stereo_link: stereo_link_param("Stereo Link", 0.0),
            oversample: oversample_param(),
            low_pump: mix_percent_param("Low Pump", 0.0),
            mid_pump: mix_percent_param("Mid Pump", 0.0),
            high_pump: mix_percent_param("High Pump", 0.0),
        }
    }
}

/// The parameters of one frequency band, borrowed from [`SpectralOrgasmParams`].
///
/// This only groups them: the parameters and their IDs are declared flat above.
#[derive(Clone, Copy)]
pub(crate) struct BandParams<'a> {
    pub(crate) attack: &'a FloatParam,
    pub(crate) sustain: &'a FloatParam,
    pub(crate) gain: &'a FloatParam,
    pub(crate) pump: &'a FloatParam,
    pub(crate) solo: &'a BoolParam,
    pub(crate) bypass: &'a BoolParam,
    pub(crate) fast_attack_mult: &'a FloatParam,
    pub(crate) fast_release_mult: &'a FloatParam,
    pub(crate) slow_attack_mult: &'a FloatParam,
    pub(crate) slow_release_mult: &'a FloatParam,
    pub(crate) comb_delay: &'a FloatParam,
    pub(crate) comb_feedback: &'a FloatParam,
    pub(crate) comb_mix: &'a FloatParam,
}

impl SpectralOrgasmParams {
    /// The band parameters in low, mid, high order. Safe on the audio thread.
    pub(crate) fn bands(&self) -> [BandParams<'_>; 3] {
        [
            BandParams {
                attack: &self.low_attack,
                sustain: &self.low_sustain,
                gain: &self.low_gain,
                pump: &self.low_pump,
                solo: &self.low_solo,
                bypass: &self.low_bypass,
                fast_attack_mult: &self.low_fast_attack_mult,
                fast_release_mult: &self.low_fast_release_mult,
                slow_attack_mult: &self.low_slow_attack_mult,
                slow_release_mult: &self.low_slow_release_mult,
                comb_delay: &self.web_low_delay,
                comb_feedback: &self.web_low_feedback,
                comb_mix: &self.web_low_mix,
            },
            BandParams {
                attack: &self.mid_attack,
                sustain: &self.mid_sustain,
                gain: &self.mid_gain,
                pump: &self.mid_pump,
                solo: &self.mid_solo,
                bypass: &self.mid_bypass,
                fast_attack_mult: &self.mid_fast_attack_mult,
                fast_release_mult: &self.mid_fast_release_mult,
                slow_attack_mult: &self.mid_slow_attack_mult,
                slow_release_mult: &self.mid_slow_release_mult,
                comb_delay: &self.web_mid_delay,
                comb_feedback: &self.web_mid_feedback,
                comb_mix: &self.web_mid_mix,
            },
            BandParams {
                attack: &self.high_attack,
                sustain: &self.high_sustain,
                gain: &self.high_gain,
                pump: &self.high_pump,
                solo: &self.high_solo,
                bypass: &self.high_bypass,
                fast_attack_mult: &self.high_fast_attack_mult,
                fast_release_mult: &self.high_fast_release_mult,
                slow_attack_mult: &self.high_slow_attack_mult,
                slow_release_mult: &self.high_slow_release_mult,
                comb_delay: &self.web_high_delay,
                comb_feedback: &self.web_high_feedback,
                comb_mix: &self.web_high_mix,
            },
        ]
    }
}

/// Input/output gain in dB. The range minimum is a true mute (`-inf` readout and
/// a linear gain of exactly 0.0) while every other value keeps the standard dB text.
fn gain_db_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: GAIN_MIN_DB,
            max: GAIN_MAX_DB,
        },
    )
    .with_smoother(SmoothingStyle::Linear(5.0))
    .with_unit(" dB")
    .with_value_to_string(gain_db_formatter())
    .with_string_to_value(gain_db_parser())
}

/// A safety-clip dB parameter within `min..max`, 5 ms linear smoothing and one decimal
/// like the other dB readouts so host text round-trips stay stable.
fn clip_db_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(5.0))
        .with_unit(" dB")
        .with_value_to_string(value_formatter(1))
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
    .with_value_to_string(value_formatter(1))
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
    .with_value_to_string(value_formatter(3))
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
    .with_value_to_string(value_formatter(4))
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
    .with_value_to_string(value_formatter(1))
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
    .with_value_to_string(value_formatter(4))
}

/// Global envelope-time scale (multiplicative). No smoother: the plugin reads `.value()` per
/// block and never steps smoothers for these (block-quantized is intentional, see ADR-0014).
fn env_scale_param(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Skewed {
            min,
            max,
            factor: FloatRange::skew_factor(0.5),
        },
    )
    .with_unit(" x")
    .with_value_to_string(value_formatter(4))
}

/// Global envelope-shape curve (0 = exponential follower, 1 = linear slew). No smoother.
fn env_curve_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_value_to_string(value_formatter(2))
}

/// Stereo detection mode: 0 = independent, 1 = linked, 2 = mid/side.
fn stereo_mode_param() -> IntParam {
    IntParam::new("Stereo Mode", 0, IntRange::Linear { min: 0, max: 2 })
        .with_value_to_string(Arc::new(|value| {
            match value {
                1 => "Linked",
                2 => "Mid/Side",
                _ => "Independent",
            }
            .to_string()
        }))
        .with_string_to_value(Arc::new(|text| {
            match text.trim().to_ascii_lowercase().as_str() {
                "independent" | "0" => Some(0),
                "linked" | "1" => Some(1),
                "mid/side" | "mid-side" | "mid_side" | "2" => Some(2),
                _ => None,
            }
        }))
}

/// Oversampling factor: 0 = off, 1 = 2x, 2 = 4x. Non-automatable because a
/// change alters host latency and requires a host restart in CLAP/VST3.
fn oversample_param() -> IntParam {
    IntParam::new("Oversample", 0, IntRange::Linear { min: 0, max: 2 })
        .non_automatable()
        .with_value_to_string(Arc::new(|value| {
            match value {
                1 => "2x",
                2 => "4x",
                _ => "Off",
            }
            .to_string()
        }))
        .with_string_to_value(Arc::new(|text| {
            match text.trim().to_ascii_lowercase().as_str() {
                "off" | "0" | "1x" | "x1" => Some(0),
                "2x" | "x2" | "2" => Some(1),
                "4x" | "x4" | "4" => Some(2),
                _ => None,
            }
        }))
}

/// Linked-mode detection blend amount (percentage). No smoother: read once per block.
fn stereo_link_param(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.0,
            max: 100.0,
        },
    )
    .with_unit(" %")
    .with_value_to_string(value_formatter(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hosts round-trip parameter values through strings (`clap_plugin_params`). Every float
    /// parameter must produce the same text after value -> text -> value -> text, otherwise the
    /// CLAP `param-conversions` test oscillates on the last digit of skewed ranges.
    #[test]
    fn param_text_conversion_is_stable() {
        let params = SpectralOrgasmParams::default();
        let param_map = params.param_map();
        assert_eq!(param_map.len(), 60);

        for (id, ptr, _name) in &param_map {
            if !matches!(ptr, ParamPtr::FloatParam(_)) {
                continue;
            }

            for step in 0..=100 {
                let normalized = step as f32 / 100.0;
                // SAFETY: `params` owns the values behind these pointers and outlives them.
                let text = unsafe { ptr.normalized_value_to_string(normalized, true) };
                let parsed = unsafe { ptr.string_to_normalized_value(&text) }
                    .unwrap_or_else(|| panic!("{id}: could not parse {text:?}"));
                let round_tripped = unsafe { ptr.normalized_value_to_string(parsed, true) };
                assert_eq!(text, round_tripped, "parameter {id} is not stable");
            }
        }

        // New global envelope shaping params: check representative values / text.
        assert_eq!(params.env_time_scale.value(), 1.0);
        assert_eq!(params.env_slow_scale.value(), 1.0);
        assert_eq!(params.env_curve.value(), 0.0);
        assert_eq!(
            params.env_time_scale.normalized_value_to_string(0.0, true),
            "0.2500 x"
        );
        assert_eq!(
            params.env_time_scale.normalized_value_to_string(1.0, true),
            "4.0000 x"
        );
        assert_eq!(
            params.env_slow_scale.normalized_value_to_string(0.0, true),
            "0.5000 x"
        );
        assert_eq!(
            params.env_slow_scale.normalized_value_to_string(1.0, true),
            "4.0000 x"
        );
        assert_eq!(
            params.env_curve.normalized_value_to_string(0.0, true),
            "0.00"
        );
        assert_eq!(
            params.env_curve.normalized_value_to_string(1.0, true),
            "1.00"
        );

        // Stereo detection params: mode 0/1/2 and 0-100 % link amount.
        assert_eq!(params.stereo_mode.value(), 0);
        assert_eq!(params.stereo_link.value(), 0.0);
        assert_eq!(
            params.stereo_mode.normalized_value_to_string(0.0, true),
            "Independent"
        );
        assert_eq!(
            params.stereo_mode.normalized_value_to_string(0.5, true),
            "Linked"
        );
        assert_eq!(
            params.stereo_mode.normalized_value_to_string(1.0, true),
            "Mid/Side"
        );
        for (text, expected) in [
            ("Independent", 0.0_f32),
            ("linked", 0.5),
            ("mid-side", 1.0),
            ("2", 1.0),
        ] {
            assert_eq!(
                params.stereo_mode.string_to_normalized_value(text),
                Some(expected),
                "stereo_mode parse of {text:?}"
            );
        }
        assert_eq!(params.stereo_mode.string_to_normalized_value("bogus"), None);
        assert_eq!(
            params.stereo_link.normalized_value_to_string(0.0, true),
            "0.00 %"
        );
        assert_eq!(
            params.stereo_link.normalized_value_to_string(1.0, true),
            "100.00 %"
        );

        // Oversampling: 0 off / 1 2x / 2 4x, non-automatable.
        assert_eq!(params.oversample.value(), 0);
        for (normalized, text) in [(0.0_f32, "Off"), (0.5, "2x"), (1.0, "4x")] {
            assert_eq!(
                params
                    .oversample
                    .normalized_value_to_string(normalized, true),
                text
            );
        }
        for (text, expected) in [
            ("Off", 0.0_f32),
            ("OFF", 0.0),
            ("1x", 0.0),
            ("2x", 0.5),
            ("X4", 1.0),
            ("4", 1.0),
        ] {
            assert_eq!(
                params.oversample.string_to_normalized_value(text),
                Some(expected),
                "oversample parse of {text:?}"
            );
        }
        assert_eq!(params.oversample.string_to_normalized_value("bogus"), None);
        assert!(params
            .oversample
            .flags()
            .contains(ParamFlags::NON_AUTOMATABLE));
    }

    /// The display names say which band and control each parameter is.
    #[test]
    fn each_band_hands_out_its_own_parameters() {
        let params = SpectralOrgasmParams::default();
        for (band, name) in params.bands().into_iter().zip(["Low", "Mid", "High"]) {
            let floats = [
                (band.attack, format!("{name} Attack")),
                (band.sustain, format!("{name} Sustain")),
                (band.gain, format!("{name} Gain")),
                (band.pump, format!("{name} Pump")),
                (band.fast_attack_mult, format!("{name} Fast Attack Mult")),
                (band.fast_release_mult, format!("{name} Fast Release Mult")),
                (band.slow_attack_mult, format!("{name} Slow Attack Mult")),
                (band.slow_release_mult, format!("{name} Slow Release Mult")),
                (band.comb_delay, format!("Web {name} Delay")),
                (band.comb_feedback, format!("Web {name} Feedback")),
                (band.comb_mix, format!("Web {name} Mix")),
            ];
            for (param, expected) in floats {
                assert_eq!(param.name(), expected);
            }
            assert_eq!(band.solo.name(), format!("{name} Solo"));
            assert_eq!(band.bypass.name(), format!("{name} Bypass"));
        }
    }

    #[test]
    fn gain_text_reads_inf_at_minimum_and_parses_mute_words() {
        let params = SpectralOrgasmParams::default();
        for (id, param) in [
            ("input_gain", &params.input_gain),
            ("output_gain", &params.output_gain),
        ] {
            assert_eq!(param.value(), 0.0);
            assert_eq!(param.normalized_value_to_string(0.0, false), "-inf");
            assert_eq!(param.normalized_value_to_string(0.0, true), "-inf dB");
            assert_eq!(
                param.normalized_value_to_string(1.0, true),
                "24.0 dB",
                "{id} maximum text changed"
            );
            assert_eq!(
                param.normalized_value_to_string(0.5, true),
                "0.0 dB",
                "{id} midpoint text changed"
            );
            for text in [
                "-inf",
                "-inf dB",
                "-infinity",
                "-Infinity dB",
                "mute",
                "MUTE",
                "off",
                "off dB",
                "  -INF  ",
            ] {
                assert_eq!(
                    param.string_to_normalized_value(text),
                    Some(0.0),
                    "{id} did not parse {text:?} as the minimum"
                );
            }
            for (text, expected) in [
                ("-23.99", -23.99_f32),
                ("-23.99 dB", -23.99),
                ("-12.0", -12.0),
                ("0.0 dB", 0.0),
                ("12.5 dB", 12.5),
                ("24.0", 24.0),
            ] {
                let normalized = param
                    .string_to_normalized_value(text)
                    .unwrap_or_else(|| panic!("{id} failed to parse {text:?}"));
                assert_eq!(
                    param.preview_plain(normalized),
                    expected,
                    "{id} parsed {text:?} to the wrong plain value"
                );
            }
            assert_eq!(param.string_to_normalized_value("not a gain"), None);
        }

        // A value just above the minimum prints a number and stays non-silent.
        let just_above = -23.99_f32;
        assert_ne!(just_above, GAIN_MIN_DB);
        assert_eq!(gain_db_to_linear(GAIN_MIN_DB), 0.0);
        assert_eq!(
            gain_db_to_linear(just_above),
            10.0_f32.powf(just_above / 20.0)
        );
        assert!(gain_db_to_linear(just_above) > 0.0);
    }

    #[test]
    fn format_gain_db_shares_the_mute_rule() {
        assert_eq!(format_gain_db(GAIN_MIN_DB, 1), "-inf");
        assert_eq!(format_gain_db(GAIN_MIN_DB, 2), "-inf");
        assert_eq!(format_gain_db(-23.99, 2), "-23.99");
        assert_eq!(format_gain_db(0.0, 1), "0.0");
        assert_eq!(format_gain_db(24.0, 2), "24.00");
    }
}
