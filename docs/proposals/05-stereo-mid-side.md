# Proposal 05 — Stereo detection modes and mid/side

**Status: implemented 2026-12-22 (see §9 Implementation notes; ADR-0015).** Additive parameters
only; no existing ID, range, default or control position changes. Today the two channels are
processed by two completely independent
`ChannelProcessor`s and the envelope followers never see each other
(`src/dsp/chain.rs:171-188`, `src/dsp/chain.rs:298-313`). This proposal adds three detection modes -
*independent* (current), *linked* and *mid/side* - plus a continuous link amount, all defaulting to
today's behaviour. The line references below are historical (written against the 41-param tree).

## 1. Problem

Every band's transient detector runs on one channel only ("are envelopes shared or per-channel?" —
per-channel: `src/dsp/chain.rs:304-305` calls two separate processors). A transient on the left
therefore ducks/boosts only the left band, which can pull a centred source toward the transient side.
For mastering you usually want the image held (linked detection); for sound design you sometimes want
the shaper to act on M and S as separate objects (mid/side). Neither is reachable today without an
external M/S encode/decode pair.

## 2. Current behaviour (verified)

- `SpectralProcessor` owns `left` and `right` `ChannelProcessor`s (`src/dsp/chain.rs:171-176`),
  each with its own crossover, three `TransientProcessor`s and three combs (`:64-76`).
- `process_stereo_sample` runs both channels and only then applies `delta`, `mix`, output gain,
  NaN guard and clip (`src/dsp/chain.rs:298-332`).
- `process_mono_sample` runs the **left** processor only (`src/dsp/chain.rs:334-341`); the host
  offers a mono configuration at `src/lib.rs:95-96`.
- Detection is per band: `EnvelopeFollower::process` takes `input.abs()` (`src/dsp/transientshaper.rs:56-69`),
  so no gain is shared across channels.

## 3. Proposed additive parameters (proposal)

| Field | `#[id]` | Type | Options / range | Default | Why default preserves sound |
|---|---|---|---|---|---|
| `stereo_mode` | `stereo_mode` | enum-style, 3 variants | `independent` / `linked` / `mid_side` (0/1/2) | `independent` (0) | Code path for 0 is today's two-processor path, untouched |
| `stereo_link` | `stereo_link` | `FloatParam` (%) | 0–100, `Linear`, 2 dp | `0.0` | Only read when `stereo_mode == linked`; 0 % = each channel's own detector |

`nice-plug` 0.3 exports `EnumParam` (`vendor/nice-plug-0.3.0/src/prelude.rs:33`; constructor
`nice-plug-core-0.3.0/src/params/enums.rs:342`), but the GUI currently has no enum widget. If the
enum widget is not wired up, implement `stereo_mode` as `IntParam` (also exported,
`prelude.rs:37`) with the same 0/1/2 values — the DSP is identical. This choice is deliberately left
open rather than assumed.

## 4. DSP sketch (proposal)

Encode once per sample, before any band work:

```text
M = 0.5 * (L + R)          S = 0.5 * (L - R)
decode: L' = M' + S'       R' = M' - S'
```

- **independent** (default): exactly `process_stereo_sample` today.
- **mid_side**: feed `M` to `self.left` and `S` to `self.right`, then decode the mixed/clipped
  results instead of assigning them back to L/R. No new DSP state; the two existing processors are
  reused. Note this is *processing axes*, not detector linking — S is shaped as its own signal.
- **linked**: keep L and R as the audio inputs, but share detection. Per sample, form the mid signal,
  split it with one extra `ThreeBandCrossover`, and run one `EnvelopeFollower` per band on it. The
  per-band gain is computed from
  `env = (1 - link) * env_own + link * env_mid`, then applied to that band in both channels. At
  `link == 0.0` the blend is `env_own`, so the gain equals today's. This needs the shaper refactored
  so the follower value can be supplied externally (`TransientProcessor` currently owns its two
  followers, `src/dsp/transientshaper.rs:77-87`); that refactor is the main cost of this proposal.
- Order: encode/detector split before crossover; decode after `mix`/`delta` and output gain, before
  the final `clamp` (`src/dsp/chain.rs:307-331`). DC blocking and input gain stay inside the channel
  processors and commute with the linear encode.
