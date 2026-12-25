//! Optional 2x / 4x oversampling around the per-channel chain.
//!
//! Two cascaded linear-phase half-band FIR stages (stage A 65 taps, stage B 33
//! taps), implemented as polyphase ring buffers. Knots:
//! - stage A maps host rate -> 2x, stage B maps 2x -> 4x;
//! - every zero phase of the half-band is exact (center 0.5, even taps 0);
//! - the host-visible latency is 32 samples at 2x and 40 at 4x;
//! - 4x is refused above 192 kHz host rate, 2x above 384 kHz (768 kHz internal cap);
//! - all state is fixed-size; no allocation happens after construction.

/// Highest internal sample rate supported (4x at 192 kHz, 2x at 384 kHz).
pub const MAX_INTERNAL_RATE: f32 = 768_000.0;

/// Parameter values: 0 = off, 1 = 2x, 2 = 4x.
pub const OVERSAMPLE_OFF: u8 = 0;
pub const OVERSAMPLE_2X: u8 = 1;
pub const OVERSAMPLE_4X: u8 = 2;

/// Half-band filter half-lengths in input samples (N = 4 * PAIRS + 1 taps).
pub const STAGE_A_PAIRS: usize = 16;
pub const STAGE_A_TAPS: usize = 4 * STAGE_A_PAIRS + 1; // 65
pub const STAGE_B_PAIRS: usize = 8;
pub const STAGE_B_TAPS: usize = 4 * STAGE_B_PAIRS + 1; // 33

/// Reported latency in host samples. Each linear-phase half-band stage delays by
/// `(N - 1) / 2` internal samples, i.e. `PAIRS` host samples at its input rate.
pub const LATENCY_2X: u32 = 32;
pub const LATENCY_4X: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factor {
    Off,
    X2,
    X4,
}

impl Factor {
    /// Unknown values fall back to off (inert default).
    #[inline]
    pub fn from_param(value: u8) -> Self {
        match value {
            OVERSAMPLE_2X => Self::X2,
            OVERSAMPLE_4X => Self::X4,
            _ => Self::Off,
        }
    }

    #[inline]
    pub fn multiplier(self) -> u8 {
        match self {
            Self::Off => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    /// Total host-sample delay from the up and down filters.
    #[inline]
    pub fn latency_samples(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::X2 => LATENCY_2X,
            Self::X4 => LATENCY_4X,
        }
    }
}

/// Sanitize a host sample rate the same way the comb / biquad helpers do.
#[inline]
pub fn sanitize_host_rate(host_rate: f32) -> f32 {
    if host_rate.is_finite() && host_rate > 0.0 {
        host_rate
    } else {
        44_100.0
    }
}

/// Resolve a requested parameter value against the host rate cap. When the
/// requested factor would exceed [`MAX_INTERNAL_RATE`], fall back to a lower
/// supported factor rather than running out of comb buffer space.
#[inline]
pub fn resolve_factor(param: u8, host_rate: f32) -> Factor {
    let host = sanitize_host_rate(host_rate);
    match Factor::from_param(param) {
        Factor::X4 if host * 4.0 <= MAX_INTERNAL_RATE => Factor::X4,
        Factor::X4 | Factor::X2 if host * 2.0 <= MAX_INTERNAL_RATE => Factor::X2,
        _ => Factor::Off,
    }
}

/// Largest factor that can be preallocated for at `host_rate`, regardless of the
/// current parameter value. Used to size comb delay lines in `new()` / `activate()`.
pub fn max_supported_factor(host_rate: f32) -> u8 {
    let host = sanitize_host_rate(host_rate);
    if host * 4.0 <= MAX_INTERNAL_RATE {
        4
    } else if host * 2.0 <= MAX_INTERNAL_RATE {
        2
    } else {
        1
    }
}

/// Internal rate needed for the comb buffers at this host rate and maximum
/// supported factor.
pub fn max_internal_rate(host_rate: f32) -> f32 {
    sanitize_host_rate(host_rate) * max_supported_factor(host_rate) as f32
}

/// Host-visible latency for a parameter value at a host rate (resolving the cap).
#[inline]
pub fn latency_for_param(param: u8, host_rate: f32) -> u32 {
    resolve_factor(param, host_rate).latency_samples()
}

// ── Half-band design ────────────────────────────────────────────────────────

/// Zero-phase modified Bessel function of the first kind, order zero.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let half = x * 0.5;
    for k in 1..=64 {
        let ratio = half / k as f64;
        term *= ratio * ratio;
        sum += term;
        if term <= sum * 1e-16 {
            break;
        }
    }
    sum
}

