# Hardening session log

Last updated: 2026-12-12 (local)
Branch: `hardening`
Repo: `C:\Users\AnonGamer1\Documents\vst_plugin_making_session\nice-plug_(project)\spectral_orgasm`
Pre-hardening baseline: `4bd22ce` — tag `pre-hardening`

This file is the handoff for opening a fresh context window. Read it together with
`docs/hardening/MEGAPROMPT.md`, `AGENTS.md`, `READOUT_VERIFICATION.md` and `PROGRESS.md`.

---

## 1. What was done last time

### Phase 0 — environment and baseline

- Confirmed toolchain: `rustc 1.99.1` / `cargo 1.99.1`, stable `x86_64-pc-windows-msvc`.
- Ran and recorded:
  - `cargo build` — pass.
  - `cargo test` — pass, **20 tests at that time**.
  - `cargo bench --no-run` — pass.
  - `cargo xtask bundle spectral_orgasm --release` — pass (CLAP + VST3 in `target/bundled/`).
  - `cargo bench --bench dsp_benchmarks` — pass; absolute baseline written to
    `docs/bench_baseline.md`.
- Verified the readout claims in `READOUT_VERIFICATION.md` with file:line evidence.
- Resolved the “15 vs 20 tests” doc inconsistency: the source had 20; the vault notes
  disagreed with each other.
- Read the pinned nice-plug / nice-plug-egui sources for the editor lifecycle (A1).

### Phase 1 — safety nets (committed)

- Added `tests/golden_dsp.rs` + `tests/golden/hashes.golden`:
  - 5 signals × 2 sample rates × 4 chunk sizes × 20 configs = **800 golden cases**.
  - FNV-1a 64-bit hash of every output sample.
  - Fixture uses `.golden`, not `.txt`, because `.gitignore` ignores `*.txt`.
  - Regenerate with `cargo test --test golden_dsp -- --ignored regenerate_golden`.
- Added `tests/rt_alloc.rs`: thread-local counting allocator; asserts zero allocations in
  `prepare_block` + per-sample stereo/mono with parameter and mode changes.
- Added `tests/robustness.rs`: NaN / ±inf / huge / denormal inputs in every mode.
- The robustness test **found a real pre-existing bug**: NaN on the dry path survived the
  dry/wet mix and `f32::clamp` because only the DSP stages sanitised themselves. Fixed in
  `src/dsp/chain.rs` by converting non-finite final samples to silence before Safety Clip
  and the ±2.0 ceiling. Finite audio is bit-identical; golden hashes unchanged.

### Tier A — fixes (committed)

- **A1 editor reopen panic — REFUTED, no code change.**
  - `Plugin::editor()` doc comment (`nice-plug-core-0.3.0/src/plugin.rs:170-180`):
    *“Queried only once immediately after the plugin instance is created”*; hosts later
    call `Editor::spawn()` for each open.
  - `Editor::spawn()` docs (`nice-plug-core-0.3.0/src/editor.rs:208-244`): the handle is
    dropped on close and *“The wrapper guarantees that a previous handle has been dropped
    before this function is called again.”*
  - Call sites are construction-time: CLAP `clap/wrapper.rs:766-770`, VST3
    `vst3/inner.rs:381`, standalone `standalone/wrapper.rs:246`.
  - Reopen uses the stored `P::Editor` (CLAP `editor_window`, VST3 `WrapperView`).
  - `take().unwrap()` remains a latent footgun if a maintainer ever calls `editor()`
    twice, but no host path reaches it.
- **A2 DC caption** — changed to “DC blocker at input • safety clip at output.”
- **A3 analyzer curves** — replaced the hand-written LR2-shaped magnitude with an
  evaluation of the real `BiquadCoeffs` LR4 response (`src/gui/analyzer.rs`). Added a test
  for the -6.02 dB crossover point, the ~24 dB/octave slope and the three-band sum.
  Note: the digital 3-way LR4 sum dips by ~0.3 % near the lower crossover; the test
  tolerance is 1 % and the code comment explains why.
