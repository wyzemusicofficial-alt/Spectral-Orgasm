---
title: Audio Signal Flow
role: architecture
verification: verified
verified_on: 2026-12-22
sources: [src/lib.rs, src/params.rs, src/dsp/chain.rs, src/dsp/band.rs, src/dsp/crossover.rs, src/dsp/transientshaper.rs, src/dsp/combfilter.rs, src/dsp/oversample.rs]
---

# Audio Signal Flow

The complete per-sample processing path, transcribed from source (2026-12-22).
Entry point: `SpectralOrgasm::process()` in `src/lib.rs`.

## Block level (once per `process()` call)

1. **Block snapshot** (`snapshot::read` in `src/snapshot.rs`) - all 57 params are read (atomics via `FloatParam::value()` /
   `BoolParam::value()` / `IntParam::value()`) and converted into one `ProcessingValues`
   **`Copy` struct**: dB values → linear gains (`10^(dB/20)`), percentages → 0..1, and
   each band's Attack, Sustain, linear gain, four envelope multipliers and comb settings are
   grouped into one `BandValues` (`src/dsp/band.rs`) in `bands: [BandValues; 3]`. Top-level
   fields cover `input_gain`, `output_gain`, `mix`, crossover frequencies, envelope base
   times and global scales/curve (`env_time_scale`, `env_slow_scale`, `env_curve`), stereo
   detection (`stereo_mode: u8` = `stereo_mode.value().clamp(0, 2) as u8`;
   `stereo_link` = `stereo_link.value() / 100.0`, 0.0..=1.0), oversampling
   (`oversample: u8` = `oversample.value().clamp(0, 2) as u8`), mode
   flags, `solo`/`bypass` and `clip: ClipParams`. The gain minimum maps to exact `0.0`
   (true mute); `ClipParams::from_db` computes `t`/`k`/`c` once per block, `lo = min(t/k, c)`,
   `hard = min(t, c)` and whether the soft branch is active ([[Parameter Architecture]]).
   No allocation.
2. **`processor.prepare_block(&vals)`** — resolves `oversample` against the host rate and,
   if the factor changed, reconfigures all rate-dependent blocks at `fs × factor` and clears
   state (allocation-free); then pushes fresh coefficients to DSP blocks:
   - crossover `set_frequencies(low_freq, high_freq)` on both channels (recomputes biquad
     coefficients, including the low-band high-split all-pass for D5, only if a frequency
     moved > 0.1 Hz),
   - `ChannelProcessor::apply_block` loops the 3 `BandState`s on each channel:
     `env_times` combines base times, per-band multipliers and the global scales with the
     scales appended last (same f32 order, so `1.0 / 1.0` stays bit-identical); then
     `set_curve(env_curve)` forwards the follower shape and comb delay/feedback/mix is set
     on all 6 combs **always** (so toggling Web on is instant),
   - `LinkedDetector::apply_block` runs **always** (cheap block-rate coefficient updates:
     mid crossover frequencies + the 6 mid follower times/curve); its per-sample `process`
     is only called in linked mode,
   - gain-ramp targets (10 ms linear, snap on activation/reset), and audition routing
     targets plus ramp increment on both channels.