/// Odd-index coefficients of a Kaiser-windowed half-band low-pass. The center tap
/// is fixed at 0.5 and all other even taps are exactly zero, so one phase of the
/// polyphase split is just a delayed copy. `PAIRS` is half the number of non-zero
/// odd taps; the full filter is `4 * PAIRS + 1` taps.
#[derive(Clone)]
pub struct HalfbandDesign<const PAIRS: usize> {
    odd: [f32; PAIRS],
}

impl<const PAIRS: usize> HalfbandDesign<PAIRS> {
    fn kaiser(stopband_db: f64) -> Self {
        let n = 4 * PAIRS + 1;
        let center = 2 * PAIRS;
        debug_assert_eq!(n, center * 2 + 1);
        let beta = if stopband_db > 50.0 {
            0.1102 * (stopband_db - 8.7)
        } else if stopband_db >= 21.0 {
            0.5842 * (stopband_db - 21.0).powf(0.4) + 0.07886 * (stopband_db - 21.0)
        } else {
            0.0
        };
        let denom = bessel_i0(beta);
        let mut odd = [0.0_f64; PAIRS];
        let mut sum = 0.0_f64;
        for (j, slot) in odd.iter_mut().enumerate() {
            let k = 2 * j + 1;
            let offset = k as f64 - center as f64;
            let ratio = offset / center as f64;
            let window = bessel_i0(beta * (1.0 - ratio * ratio).max(0.0).sqrt()) / denom;
            let arg = std::f64::consts::PI * 0.5 * offset;
            let sinc = arg.sin() / arg;
            let tap = 0.5 * sinc * window;
            *slot = tap;
            sum += tap;
        }
        // Exact unity DC gain: center 0.5 + 2 * sum(odd) = 1.0.
        let scale = if sum.abs() > 1e-12 { 0.25 / sum } else { 0.0 };
        let mut result = [0.0_f32; PAIRS];
        for (dst, &tap) in result.iter_mut().zip(odd.iter()) {
            *dst = (tap * scale) as f32;
        }
        Self { odd: result }
    }

    #[cfg(test)]
    fn dc_gain(&self) -> f64 {
        0.5 + 2.0 * self.odd.iter().map(|&c| f64::from(c)).sum::<f64>()
    }
}

// ── Polyphase ring-buffer states ────────────────────────────────────────────

/// Up-sampling half-band: one input sample -> two outputs per stage.
pub struct HalfbandUp<const PAIRS: usize, const RING: usize> {
    buf: [f32; RING],
    pos: usize,
}

