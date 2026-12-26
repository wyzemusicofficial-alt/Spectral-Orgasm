# Proposal 03 — Soft-clip / limiter for the safety stage
Status: **implemented** (2026-12-21, branch `gui-neon`; 47 → 51 parameters:
40 float + 11 bool; defaults and `safety_clip` off stay bit-identical; see
[[ADR-0013 Soft Clip Limiter Stage]]). The original "41 → 45" count note below is
historical context (the solo/bypass pass added the 6 bools before this phase). Branch `gui-neon`, 2026-12-13. Scope: replace the hard
`clamp()` behind `safety_clip` with an optional soft-knee curve plus threshold/knee/ceiling
controls, keeping every existing parameter ID, range and default bit-identical.
## 1. Summary
`safety_clip` currently hard-limits the output to ±1.0 before a final ±2.0 guard
(`src/dsp/chain.rs:326-331`). A hard clamp is cheap and perfectly transparent below threshold,
but it folds every overshoot into a flat top, audible as buzz/edges on dense or bass-heavy
material — the main reason users leave the switch off. This proposal keeps that path as the
default and adds an opt-in soft-knee stage with explicit threshold, knee width and ceiling: a
memoryless, allocation-free, division-only curve that is bit-exact to `clamp()` when disabled
or when the knee is zero.
## 2. Problem
- **Harmonic splatter.** Hard clipping generates high-order odd harmonics; content near Nyquist
  aliases them back into the audible band, exactly on the saturated bass and transients this
  plugin receives.
- **All-or-nothing level management.** The limiter exists only at 0 dBFS: no loudness-vs-
  distortion trade-off and no lower ceiling for downstream headroom.
- **No soft onset, no usable default protection.** There is no knee, and `safety_clip` defaults
  to off (`src/params.rs:248`), so users who never open the Expert page get no protection from
  `output_gain` boosts (`src/params.rs:97-98`, `225`).
## 3. Current behaviour (verified against source)
- `safety_clip` is a `BoolParam`, ID `safety_clip`, default `false`
  (`src/params.rs:141-142`, `248`); it keeps that ID and meaning here.
- `output_gain` is −24…+24 dB, default 0 dB, 5 ms linear smoothing
  (`src/params.rs:97-98`, `225`, `254-267`), converted to linear in `process()`
  (`src/lib.rs:145`) and carried as `ProcessingValues::output_gain` (`src/dsp/chain.rs:16`).
- Per-sample order: delta/mix (`src/dsp/chain.rs:307-313`), output gain (`316-317`),
  `finite_or_zero` (`322-323`, defined `356-364`), optional `clamp(-1.0, 1.0)` (`326-329`),
  then an unconditional `clamp(-2.0, 2.0)` (`331`); mono mirrors this (`343-352`). The DC
  blocker runs earlier on the dry signal before the crossover (`src/dsp/chain.rs:131-140`).
- Golden tests pin a `safety_clip = true` configuration (`tests/golden_dsp.rs:108`); robustness
  tests assert finite output within ±2.0 (`tests/robustness.rs:76-82`, matrix `91-107`).

## 4. Proposed additive parameters
`safety_clip` remains the master enable. With it off, none of the fields below are read; with
it on and all new fields at defaults, the result is the existing `clamp()` bit-for-bit.

| Field | `#[id]` | Type | Range | Default |
|---|---|---|---|---|
| `clip_soft` | `clip_soft` | `BoolParam` | false = hard, true = soft | `false` |
| `clip_threshold` | `clip_threshold` | `FloatParam` (dBFS) | −36.0 … 0.0 | `0.0` |
| `clip_knee` | `clip_knee` | `FloatParam` (dB) | 0.0 … 12.0 | `0.0` |
| `clip_ceiling` | `clip_ceiling` | `FloatParam` (dBFS) | −36.0 … 0.0 | `0.0` |
Mode uses a `BoolParam` (already used for `safety_clip`) rather than `EnumParam`/`IntParam`,
whose pinned nice-plug 0.3 API is not exercised here; a three-way selector is not proposed.
The dB fields use `value_formatter(1)` (`src/params.rs:11-13`) and 5 ms linear smoothing like
`db_param` (`src/params.rs:264`) for a stable CLAP text round-trip (`src/params.rs:338-357`);
the count at `src/params.rs:342` changes 41 → 45.

## 5. DSP sketch
All dB→linear conversion happens once per block in `prepare_block()`. With
`t = 10^(clip_threshold/20)`, `c = 10^(clip_ceiling/20)`, `k = 10^(clip_knee/20)`,
`lo = min(t / k, c)`, and `a = |x|`:
```
hard path (safety_clip && !clip_soft):
    y = clamp(x, -L, L)                         with L = min(t, c)
soft path (safety_clip && clip_soft && clip_knee > 0 && c > lo):
    if a <= lo:  y = x                          // transparent, bit-exact
    else:        u = (a - lo) / (c - lo)
                 m = lo + (c - lo) * u / (1 + u) // saturating, C1 at lo
                 y = copysign(m, x)
knee == 0 or c <= lo: fall back to the hard path bit-exactly.
```