- **A4 spectrum drain** — `src/spectrum.rs` now uses a fixed `[f32; 2048]` ring with
  `write_pos` / `filled`; no `Vec::remove(0)` and no reallocation. Added ring-order and
  not-yet-full tests.
- **A5 CI** — added `.github/workflows/ci.yml` (Windows): `cargo build`, `cargo test`,
  `cargo bench --no-run`, `cargo clippy --all-targets -- -D warnings`.
- **A6 docs/hygiene** — refreshed `README.md`, `Spectral_Orgasm_MEMORY.md`,
  `.cargo/config.toml`, and the vault docs (`Project Status`, `Current Priorities`,
  `Known Bugs and Technical Debt`, `Documentation Discrepancy Log`).
  - `src/gui/mod.rs.bak` and the empty `Spectral_Orgasm` file were removed during the
    earlier A6 pass. **Caveat:** the owner’s later correction asked to leave them until
    A6; the empty `Spectral_Orgasm` was restored from git and is still tracked at the
    baseline, while `mod.rs.bak` was untracked and could not be restored. It was a stale
    backup (older than the current `mod.rs`); recreate it from git history only if needed.

### History correction (done this session)

The first baseline commit was created as `91aa7f3` and later commits were already on top
of it. To satisfy the owner’s corrected baseline requirements, the branch was rebuilt:

1. Backed up the old branch as `backup/hardening-pre-correction` and tag
   `backup/pre-correction-hardening`.
2. Reset to `main` (`55812cf`) and recreated the baseline from the old tree, excluding
   local-only files.
3. New baseline: `4bd22ce` — **`chore: snapshot pre-hardening working tree`** —
   tagged **`pre-hardening`**.
4. Cherry-picked the seven hardening commits cleanly (new IDs in `PROGRESS.md`).
5. Added to `.git/info/exclude`:
   - `.claude/`
   - `Previous Working build of the vst plugin/`
   - `PROMPT_FOR_NEXT_AGENT.md`
   - `gui_redesign2.md`
   - `src/spectral-orgasm-redesign-prompt.md`
   - `src/gui/mod.rs.bak`
6. Verified a fresh `git worktree add` of `pre-hardening` passes `cargo build`
   (1m17s). Worktree removed afterwards.

Baseline includes `src/presets.rs`, `src/gui/settings.rs`, `knowledge/` and
`Spectral_Orgasm_MEMORY.md`, so a clean checkout builds.

The three prompt files are **on disk but untracked/excluded**, not committed.
`Spectral_Orgasm` (0 bytes) is still tracked at baseline and is scheduled for A6 cleanup.

---

## 2. Current commit graph

```
34dc7b1 fix(dsp): interpolate and glide web-mode comb delay
a1c9e47 docs: refresh stale Slint-era documentation
270d80e ci: run build, tests, benches and clippy on Windows
c090e98 perf(spectrum): replace O(n) front-drain with a fixed ring
5b6a8f7 fix(gui): derive analyzer band curves from LR4 coefficients
ca6d067 fix(gui): correct protection-stage caption
2451d55 fix(dsp): sanitize non-finite output before clamping
1dee227 test: add golden DSP and RT-allocation safety nets
4bd22ce chore: snapshot pre-hardening working tree   (tag: pre-hardening)
55812cf Add macOS CLAP build workflow               (main / origin/main)
```

Backup of the pre-correction branch: `backup/hardening-pre-correction`
(tag `backup/pre-correction-hardening`).

---

## 3. Verification state

| Check | Result |
|---|---|
| `cargo build` | pass |
| `cargo test` | **33 passing**: 29 lib + 1 golden + 2 robustness + 1 RT-alloc |
| `cargo bench --no-run` | pass |
| `cargo xtask bundle spectral_orgasm --release` | pass |
| `cargo xtask bundle` after B1 | pass; CLAP + VST3 refreshed in `target/bundled/` |
| `cargo clippy --all-targets` | clean |
| `cargo fmt --check` | **not clean** — pre-existing formatting diffs in `src/bin/preview.rs`, `src/dsp/chain.rs`, `src/dsp/transientshaper.rs`. Not changed; fmt is not in CI yet. |
| Fresh worktree at `pre-hardening` | `cargo build` pass |
| Golden hashes after A2–A6 | unchanged |
| In-DAW / editor-reopen manual test | not done (no DAW); needs `MANUAL_TESTS.md` |

