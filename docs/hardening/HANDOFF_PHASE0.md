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

## Human release-gate evidence (owner, 2026-12-19)

- **Result: PASS** for tested build **`3b7e950`**, VST3, bundle timestamp
  `2026-12-19T11:02:32Z` (7,742,464 B).
- **Host / environment:** FL Studio 26.2.1, [64-bit], Windows 11.
- **Rates / buffer:** 44.1 kHz and 48 kHz; 2048-sample buffer.
- **Scope:** `MANUAL_TESTS.md` covered in full per owner record: lifecycle, scale/resize,
  Web delay/toggle, DC blocker/clip, mono/stereo, Phase 0 gain/mix/crossover, solo/bypass,
  state save/restore, automation and reopened project. All passed; no audible clicks,
  dropouts or stale echoes; no crashes.
- **Host `-inf` entry:** done in the host parameter text field; editor badges are read-only
  display, not text inputs.
- **UNVERIFIED / not tested:** CLAP format; 384 kHz Web delay check; 64/512-sample buffers;
  96 kHz DC-blocker rate-change step; §7 hostile/NaN host input; `-inf` editor badge on
  the current bundle (post-test `03af6b9`).
- **Post-test delta:** current HEAD `55faeac` / bundle `2026-12-19T12:15:39Z` includes
  `03af6b9` (GUI), `c04327a` (O(1) comb invalidation), `ee2c1ef`/`8345f60` (tests/fmt).
  Manual FL verification for the current bundle is **UNVERIFIED pending delta retest**.

## Step checklist

| Step | Status | Evidence |
|---|---|---|
| Orient + handoff | DONE | handoff created 2026-12-18 against `08712a7` |
| Baseline golden + test run | DONE | golden passes unchanged; baseline copy 45,911 B saved outside repo |
| D1 invalid-sample recovery | DONE+VERIFIED | T3 5 tests pass; golden byte-identical; `cargo test` all pass |
| D2 Web fade/clean buffers | DONE+VERIFIED | T5 4 tests pass; golden byte-identical; `cargo test` all pass |
| D3 deterministic preset recall (P1) | DONE+VERIFIED | T6 tests in `presets.rs`: 47 balanced gestures, defaults restored, fixture unchanged |
| D5 flat three-band sum (A) | DONE+VERIFIED | allpass on low band; T1 real renders 48k: 500/1000 -0.00013/-0.00019/-0.00013 dB; full sweep worst 48k -0.07512 dB, 44.1k -0.07145 dB (<=0.10); 96k f32 low-split corner -0.37010 dB logged separately |
| D4 phase-matched Mix/Delta (A) | DONE+VERIFIED | reference = raw band sum; T2: Mix50 == wet within 0.001 dB (all 18 tones), neutral Delta 0; +6 dB attack residual 5.16e-4; Mix 0/100 flat |
| D6 gain mute + ramp (M) | DONE+VERIFIED | gain min true mute, formatter/parser, 10ms shared ramp; T9 pass; extra gain hashes match bb0528d worktree capture |
| Tests T1–T9 (`tests/dsp_correctness.rs`, `rt_alloc`, fixtures) | DONE+VERIFIED | T1/T2/T3/T4/T5/T7/T9 pass; `full_sweep` release 5.56s pass; T6 presets pass; T8 rt_alloc 2 tests 0 alloc; benches added |
| Golden regen for A (dedicated commit) + ADR | DONE+VERIFIED | 704 non-silence hashes changed, 176 silence hashes identical; regen committed separately; ADR-0011 added |
| Docs sync + `NEXT_MEGAPROMPT.md` addendum + `MANUAL_TESTS.md` | DONE+VERIFIED | `PROGRESS.md`, `MANUAL_TESTS.md` §6b (owner FL run recorded 2026-12-19), 15 vault notes, ADR index; `docs/NEXT_MEGAPROMPT.md:272` addendum; `docs/bench_after.md` Phase 0 gate section; `git diff --check` exit 0 |
| Phase 0 release gates: test, clippy, bench, bundle, clap-validator, preview | DONE+VERIFIED | At Phase 0 code tip `8b6e425` (docs-only through `e299e27`): `cargo check --all-targets` pass; `cargo clippy --all-targets -- -D warnings` pass; `cargo test` 71 passed / 0 failed / 3 ignored; release `full_sweep` 1 passed; bench `--no-run` pass; `cargo bench` pass (full stereo 324.65 ns / web 346.19 ns / chain 129.70 ns; see `docs/bench_after.md`); bundle both artifacts fresh 2026-12-19 10:57:12Z 7742464 B; clap-validator 33/0/0/11; preview alive >12 s then stopped |
| Owner FL Studio manual release gate | PASS (tested build `3b7e950`) | 2026-12-19: FL Studio 26.2.1 [64-bit], Windows 11, VST3, 44.1/48 kHz, buffer 2048; recorded in `MANUAL_TESTS.md`; current `55faeac` bundle manual retest **UNVERIFIED** |
| Post-Phase-0 overview review + current gates | DONE+VERIFIED (automated); manual current bundle UNVERIFIED | `03af6b9` GUI `-inf`/click-jump, `c04327a` O(1) comb invalidation + ADR-0012, `ee2c1ef` rate tests, `8345f60` fmt, `e14006c` CI, `55faeac` docs; 2026-12-19 `cargo test` 77 passed / 0 failed / 3 ignored; clippy `-D warnings` pass; `cargo fmt --all -- --check` pass; current bundle `12:15:39Z` 7,743,488 B; clap-validator 33/0/0/11 |

