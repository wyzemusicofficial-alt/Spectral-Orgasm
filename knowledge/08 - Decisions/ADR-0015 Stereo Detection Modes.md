---
title: ADR-0015 Stereo Detection Modes
type: adr
status: accepted
date: 2026-12-22
supersedes: []
verification: verified
verified_on: 2026-12-22
sources: [src/params.rs, src/lib.rs, src/dsp/chain.rs, src/dsp/transientshaper.rs, src/presets/format.rs, src/gui/mod.rs, src/gui/widgets/toggles.rs, tests/dsp_stereo_modes.rs, tests/golden_dsp.rs, tests/rt_alloc.rs, tests/robustness.rs, benches/dsp_benchmarks.rs, docs/proposals/05-stereo-mid-side.md]
---

# ADR-0015: Stereo Detection Modes

## Context

Proposal 05 added independent, linked and mid/side stereo detection modes plus a
continuous link amount to the hardened plugin. Constraints: additive parameters only,
independent mode + 0 % link must be bit-identical (all existing golden hashes unchanged),
the DSP value contract stays plain data in `ProcessingValues`, the real-time `process()`
path stays allocation- and lock-free, and existing GUI controls must not move. Mono
processing must stay defined for a mono host (only the left processor exists there).

## Decision

- Add two host parameters (54 → **56 = 44 `FloatParam` + 11 `BoolParam` + 1 `IntParam`**):
  - `stereo_mode`: **`IntParam`** 0/1/2 (`IntRange::Linear { min: 0, max: 2 }`), default 0,
    value text `Independent` / `Linked` / `Mid/Side`, parser accepts those names
    case-insensitively plus `mid-side` / `mid_side` / `0` / `1` / `2`. `EnumParam` was
    available in nice-plug 0.3 but rejected because the editor uses a custom painted
    selector and presets/host text need a simple integer; `IntParam` avoids adding an
    enum-widget dependency and keeps JSON values plain integers. No smoother: read once
    per block.
  - `stereo_link`: `FloatParam` 0-100 %, linear, 2 dp, default 0.0, no smoother, read once
    per block and divided by 100 in the snapshot. Only read by DSP in linked mode.
- `ProcessingValues` gains `stereo_mode: u8` (0 independent, 1 linked, 2 mid/side; DSP
  clamps/falls back to 0 for unknown values) and `stereo_link: f32` (0.0..=1.0, clamped
  and non-finite-safe inside the linked path). `src/lib.rs` snapshots
  `stereo_mode.value().clamp(0, 2) as u8` and `stereo_link.value() / 100.0`.
- **Mode 0 (independent):** the original two-`ChannelProcessor` path is untouched and
  bit-identical. `LinkedDetector::apply_block` still runs in `prepare_block` (cheap
  block-rate coefficient updates) but its per-sample `process` is never called in mode 0.
- **Mode 1 (linked):** audio stays L/R; each channel preprocesses its own input (shared
  input-gain ramp step, finite guard, optional DC blocker). The detector input is
  `mid_dry = finite_or_zero(0.5 * (left_dry + right_dry))`. `LinkedDetector` owns one extra
  `ThreeBandCrossover` and six `EnvelopeFollower`s (fast + slow per band) preallocated in
  `SpectralProcessor::new()`, updated on sample-rate change, reset with the processor, and
  configured in `prepare_block` with the same frequencies, `env_times` (per-band
  multipliers + global scales) and `env_curve` as the channel processors. Per band,
  `TransientProcessor::process_linked` still ticks the channel's own followers and blends
  envelopes `env = (1 - link) * env_own + link * env_mid`; with an explicit `link == 0.0`
  branch it uses the own envelopes directly, so linked mode at 0 % is bit-identical to
  independent mode. At 100 % both channels receive the same per-band gain (the image is
  held); detected gains, band audio, combs and solo/bypass routing still run per channel.
  Audio amplitude is never collapsed to mid - only detection is shared.
