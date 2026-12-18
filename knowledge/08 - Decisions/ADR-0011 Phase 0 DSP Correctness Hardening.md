---
title: ADR-0011 Phase 0 DSP Correctness Hardening
type: adr
status: accepted
date: 2026-12-18
supersedes: []
verification: verified
verified_on: 2026-12-18
sources: [src/dsp/chain.rs, src/dsp/biquad.rs, src/dsp/crossover.rs, src/dsp/combfilter.rs, src/dsp/transientshaper.rs, src/params.rs, src/lib.rs, src/presets.rs, tests/dsp_correctness.rs, tests/golden/hashes.golden]
---

# ADR-0011: Phase 0 DSP Correctness Hardening

## Context

Phase 0 of the pre-release hardening effort (`PHASE0_DEEPSEEK_PROMPT_v2.md`)
audited the DSP chain before release and found six correctness defects that
were acceptable only while the plugin was unreleased:

1. Non-finite or overflowing input samples could poison the DC blocker,
   envelope followers, biquad and comb state, leaving silence or NaN until reset.
2. Web mode toggled instantly and reused stale comb history from the previous
   Web session, producing clicks and lingering echoes.
3. Preset recall only wrote keys present in the preset, leaving omitted
   parameters at whatever value the host/session happened to hold.
5. The neutral three-band crossover sum was not flat: the low band was missing
   the high-split all-pass phase compensation, causing up to -3.56 dB error
   around the split on correlated tones.
4. `mix` and `delta` compared the wet path against the post-DC dry signal
   instead of the crossover sum, so intermediate Mix values comb-filtered
   (-29.98 dB at 195 Hz, -92.63 dB at 4182 Hz) and neutral Delta did not cancel.
6. The bottom of `input_gain` / `output_gain` (-24 dB) was still audible, and
   abrupt gain changes stepped discontinuously.

Constraints: the real-time `process()` path stays allocation- and lock-free,
parameter IDs/ranges/defaults and preset v1 stay compatible unless explicitly
decided, and the GUI layout does not move.

The owner chose during the session:

- **SOUND = A**: fix the DSP by default even though renders change; regenerate
  golden hashes only where explained, in one dedicated commit, with this ADR.
- **PRESET = P1**: restore every declared default first, then overlay the keys
  present in the preset.
- **GAIN = M**: keep the existing `-24..+24 dB` range; the exact minimum means
  true mute (`-inf` readout), with a 10 ms linear ramp and no new parameters.
- Web switching W1: fade with no veto.

## Decision

- **D1 invalid/overflow recovery.** Sanitize `input * input_gain` before the DC
  blocker, reset non-finite DC/band state, and guard the envelope/transient/
  biquad/comb filters and approach step so a single bad sample is contained and
  the chain recovers to its zero-control trajectory.
- **D2 Web fade and clean buffers.** Crossfade Web mode with a 10 ms fade, and
  clear every comb buffer once with `CombFilter::clear_buffer()` when the
  fade-out settles. No fade is applied on activation/reset.
- **D3 deterministic preset recall (P1).** `Preset::apply` emits one balanced
  begin/set/end gesture for all 47 parameters: declared factory default when a
  key is absent or type-mismatched, preset value when present. Preset v1 keys
  and the 41-key fixture stay unchanged.
- **D5 flat three-band sum (SOUND A).** Add `BiquadCoeffs::allpass` and apply a
  second-order all-pass at the high split frequency to the low band, refreshed
  and reset by the same crossover-update rule. The low+mid+high sum becomes
  flat (within f32 coefficient precision) across the split, including the
  worst low-split/20 Hz corners (48 kHz worst -0.075 dB; 44.1 kHz -0.071 dB;
  96 kHz f32 low-split corner -0.370 dB logged separately).