impl<const PAIRS: usize, const RING: usize> HalfbandUp<PAIRS, RING> {
    fn new() -> Self {
        const {
            assert!(RING == 2 * PAIRS, "halfband ring must hold 2 * PAIRS");
            assert!(
                RING.is_power_of_two(),
                "halfband ring must be a power of two"
            );
        }
        Self {
            buf: [0.0; RING],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// Returns `(even_high_sample, odd_high_sample)` for the current input.
    #[inline]
    fn process(&mut self, design: &HalfbandDesign<PAIRS>, input: f32) -> (f32, f32) {
        let mask = RING - 1;
        let pos = self.pos;
        self.buf[pos] = input;
        let even = self.buf[(pos + RING - PAIRS) & mask];
        let mut odd = 0.0_f32;
        for j in 0..PAIRS {
            let a = self.buf[(pos + RING - j) & mask];
            let b = self.buf[(pos + 1 + j) & mask];
            odd += design.odd[j] * (a + b);
        }
        // Zero-stuffing halves the average amplitude, so interpolation needs a
        // gain of 2: center tap 0.5 becomes 1.0 and the odd phase is doubled.
        self.pos = (pos + 1) & mask;
        (even, 2.0 * odd)
    }
}

/// Down-sampling half-band: consumes a pair (even, odd) per input-rate sample and
/// emits one output sample.
pub struct HalfbandDown<const PAIRS: usize, const RING: usize> {
    even: [f32; RING],
    odd: [f32; RING],
    pos: usize,
}

impl<const PAIRS: usize, const RING: usize> HalfbandDown<PAIRS, RING> {
    fn new() -> Self {
        const {
            assert!(RING == 2 * PAIRS, "halfband ring must hold 2 * PAIRS");
            assert!(
                RING.is_power_of_two(),
                "halfband ring must be a power of two"
            );
        }
        Self {
            even: [0.0; RING],
            odd: [0.0; RING],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.even.fill(0.0);
        self.odd.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn process(&mut self, design: &HalfbandDesign<PAIRS>, even_in: f32, odd_in: f32) -> f32 {
        let mask = RING - 1;
        let pos = self.pos;
        self.even[pos] = even_in;
        self.odd[pos] = odd_in;
        let mut acc = 0.5 * self.even[(pos + RING - PAIRS) & mask];
        for j in 0..PAIRS {
            let a = self.odd[(pos + RING - 1 - j) & mask];
            let b = self.odd[(pos + j) & mask];
            acc += design.odd[j] * (a + b);
        }
        self.pos = (pos + 1) & mask;
        acc
    }
}

/// Per-channel resampler state: one up and one down state for each active stage.
pub struct ChannelOversampler {
    up_a: HalfbandUp<STAGE_A_PAIRS, 32>,
    up_b: HalfbandUp<STAGE_B_PAIRS, 16>,
    down_b: HalfbandDown<STAGE_B_PAIRS, 16>,
    down_a: HalfbandDown<STAGE_A_PAIRS, 32>,
}

impl ChannelOversampler {
    fn new() -> Self {
        Self {
            up_a: HalfbandUp::new(),
            up_b: HalfbandUp::new(),
            down_b: HalfbandDown::new(),
            down_a: HalfbandDown::new(),
        }
    }

    fn reset(&mut self) {
        self.up_a.reset();
        self.up_b.reset();
        self.down_b.reset();
        self.down_a.reset();
    }
}

/// Stereo (or mono, using channel 0) oversampling wrapper with fixed state.
pub struct Oversampler {
    factor: Factor,
    design_a: HalfbandDesign<STAGE_A_PAIRS>,
    design_b: HalfbandDesign<STAGE_B_PAIRS>,
    channels: [ChannelOversampler; 2],
}

impl Oversampler {
    #[must_use]
    pub fn new() -> Self {
        Self {
            factor: Factor::Off,
            design_a: HalfbandDesign::kaiser(80.0),
            design_b: HalfbandDesign::kaiser(80.0),
            channels: [ChannelOversampler::new(), ChannelOversampler::new()],
        }
    }

    #[must_use]
    pub fn factor(&self) -> Factor {
        self.factor
    }

    /// Changing factor clears all filter histories. Do not call per sample.
    pub fn set_factor(&mut self, factor: Factor) {
        if self.factor != factor {
            self.factor = factor;
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    /// Produce `1`, `2`, or `4` internal-rate samples for one input sample.
    /// Returns the number of valid samples written to the front of `out`.
    #[inline]
    pub fn upsample(&mut self, channel: usize, input: f32, out: &mut [f32; 4]) -> usize {
        let factor = self.factor;
        let design_a = &self.design_a;
        let design_b = &self.design_b;
        let state = &mut self.channels[channel & 1];
        match factor {
            Factor::Off => {
                out[0] = input;
                1
            }
            Factor::X2 => {
                let (even, odd) = state.up_a.process(design_a, input);
                out[0] = even;
                out[1] = odd;
                2
            }
            Factor::X4 => {
                let (a_even, a_odd) = state.up_a.process(design_a, input);
                let (e0, o0) = state.up_b.process(design_b, a_even);
                let (e1, o1) = state.up_b.process(design_b, a_odd);
                out[0] = e0;
                out[1] = o0;
                out[2] = e1;
                out[3] = o1;
                4
            }
        }
    }

    /// Consume `self.factor.multiplier()` internal-rate samples and emit one
    /// host-rate output sample.
    #[inline]
    pub fn downsample(&mut self, channel: usize, input: &[f32; 4]) -> f32 {
        let factor = self.factor;
        let design_a = &self.design_a;
        let design_b = &self.design_b;
        let state = &mut self.channels[channel & 1];
        match factor {
            Factor::Off => input[0],
            Factor::X2 => state.down_a.process(design_a, input[0], input[1]),
            Factor::X4 => {
                let m0 = state.down_b.process(design_b, input[0], input[1]);
                let m1 = state.down_b.process(design_b, input[2], input[3]);
                state.down_a.process(design_a, m0, m1)
            }
        }
    }
}

impl Default for Oversampler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factor_resolution_and_latency() {
        assert_eq!(Factor::from_param(0), Factor::Off);
        assert_eq!(Factor::from_param(1), Factor::X2);
        assert_eq!(Factor::from_param(2), Factor::X4);
        assert_eq!(Factor::from_param(3), Factor::Off);
        assert_eq!(Factor::from_param(255), Factor::Off);
        assert_eq!(Factor::Off.latency_samples(), 0);
        assert_eq!(Factor::X2.latency_samples(), 32);
        assert_eq!(Factor::X4.latency_samples(), 40);

        assert_eq!(resolve_factor(0, 44_100.0), Factor::Off);
        assert_eq!(resolve_factor(1, 44_100.0), Factor::X2);
        assert_eq!(resolve_factor(2, 44_100.0), Factor::X4);
        assert_eq!(resolve_factor(2, 192_000.0), Factor::X4);
        assert_eq!(resolve_factor(2, 192_001.0), Factor::X2);
        assert_eq!(resolve_factor(1, 384_000.0), Factor::X2);
        assert_eq!(resolve_factor(2, 384_000.0), Factor::X2);
        assert_eq!(resolve_factor(1, 384_001.0), Factor::Off);
        assert_eq!(resolve_factor(2, f32::NAN), Factor::X4);
        assert_eq!(latency_for_param(2, 192_000.0), 40);
        assert_eq!(latency_for_param(2, 384_000.0), 32);
        assert_eq!(max_supported_factor(192_000.0), 4);
        assert_eq!(max_supported_factor(384_000.0), 2);
        assert_eq!(max_supported_factor(768_000.0), 1);
        assert_eq!(max_internal_rate(48_000.0), 192_000.0);
    }

    #[test]
    fn halfband_design_is_symmetric_unity_dc_and_zero_even_taps() {
        let a: HalfbandDesign<STAGE_A_PAIRS> = HalfbandDesign::kaiser(80.0);
        let b: HalfbandDesign<STAGE_B_PAIRS> = HalfbandDesign::kaiser(80.0);
        assert!((a.dc_gain() - 1.0).abs() < 1e-6, "A dc {}", a.dc_gain());
        assert!((b.dc_gain() - 1.0).abs() < 1e-6, "B dc {}", b.dc_gain());
        // Symmetry h[k] == h[N-1-k] is built in by storing only the first half
        // of the odd taps; check the values are finite and non-trivial.
        for design in [&a.odd[..], &b.odd[..]] {
            assert!(design.iter().all(|c| c.is_finite()));
            assert!(design.iter().any(|&c| c.abs() > 1e-6));
        }
    }

    #[test]
    fn halfband_stage_impulse_latency_matches_constant() {
        let design: HalfbandDesign<STAGE_A_PAIRS> = HalfbandDesign::kaiser(80.0);
        let mut up = HalfbandUp::<STAGE_A_PAIRS, 32>::new();
        let mut down = HalfbandDown::<STAGE_A_PAIRS, 32>::new();
        let mut high = Vec::new();
        for n in 0..64 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let (e, o) = up.process(&design, x);
            high.push(e);
            high.push(o);
        }
        let mut out = Vec::new();
        for pair in high.as_chunks::<2>().0 {
            out.push(down.process(&design, pair[0], pair[1]));
        }
        let peak = out
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
            .map(|(i, _)| i)
            .unwrap();
        // Each stage contributes (N-1)/2 = PAIRS host samples each way.
        assert_eq!(peak, 32, "out={out:?}");
    }

    #[test]
    fn oversampler_impulse_peak_is_reported_latency() {
        for (factor, latency) in [(Factor::Off, 0), (Factor::X2, 32), (Factor::X4, 40)] {
            let mut over = Oversampler::new();
            over.set_factor(factor);
            let mut out = Vec::new();
            for n in 0..96 {
                let input = if n == 0 { 1.0 } else { 0.0 };
                let mut stage = [0.0_f32; 4];
                let count = over.upsample(0, input, &mut stage);
                let internal: Vec<f32> = stage[..count].to_vec();
                let _ = internal;
                // Direct chain simulation for a single channel at Off has no stage.
                if factor == Factor::Off {
                    out.push(stage[0]);
                } else {
                    let mut buf = [0.0_f32; 4];
                    buf[..count].copy_from_slice(&stage[..count]);
                    out.push(over.downsample(0, &buf));
                }
            }
            let peak = out
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
                .map(|(i, _)| i)
                .unwrap() as u32;
            assert_eq!(peak, latency, "factor {factor:?}");
        }
    }

    #[test]
    fn oversampler_passband_tone_survives_with_expected_delay() {
        let sr = 44_100.0_f32;
        let freq = 1_000.0_f64;
        for (factor, latency) in [(Factor::X2, 32usize), (Factor::X4, 40)] {
            let mut over = Oversampler::new();
            over.set_factor(factor);
            let total = 4096;
            let mut input = Vec::with_capacity(total);
            for n in 0..total {
                let phase = std::f64::consts::TAU * freq * n as f64 / f64::from(sr);
                input.push((0.5 * phase.sin()) as f32);
            }
            // Feed the whole stream through up then down, matching the chain.
            let mut over = Oversampler::new();
            over.set_factor(factor);
            let mut high = Vec::new();
            for &sample in &input {
                let mut stage = [0.0_f32; 4];
                let count = over.upsample(0, sample, &mut stage);
                high.extend_from_slice(&stage[..count]);
            }
            let mut out = Vec::new();
            if factor == Factor::X2 {
                for pair in high.as_chunks::<2>().0 {
                    out.push(over.downsample(0, &[pair[0], pair[1], 0.0, 0.0]));
                }
            } else {
                for quad in high.as_chunks::<4>().0 {
                    out.push(over.downsample(0, quad));
                }
            }
            assert_eq!(out.len(), input.len());
            let mut worst = 0.0_f32;
            for n in 1024..2048 {
                let expected = input[n - latency];
                worst = worst.max((out[n] - expected).abs());
            }
            assert!(worst < 0.01, "factor {factor:?} passband error {worst}");
        }
    }
}
