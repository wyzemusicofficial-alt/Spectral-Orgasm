# Hardening progress

Branch: `hardening`
Started: 2026-12-10 (local, +11:00)
Pre-hardening baseline: `4bd22ce` — tag `pre-hardening`
(`chore: snapshot pre-hardening working tree`)

## Phase status

| Phase | Status | Notes |
|---|---|---|
| 0 — Recon + claim verification | done | build/test/bench/bundle recorded; claims in `READOUT_VERIFICATION.md` |
| 1 — Safety net | done | golden DSP, RT-allocation, robustness; robustness exposed a pre-existing NaN leak, fixed in `fix(dsp)` |
| 2 — Tier A | done | A1 refuted; A2–A6 implemented |
| 3 — Tier B | done | B1 comb delay interpolation + 384 kHz capacity + 20 ms glide |
| 4 — Tier C | not started | proposals only |
| 5 — Verification gates | not started | |
| 6 — Adversarial review | not started | |
| 7 — Lessons | not started | |
| 8 — Final report | not started | |

## Commit sequence (after history correction)

| Commit | Purpose |
|---|---|
| `4bd22ce` | `chore: snapshot pre-hardening working tree` (tag `pre-hardening`) |
| `1dee227` | `test: add golden DSP and RT-allocation safety nets` |
| `2451d55` | `fix(dsp): sanitize non-finite output before clamping` |
| `ca6d067` | `fix(gui): correct protection-stage caption` |
| `5b6a8f7` | `fix(gui): derive analyzer band curves from LR4 coefficients` |
| `c090e98` | `perf(spectrum): replace O(n) front-drain with a fixed ring` |
| `270d80e` | `ci: run build, tests, benches and clippy on Windows` |
| `a1c9e47` | `docs: refresh stale Slint-era documentation` |
| `34dc7b1` | `fix(dsp): interpolate and glide web-mode comb delay` (B1) |

The pre-correction branch is preserved as `backup/hardening-pre-correction`
(tag `backup/pre-correction-hardening`) if anything needs to be recovered.

## Commands run

| Command | Result |
|---|---|
| `cargo build` | pass, 1m09s |
| `cargo test` | pass, **27 tests** (23 lib + 1 golden + 2 robustness + 1 RT-alloc) |
| `cargo bench --no-run` | pass, 2m55s |
| `cargo xtask bundle spectral_orgasm --release` | pass; CLAP + VST3 bundles produced |
| `cargo bench --bench dsp_benchmarks` | pass; baseline saved to `docs/bench_baseline.md` |
| `cargo clippy --all-targets` | clean |
| fresh `git worktree add` of `pre-hardening` + `cargo build` | pass, 1m17s |
| `cargo test` after A2–A6 | pass, 27 tests, golden hashes unchanged |
| `cargo test` after B1 | pass, **33 tests**, 32 web hashes differ from `pre-hardening` |

## Phase 1 result

- Golden matrix: 5 signals × 2 sample rates × 4 chunk sizes × 20 configs = 800 cases
  (`tests/golden/hashes.golden`; `.golden` because `.gitignore` ignores `*.txt`).
- RT-allocation test covers `SpectralProcessor::prepare_block` + per-sample stereo/mono
  with parameter and mode changes; zero allocations after warm-up.
- Robustness test found that NaN on the dry path survived the mix/delta and `clamp()`.
  Fixed in `src/dsp/chain.rs` by replacing non-finite output with silence before the
  protection stages. Golden hashes are unchanged (finite signals).

## Tier A result

- **A1** — REFUTED. `Plugin::editor()` is documented as queried once at instance
  creation (`nice-plug-core-0.3.0/src/plugin.rs:170-180`); each open calls
  `Editor::spawn()` (`editor.rs:208-244`). No code change.
