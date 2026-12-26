# Proposal 01 - Global envelope shaping on top of the per-band multipliers

Status: **implemented** (2026-12-21/22, branch `gui-neon`; 51 → 54 parameters: 43 float +
11 bool; defaults `env_time_scale` 1.0 / `env_slow_scale` 1.0 / `env_curve` 0.0 keep every
pre-existing golden hash bit-identical; the 12 multipliers are exposed in the editor's
ENVELOPE SHAPING accordion; see [[ADR-0014 Global Envelope Shaping]]). The line references
and counts below are the original proposal text. Additive parameters and DSP changes for
the envelope-timing layer. No existing ID, range, default or behaviour changes. The 12
per-band multipliers already shipped; what was missing was a macro layer over them: no
single control scaling *all* follower times while preserving the attack:release ratio and
per-band character, no cross-band fast/slow control, and no way to change the follower's
response law.

## 1. Problem

The multipliers (`src/params.rs:62-91`, consumed at `src/dsp/chain.rs:220-270`) are ratios,
host-visible but GUI-less (`knowledge/02 - Architecture/Parameter Architecture.md:54-55`), and
leave three gaps:

- **No global time scale.** `attack_time` (`src/params.rs:56-57`) and `release_time`
  (`src/params.rs:59-60`) each scale one half of every follower, so changing overall speed while
  keeping the 5 ms : 50 ms default ratio takes two automation lanes and arithmetic.
- **No fast/slow macro.** The slow/fast relationship is four per-band values (default 4.0,
  `src/params.rs:212-223`); "more transient contrast" needs six edits.
- **No curve.** `EnvelopeFollower` is a fixed one-pole (`src/dsp/transientshaper.rs:29-36,59-65`):
  only the time constant is adjustable, never the rise/fall law.

## 2. Current behaviour (verified)

| Stage | Code |
|---|---|
| Base × mult → times → coefficients | `src/dsp/chain.rs:231-270`; `src/dsp/transientshaper.rs:122-131` → `:38-46` |
| Coefficient law and follower | `N = max(ms·0.001·fs, 1)`, `coeff = exp(−1/N)` (`:29-36`); `:56-70`; clamp `0..10` `:68` |

`set_times` skips changes ≤ 0.001 ms (`:39-45`), so times are block-quantised; `src/params.rs:342`
asserts 41 params.

## 3. Proposed additive parameters (proposal)

Three new `FloatParam`s; count 41 → 44 (40 float + 4 bool). No ID is reused: host automation and
JSON preset keys are keyed by ID (`Parameter Architecture.md:15-17`). Use `envelope_mult_param`
(`src/params.rs:316-329`) plus an `env_curve_param` mirroring `mix_percent_param` (`:301-313`).

| Rust field | `#[id]` | Type | Range / skew / text | Default | Why default preserves sound |
|---|---|---|---|---|---|
| `env_time_scale` | `env_time_scale` | `FloatParam` | 0.25–4.0, `Skewed(0.5)`, `" x"`, 4 dp | `1.0` | `t × 1.0` is bit-exact for finite `t`, appended last in §4 |
| `env_slow_scale` | `env_slow_scale` | `FloatParam` | 0.5–4.0, `Skewed(0.5)`, `" x"`, 4 dp | `1.0` | touches only slow times, appended last; `×1.0` inert |
| `env_curve` | `env_curve` | `FloatParam` | 0.0–1.0, `Linear`, 2 dp | `0.0` | `0.0` takes the existing expression verbatim (§4) |

No `with_smoother` is proposed for these: §4 explains that this plugin reads `.value()` per block
and never steps a smoother, so a declared smoothing style would be inert and misleading.

## 4. DSP sketch (proposal)

Replace the repeated products in `prepare_block` with one pure, unit-testable helper called per
band per channel:

```rust
// chain.rs — multipliers appended last, so scale == 1.0 stays bit-exact.
fn env_times(a: f32, r: f32, fam: f32, frm: f32, sam: f32, srm: f32,
             t_scale: f32, s_scale: f32) -> [f32; 4] {
    [(a * fam) * t_scale,               // fast attack
     (r * frm) * t_scale,               // fast release
     ((a * sam) * s_scale) * t_scale,   // slow attack
     ((r * srm) * s_scale) * t_scale]   // slow release
}
```

`ProcessingValues` gains the fields next to `env_attack_ms`/`env_release_ms` (`src/dsp/chain.rs:34-37`),
read once per block via `.value()` (`src/lib.rs:143-191`) — `.value()` returns the target and
`next_step()` is never called, so values are block-quantized and the declared `SmoothingStyle` is
inert; smoothing would need a per-sample ramp in the processor. Curve: `TransientProcessor::set_curve`
forwards to both followers (beside `set_envelope_times`, `:122-131`); `update_coeffs` precomputes
`step_exp = 1 − coeff` and `step_lin = 1/N`, and `process` becomes:

```rust
if self.curve == 0.0 {
    self.envelope = input_abs + coeff * (self.envelope - input_abs); // current line, unchanged
} else {
    let step = step_exp + self.curve * (step_lin - step_exp);        // exponential → linear slew
    self.envelope = self.envelope + (input_abs - self.envelope) * step;
}
```

The blend is algebraically equal to today at `curve = 0` but **not** bit-identical (`1 − coeff`
rounds), so the branch provides the identity. `process` already selects the coefficient by direction
(`:59-63`); the silence path and `0..10` clamp are untouched.

## 5. Real-time safety and CPU

- **Allocation-free:** `[f32; 4]` by value, no heap state, no locks (`AGENTS.md:53-56`); new state
  is one `f32` (`curve`) + two cached steps per follower (6 per channel, `src/dsp/chain.rs:20-23`).
- **Cost:** 24 extra multiplies per block (6 processors × 4 times × 2 channels); per sample one
  predictable branch at `curve == 0`, else two extra ops per follower — ≤ 24 flops per stereo frame
  against 9.86 ns shaper / 466 ns stereo baselines (`docs/bench_baseline.md:33,39`). No smoother is
  stepped, so moves land on block boundaries and cost no per-sample interpolation.

## 6. Preset compatibility and migration

v1 presets load unchanged and sound identical: `Preset::apply` only writes IDs present in the map
(`src/presets.rs:129-148`), and the defaults reproduce the pre-change products exactly, so a v1
preset renders hash-identically (asserted in §7). Nothing on disk needs rewriting.

1. Add the three IDs to `Preset::from_params` / `apply` (`src/presets.rs:45-113,129-194`), else saved
   presets omit them while `Preset::clean()` (`:119-126`) silently stops resetting them — and
   `test_clean_preset_matches_factory_defaults` (`:423-449`) still passes.
2. A v1 preset does not reset new params; session values persist. Recommend `PRESET_VERSION = 2`
   (`src/presets.rs:18`) with an explicit reset when `version < 2`. Cost: v1 builds reject v2 files
   (`:209-211`); staying at v1 is the §8 alternative.

## 7. Test plan

1. `src/params.rs:342` → 44; the text round-trip sweep (`:338-359`) covers the new formatters.
2. `chain.rs` helper tests: `env_times(5,50,1,1,4,4,1.0,1.0)` bit-equals the old products;
   `t_scale = 2.0` doubles all four; `s_scale` touches indices 2–3 only.
3. Golden, unchanged: neutral fields in both `ProcessingValues` literals (`tests/golden_dsp.rs:27-77`,
   `tests/rt_alloc.rs:56-106`); `cargo test --test golden_dsp` passes without regenerating hashes.
4. Golden, new: cases for `env_time_scale` 0.5/2.0 and `env_curve` 1.0, regenerated in a separate
   commit; confirm only new case names appear.
5. RT allocation: sweep the three new values (including `curve` 0.0/1.0) in
   `tests/rt_alloc.rs:125-185`; `allocations == 0` must hold.
6. Preset fixture: `tests/fixtures/clean-v1.json` still loads with 41 keys
   (`src/presets.rs:466-484`); after the §6 reset new IDs equal defaults, re-save holds 44.
7. Follower shape: a unit step hits ~63 % of target at the requested ms for `curve` 0 and 1 (guards
   a wrong `1/N`); add `curve = 1.0` to `transient_shaper_process_sample` (`docs/bench_baseline.md:33`).

## 8. Risks and open questions

- **Hidden params.** 44 host params, 2 in the GUI (`src/gui/mod.rs:1023-1044`); the new knobs pay
  off only if the ENVELOPE column grows. Out of scope here.
- **Extreme stacks.** 4 × 4 × 10 on the 50 ms base is an ~8 s slow release; only floors exist
  (`src/dsp/transientshaper.rs:42-43`), so cap or document it.
- **Curve semantics.** Exponential↔linear slew changes the meaning of "63 %"; sell as character,
  not time. A tiny non-zero curve (automation on 1e-6) leaves the exact branch and drifts by an ulp
  — bit-equality holds only at exactly `0.0`.
- **Preset version** (§6): deterministic loads vs. v1 builds opening newly saved files. **Unverified:**
  how nice-plug 0.3 restores *host* plugin state (VST3/CLAP) for IDs absent from old state — the
  compatibility claim above is stated for JSON presets and assumed for host state.