- Mono: unchanged (`process_mono_sample` uses left). In `mid_side` mode a mono host has
  `S == 0`, so decoding reduces to the M path; document that mono monitoring does not hear the
  S processing.

## 5. Real-time safety and CPU

- No allocation: encode/decode is scalar arithmetic; the linked detector reuses preallocated
  crossover and follower state in `activate()`/`new()`.
- Extra per-sample cost: mid/side is 4 add + 4 mul; linked adds one 3-band split plus three follower
  updates (~+30–40 % of detection cost; an **estimate**, to be measured with the existing
  `full_process_stereo_sample` bench, `docs/bench_baseline.md:39`).
- No locks, I/O or panics; NaN guard already runs after decode (`src/dsp/chain.rs:319-323`).
  Denormals are covered by the FTZ feature enabled in Phase 3.5.

## 6. Preset compatibility

Old presets omit both keys, so `Preset::apply` leaves them at defaults (`src/presets.rs:129-148`);
`independent` + `link 0` is the current code path, so output is bit-identical and every golden hash
must stay unchanged. `tests/fixtures/clean-v1.json` still loads with 41 keys. New keys are added to
`Preset::from_params`/`apply` so newly saved presets carry them. Host-state restoration of IDs absent
from old state is the same unverified assumption as proposal 01.

## 7. Test plan

1. **Default goldens**: `cargo test --test golden_dsp` unchanged (mode 0, link 0).
2. **Encode/decode**: unit test that `decode(encode(l, r)) == (l, r)` within 1 ulp for random pairs.
3. **Linked image**: a left-only transient at `link = 100` produces an identical gain on both
   channels per band (compare processed L/R with a centred-reference run); at `link = 0` it matches
   the old per-channel result.
4. **Mid/side silence**: `L == R` ⇒ `S == 0`; assert the right processor sees silence and the output
   stays on the mid axis.
5. **Mono equivalence**: `process_mono_sample` bit-identical to today for all modes except the
   documented mid-side reduction.
6. **RT allocation**: sweep modes and link values in `tests/rt_alloc.rs`; zero allocations.
7. **Preset**: round-trip a preset containing both new keys; v1 fixture unchanged.

## 8. Risks and open questions

- **Mono compatibility** in `mid_side`: S is discarded by a mono fold-down, so the audible result
  differs from the stereo mix by design. Must be documented, not hidden.
- **Clipping before decode**: the final `clamp(-2, 2)` (`src/dsp/chain.rs:331`) is per decoded
  channel; in mid/side the clip must run after decode to keep L/R bounds meaningful.
- **`delta` and `web_mode`**: both are per-channel today; define them on the decoded L/R axis in all
  modes to avoid surprising automation.
- **Comb delays** on S in mid/side can decorrelate the image; offer it as a sound-design mode, not a
  default.
- **Enum vs Int GUI**: unverified until an enum widget is chosen; keep the DSP value contract at
  0/1/2 either way.

## 9. Implementation notes (2026-12-22)

Implemented in remediation Phase 9 on `gui-neon`; decision record:
[[ADR-0015 Stereo Detection Modes]].

- **Parameters (2 additive, 54 -> 56 = 44 float + 11 bool + 1 int):** `stereo_mode` is an
  `IntParam` (0 independent / 1 linked / 2 mid/side, default 0, text `Independent` / `Linked` /
  `Mid/Side`, case-insensitive text parser accepts `mid-side` / `mid_side` / numeric strings);
  `stereo_link` is a `FloatParam` 0-100 % linear 2 dp, default 0.0. Neither declares a smoother:
  `process()` snapshots `.value()` once per block (`stereo_mode` as clamped `u8`,
  `stereo_link` divided by 100 into 0..=1). `EnumParam` was rejected in favour of `IntParam` for
  the custom painted selector and plain integer JSON values.
  Note: `REMEDIATION_PLAN.md` Phase 9 says "3 additive IDs" once and shows a stale count, but the
  proposal table and `NEXT_MEGAPROMPT.md` both specify **two** parameters (54 -> 56); no third
  parameter was invented (logged in [[Documentation Discrepancy Log]]).