`m` is strictly increasing in `a`, `m <= a` for `a >= lo` (since `u/(1+u) < u`), `lim m = c`,
and slope at `lo` is 1, so the knee entry is corner-free. `copysign` preserves `-0.0`; below the
knee samples pass through unmodified, leaving quiet material and denormals untouched.
Placement is unchanged: after `output_gain` and `finite_or_zero`, before the ±2.0 backstop
(`src/dsp/chain.rs:316-331`); sanitisation stays before the nonlinearity so NaN never reaches
the comparator. Mix and the pre-crossover DC blocker are untouched. The curve is memoryless —
no attack/release, lookahead or per-channel state; a true feedback limiter is out of scope for
phase 1. With threshold 0 dBFS, ceiling 0 dBFS, knee 6 dB (`lo ≈ 0.501`):

| Input peak | Hard clip (today) | Soft knee 6 dB |
|---|---|---|
| 0.50 (−6.0 dBFS) | 0.500 | 0.500 |
| 0.707 (−3.0 dBFS) | 0.707 | 0.647 |
| 1.00 (0.0 dBFS) | 1.000 | 0.751 |
| 2.00 (+6.0 dBFS) | 1.000 | 0.875 |
| 4.00 (+12.0 dBFS) | 1.000 | 0.938 |
## 6. Real-time safety and CPU cost
- **Allocation-free, lock-free**: floats, one branch, `copysign`; no table, no per-sample
  `powf`/`ln`/`tanh`. `10^(dB/20)` is evaluated in `prepare_block` like the other gains
  (`src/lib.rs:143-191`).
- **Cost**: one division per channel when `a > lo`, a compare otherwise. Baseline stereo cost
  is ~482 ns/sample (`docs/bench_baseline.md:23`), so two f32 divisions should be < 1 % — to
  confirm with `cargo bench`. Latency is 0 samples; parameters are read at block rate.
## 7. Preset compatibility
- Existing IDs and ranges are untouched: `safety_clip` (`src/params.rs:141-142`), `output_gain`
  (`src/params.rs:97-98`).
- Host state restore sets only parameters present in the saved state
  (`vendor/nice-plug-0.3.0/src/wrapper/state.rs:144-194`), so old sessions get the new defaults.
  JSON presets apply only IDs found in the file (`src/presets.rs:129-148`); "Clean" gains four
  keys with no migration (`src/presets.rs:119-126`).
- `safety_clip` off → new fields never read → bit-identical output. `safety_clip` on with
  `clip_soft` off → the same `clamp()` → bit-identical, including the golden case
  (`tests/golden_dsp.rs:108`). Only the count assertion (`src/params.rs:342`) and preset lists
  (`src/presets.rs:63-105`, `150-193`) need additive edits.
## 8. Test plan
1. **Transfer curve** (`src/dsp/chain.rs` unit test): amplitudes `0..4.0` plus 1e30; assert
   finite, `|y| <= c`, `|y| <= |x|` above the knee, and `y == x` below it.
2. **Monotonicity**: 10 000 increasing amplitudes incl. denormals and knee corners;
   non-decreasing output, no overshoot at knee entry.
3. **Equivalent paths**: `clip_soft` false, and `clip_soft` true with `clip_knee == 0`, must be
   bit-identical to `clamp(-1.0, 1.0)` via `to_bits()`.
4. **Hostile values**: extend the robustness matrix (`tests/robustness.rs:91-107`) with soft
   clipping enabled; output must stay finite within ±2.0 (`tests/robustness.rs:76-82`).
5. **Golden renders**: every hash in `tests/golden/hashes.golden` unchanged, including
   `safety_clip` (`tests/golden_dsp.rs:277-304`). If defaults ever flip to soft, regenerate only
   that case as a documented Tier B change.
6. **RT allocation + CPU**: a test-only counting allocator around a long `process_stereo_sample`
   loop asserting zero allocations (`assert_no_alloc` is absent today). Add a criterion case;
   acceptance is < +2 % on `full_process_stereo_sample` versus 482 ns.
## 9. Risks and open questions
- **Inter-sample peaks**: sample-peak limiting; a 0 dBFS ceiling still permits reconstruction
  overshoot. True-peak needs oversampling — deferred.
- **Aliasing**: the knee reduces harmonic order but does not remove aliasing. The oversampling
  proposal must decide whether clipping moves into the oversampled region; the stage is
  rate-agnostic but its threshold must not be re-scaled.
- **Per-channel vs linked**: independent clipping preserves current behaviour
  (`src/dsp/chain.rs:326-329`) but can shift the stereo image on loud asymmetric material; a
  linked ceiling needs shared state and a behaviour change, so it is not proposed.
- **Clipping DC**: the blocker is upstream (`src/dsp/chain.rs:131-140`), so residual from
  asymmetric clipping is not removed; the curve is odd-symmetric, so this is small.
- **Default policy** (open): keep `clip_soft = false` for guaranteed bit-identity, or flip it
  later with a preset-version bump and Tier B golden regeneration; opt-in is recommended.
- **UI**: controls belong on the Expert row next to `safety_clip` (`src/gui/mod.rs:1216`).
  **Unverified**: whether pinned nice-plug 0.3 exposes `IntParam`/`EnumParam` well enough for a
  three-way mode — avoided via `BoolParam`.
