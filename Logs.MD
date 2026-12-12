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
| `cargo test` | **27 passing**: 23 lib + 1 golden + 2 robustness + 1 RT-alloc |
| `cargo bench --no-run` | pass |
| `cargo xtask bundle spectral_orgasm --release` | pass |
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

## 6. Next move (unchanged plan, corrected order)

1. Paste the full original megaprompt into `docs/hardening/MEGAPROMPT.md` and re-read it.
2. Re-run the Phase 0 commands and confirm 27 tests (no code changes expected).
3. Phase 3 / B1 — comb filter:
   - dynamic capacity for 50 ms at the maximum supported sample rate (the current
     10,000-sample buffer is too small above 192 kHz; 50 ms @ 384 kHz = 19,200 samples);
   - fractional/interpolated delay and/or smoothing to remove integer-jump clicks;
   - deliberately regenerate the affected web-on golden hashes and record why;
   - re-run criterion and compare against `docs/bench_baseline.md`.
4. Phase 4 — Tier C proposals only.
5. Phases 5–8 — verification gates, adversarial review, lessons, final report.
6. Add `MANUAL_TESTS.md` for DAW/UI checks that cannot be automated here.