- **Independent (default):** original two-`ChannelProcessor` branch is untouched and bit-exact.
  Unknown `u8` values fall back to independent. `stereo_link` is inert in independent and
  mid/side (verified bit-for-bit).
- **Linked:** audio stays L/R; each channel preprocesses its own input (shared input-gain ramp,
  finite guard, optional DC blocker), then `mid_dry = finite_or_zero(0.5 * (left_dry + right_dry))`
  drives a preallocated `LinkedDetector` (one extra `ThreeBandCrossover` + 6 `EnvelopeFollower`s)
  configured per block with the same frequencies, `env_times` (multipliers + global scales) and
  `env_curve` as the channels. Each band blends its own envelopes with the mid envelopes:
  `env = (1 - link) * env_own + link * env_mid`; an explicit `link == 0.0` branch uses own
  envelopes directly, making linked 0 % bit-identical to independent. At 100 % both channels get
  the same per-band gain; bands, combs and routing remain per channel. State is allocated in
  `SpectralProcessor::new()`, updated on sample-rate changes and cleared in `reset()`.
- **Mid/side:** `M = 0.5*(L+R)`, `S = 0.5*(L-R)` feed `self.left` / `self.right`; wet and raw
  reference are both decoded (`L = M+S`, `R = M-S`) before `finalize_sample`, so Delta, Mix,
  output gain, finite guard, Safety Clip and ±2.0 clamp all run on decoded L/R (the linear stages
  commute; decoding earlier guarantees L/R bounds). **Nuance vs §8:** `web_mode` combs are
  per-channel state inside `ChannelProcessor`, so in mid/side the combs shape the M and S axes,
  not decoded L/R; `delta` and `mix` are decoded-L/R quantities. `L == R` gives `S == 0` and the
  output stays on the mid axis.
- **Mono:** `process_mono_sample` is unchanged and ignores mode/link (left processor only); a
  mono host in mid/side has `S == 0` and does not hear side processing.
- **Plumbing/presets:** `ParamValue::Int(i32)` (ordered before `Float`) carries `stereo_mode`;
  `stereo_link` stays a float; `apply_float` accepts integer-coded floats. `PRESET_VERSION` stays
  1, the 41-key fixture restores Independent / 0.00 % via P1, and P1 recall emits 56 balanced
  gestures.
- **GUI:** Advanced body grows 64 -> 90 px with row 3: `STEREO DETECTION` segmented selector
  (`INDEPENDENT` / `LINKED` / `MID/SIDE`) plus `Link` slider, dimmed and pointer-disabled unless
  Linked. Rows 1-2 keep their positions. New reusable `segmented` widget in
  `src/gui/widgets/toggles.rs` supports click-to-select, pointer-click focus, Arrow keys
  (±1 clamped), Home/End and a focus outline; unit-tested in egui.
- **Verification:** `tests/dsp_stereo_modes.rs` adds 4 tests (default bit-exact + invalid fallback
  + link inert; linked 100 % common gain and linked 0 % bit-identical own path; encode/decode
  within 1 ulp in `dsp::chain` unit test + mid-axis/mono reduction; mono path invariant across all
  modes/links). `tests/rt_alloc.rs` has a third zero-allocation test sweeping modes 0/1/2/3 and
  links 0/0.25/0.5/0.75/1.0; `tests/robustness.rs` runs hostile inputs across all three modes;
  `tests/golden_dsp.rs` adds `linked_100` and `mid_side` (80 cases, 1080 total) in a separate
  commit with all 1000 previous hashes byte-identical; `benches/dsp_benchmarks.rs` adds
  `full_process_stereo_sample_linked_100` and `full_process_stereo_sample_mid_side` (17 cases
  total). Measured costs are in `docs/bench_after.md` / [[Benchmarks]].
- **Remaining risks / unverified:** interactive FL Studio listening checks (image at link 0 vs
  100, mid/side on stereo material and mono fold-down, mode switch/link sweep while playing,
  preset restore) are **UNVERIFIED** owner checks listed in `MANUAL_TESTS.md`; mode changes are
  block-quantised (no crossfade); in mid/side, comb delays on S can decorrelate the image by
  design.