- **A2** — caption now "DC blocker at input • safety clip at output".
- **A3** — analyzer curves evaluated from the real `BiquadCoeffs` LR4 response + test.
- **A4** — spectrum rolling window is a fixed `[f32; 2048]` ring; no `Vec::remove(0)`.
- **A5** — `.github/workflows/ci.yml` runs build/test/bench-compile/clippy on Windows.
- **A6** — README, MEMORY and vault docs refreshed; `.cargo/config.toml` comment fixed.
  `src/gui/mod.rs.bak` and the empty `Spectral_Orgasm` were removed during the earlier
  A6 pass (see `Logs.MD` for the caveat).

## Phase 3 result (B1)

- `MAX_DELAY_SAMPLES = 19_200` (50 ms @ 384 kHz); `BUFFER_LEN = 19_201` keeps the
  interpolator's second tap in range at maximum delay.
- Delay is stored as `f32` samples (`delay_target` / `delay_current`). `process()` reads
  the line with linear interpolation between `floor(delay)` and the next older sample.
- A 20 ms one-pole glide (`DELAY_SMOOTHING_MS`) moves `delay_current` towards the target
  per sample; the first value after construction/reset snaps (`primed`), and the steady
  state caches integer/fraction parts so the hot path has no f32→usize dependency chain.
- `update_sample_rate` rescales current and target (delay time preserved); 0/NaN/inf rates
  ignored. Six new unit tests cover interpolation, glide, 384 kHz max delay, rate change
  and invalid input.
- Golden: 32 web-on, non-silent hashes changed by design; all other 768 cases unchanged
  (silence cases are bit-identical). `tests/golden/hashes.golden` regenerated with
  `cargo test --test golden_dsp -- --ignored regenerate_golden`.
- Docs: new `ADR-0008`, ADR-0006 marked superseded, Web Mode/Architecture/Testing/DSP-index
  notes updated, `MANUAL_TESTS.md` added for DAW/UI checks.
- Bench: comb micro 2.15 → 2.69 ns (fractional path always active); full stereo web-on
  496.6 → 492.3 ns (−0.9 %, within noise). See `docs/bench_baseline.md`.

## Phases 3.5-8 result (2026-12-14)

- **3.5 CLAP failures fixed.** clap-validator 0.4.1: 27/5/1/11 → **33 success / 0 failed /
  0 warnings / 11 skipped**. Corrupt state returns `false` instead of aborting; state load
  requests a parameter rescan; float text round-trips; FTZ enabled. See
  `docs/hardening/clap_validation_after.md` and `ADR-0009`.
- **4 proposals.** `docs/proposals/` has five additive design docs + index; no code.
- **5 gates.** `docs/bench_after.md` (clippy clean, 35 tests, benches, bundle, preview,
  validator) and `tests/fixtures/clean-v1.json` + round-trip test.
- **6 adversarial review.** `docs/hardening/ADVERSARIAL_REVIEW.md`; fixed an audio-thread
  `unwrap`, bounded the vendored state read, corrected the 16→32 web-hash count.
- **7 lessons.** `LESSONS_NICE_PLUG.md`, every fact cited to source.
- **8 report.** `FINAL_REPORT.md` with evidence, gaps and the FL Studio hand-test list.

## Post-hardening feature - per-band solo/bypass (2026-12-15)

- Proposal 02 implemented on `gui-neon`: six additive bools (`*_solo`, `*_bypass`), 41 → 47
  parameters, 15 ms per-sample routing crossfade in `ChannelProcessor`, S/B chips in each
  band-card header, preset save/apply, ADR-0010.
- All-off keeps the original wet sum: **all pre-existing golden hashes unchanged**; two new
  configs (`solo_low`, `bypass_mid`) add 80 cases. `cargo test`: **41 passing / 2 ignored**;
  clippy `-D warnings` clean.
- New tests: 8-way solo truth table, bypass/solo precedence, ramp snapping, click bound,
  preset flag round-trip, RT-allocation with masks toggling every block.
- Docs: proposal 02 marked implemented with implementation notes; parameter/flow/UI/preset
  notes and ADR index updated; `MANUAL_TESTS.md` gained a solo/bypass section.

