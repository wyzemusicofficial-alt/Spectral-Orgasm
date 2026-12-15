---
title: Audio Signal Flow
role: architecture
verification: verified
verified_on: 2026-12-15
sources: [src/lib.rs, src/dsp/chain.rs, src/dsp/crossover.rs, src/dsp/transientshaper.rs, src/dsp/combfilter.rs]
---

# Audio Signal Flow

The complete per-sample processing path, transcribed from source (2026-12-15).
Entry point: `SpectralOrgasm::process()` in `src/lib.rs`.

## Block level (once per `process()` call)

1. **Parameter snapshot** - all 47 params are read (atomics via `FloatParam::value()` /
   `BoolParam::value()`) and converted into one `ProcessingValues` **`Copy` struct**:
   dB values → linear gains (`10^(dB/20)`), percentages → 0..1, comb settings into
   `CombParams { delay_ms, feedback, mix }`. No allocation.
2. **`processor.prepare_block(&vals)`** — pushes fresh coefficients to DSP blocks:
   - crossover `set_frequencies(low_freq, high_freq)` on both channels (recomputes biquad
     coeffs only if the frequency moved > 0.1 Hz),
   - per-band envelope times = `env_attack_ms × fast_attack_mult` etc. (recompute only if
     time changed > 0.001 ms),
   - comb delay/feedback/mix on all 6 combs **always** (so toggling Web on is instant -
     code comment in `chain.rs`),
   - audition routing targets and the per-sample ramp increment on both channels.
3. **Per-sample loop** — `buffer.iter_samples()`; stereo frames take the
   `process_stereo_sample(l, r, &vals)` path, mono frames `process_mono_sample`.
4. **Analysis tap** — each processed output sample (mono mix `(l+r)/2` for stereo) is
   pushed into the `rtrb` producer; if the 8192-slot ring is full the push result is
   **discarded** (`let _ = push`) — the audio thread never blocks (see
   [[Threading and Real-Time Safety]]).

## Channel path (`ChannelProcessor::process` → `(wet, dry)`)

```
input sample
   │
   ├─ × input_gain ────────────────────────────► dry  (= post-gain, pre-split)
   │        │
   │   [DC Blocker, if enabled]  y0 = x0 − x1 + coeff·y1   (coeff = 1 − 2π·20/sr)
   │   (denormal flush: |y| < 1e-20 → 0; state x1,y1 kept per channel)
   │        │
   │        ▼  (dc-blocked signal continues into the splitter)
   ├─ ThreeBandCrossover: LR4 low split @ low_freq
   │        ├─► low  ─► TransientProcessor(low) ─► × low_gain ─► comb_low (if WEB) ─┐
   │        └─► rest ─► LR4 high split @ high_freq                                   │
   │                 ├─► mid   ─► TransientProcessor(mid) ─► × mid_gain ─► comb_mid ─┤
   │                 └─► high  ─► TransientProcessor(high)─► × high_gain─► comb_high ┤
   │                                                                                │
   └──────────────────────────────────────────── wet = low' + mid' + high' ◄─────────┘
```

Notes (verified):
- The DC blocker sits **before** the crossover, so it shapes *both* wet and dry; the GUI
  caption now says "DC blocker at input · safety clip at output".
- `dry` returned from `process()` is the **post-input-gain, pre-split** signal (post-DC
  if the blocker is on).
- Mono mode uses only the `left` `ChannelProcessor`; the right one is idle.
- **Audition routing** sits between each band's comb and the wet sum. Every band's
  shaper, gain and comb still run (state stays warm); the router selects raw vs. shaped
  content and applies a 15 ms per-sample gate. All-off takes the original
  `p_low + p_mid + p_high` path, so default output is bit-identical
  ([[ADR-0010 Per-Band Solo and Bypass Routing]]).

## Output stage (`process_stereo_sample` / `process_mono_sample`)

```
if delta:   out = wet − dry
else:       out = dry × (1 − mix) + wet × mix          (linear crossfade)
out ×= output_gain
if safety_clip: out = clamp(out, −1, +1)
out = clamp(out, −2, +2)          ← always-on final ceiling
```

Order matters: safety clip is applied **after** output gain; the ±2.0 clamp is the last
operation on every sample.

## Transient stage internals (`TransientProcessor::process`)

Verified algorithm (source: `src/dsp/transientshaper.rs`):

1. If `|input| < 1e-10` (silence): tick both envelopes with 0.0 and pass the input
   through **unshaped** — keeps envelopes decaying so the first hit after silence is caught.
2. Otherwise compute `fast_env` and `slow_env` (independent one-pole followers).
3. `diff = max(fast − slow, 0)`; `transient_ratio = diff / max(fast, 1e-6)` clamped 0..1;
   `sustain_ratio = 1 − transient_ratio`.
4. `attack_gain = 10^(attack_dB/20)`, `sustain_gain = 10^(sustain_dB/20)`.
5. `gain = (1 + (attack_gain−1)·transient_ratio) × (1 + (sustain_gain−1)·sustain_ratio)`
   clamped to 0.06..16.0 (≈ −24..+24 dB combined).
6. `out = input × gain`, with a finite-check fallback to 0 and a ±10 safety clamp.

So **Attack** only affects the transient portion and **Sustain** only the sustained
portion of each band's envelope — see [[Transient Shaper]] and [[Envelope Follower]].

## Comb stage (`CombFilter::process`, only when `web_mode`)

```
delay      = delay + (delay_target − delay) × coeff      (20 ms one-pole glide)
i = floor(delay);  f = delay − i
delayed    = buffer[write_pos − i] + f × (buffer[write_pos − i − 1] − buffer[write_pos − i])
out        = clamp(input + delayed × feedback, −10, 10)   (non-finite → 0)
buffer[write_pos] = out;  write_pos = (write_pos + 1) mod 19201
return input × (1 − mix) + out × mix
```

Fixed-capacity buffer (19 201 samples ≙ 50 ms at 384 kHz) allocated **once at
construction** — see [[Web Mode Comb Filter]] and
[[ADR-0008 Interpolated Smoothed Comb Delay]].

## Sample-rate handling

- `activate()` → `update_sample_rate(sr)` recomputes: DC coefficient, both crossovers,
  all 6 transient followers, all 6 comb delay lengths (comb preserves delay **time** in ms),
  and the audition-routing ramp increment.
- `reset()` zeroes crossover/envelope/comb/DC state on both channels and returns the
  audition gates to neutral.

## Analyze-only path (GUI thread, not in the audio path)

Output samples → `rtrb` → `SpectrumAnalyzer::process_fft()` (drain, Hann window,
`realfft` forward 2048, magnitudes → dB bins clamped −80..+12) → drawn by
[[Analyzer Interaction]]. The audio thread never touches FFT or rendering.

## Related

[[Parameter Architecture]] (what feeds `ProcessingValues`) ·
[[DC Blocker and Safety Clip]] · [[Three-Band Crossover]] · [[Threading and Real-Time Safety]]
