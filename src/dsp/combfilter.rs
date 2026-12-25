// src/dsp/combfilter.rs
// Comb filter for spectral effects

const MAX_DELAY_MS: f32 = 50.0;

/// One-pole glide time constant for delay-time changes. Long enough to turn a
/// slider jump into a short sweep, short enough to feel immediate.
const DELAY_SMOOTHING_MS: f32 = 20.0;
/// Consider the glide finished when it is this close (samples) to the target.
const DELAY_CONVERGED: f64 = 1e-4;

/// Number of delay samples needed for the 50 ms maximum at `sample_rate`.
fn max_delay_samples_for_rate(sample_rate: f32) -> usize {
    let sample_rate = sanitize_sample_rate(sample_rate);
    let samples = f64::from(MAX_DELAY_MS) * 0.001 * f64::from(sample_rate);
    if samples.is_finite() && samples >= 1.0 {
        samples.ceil() as usize
    } else {
        1
    }
}

pub struct CombFilter {
    buffer: Vec<f32>,
    write_pos: usize,
    sample_rate: f32,
    /// Delay in (fractional) samples requested by the parameter.
    delay_target: f64,
    /// Delay actually used, gliding towards `delay_target`.
    delay_current: f64,
    /// Per-sample one-pole coefficient for `delay_current`.
    delay_coeff: f64,
    /// False until the first delay value is set; that value is applied directly
    /// so startup and post-reset state do not ramp in from the default.
    primed: bool,
    /// True while `delay_current` is gliding towards `delay_target`.
    gliding: bool,
    /// Cached integer/fractional parts of `delay_current` for the steady-state path.
    delay_samples_int: usize,
    delay_frac: f32,
    feedback: f32,
    mix: f32,
    /// Number of most-recent samples in `buffer` that hold valid history. Clearing
    /// history only resets this to 0 (O(1)); reads older than the valid tail see zero,
    /// matching a zero-filled buffer without a 19,201-float memset on the audio thread.
    valid_len: usize,
}