## Phase 0 DSP correctness hardening (2026-12-18, branch `gui-neon`)

Owner decisions: **SOUND = A** (fix by default, regenerate explained goldens), **PRESET = P1**
(restore all defaults, then overlay preset keys), **GAIN = M** (existing `-24..+24 dB` range,
exact minimum = true mute / `-inf`, 10 ms linear ramp, no new params).

- **D1 invalid-sample recovery** (`7b886ec`): sanitize input×gain before DC, reset non-finite
  state, finite guards in envelope/transient/biquad/comb; T3.
- **D2 Web fade + clean buffers** (`1508036`): 10 ms Web crossfade, one-time `CombFilter`
  buffer clear after fade-out; T5.
- **D3 deterministic preset recall** (`170e10c`): `Preset::apply` emits 47 balanced
  begin/set/end gestures, absent/mismatched keys restore declared defaults; 41-key v1 fixture
  unchanged; T6.
- **D5 flat three-band sum** (`f10ccc5`): low-band all-pass at high split; 48 kHz worst
  0.075 dB, 44.1 kHz 0.071 dB (96 kHz f32 low-split corner 0.370 dB logged); T1.
- **D4 phase-matched Mix/Delta** (`bb0528d`): reference is ordered post-D5 raw band sum;
  Mix 50% matches wet within 0.001 dB, neutral Delta cancels; T2.
- **D6 true-mute gain + shared ramp** (`4866450`): `GAIN_MIN_DB/MAX_DB`, `gain_db_param`,
  `-inf` formatter/parser, exact min -> linear 0, 10 ms `GainRamp` per shared gain; T9.
- **T4/T7/T3 extras/T8/full_sweep** (`a492f70`): block invariance across 6 block sizes,
  automation measurements, RT-allocation sweep, corrected-path benches, ignored release
  sweep (`cargo test --release --test dsp_correctness full_sweep -- --ignored --nocapture`,
  pass 5.56 s; 48k real worst 0.075 dB, 44.1k 0.071 dB, 96k corner 0.370 dB).
- **Golden regen + ADR** (`50f8ced`): 704 non-silence hashes changed, 176 silence hashes
  identical, no keys added/removed, dedicated commit; `ADR-0011`. Full `cargo test` at
  Phase 0: **71 passed / 0 failed / 3 ignored** (golden, fixture and `full_sweep` generators).
- Owner FL Studio manual release-gate testing completed **PASS** on 2026-12-19 for tested
  build `3b7e950` / VST3 bundle `2026-12-19T11:02:32Z`: FL Studio 26.2.1 [64-bit],
  Windows 11, 44.1 & 48 kHz, buffer 2048; full record and unverified items in
  `MANUAL_TESTS.md`. Current post-review `55faeac` / bundle `12:15:39Z` manual delta
  verification remains **UNVERIFIED**. Soft-limiter phase not started.

## Post-Phase-0 overview review - 2026-12-19

Follow-up from `docs/overview/` (untracked owner reports):

- `fix(gui): show -inf gain mute and jump on slider click` (`03af6b9`): shared
  `params::format_gain_db`, `gain_db` row flag, slider click-to-jump; egui interaction tests
  for click, drag, double-click reset and `-inf` badge.
- `perf(dsp): invalidate comb history in O(1) instead of clearing buffers` (`c04327a`):
  `CombFilter::valid_len` + `invalidate_history()`, chain Web-off path no longer memsets six
  19,201-float buffers; removed `clear_buffer`; bit-identical to fresh zeroed comb at
  44.1/48/96/384 kHz; golden unchanged. ADR-0012.
- CI: `cargo fmt --all -- --check` added and `gui-neon` included in push triggers; source
  formatted in a dedicated commit after the feature commits.
- Remaining review proposals (split `tests/dsp_correctness.rs`, pair per-band DSP values/state,
  deeper GUI section modules, held/pressed paint feedback, multiplier GUI) are not done.