- **Mode 2 (mid/side):** encode `M = 0.5 * (L + R)`, `S = 0.5 * (L - R)` at the top of
  `process_stereo_sample`; feed M to `self.left` and S to `self.right`. Each channel
  returns `(wet, reference)` on its axis; both are decoded (`L = M + S`, `R = M - S`)
  **before** `finalize_sample`, so Delta, Mix, output gain, non-finite guard, Safety Clip
  and the ±2.0 clamp all run on decoded L/R. This is a small deviation from the proposal
  sketch ("decode after mix/delta/output gain"): the linear stages commute, and decoding
  first guarantees the safety clip and clamp see decoded L/R. Note `web_mode` combs are
  per-channel DSP state, so in mid/side the comb network shapes the M and S axes (not
  decoded L/R); Delta/Mix remain decoded L/R.
- **Mono:** `process_mono_sample` is unchanged and ignores `stereo_mode`/`stereo_link`
  entirely (uses the left processor only). In `mid_side` a mono host has `S == 0`, so it
  does not hear side processing; this is documented in `MANUAL_TESTS.md` and the proposal
  notes.
- **Presets:** `ParamValue` gains `Int(i32)` ordered before `Float` (serde untagged) so
  whole-number JSON values decode as integers; `stereo_mode` is written as an integer and
  `stereo_link` as a float. `apply_int` restores `stereo_mode`; `apply_float` also accepts
  integer-coded floats for hand-edited/older JSON. `PRESET_VERSION` stays 1 and the 41-key
  v1 fixture restores Independent / 0.00 % via P1; P1 recall now emits 56 balanced
  gestures.
- **GUI:** a reusable `segmented` widget in `src/gui/widgets/toggles.rs` (click segment,
  focus ring, Arrow keys step, Home/End jump, arrow focus-lock filter, `enabled` flag).
  The Advanced body grows 64 → 90 px and gains row 3: `STEREO DETECTION` selector
  (`INDEPENDENT` / `LINKED` / `MID/SIDE`) and a `Link` slider on the right, dimmed and
  non-interactive unless mode is Linked. Rows 1-2 keep their existing positions.

## Consequences

- Defaults are bit-identical: all 1000 pre-Phase-9 golden hashes are unchanged; two new
  configs (`linked_100`, `mid_side`) add 80 cases (1080 total) in a separate commit.
- Real-time safety: no allocation, locks or heap growth added. `LinkedDetector` state is
  fixed-size in `SpectralProcessor`; `tests/rt_alloc.rs` adds a third test sweeping modes
  0/1/2 plus invalid 3 and link 0/0.25/0.5/0.75/1.0 with zero allocations.
- Linked mode adds one extra 3-band crossover split and six follower updates per stereo
  sample when active (link handling itself is block-rate coefficient setup + a few
  multiplies). Mid/side adds 4 add + 4 mul per frame. Measured cost vs. the default path
  is recorded in [[Benchmarks]] / `docs/bench_after.md`.
- `TransientProcessor::process` and `process_linked` share `apply_detected_gain` so
  linked detection cannot silently drift from the independent gain law.
- Mode/link changes are block-quantised (no declared smoothers); no new click-free
  crossfade was added between modes. Host automation of `stereo_mode` switches path per
  block; manual listening check is listed in `MANUAL_TESTS.md`.
- `stereo_link` has no effect in independent or mid/side modes (tested bit-for-bit).
- Robustness matrices run hostile inputs across all three modes; `tests/dsp_stereo_modes.rs`
  covers encode/decode within 1 ulp, linked gain equality at 100 %, linked 0 % bit-equality,
  mid-axis preservation, mono invariance, invalid fallback and inert link outside linked.

## Alternatives considered

- `EnumParam` for `stereo_mode` - rejected for now: no enum widget exists in the editor and
  `IntParam` keeps host/preset text and GUI selector wiring simple; DSP contract is `u8`
  either way, so switching later would not touch the DSP.
- Processing one mono sum in linked mode - rejected: would collapse stereo image; only
  detection/envelopes are shared.
- Running Web combs on decoded L/R in mid/side - rejected: combs are per-channel state
  inside `ChannelProcessor`; keeping them on the M/S axes preserves the documented
  "process the two axes" sound-design behaviour and avoids extra encode/decode state.
- Applying clip per M/S channel before decode - rejected: ±2.0 bounds would be meaningless
  for L/R; the finalizer runs on decoded L/R instead.

## Related

[[ADR Index]] · [[Audio Signal Flow]] · [[Parameter Architecture]] ·
[[Threading and Real-Time Safety]] · [[UI Overview]] · [[Preset System]] ·
`docs/proposals/05-stereo-mid-side.md`
