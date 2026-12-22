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

## Remediation Phase 10 - oversampling + latency reporting (2026-12-22)

- Branch `gui-neon` (base `9638df0`); proposal 04 implemented under
  [[ADR-0016 Oversampling and Latency Reporting]].
- Parameters: 56 → **57 (44 float + 11 bool + 2 int)**: `oversample` `IntParam`
  0 Off / 1 2x / 2 4x (default 0), `.non_automatable()`; JSON integer, `PRESET_VERSION` 1,
  P1 emits 57 gestures, old v1 fixture restores Off.
- DSP: new `src/dsp/oversample.rs` — two cascaded linear-phase half-band FIR stages
  (65/33 taps, Kaiser-windowed sinc, exact zero even taps, unity DC, 2x interpolation gain)
  in fixed inline ring buffers; `SpectralProcessor` upsamples L/R (or mono), runs the whole
  existing chain at `fs × factor` through the finalizer, then downsamples. Off calls the
  original path directly (bit-identical); mono channel 0; modes 0/1/2 work at internal rate;
  latency **32/40** host samples; internal-rate cap **768 kHz** (4x ≤ 192 kHz host, 2x ≤
  384 kHz, fallback to lower factor). Factor changes reconfigure rate-dependent blocks
  allocation-free; comb buffers reserve `ceil(0.05 × max_internal_rate) + 1` samples in
  `new()`/`activate()` (`update_sample_rate` is fallible), never in `process`.
- Ceiling: internal finalizer uses **1.8** while oversampling; host helper still clamps
  **±2.0** after decimation. Measured reason: internal ±2 + host clamp made the Web gate
  fail (5.65/6.65 dB); no post clamp broke robustness (2.68 > 2.0).
- Latency API verified: `ProcessContext::set_latency_samples(&self, u32)`; `SpectralOrgasm`
  reports only on change. **Third vendored nice-plug CLAP patch** (documented, no version
  bump): `Task::LatencyChanged` records `latency_changed` when deactivated instead of
  calling `host_latency.changed` outside `activate` — fixed 3 clap-validator failures.
- Measurement gate (`docs/oversampling_measurement.md`): literal 6.3 kHz = 44.1/7 aliases
  onto harmonics and peak −1 dBFS never clips; probe uses 6.173 kHz at −1 dBFS RMS.
  Results: safety-clip non-harmonic energy **+17.04 dB (2x) / +29.76 dB (4x)**; Web feedback
  0.95 +12 dB **+15.59 dB (2x) / +25.95 dB (4x)**; worst-spur improvements 19.73/30.47 and
  17.59/27.15 dB. Gate (10/15 dB) passes.
- GUI: reused `segmented()`; Advanced body 90 → 124 px with row 4 `OVERSAMPLING`
  (`OFF`/`2X`/`4X`) and `Latency: N samples`; rows 1–3 unchanged.
- Tests: new `tests/dsp_oversampling.rs` (4 + 1 ignored gate); `rt_alloc` fourth test
  (factor switch 0/1/2/invalid 3, zero allocations); robustness matrices loop all factors;
  preset round-trip/absence; golden 1160 cases (80 added / 0 removed; all 1080
  pre-Phase-10 hashes byte-identical).
- Bench 19 cases: `full_process_stereo_sample` **301.47 ns**, `oversample_2x` **674.27 ns
  (2.24×)**, `oversample_4x` **1331.03 ns (4.42×)** (+~71/125 ns resampler; 6–8 % above
  proposal ratio estimates). See `docs/bench_after.md`.
- Gates: `cargo fmt --all -- --check` clean; `cargo clippy --all-targets -- -D warnings`
  clean; `cargo test` **114 passed / 0 failed / 4 ignored**; `cargo bench --no-run` pass;
  bundle `2026-12-22T09:06:26Z` (7,830,016 B, SHA-256
  `3227341ADDA8C5DC5C66A12C9CB4325AA5E0CDCF43849177BCE83898F95BB162`; CLAP/VST3/dll
  byte-identical); clap-validator **33 success / 0 failed / 0 warnings / 11 skipped**;
  preview smoke pass (alive 6 s).
- **UNVERIFIED (owner):** interactive FL Studio 26 pass on the Phase 10 build (listening
  for pre-ringing, factor switching/host restart, PDC alignment, 4x at high host rates,
  100/150 % Advanced row-4 layout) — checklist in `MANUAL_TESTS.md`. Installed copies remain
  old; installer rebuild pending.
- **Phase 11 final release gate not started.**

## Next

- Phase 11 final release gate per `docs/overview/REMEDIATION_PLAN.md` when the owner asks:
  full gates, manual FL Studio 26 pass (VST3 + CLAP) on the current bundle including new
  Phase 10 controls (see `MANUAL_TESTS.md`), refresh installed copies in
  `C:\Program Files\Common Files\{CLAP,VST3}`, rebuild the installer.
- Standing owner items: paste the original megaprompt into
  `docs/hardening/MEGAPROMPT.md` (pending), upstream the three vendored nice-plug patches
  (`vendor/nice-plug-0.3.0/PATCHES.md`) then drop `vendor/` + `[patch.crates-io]`.