## Current step and last verified result

All authorized Phase 0 items (D1, D2, D3, D5, D4, D6) and tests T1-T9 are DONE+VERIFIED;
Phase 0 automated release gates passed on code tip `8b6e425` and docs through `e299e27`
(see rows above and `docs/bench_after.md` §"Re-run after Phase 0 DSP correctness").
Owner FL Studio manual testing **PASSED** for tested build `3b7e950` / VST3 bundle
`2026-12-19T11:02:32Z` (FL Studio 26.2.1 [64-bit], Windows 11, 44.1 & 48 kHz, buffer 2048);
details and unverified items are recorded in `MANUAL_TESTS.md` and above.

Current HEAD `55faeac` includes post-test review changes (`03af6b9`, `c04327a`, `ee2c1ef`,
`8345f60`, CI `e14006c`, docs `55faeac`). Automated gates on current source pass
(2026-12-19: `cargo test` 77 passed / 0 failed / 3 ignored, clippy `-D warnings`, fmt check)
and `target/bundled/` + `target/release/spectral_orgasm.dll` were rebuilt at
`2026-12-19T12:15:39Z` (7,743,488 B; clap-validator 33/0/0/11). Manual FL verification for
this current bundle is **UNVERIFIED pending delta retest**. No soft-limiter code was started.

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
D4 (SOUND A) is implemented: `ChannelProcessor::process` returns the raw band
reference `low + mid + high` (post-D5 compensated) as the second value instead
of the post-DC dry signal. T2 RED first: Mix50 notches up to -29.98083 dB at 195
and -92.62639 dB at 4182 (with D5 already applied; original prompt baseline
-48.215/-92.548 predates D5), neutral Delta residual 0.073807 at 50 Hz. After
fix: Mix50 == wet to <=0.001 dB for all 18 tones (e.g. 50 +0.00151, 195
-0.00020, 4000 -0.00000, 4182 -0.00000), neutral Delta exactly 0 on tones,
impulses and noise, +6 dB Attack delta residual 0.000516; Mix 0% flat and
phase-shifted (not bypass). D6 (GAIN M) is implemented: `GAIN_MIN_DB`/`GAIN_MAX_DB` in params.rs; only
input_gain/output_gain use `gain_db_param` (range built from the constants,
min formatter `-inf`, parser accepts -inf/-infinity/mute/off case-insensitively
with or without unit; other values keep `:.1` and numeric parse); lib.rs maps
the exact minimum to linear 0.0 via `gain_db_to_linear`. `SpectralProcessor`
owns a shared `GainRamp` per gain: 10 ms = ceil(0.01*sr) samples linear ramp,
exact target snap on final sample, activation/reset snap, unchanged targets
bit-identical. T9 tests pass: exact silence at min (mix100/mix0/delta/web/dc,
mono+stereo, in/out), ramp worst jumps 0.003273/0.003272 (output exact zero
right after ramp; input filter tail nonzero until frame 52378 then zeros by
settled 53952; recovered tail peaks 0.124994/0.124995), NaN-while-muted tail
peak 0.100001, extra constant gains match pre-D6 worktree bb0528d hashes
exactly (above/below -24 min, -23.99, -12, 0, +24). Note: after input-mute ramp,
crossover filter ring-down adds ~67 ms before exact zero (output mute is exact
immediately).