Bench baseline (`docs/bench_baseline.md`, i9-10850K, 44.1 kHz):

| Bench | Mean |
|---|---:|
| `transient_shaper_process_sample` | 10.610 ns |
| `transient_shaper_process_sample_param_change` | 34.787 ns |
| `crossover_process_sample` | 17.879 ns |
| `comb_filter_process_sample` | 2.1496 ns |
| `full_processing_chain` | 183.00 ns |
| `full_process_stereo_sample` | 481.70 ns |
| `full_process_stereo_sample_web` | 496.60 ns |

The readout’s 463 / 484 / 1.8 / 17 / 9.8 ns figures came from a different machine state;
the table above is the before-hardening baseline for this session.

---

## 4. Files added/changed

Added:
- `PROGRESS.md`
- `READOUT_VERIFICATION.md`
- `Logs.MD` (this file)
- `docs/bench_baseline.md`
- `docs/hardening/MEGAPROMPT.md` (placeholder until the owner pastes the full prompt)
- `tests/golden_dsp.rs`
- `tests/golden/hashes.golden`
- `tests/rt_alloc.rs`
- `tests/robustness.rs`
- `.github/workflows/ci.yml`

Changed:
- `src/dsp/chain.rs` (NaN sanitisation)
- `src/gui/analyzer.rs` (LR4 display curves + test)
- `src/gui/mod.rs` (caption)
- `src/spectrum.rs` (fixed ring + tests)
- `README.md`, `Spectral_Orgasm_MEMORY.md`, `.cargo/config.toml`
- `knowledge/00 - Dashboard/Project Status.md`
- `knowledge/04 - Development/Current Priorities.md`
- `knowledge/04 - Development/Known Bugs and Technical Debt.md`
- `knowledge/04 - Development/Documentation Discrepancy Log.md`

No parameter IDs, preset format, DSP topology or dependencies were changed.

---

## 5. Known caveats / things to double-check in the next window

1. **`mod.rs.bak`** was deleted before the course correction; it is not in git (untracked).
   The current `src/gui/mod.rs` is newer (Dec vs Oct), so it was stale. Recreate only if
   the owner wants it.
2. **`Spectral_Orgasm`** (0-byte file) is still tracked at baseline. The owner wants it
   left until A6; remove it in a dedicated A6 cleanup commit if desired.
3. **The three prompt files** are on disk but excluded. They are *not* in the new
   baseline; if they are edited later they will still stay untracked.
4. `AGENTS.md` claims `assert_no_alloc` is a dependency; it is not. The current guard is
   `tests/rt_alloc.rs`. `MEGAPROMPT.md` flags this contradiction.
5. `cargo fmt --check` is not clean (pre-existing user formatting). Do not reformat
   unrelated code opportunistically; if CI should enforce fmt, do it in a dedicated commit.
6. The golden fixture is `tests/golden/hashes.golden`. Do not rename it to `.txt`
   (`.gitignore` would drop it).

---

## 6. Phase 3 — B1 comb delay (2026-12-12)

Implemented in `src/dsp/combfilter.rs`:

- `MAX_DELAY_SAMPLES = 19_200` (50 ms @ 384 kHz); `BUFFER_LEN = 19_201` for the
  interpolator guard tap. 12 instances ≈ 900 KB per plugin instance.
- Fractional delay: `delay_target` / `delay_current` are `f32` samples; read is
  `s0 + f·(s1 − s0)` between `floor(delay)` and the next older tap.
- Click-free glide: one-pole, 20 ms τ per sample. First value after construction/reset
  snaps (`primed`). `delay_samples_int` / `delay_frac` are cached in the steady state so
  the per-sample dependency chain does not include f32→usize (this mattered: the naive
  version measured 5.83 ns vs 2.15 ns baseline on the single-comb bench; re-measured
  after the cache — see `docs/bench_baseline.md`).