- **D4 phase-matched Mix and Delta (SOUND A).** `ChannelProcessor::process`
  returns the ordered raw band sum `low + mid + high` (post-D5) as the Mix/Delta
  reference instead of the post-DC dry signal. Mix 50% matches wet within
  0.001 dB on all tested tones; neutral Delta cancels exactly; Mix 0% is the
  crossover all-pass (flat magnitude, shifted phase), not bit-exact bypass.
  Bypass routing remains raw unity crossover bands.
- **D6 true mute at gain minimum and 10 ms ramp (GAIN M).**
  `GAIN_MIN_DB`/`GAIN_MAX_DB` are shared constants; only `input_gain` and
  `output_gain` use `gain_db_param`, whose minimum formats as `-inf` and whose
  parser accepts `-inf`, `-infinity`, `mute`, `off` (case-insensitive). The
  plugin maps the exact minimum to linear `0.0` before calling the processor.
  `SpectralProcessor` owns a shared per-gain `GainRamp`: `ceil(0.01 * sr)`
  linear samples to the exact target, snap on activation/reset, and bit-exact
  passthrough when the target is unchanged. Input and output ramps share the
  same step logic in mono and stereo.
- **Golden hashes.** All 704 non-silence cases changed because D5/D4 change
  every active render; all 176 silence cases stayed byte-identical. The
  reference file was regenerated in its own commit.
- **Tests.** Added T1–T9 coverage in `tests/dsp_correctness.rs`, `src/presets.rs`
  and `tests/rt_alloc.rs`, corrected-path benches in `benches/dsp_benchmarks.rs`,
  and an ignored release `full_sweep` test.

## Consequences

- ✅ Three-band sum is flat, Mix/Delta are phase-consistent, and gain minimum
  gives true silence with click-free changes.
- ✅ Bad/overflow samples, Web toggles and partial presets recover
  deterministically; RT allocation tests remain at zero allocations (also over
  mute ramps, invalid samples, rapid Web reversals and split compensation).
- ✅ Parameter IDs, ranges, count (47), preset v1 fixture and GUI layout are
  unchanged; only the gain minimum readout/parser semantics and DSP output
  differ.
- ⚠️ Existing renders/projects change under SOUND A, and the golden reference
  file is different (704 hashes). Mix 0% is no longer bit-exact bypass; it is
  the Neve-style LR4 all-pass sum. Input mute leaves a ~67 ms crossover
  ring-down before exact zeros; output mute reaches exact zero right after the
  ramp. Low-split changes at 20 Hz can show ~0.37 dB error at 96 kHz from f32
  low-split LR4 coefficient quantization.
- ℹ️ Abrupt automation remains unsmoothed except where the processor already
  ramps (routing, Web fade, gain). T7 measures legacy ceilings; the neutral Mix
  and gain jumps are small, while abrupt low-split changes ring through the
  compensated all-pass between block boundaries.
- ℹ️ Golden regen of any future DSP change is still a deliberate,
  separately-reviewed act; never regenerate `tests/fixtures/clean-v1.json`.

## Alternatives considered

- **SOUND = B (keep legacy sound)** — rejected by owner: plugin is unreleased
  and the flat sum / phase-matched Mix fixes are worth the render change.
- **Fix D5 by moving the crossover topology or adding a fourth band** —
  rejected: an all-pass on the low band is the minimal LR4 phase-compensation
  fix and preserves the three-band signal flow and controls.
- **GAIN = R (relabel range) or X (extra mute switch)** — rejected by owner:
  GAIN M preserves all 41+6 parameter IDs/ranges, avoids new GUI controls, and
  makes the existing minimum the natural true-mute point.
- **Smooth all automation** — rejected for Phase 0: out of scope; measured
  ceilings and the existing routing/Web/gain ramps cover the defects without
  changing every control's automation response.

## Related

[[ADR Index]] · [[Audio Signal Flow]] · [[Parameter Architecture]] ·
[[Preset System]] · [[Threading and Real-Time Safety]] ·
`docs/hardening/HANDOFF_PHASE0.md`