3. **Per-sample loop** — `buffer.iter_samples()`; stereo frames take the
   `process_stereo_sample(l, r, &vals)` path (which dispatches on `stereo_mode`, see
   [[#Stereo detection modes (Phase 9, ADR-0015)]]), mono frames `process_mono_sample`.
4. **Analysis tap** — each processed output sample (mono mix `(l+r)/2` for stereo) is
   pushed into the `rtrb` producer; if the 8192-slot ring is full the push result is
   **discarded** (`let _ = push`) — the audio thread never blocks (see
   [[Threading and Real-Time Safety]]).

## Channel path (`ChannelProcessor::process` → `(wet, reference)`)

```
input sample
   │
   ├─ × input_gain ramp (10 ms linear; exact 0 at minimum) ──► sanitize finite before DC ──► dry (reference path below)
   │        │
   │   [DC Blocker, if enabled]  y0 = x0 − x1 + coeff·y1   (coeff = 1 − 2π·20/sr)
   │   (denormal flush: |y| < 1e-20 → 0; state x1,y1 kept per channel)
   │        │
   │        ▼  (dc-blocked signal continues into the splitter)
   ├─ ThreeBandCrossover: LR4 low split @ low_freq; low band carries a 2nd-order all-pass
   │   at high_freq (D5) so the neutral sum is flat
   │        ├─► low  ─► BandState[LOW].trans  ─► × band.gain ─► .comb (if WEB) ─┐
   │        └─► rest ─► LR4 high split @ high_freq                              │
   │                 ├─► mid   ─► BandState[MID].trans  ─► × band.gain ─► .comb ┤
   │                 └─► high  ─► BandState[HIGH].trans ─► × band.gain ─► .comb ┤
   │                                                                           │
   └────────────────────────────────────────── wet = band[0] + band[1] + band[2] ◄┘
```

Notes (verified):
- **D1:** the input×gain value is checked/sanitized before the DC blocker; non-finite
  filter states are reset and bands/envelopes return to their zero-control trajectory.
- **D6:** `input_gain` and `output_gain` share a 10 ms linear ramp (`GainRamp`), snap on
  activation/reset, and hold bit-identical when the target is unchanged.
- **Band ownership (Phase 4, 2026-12-20):** `src/dsp/band.rs` defines `BandValues`,
  `BandState` (one `TransientProcessor` + one `CombFilter` per band per channel) and the
  `BANDS`/`LOW`/`MID`/`HIGH` indices. `ChannelProcessor.bands` replaces the six flat
  trans/comb fields, and `process_with_input_gain` loops the bands for shaping, gain and
  comb processing. The per-band order of f32 multiplications is unchanged, so golden
  output is bit-identical.
- The DC blocker sits **before** the crossover, so it shapes *both* wet and reference; the
  GUI caption now says "DC blocker at input · safety clip at output".
- **D4:** the second value returned from `process()` is the **ordered post-D5 raw band
  sum** (`reference = low + mid + high`, before shaping/gain/Web/audition), not the old
  post-DC dry signal. `ChannelProcessor::process` computes it from the splitter's raw
  outputs; `reference` feeds both the Mix crossfade and Delta.
- Mono mode uses only the `left` `ChannelProcessor`; the right one is idle.
- **Web mode:** the fade target/position advances per sample in
  `process_with_input_gain`; a settled fade-out invalidates all 3 band combs once, and
  `update_sample_rate` resets the fade priming so activation snaps to the current target.
- **Audition routing** sits between each band's comb and the wet sum. Every band's
  shaper, gain and comb still run (state stays warm); the router selects raw vs. shaped
  content and applies a 15 ms per-sample gate. All-off takes the original band-sum path,
  so default output is bit-identical
  ([[ADR-0010 Per-Band Solo and Bypass Routing]]).

## Stereo detection modes (Phase 9, ADR-0015)

`SpectralProcessor::process_stereo_sample` reads `vals.stereo_mode` each sample; values
above 2 fall back to mode 0. Mode and link changes are block-quantised (no smoothers, no
crossfade between modes). `stereo_link` has no effect in modes 0 and 2. Full rationale:
[[ADR-0015 Stereo Detection Modes]].

- **Mode 0 — independent (default):** the original two-`ChannelProcessor` path is untouched
  and bit-identical: shared input-gain ramp step → left/right `process_with_input_gain` →
  shared output-gain ramp step → `finalize_sample` per channel.
- **Mode 1 — linked:** audio stays L/R. Each channel runs `preprocess_input` (input-gain
  ramp step, finite guard, optional DC blocker) to produce `left_dry` / `right_dry`; the
  detector input is `mid_dry = finite_or_zero(0.5 * (left_dry + right_dry))`.
  `LinkedDetector` (one extra `ThreeBandCrossover` + 6 `EnvelopeFollower`s, preallocated in
  `SpectralProcessor::new`) splits `mid_dry` and ticks fast/slow followers per band.
  Each channel then runs `process_preprocessed(..., Some(mid_envs), stereo_link)`:
  per band `TransientProcessor::process_linked` still ticks the channel's own followers and
  computes `env = (1 - link) * own + link * mid` (link clamped to 0..=1, non-finite → 0;
  explicit `link == 0.0` branch uses the own envelopes directly, bit-identical to mode 0)
  and passes the blended envelopes to the shared `apply_detected_gain`. Only detection is
  shared — crossovers, band audio, gain, combs, solo/bypass routing and the raw band
  reference remain per channel. At link 100 % both channels receive the same per-band gain
  (the image is held); audio amplitude is never collapsed to mid. Output-gain ramp advances
  once per frame, then `finalize_sample` per channel.
- **Mode 2 — mid/side:** encode `M = 0.5 * (L + R)`, `S = 0.5 * (L - R)` at the top of
  `process_stereo_sample`; M feeds `self.left`, S feeds `self.right` through the normal
  `process_with_input_gain`. Each returns `(wet, reference)` on its axis; **both** are
  decoded (`L = M + S`, `R = M - S`) before the per-channel `finalize_sample`, so Mix,
  Delta, output gain, non-finite guard, Safety Clip and the ±2.0 clamp all run on decoded
  L/R (the linear stages commute; decoding first keeps the clip/clamp meaningful). Note
  `web_mode` combs are per-channel state inside `ChannelProcessor`, so in mid/side the
  comb network shapes the M and S axes, not decoded L/R.
- **Mono:** `process_mono_sample` is unchanged and ignores `stereo_mode`/`stereo_link`
  (left processor only). In mid/side a mono host has `S == 0`, so it does not hear side
  processing.

## Oversampling (Phase 10, ADR-0016)

`ProcessingValues.oversample` is resolved per block: `0` Off, `1` 2x, `2` 4x (unknown → off).
The internal rate is `host_rate × factor`; 4x is allowed at ≤ 192 kHz host and 2x at ≤ 384 kHz
(768 kHz cap), with requests above the cap falling back to the next lower factor.

- **Off:** `process_stereo_sample` / `process_mono_sample` call the original internal path
  directly — bit-identical, zero latency, resampler state untouched.
- **2x / 4x:** host L/R (or mono input) → `Oversampler::upsample` (stage A 65-tap half-band;
  stage B 33-tap for 4x) → **the whole per-channel chain above at internal rate** (input gain
  ramp, DC blocker, crossover, shapers, comb network, stereo routing, Mix/Delta, output gain,
  non-finite guard, Safety Clip, ceiling) → `Oversampler::downsample` (the same FIR stages in
  reverse) → `finalize_oversampled` enforces the finite ±2.0 host ceiling. Mono uses resampler
  channel 0. Stereo modes 0/1/2 (including linked detection and mid/side encode/decode) run on
  the internal samples. Gain ramps, Web/routing fades and DC coefficient use internal-rate
  steps so wall-clock timing is preserved.
- **Latency:** 32 host samples at 2x, 40 at 4x (linear-phase FIR group delay, 16 or 20 per
  direction + stage B). `src/lib.rs` calls `ProcessContext::set_latency_samples` only when the
  value changes; the off path reports 0. A factor change requests a host restart (CLAP/VST3).
- **Internal ceiling:** `finalize_sample_at` takes the ceiling as a parameter: the off path
  uses **2.0**, the oversampled internal loop uses **1.8** to leave room for the decimation
  filter's ~9 % Gibbs overshoot on hard-limited waveforms; the host ±2.0 clamp still bounds
  hostile inputs after decimation (see [[ADR-0016 Oversampling and Latency Reporting]]).

## Output stage (shared `finalize_sample_at`)

```
out = if delta: wet − reference
      else:     reference × (1 − mix) + wet × mix                        (linear crossfade)
out ×= output_gain ramp (10 ms linear; exact 0 at minimum)
non-finite out → 0
if safety_clip:
    if soft (clip_soft && knee > 0 dB && ceiling > lo):
        a = |out|
        if a <= lo: out unchanged                                    (bit-exact, keeps −0.0)
        else:       m = lo + (c − lo) × (a − lo) / ((a − lo) + (c − lo))
                    out = copysign(m, out)                            (monotonic → c, C1 at lo)
    else: out = clamp(out, −hard, +hard)                              (hard = min(t, c))
out = clamp(out, −ceiling, +ceiling) ← host ceiling 2.0 (off/default); internal oversampled loop 1.8, then host 2.0 after decimation
```

`finalize_sample_at(wet, dry, vals, output_gain, ceiling)` in `src/dsp/chain.rs` implements
this one rule for both paths (the test helper `finalize_sample` wraps it at 2.0).
`process_stereo_sample` advances the shared output-gain ramp **once per frame** and calls the
helper for L and R; `process_mono_sample` advances its own ramp step and calls it once. Order
matters: the non-finite guard runs before Safety Clip, safety clip is applied **after** output
gain, and the ceiling clamp is the last operation on every sample. Safety Clip calls the
private `#[inline]` `safety_clip_sample`: hard branch is the original `clamp(-1, 1)` at
defaults; knee 0 or `ceiling <= lo` falls back to it bit-exactly; the soft branch is memoryless
(no per-sample `powf`/logs/tables, allocation-free). The oversampled path's host-rate
`finalize_oversampled` replaces non-finite values and clamps to ±2.0 after decimation.
See [[ADR-0013 Soft Clip Limiter Stage]] and [[ADR-0016 Oversampling and Latency Reporting]].
Envelope follower coefficients/times come from `env_times` and the follower curve from
`env_curve` ([[ADR-0014 Global Envelope Shaping]]).
Because the Mix/Delta reference is the same ordered band sum
as the wet path ([[ADR-0011 Phase 0 DSP Correctness Hardening]]), Mix 50% matches wet
within 0.001 dB and neutral Delta cancels; Mix 0% is the crossover all-pass (flat
magnitude, shifted phase), not bit-exact bypass.

## Transient stage internals (`TransientProcessor::process`)

Verified algorithm (source: `src/dsp/transientshaper.rs`). `process` and the linked-mode
variant `process_linked` (Phase 9) share `apply_detected_gain` for steps 3-6, so linked
detection cannot drift from the independent gain law; `process_linked` differs only in
steps 2-3: it blends the own fast/slow envelopes with the supplied mid envelopes using
`(1 - link) * own + link * mid`, with an explicit `link == 0.0` branch that is bit-identical
to `process`.

1. If `|input| < 1e-10` (silence): tick both envelopes with 0.0 and pass the input
   through **unshaped** — keeps envelopes decaying so the first hit after silence is caught.
2. Otherwise compute `fast_env` and `slow_env` (independent one-pole followers). Each
   follower's pole coefficient is precomputed once per block: at `env_curve == 0.0` it is
   the raw exponential coefficient (bit-identical default), while `env_curve > 0` blends
   it toward the linear-slew limit `1 − 1/N`, so `process` stays a branch-free one-pole
   update (the silence path, `0..10` clamp and finite guards are unchanged).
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

**D2 Web toggle:** when Web is switched on/off, the chain crossfades over 10 ms instead
of jumping, and once the off-fade settles it invalidates every comb delay line with
`CombFilter::invalidate_history()` (O(1) `valid_len = 0`, ADR-0012) so stale echoes cannot
replay on the next enable. Activation and reset snap with no fade and invalidate history.

Comb delay lines are per-instance `Vec<f32>` buffers of `ceil(0.05 × max_supported_rate) + 1`
samples, reserved in `SpectralProcessor::new()` / `update_sample_rate()` for
`max_internal_rate(host_rate)` (up to 4× host, 768 kHz cap) — 8,821 samples per comb at
44.1 kHz/4×, 38,401 at 192 kHz/4× — with a fallible reserve in `activate()`. `CombFilter` itself
uses its buffer length as the delay clamp; `reset()`/`invalidate_history()` stay O(1). See
[[ADR-0008 Interpolated Smoothed Comb Delay]], [[ADR-0012 O(1) Comb History Invalidation]]
and [[Web Mode Comb Filter]].

## Sample-rate handling

- `activate()` → `update_sample_rate(sr)` reserves comb capacity for the maximum supported
  internal rate at `sr` (fallible; `activate` returns `false` on failure) and recomputes:
  DC coefficient, both crossovers (including the low-band high-split all-pass), all 6
  transient followers and all 6 comb delay lengths through `BandState::update_sample_rate`
  (comb preserves delay **time** in ms), the `LinkedDetector` (its extra crossover + 6 mid
  followers), the audition-routing ramp increment and (re)configures the internal factor
  path. Gain ramps snap to targets on activation. `prepare_block` reconfigures the same
  blocks at `fs × factor` when `oversample` changes (allocation-free). The safety-clip stage
  is memoryless and has no sample-rate state.
- `reset()` zeroes crossover/envelope/comb/DC state on both channels (via
  `ChannelProcessor::reset` → `BandState::reset`), resets the `LinkedDetector` and
  `Oversampler` state, snaps gain ramps to their targets, and returns routing gates to
  neutral; the active factor/rates are kept.

## Analyze-only path (GUI thread, not in the audio path)

Output samples → `rtrb` → `SpectrumAnalyzer::process_fft()` (drain, Hann window,
`realfft` forward 2048, magnitudes → dB bins clamped −80..+12) → drawn by
[[Analyzer Interaction]]. The audio thread never touches FFT or rendering.

## Related

[[Parameter Architecture]] (what feeds `ProcessingValues`) ·
[[DC Blocker and Safety Clip]] · [[ADR-0013 Soft Clip Limiter Stage]] ·
[[ADR-0014 Global Envelope Shaping]] · [[ADR-0015 Stereo Detection Modes]] ·
[[ADR-0016 Oversampling and Latency Reporting]] ·
[[Three-Band Crossover]] · [[Threading and Real-Time Safety]]