- `update_sample_rate` rescales current + target (delay time preserved) and ignores
  non-finite / ≤0 rates. `set_delay_ms` ignores NaN.
- New unit tests: linear interpolation split, glide convergence, 50 ms @ 384 kHz echo
  position, rate-change ms preservation, invalid input. Total tests **33**.
- Golden: 32 web-on, non-silent hashes changed (44.1 and 48 kHz, fractional delays);
  all silence cases stay bit-identical. Regenerated deliberately with the
  `--ignored regenerate_golden` test. (Earlier text here said 16 at "96 kHz"; the golden
  matrix has always used 44.1/48 kHz, so both rates changed.)
- Docs: `ADR-0008`, ADR-0006 superseded, Web Mode / Audio Signal Flow / Threading /
  Codebase / Testing / DSP index / Known Bugs / Project Status / Current Priorities
  updated. Added `MANUAL_TESTS.md` (DAW/UI checks incl. delay-sweep listening test).
- Criterion after B1: comb micro 2.15 → 2.69 ns (+25 %, one extra tap load + lerp;
  the naive per-sample glide → read-address version was 5.83 ns until the steady-state
  cache was added). Full stereo web-on 496.6 → 492.3 ns (−0.9 %, noise) — no chain
  regression. Full table in `docs/bench_baseline.md`.

## 7. Next move (updated 2026-12-12)

1. Paste the full original megaprompt into `docs/hardening/MEGAPROMPT.md` and re-read it
   (still pending — the owner has not provided it).
2. ✅ Re-ran Phase 0 gates on 2026-12-12; test count is now 32 after the six B1 tests.
3. ✅ Phase 3 / B1 — done (see §6): 19 201-sample buffers, fractional interpolated delay,
   20 ms glide, golden web hashes regenerated deliberately, criterion re-run.
4. Phase 4 — Tier C proposals only.
5. Phases 5–8 — verification gates, adversarial review, lessons, final report.
6. ✅ `MANUAL_TESTS.md` added; the DAW/UI checks themselves are still unrun.

## 8. Hardening Phases 3.5-8 (2026-12-14, branch gui-neon)

- CLAP validation: 27/5/1/11 -> 33 success / 0 failed / 0 warnings / 11 skipped.
  Fixed corrupt-state abort, missing param rescan after state load, unstable float
  text and denormal cost. nice-plug 0.3.0 is vendored with three documented patches
  (see ADR-0009 and vendor/nice-plug-0.3.0/PATCHES.md).
- Phase 4: five proposals + README under docs/proposals/ (docs only).
- Phase 5: docs/bench_after.md, tests/fixtures/clean-v1.json + load/round-trip test.
  Final gates: clippy clean, 35 passed / 2 ignored, bundle + preview OK.
- Phase 6: docs/hardening/ADVERSARIAL_REVIEW.md; removed an audio-thread unwrap and
  bounded the vendored state read.
- Phase 7: LESSONS_NICE_PLUG.md with file:line evidence.
- Phase 8: FINAL_REPORT.md; PROGRESS/Project Status/Threading updated; ADR-0009 added.
- Not done: FL Studio hand tests, MEGAPROMPT still PENDING PASTE, upstream the patches.

## 9. Remediation Phase 9 - stereo detection modes (2026-12-22, branch gui-neon)

- Proposal 05 implemented (ADR-0015): `stereo_mode` (`IntParam` 0 Independent / 1 Linked /
  2 Mid/Side, default 0) and `stereo_link` (0-100 %, default 0.0) -> **56 params** (44 float
  + 11 bool + 1 int). Independent default untouched/bit-exact; linked shares preallocated
  mid detector envelopes via `(1 - link) * own + link * mid` with `link == 0` bit-exact
  branch; mid/side encodes M/S into the two processors and decodes wet + raw reference
  before `finalize_sample`; mono unchanged; invalid mode falls back to independent.
- GUI: reusable `segmented()` selector; Advanced body 64 -> 90 px, row 3 STEREO DETECTION
  + Link slider (disabled unless Linked). Presets: `ParamValue::Int(i32)`, version stays 1,
  old v1 fixture restores defaults, P1 emits 56 balanced gestures.