Tests now complete: T4 static settings (neutral, Web, shaped+Mix+DC, routing/delta)
and aligned parameter events are bit-identical across blocks 1/32/64/127/512/1024
mono+stereo. T3 extended: input gain x2 across NaN/±Inf/±1e30/±MAX for all configs
passes zero-control tolerance, and a NaN inside an active solo/bypass 15 ms routing
ramp leaves the other channel bit-identical and recovers. T7 measurements (96 warm
blocks + 64 changes of 512 frames at 48 kHz): output gain 1<->2 boundary jump
0.00026049 (post-warmup adjacent 0.00026239), neutral Mix 1<->0 boundary jump
0.00326874 (adjacent 0.00327226 <= 0.004), low split 200<->500 boundary jump
0.00482642 (<= legacy ceiling 0.006) but post-warmup max adjacent 0.01021710 at
frame 69641 (second frame after a split change): the compensated low band carries
a 4000 Hz all-pass, so an abrupt split change rings through it between block
boundaries; whole-render bound set to 0.02 to catch regressions. Stepped controls
stress finite and <=2.0. T8: `rt_alloc` sweeps gains to min/back, invalid inputs,
both Web directions, flags, split compensation, mono/stereo, rapid reversals with
0 allocations; corrected-path benches added (`mix50`, `mix0`, `delta`, `gain_muted`,
`gain_ramp`, `block512_web_toggle`). `full_sweep` (release, 5.56s): 48k grid model
worst +0.06260/-0.07475 dB, real +0.06099/-0.07512 dB; 44.1k model +0.05785/-0.07166,
real +0.04320/-0.07145; 96k model +0.28214/-0.36847, real +0.28316/-0.37010
(low split <=41 Hz at 20 Hz: f32 LR4 coefficient quantization of the low split itself,
high-split allpass matches LR4 sum to 0.00046 dB; logged separately); 1 Hz tone sweep
48k lows 20/21/22/41/200/500 all highs reproduces +0.06260 at 41/1280/20 and -0.07475
at 20/1000/20; 48k boundary real matrix worst -0.07512; T2 98-tone sweep Mix50==wet
(0.000e0 dB), neutral Delta residual 0.000e0. Golden regen: predicted 704
non-silence cases from D5/D4 and 176 unchanged silence cases; actual mismatch
log showed exactly 704 (impulse/noiseburst/sine1k/square200 176 each, silence 0);
regenerated `tests/golden/hashes.golden` (SHA-256 B88D553C...F968F, 45,911 B),
compared line-by-line with the protected baseline copy: all 704 non-silence
hashes changed, all 176 silence hashes identical, no key added/removed; golden
test passes. ADR-0011 recorded and index updated (next free ADR-0012).

## Verified / UNVERIFIED / bugs found / failed approaches

- Verified: branch `gui-neon`, baseline `08712a7`, final tip `e299e27` (docs-only commits `49ca799`/`cb62985`/`e299e27`; no code changed since `8b6e425`).
  Phase 0 commits D1 `7b886ec`, D2 `1508036`, D3 `170e10c`, D5 `f10ccc5`, D4 `bb0528d`,
  D6 `4866450`, tests `a492f70`, golden+ADR `50f8ced`, clippy `8b6e425`.
- D1 verified: sanitize `input * input_gain` before DC, reset non-finite DC state,
  finite guards in EnvelopeFollower/TransientProcessor/BiquadFilter/CombFilter/approach.
- D1 overflow detail: large finite `f32::MAX` with DC on needs ~48k samples to decay
  below 1e-4 vs the zero control (20 Hz DC blocker time constant); mid-stream test uses
  a 96k total length so 48000 samples follow the bad sample.
- Verified T3 detector probe 0.1746 after NaN for +6 dB Attack.
- Verified final gates (run on code tip `8b6e425` (docs-only tip `e299e27`), 2026-12-19): `cargo check --all-targets`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test` (71/0/3), release `full_sweep`,
  `cargo bench --no-run`, `cargo bench`, fresh CLAP/VST3 bundle, clap-validator 33/0/0/11,
  preview smoke >12 s; `git diff --check` exit 0. Owner FL Studio checks were pending at
  this commit; they were later recorded as PASS for tested build `3b7e950` on 2026-12-19
  (current `55faeac` bundle delta retest UNVERIFIED)
  (`MANUAL_TESTS.md` §6b).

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
- `src/dsp/chain.rs`, `tests/dsp_correctness.rs` (D4 reference + T2 tests)
- `src/params.rs`, `src/lib.rs`, `src/dsp/chain.rs`, `tests/dsp_correctness.rs` (D6 mute/ramp/T9)
- `tests/dsp_correctness.rs` (T4/T7/T3 extras/full_sweep)
- `tests/rt_alloc.rs`, `benches/dsp_benchmarks.rs` (T8)
- `tests/golden/hashes.golden` (dedicated Phase 0 regen commit)
- `knowledge/08 - Decisions/ADR-0011 Phase 0 DSP Correctness Hardening.md`,
  `knowledge/08 - Decisions/ADR Index.md`

## Gotchas

- `AGENTS.md` stale-file warnings; `docs/PROJECT_OVERVIEW.md` is the review brief written
  2026-12-18 (untracked).
- Skills available: `nice-plug-dev`, `nice-plug-egui`, `audio-plugin-ui-ux`,
  `validate-clap`, `validate-vst3`, etc.
- One cargo process at a time on `target/`. clap-validator 0.4.1 location:
  `%TEMP%\opencode\clap-validator\clap-validator.exe`.
- `FINAL_REPORT.md` stays deleted in the worktree.
