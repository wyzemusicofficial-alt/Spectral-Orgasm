# Feature proposals after hardening

Status: **01 (2026-12-21/22), 02 (2026-12-15), 03 (2026-12-21) and 05 (2026-12-22)
implemented; 04 remains a proposal, not implemented.**
These documents describe additive features that can be built on top of the hardened
`gui-neon` branch. None of them changes an existing parameter ID, range, default or control
position.

> **Count note:** proposals 01/03/04/05 were written against the **41-parameter** tree.
> Proposals 02, 03, 01 and 05 have since been implemented; the current tree has **56**
> parameters (44 float + 11 bool + 1 int). Proposal 04 needs the remaining additions
> (+1 -> 57). See [[Parameter Architecture]].
## Why these five

The hardening work (Phases 0-3, see `../hardening/`) made the existing 41 parameters safe, stable
and fast. The proposals target the gaps that hardening exposed but did not fill: timing control
above the per-band multipliers, band auditioning, a gentler safety stage, an anti-aliasing option,
and a stereo-detection mode.

## Index

| # | Document | Adds | New IDs | Default effect |
|---|---|---|---|---|
| 01 | [Envelope multipliers](01-envelope-multipliers.md) — **implemented 2026-12-21/22** | Global time scale, slow-envelope scale and follower curve above the 12 per-band multipliers | `env_time_scale`, `env_slow_scale`, `env_curve` | Inert at `1.0 / 1.0 / 0.0` |
| 02 | [Per-band solo and bypass](02-band-solo-bypass.md) — **implemented 2026-12-15** | Solo one band, or take a band out of the shaper without moving its knobs | `low_solo`, `mid_solo`, `high_solo`, `low_bypass`, `mid_bypass`, `high_bypass` | All `false` = current output |
| 03 | [Soft clip / limiter](03-soft-clip-limiter.md) — **implemented 2026-12-21** | Opt-in soft-knee curve, threshold, knee and ceiling behind the existing `safety_clip` switch | `clip_soft`, `clip_threshold`, `clip_knee`, `clip_ceiling` | `safety_clip` off / `clip_soft` false = hard clamp as today |
| 04 | [Oversampling](04-oversampling.md) | Optional 2x/4x oversampled per-channel chain with reported latency | `oversample` | `off` = bit-identical |
| 05 | [Stereo detection modes](05-stereo-mid-side.md) - **implemented 2026-12-22** | Independent / linked / mid-side detection and a stereo link amount | `stereo_mode`, `stereo_link` | `independent` + `0 %` = current behaviour |

## Common constraints (apply to every proposal)

- **Additive only.** No existing `#[id]` may be renamed, retyped or re-ranged; the **56** current IDs
  are the contract (`src/params.rs`). No proposal reuses one of them.
- **Preset v1 stays loadable.** Old presets omit the new keys, so they load with defaults and must
  sound identical. `tests/fixtures/clean-v1.json` is the regression fixture.
- **Real-time safe.** New state is allocated in `activate()`/`new()`, never in `process()`.
  No locks, I/O, panics or unbounded work on the audio thread; `tests/rt_alloc.rs` is the gate.
- **Defaults are a no-op.** Each document states why its default reproduces current output and
  which golden hash would have to change if it did not.
- **GUI-neutral.** New controls are additive; existing control positions do not move.

## Budget and sequencing

Each document ends with a test plan. A reasonable order if these are picked up one at a time is
02 (smallest, pure routing) → 03 (memoryless curve) → 01 (DSP timing) → 05 (stereo correctness) →
04 (largest: resampler, latency, CPU). Each would be its own sub-phase with its own golden
hash review.

## Verification language

Code citations (`src/...:line`) were checked against the `gui-neon` tree at the time of writing.
CPU, latency and tap-count figures are **estimates**, explicitly labelled as such in each document.
Where a nice-plug 0.3 API is claimed, the cited file is in `vendor/nice-plug-0.3.0` or the
cargo registry source for `nice-plug-core 0.3.0`.