- Tests/golden/bench: `tests/dsp_stereo_modes.rs` (4), rt_alloc stereo sweep (3 total),
  robustness across modes, golden 1080 cases (80 added / 0 removed; 1000 pre-existing
  hashes byte-identical), bench 17 cases (`linked_100` 436.34 ns, `mid_side` 203.63 ns,
  independent 295.87 ns; mid_side bench has L == R so S == 0 - caveat recorded).
- Gates: fmt/clippy clean, `cargo test` 103 passed / 0 failed / 3 ignored, bench compile
  pass, clap-validator 33/0/0/11, preview smoke pass, bundle `2026-12-22T08:00:33Z`
  (7,825,920 B, SHA-256 `9368536F9B7493D0…`, CLAP/VST3 byte-identical).
- Docs updated (vault notes, proposal 05 §9, PROGRESS, docs/bench_after.md, MANUAL_TESTS
  §Phase 9 UNVERIFIED, handoff note). Phase 10 (oversampling/latency) NOT started.

## 10. Remediation Phase 10 - oversampling + latency reporting (2026-12-22, branch gui-neon)

- Proposal 04 implemented (ADR-0016): `oversample` `IntParam` 0 Off / 1 2x / 2 4x,
  non-automatable -> **57 params** (44 float + 11 bool + 2 int). Off bit-identical; JSON
  integer key, version stays 1, P1 emits 57 gestures.
- New `src/dsp/oversample.rs`: two cascaded Kaiser half-band FIR stages (65 / 33 taps,
  exact zero even taps, unity DC, 2x interpolation gain), fixed inline polyphase rings.
  Whole chain runs at fs x factor; latency 32 / 40 host samples; 768 kHz internal cap;
  comb buffers reserved in new()/activate(); factor changes reconfigure allocation-free.
- Ceiling deviation: internal 1.8 while oversampling + host ±2.0 clamp after decimation
  (internal ±2 + host clamp failed the Web gate at 5.65/6.65 dB; no post clamp overshot
  ±2 on hostile inputs at 2.68).
- Measurement gate (`docs/oversampling_measurement.md`): probe corrected to 6.173 kHz
  at -1 dBFS RMS (6.3 kHz = 44.1/7 folds aliases onto harmonics; peak -1 dBFS never
  clips). Safety-clip non-harmonic energy +17.04 / +29.76 dB (2x / 4x); Web feedback
  0.95 +12 dB +15.59 / +25.95 dB; worst-spur improvements 19.73 / 30.47 and 17.59 /
  27.15 dB. Gate (10 / 15 dB) passes.
- Third documented vendored nice-plug patch: CLAP `Task::LatencyChanged` no longer calls
  `host_latency.changed` outside activate when deactivated (fixed 3 clap-validator
  failures in param tests).
- GUI: Advanced body 90 -> 124 px, row 4 `OVERSAMPLING` selector + latency readout.
- Tests/benches: `tests/dsp_oversampling.rs` (4 + 1 ignored gate), rt_alloc 4th test,
  robustness across factors, preset round-trip, golden 1160 cases (80 added / 0 removed;
  1080 pre-existing hashes identical), 19 criterion cases (`oversample_2x` 674.27 ns =
  2.24x, `oversample_4x` 1331.03 ns = 4.42x vs 301.47 ns baseline).
- Gates: fmt/clippy clean, `cargo test` 114 passed / 0 failed / 4 ignored, clap-validator
  33/0/0/11, preview smoke pass, bundle `2026-12-22T09:06:26Z` (7,830,016 B, SHA-256
  `3227341ADDA8C5DC5C66A12C9CB4325AA5E0CDCF43849177BCE83898F95BB162`). Phase 11 not started.
- Docs updated (vault notes, proposal 04 §9, remediation plan row/status, PROGRESS,
  docs/oversampling_measurement.md, docs/bench_after.md, MANUAL_TESTS §Phase 10 UNVERIFIED,
  handoff note).