impl CombFilter {
    fn compute_delay_ms(delay_ms: f32, sample_rate: f32, max_delay_samples: usize) -> Option<f64> {
        if !delay_ms.is_finite() {
            return None;
        }
        let delay_ms = delay_ms.clamp(0.1, MAX_DELAY_MS);
        let samples = f64::from(delay_ms) * 0.001 * f64::from(sample_rate);
        if samples.is_finite() {
            Some(samples.clamp(1.0, max_delay_samples.max(1) as f64))
        } else {
            Some(1.0)
        }
    }

    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let max_delay_samples = max_delay_samples_for_rate(sample_rate);
        // The extra slot keeps the interpolator's second tap inside the buffer
        // when the full integer delay is requested.
        let buffer = vec![0.0; max_delay_samples + 1];
        let delay = Self::compute_delay_ms(5.0, sample_rate, max_delay_samples)
            .expect("finite default delay");
        let delay_samples_int = delay as usize;
        Self {
            buffer,
            write_pos: 0,
            sample_rate,
            delay_target: delay,
            delay_current: delay,
            delay_coeff: Self::smoothing_coeff(sample_rate),
            primed: false,
            gliding: false,
            delay_samples_int,
            delay_frac: (delay - delay_samples_int as f64) as f32,
            feedback: 0.5,
            mix: 0.5,
            valid_len: 0,
        }
    }

    fn smoothing_coeff(sample_rate: f32) -> f64 {
        let tau_samples = f64::from(DELAY_SMOOTHING_MS) * 0.001 * f64::from(sample_rate);
        if tau_samples <= 1.0 {
            1.0
        } else {
            1.0 - (-1.0 / tau_samples).exp()
        }
    }

    pub fn set_delay_ms(&mut self, delay_ms: f32) {
        let max_delay_samples = self.buffer.len().saturating_sub(1).max(1);
        let Some(delay) = Self::compute_delay_ms(delay_ms, self.sample_rate, max_delay_samples)
        else {
            return;
        };
        self.delay_target = delay;
        if !self.primed {
            self.delay_current = self.delay_target;
            self.primed = true;
        }
        self.gliding = self.delay_current != self.delay_target;
        self.refresh_cache();
    }

    pub fn set_feedback(&mut self, feedback: f32) {
        // Clamp feedback to prevent runaway
        self.feedback = feedback.clamp(-0.95, 0.95);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn update_sample_rate(&mut self, sample_rate: f32) {
        let sample_rate = sanitize_sample_rate(sample_rate);
        if (self.sample_rate - sample_rate).abs() > 0.1 {
            // Preserve delay time in ms, not sample count: the sample count scales
            // linearly with the rate.
            let ratio = f64::from(sample_rate) / f64::from(self.sample_rate);
            let max_delay_samples = self.buffer.len().saturating_sub(1).max(1) as f64;
            self.sample_rate = sample_rate;
            self.delay_current = (self.delay_current * ratio).clamp(1.0, max_delay_samples);
            self.delay_target = (self.delay_target * ratio).clamp(1.0, max_delay_samples);
            self.delay_coeff = Self::smoothing_coeff(sample_rate);
            self.gliding = self.delay_current != self.delay_target;
            self.refresh_cache();
        }
    }

    /// Grow the delay line so a 50 ms delay fits at `max_sample_rate`. This can
    /// allocate and is therefore only called from `new()` / `activate()`, never
    /// from the audio processing path. Returns `false` if the reservation fails.
    pub fn ensure_capacity_for_rate(&mut self, max_sample_rate: f32) -> bool {
        let required = max_delay_samples_for_rate(max_sample_rate);
        let target_len = required + 1;
        if self.buffer.len() >= target_len {
            return true;
        }
        let additional = target_len - self.buffer.len();
        if self.buffer.try_reserve_exact(additional).is_err() {
            return false;
        }
        self.buffer.resize(target_len, 0.0);
        // The ring layout changed; restart from an empty history.
        self.reset();
        true
    }

    /// Cache the integer and fractional read offsets. The steady-state path runs
    /// without touching `delay_current`, so the f32→usize conversion is not part
    /// of the per-sample dependency chain when no glide is in progress.
    #[inline]
    fn refresh_cache(&mut self) {
        let delay = self.delay_current;
        self.delay_samples_int = delay as usize;
        self.delay_frac = (delay - self.delay_samples_int as f64) as f32;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        // Non-finite input is treated as silence before it can enter the delay line.
        let input = if input.is_finite() { input } else { 0.0 };

        // Glide the read position instead of jumping between integer offsets.
        if self.gliding {
            self.delay_current += (self.delay_target - self.delay_current) * self.delay_coeff;
            if (self.delay_target - self.delay_current).abs() < DELAY_CONVERGED {
                self.delay_current = self.delay_target;
                self.gliding = false;
            }
            self.refresh_cache();
        }
        let delay_int = self.delay_samples_int;
        let frac = self.delay_frac;

        // Read the two neighbouring taps around the fractional delay.
        let len = self.buffer.len();
        let read0 = if self.write_pos >= delay_int {
            self.write_pos - delay_int
        } else {
            len + self.write_pos - delay_int
        };
        let read1 = if read0 == 0 { len - 1 } else { read0 - 1 };
        // Tap distances behind the next write position: read0 is `delay_int` samples
        // back and read1 one further. Taps beyond the valid history read as silence.
        let s0 = if delay_int <= self.valid_len {
            self.buffer[read0]
        } else {
            0.0
        };
        let s1 = if delay_int < self.valid_len {
            self.buffer[read1]
        } else {
            0.0
        };
        let delayed = s0 + frac * (s1 - s0);

        // Calculate output with feedback
        let output = input + delayed * self.feedback;

        // Safety check
        let output = if output.is_finite() {
            output.clamp(-10.0, 10.0)
        } else {
            0.0
        };

        // Write to buffer
        self.buffer[self.write_pos] = output;

        // Increment write position with wrap — branch instead of modulo with a
        // runtime divisor (integer division per sample per comb).
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
        if self.valid_len < len {
            self.valid_len += 1;
        }

        // Mix dry and wet
        input * (1.0 - self.mix) + output * self.mix
    }

    pub fn reset(&mut self) {
        self.invalidate_history();
        self.write_pos = 0;
        self.delay_current = self.delay_target;
        self.primed = false;
        self.gliding = false;
        self.refresh_cache();
    }

    /// Discard all prior delay history in O(1) by dropping the valid-sample count.
    /// Stale buffer contents are never read again: every tap compares against
    /// `valid_len`, and new writes overwrite slots as the valid tail grows.
    pub fn invalidate_history(&mut self) {
        self.valid_len = 0;
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        44_100.0
    }
}