- Current release-gate status (2026-12-19): `cargo test` **77 passed / 0 failed / 3 ignored**;
  `cargo clippy --all-targets -- -D warnings` pass; `cargo fmt --all -- --check` pass;
  current bundle rebuilt `2026-12-19T12:15:39Z` (7,743,488 B; clap-validator 33/0/0/11).
  Manual FL Studio PASS applies to `3b7e950` / bundle `11:02:32Z`; current bundle manual
  retest is **UNVERIFIED**.

## Remediation Phase 9 - stereo detection modes (2026-12-22)

- Branch `gui-neon` (base `66c28cf`); proposal 05 implemented under
  `knowledge/08 - Decisions/ADR-0015 Stereo Detection Modes.md`.
- Parameters: 54 → **56 (44 float + 11 bool + 1 int)**: `stereo_mode` `IntParam`
  0 Independent / 1 Linked / 2 Mid/Side (default 0); `stereo_link` 0–100 % linear 2 dp
  (default 0.0). No smoothers; snapshot once per block (`clamp(0, 2) as u8`, link / 100).
- DSP: independent path untouched and bit-exact; `LinkedDetector` (preallocated extra
  `ThreeBandCrossover` + 6 followers) drives shared mid envelopes blended per band as
  `(1 - link) * own + link * mid` with an explicit `link == 0` bit-identical branch;
  mid/side encodes `M = 0.5*(L+R)` / `S = 0.5*(L-R)` into the two processors and decodes
  wet + raw reference before `finalize_sample`; mono unchanged; invalid mode > 2 falls
  back to independent; `stereo_link` inert outside linked.
- GUI: reusable `segmented()` in `src/gui/widgets/toggles.rs`; Advanced body 64 → 90 px
  with row 3 STEREO DETECTION + Link slider (dimmed/disabled unless Linked); rows 1-2 keep
  positions.
- Presets: `ParamValue::Int(i32)` ordered before `Float`; `apply_float` accepts
  integer-coded floats; `PRESET_VERSION` stays 1; 41-key v1 fixture loads defaults; P1
  recall emits 56 balanced gestures.
- Tests: new `tests/dsp_stereo_modes.rs` (4); `rt_alloc` stereo mode/link sweep (3 total);
  robustness matrices across modes; golden 1080 cases (80 new lines, 0 removals; all 1000
  pre-Phase-9 hashes byte-identical); bench 17 cases (`linked_100` 436.34 ns, `mid_side`
  203.63 ns, independent 295.87 ns; the mid/side bench feeds L == R so S == 0).
- Gates: `cargo fmt --all -- --check` clean; `cargo clippy --all-targets -- -D warnings`
  clean; `cargo test` **103 passed / 0 failed / 3 ignored**; `cargo bench --no-run` pass;
  bundle `2026-12-22T08:00:33Z` (7,825,920 B, SHA-256
  `9368536F9B7493D03E5C0F319F6015474B9C0E2597D83EBEB4FF4AF614E1DB83`; CLAP/VST3
  byte-identical); clap-validator 33/0/0/11; preview smoke pass.
- **UNVERIFIED (owner):** interactive FL Studio pass on the Phase 9 build, 150 % Advanced
  row-3 layout, listening checks in `MANUAL_TESTS.md` §"Stereo detection modes checks".
- **Phase 10 (proposal 04 oversampling/latency) NOT started — stop before it.**

## Next

- Continue with `docs/overview/REMEDIATION_PLAN.md` Phase 10 (proposal 04 oversampling +
  latency reporting) only when the owner asks; it is the largest/riskiest phase. Phase 11
  final release gate follows it.
- Owner: interactive FL Studio 26 pass (VST3 + CLAP) on the Phase 9 bundle, including the
  stereo-mode listening checks; refresh installed copies in
  `C:\Program Files\Common Files\{CLAP,VST3}` (still `6b86cb7`) and rebuild the installer.
- Paste the original megaprompt into `docs/hardening/MEGAPROMPT.md` (still pending).
- Upstream the two nice-plug state fixes, then drop `vendor/` and `[patch.crates-io]`.
