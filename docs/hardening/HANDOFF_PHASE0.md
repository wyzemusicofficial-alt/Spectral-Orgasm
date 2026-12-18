# HANDOFF — Phase 0 DSP correctness

Objective: execute `PHASE0_DEEPSEEK_PROMPT_v2.md` on branch `gui-neon` from baseline
`08712a7`: D1 (invalid-sample recovery), D2 (Web fade/clean buffers), D3 (deterministic
preset recall), D5 (flat 3-band sum), D4 (phase-matched Mix/Delta), D6 (true silence at
the bottom of In/Out gain). Do not start the soft-limiter phase.

## Repo state at start (2026-12-18)

- Branch `gui-neon`, baseline SHA `08712a7`; no staged changes.
- Deliberately deleted in worktree (preserve): `FINAL_REPORT.md`.
- Owner untracked files (do not touch/stage): `Graphical Assets/`, `opencode.jsonc`,
  `docs/NEXT_MEGAPROMPT.md`, `docs/PROJECT_OVERVIEW.md`, `docs/prompts/`,
  `PHASE0_DEEPSEEK_PROMPT_v2.md`.
- `docs/hardening/HANDOFF.md` is the stale previous-cycle file: do not follow or overwrite.
- `docs/hardening/HANDOFF_PHASE0.md` (this file) is the Phase 0 handoff.

## Owner decisions (exact text)

```
SOUND  [A | B]   = A
PRESET [P1 | P2] = P1
GAIN   [M | R | X] = M
Approved by / date = owner (this session), 2026-12-18
```

- SOUND A: unreleased, fix by default. D5/D4 apply to every project; existing renders
  change; golden hashes regenerated only where explained (dedicated commit) + ADR.
- PRESET P1: restore every declared default first, then overlay keys present in the preset.
- GAIN M: bottom of `input_gain` / `output_gain` means mute; `-inf` readout; 10 ms ramp;
  same IDs/range; no new params.
- Web switching (D2) approved as W1: no `WEB: VETO`.

## Step checklist

| Step | Status | Evidence |
|---|---|---|
| Orient + handoff | DONE | handoff created 2026-12-18 against `08712a7` |
| Baseline golden + test run | DONE | golden passes unchanged; baseline copy 45,911 B saved outside repo |
| D1 invalid-sample recovery | DONE+VERIFIED | T3 5 tests pass; golden byte-identical; `cargo test` all pass |
| D2 Web fade/clean buffers | DONE+VERIFIED | T5 4 tests pass; golden byte-identical; `cargo test` all pass |
| D3 deterministic preset recall (P1) | DONE+VERIFIED | T6 tests in `presets.rs`: 47 balanced gestures, defaults restored, fixture unchanged |
| D5 flat three-band sum (A) | DONE+VERIFIED | allpass on low band; T1 real renders: 500/1000 -0.00013/-0.00019/-0.00013 dB; worst corner 20 Hz -0.07512 dB (<=0.10); 44.1k/96k pass |
| D4 phase-matched Mix/Delta (A) | TODO | |
| D6 gain mute + ramp (M) | TODO | |
| Tests T1–T9 (`tests/dsp_correctness.rs`, `rt_alloc`, fixtures) | ACTIVE | T3 done; T1/T2/T4-T9 TODO |
| Golden regen for A (dedicated commit) + ADR | TODO | |
| Docs sync + `NEXT_MEGAPROMPT.md` addendum + `MANUAL_TESTS.md` | TODO | |
| Release gates: test, clippy, bench, bundle, clap-validator, preview | TODO | |

## Current step and last verified result

D1 (`7b886ec`) and D2 are committed. D2 RED first: stale echo peak 0.04239 and
first-frame excess 0.00818; after the 10 ms fade + one-time buffer clear, history
peak is 0 and worst first-frame excess is 0.000105 (512-block) / 0.000034 (120-frame
reversals); worst adjacent error delta 0.00926 / 0.00375. Golden byte-identical.
D3 (P1) is implemented: `Preset::apply` now writes a target for all 47 parameters
(preset value when present with matching type, otherwise the declared factory
default), each with one balanced begin/set/end. RED first: 2 new tests failed
(`applying_legacy_fixture_is_deterministic_p1` expected 47 gestures,
`partial_preset_overlays_explicit_values_and_resets_omitted_keys` failed on
normalized default check); after fix all 9 presets tests pass and the 41-key
fixture bytes are asserted unchanged. D5 (SOUND A) is implemented: `BiquadCoeffs::allpass` + `BiquadFilter` on the low
band at the high split frequency (refreshed with the crossover >0.1 Hz rule and
reset with it). f32-coefficient check against the legal high-split range
(1k-16k) over 20 Hz-20 kHz: worst magnitude 0.000128 dB, phase 0 rad. T1 RED
before fix (500/1000 at 500/610/1000 = -2.75491/-3.55960/-1.08260 dB); after fix
-0.00013/-0.00019/-0.00013 dB. Worst real-render corner low=20 Hz tone=20 Hz:
-0.07512 dB (baseline -0.07859), all cases <=0.10 dB at 48k; 44.1k/96k pass.
Note: golden hashes intentionally change under SOUND A from here until the
dedicated regeneration commit after D4/D6. Next: D4 phase-matched Mix/Delta (A).

## Verified / UNVERIFIED / bugs found / failed approaches

- Verified: branch `gui-neon`, HEAD `08712a7`, worktree state as above (`git status`).
- D1 verified: sanitize `input * input_gain` before DC, reset non-finite DC state,
  finite guards in EnvelopeFollower/TransientProcessor/BiquadFilter/CombFilter/approach.
- D1 overflow detail: large finite `f32::MAX` with DC on needs ~48k samples to decay
  below 1e-4 vs the zero control (20 Hz DC blocker time constant); mid-stream test uses
  a 96k total length so 48000 samples follow the bad sample.
- Verified T3 detector probe 0.1746 after NaN for +6 dB Attack.
- UNVERIFIED: all remaining prompt measurements until reproduced by RED tests.

## Subagent log

(none yet)

## Files touched

- `docs/hardening/HANDOFF_PHASE0.md`
- `src/dsp/chain.rs`, `src/dsp/transientshaper.rs`, `src/dsp/biquad.rs`,
  `src/dsp/combfilter.rs` (D1)
- `tests/dsp_correctness.rs` (T3 tests)
- `src/dsp/chain.rs`, `src/dsp/combfilter.rs` (D2)
- `src/presets.rs` (D3 P1 apply + T6 tests)
- `src/dsp/biquad.rs`, `src/dsp/crossover.rs` (D5 all-pass low compensation)
- `tests/dsp_correctness.rs` (T1 tests)

## Gotchas

- `AGENTS.md` stale-file warnings; `docs/PROJECT_OVERVIEW.md` is the review brief written
  2026-12-18 (untracked).
- Skills available: `nice-plug-dev`, `nice-plug-egui`, `audio-plugin-ui-ux`,
  `validate-clap`, `validate-vst3`, etc.
- One cargo process at a time on `target/`. clap-validator 0.4.1 location:
  `%TEMP%\opencode\clap-validator\clap-validator.exe`.
- `FINAL_REPORT.md` stays deleted in the worktree.