impl Default for CombFilter {
    fn default() -> Self {
        Self::new(44100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_comb_filter_basic() {
        let mut comb = CombFilter::new(44100.0);
        comb.set_delay_ms(1.0);
        comb.set_feedback(0.5);
        comb.set_mix(1.0);

        // Process impulse
        let output = comb.process(1.0);
        assert!(output.is_finite());
    }

    #[test]
    fn test_no_runaway() {
        let mut comb = CombFilter::new(44100.0);
        comb.set_delay_ms(1.0);
        comb.set_feedback(0.9);
        comb.set_mix(1.0);

        // Process many samples - should not blow up
        for _ in 0..10000 {
            let output = comb.process(1.0);
            assert!(output.abs() < 20.0);
        }
    }

    #[test]
    fn fractional_delay_is_linearly_interpolated() {
        // 1 kHz sample rate, 2.5 ms delay = 2.5 samples: the impulse is split
        // equally between taps 2 and 3, scaled by the feedback gain.
        let mut comb = CombFilter::new(1000.0);
        comb.set_delay_ms(2.5);
        comb.set_feedback(0.95);
        comb.set_mix(1.0);

        let mut out = Vec::new();
        for i in 0..12 {
            out.push(comb.process(if i == 0 { 1.0 } else { 0.0 }));
        }

        assert!((out[0] - 1.0).abs() < 1e-6, "direct path at n=0: {out:?}");
        assert!(out[1].abs() < 1e-6, "n=1: {out:?}");
        assert!((out[2] - 0.475).abs() < 1e-5, "n=2: {out:?}");
        assert!((out[3] - 0.475).abs() < 1e-5, "n=3: {out:?}");
    }

    #[test]
    fn delay_change_glides_instead_of_jumping() {
        let mut comb = CombFilter::new(48_000.0);
        comb.set_delay_ms(5.0);
        let before = comb.delay_current;

        comb.set_delay_ms(50.0);
        assert_eq!(comb.delay_current, before, "target change must not jump");
        assert!(comb.delay_target > before);

        comb.process(0.0);
        assert!(comb.delay_current > before);
        assert!(comb.delay_current < comb.delay_target);

        // ~20 ms time constant: after two seconds it has converged and the
        // steady-state cache is back in use.
        for _ in 0..96_000 {
            comb.process(0.0);
        }
        assert_eq!(comb.delay_current, comb.delay_target);
        assert!(!comb.gliding);
    }

    #[test]
    fn long_delay_glide_terminates_at_384_khz() {
        // f32 glide state would stall a few samples short of 19 200; the f64
        // state must actually reach the target and clear `gliding`.
        let mut comb = CombFilter::new(384_000.0);
        comb.set_delay_ms(5.0);
        comb.set_delay_ms(50.0);
        for _ in 0..768_000 {
            comb.process(0.0);
        }
        assert_eq!(comb.delay_current, comb.delay_target);
        assert!(!comb.gliding);
    }

    #[test]
    fn maximum_delay_fits_at_384_khz() {
        let mut comb = CombFilter::new(384_000.0);
        comb.set_delay_ms(50.0);
        assert!((comb.delay_target - 19_200.0).abs() < 1e-3);
        comb.set_feedback(0.95);
        comb.set_mix(1.0);

        let mut out = Vec::with_capacity(19_205);
        for i in 0..19_205 {
            out.push(comb.process(if i == 0 { 1.0 } else { 0.0 }));
        }

        assert!(out.iter().all(|s| s.is_finite()));
        assert!(
            (out[19_200] - 0.95).abs() < 1e-4,
            "echo at 19200: {}",
            out[19_200]
        );
        assert!(out[19_000].abs() < 1e-6);
    }

    #[test]
    fn sample_rate_change_preserves_delay_time() {
        let mut comb = CombFilter::new(44_100.0);
        comb.set_delay_ms(5.0);
        comb.update_sample_rate(96_000.0);
        assert!((comb.delay_target - 480.0).abs() < 1e-3);
    }

    #[test]
    fn invalid_delay_and_rate_are_ignored() {
        let mut comb = CombFilter::new(44_100.0);
        comb.set_delay_ms(5.0);
        let target = comb.delay_target;
        comb.set_delay_ms(f32::NAN);
        assert_eq!(comb.delay_target, target);
        comb.update_sample_rate(0.0);
        assert_eq!(comb.sample_rate, 44_100.0);
    }

    #[test]
    fn invalidated_history_matches_a_fresh_zeroed_comb_at_supported_rates() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 384_000.0] {
            let mut comb = CombFilter::new(rate);
            comb.set_delay_ms(50.0);
            comb.set_feedback(0.9);
            comb.set_mix(0.75);

            let buffer_len = comb.buffer.len();

            // Fill the whole delay line with signal.
            for i in 0..(buffer_len + 1024) {
                comb.process(((i as f32) * 0.07).sin() * 0.5);
            }

            comb.invalidate_history();

            // A brand-new comb has the same parameters and an all-zero history.
            let mut fresh = CombFilter::new(rate);
            fresh.set_delay_ms(50.0);
            fresh.set_feedback(0.9);
            fresh.set_mix(0.75);

            for i in 0..(buffer_len + 64) {
                let input = ((i as f32) * 0.03).cos() * 0.25;
                let got = comb.process(input);
                let expected = fresh.process(input);
                assert_eq!(
                    got.to_bits(),
                    expected.to_bits(),
                    "rate {rate}, sample {i}: invalidated history must behave like a zeroed buffer"
                );
            }
        }
    }
}
