# Strict code-quality review

**Scope:** current source at `HEAD`, with behavior changes reviewed from `65bbb82..HEAD` (19 commits after that base). `git log --oneline -20` shows repeated hardening work in DSP, parameters, presets and tests. The source change range adds 527 lines to `src/dsp/chain.rs`, 162 to `src/params.rs`, 458 to `src/presets.rs`, and creates `tests/dsp_correctness.rs` at 2,098 lines. Later commits in range are documentation-only per `docs/hardening/HANDOFF_PHASE0.md:49-55`.

This is a maintainability review, not a behavior approval. No source was changed. Findings are ranked by impact.

## Findings

### HIGH — Web-off callback does a maximum-size history wipe

`src/dsp/chain.rs:250-280` calls `clear_buffer()` for each of three bands after the Web fade. This runs in the per-sample `ChannelProcessor` path; stereo can execute six buffer fills together. Each buffer is fixed at 19,201 floats (`src/dsp/combfilter.rs:1-10,188-191`), so the clear writes 115,206 floats per channel pair, about 460,824 bytes/0.44 MiB. The cost is bounded and allocation-free, but the point-in-time burst is part of the audio callback and `tests/rt_alloc.rs` measures allocations, not execution time (`tests/rt_alloc.rs:222-304`).

**Code-judo move:** represent stale history as invalidated in O(1), while keeping “no old echo after Web-off” semantics. Add a focused comb test and a worst-case callback benchmark. Do not hide `.fill(0)` behind another abstraction.

### HIGH — Newly added DSP test file crosses 2,000 lines without a module boundary

`tests/dsp_correctness.rs` is 2,098 lines and was introduced by the reviewed hardening range. It combines invalid-input recovery (for example `:80-357`), Web history and fade cases (`:366-632`), crossover / Mix / Delta sweeps (`:634-827,1698-2098`), gain ramps (`:828-1114`), block invariance and automation (`:1237-1695`). This crosses the skill’s 1k-line threshold and makes the test interface a file-wide set of helpers and shared state.

**Remedy:** split into behavior-focused integration test files and keep each file’s helpers local. Preserve the existing test names and golden inputs. The deletion test passes if helpers stop needing cross-topic visibility and a reader can run a single subsystem’s tests without scanning the entire sweep harness.

### HIGH — `prepare_block()` duplicates per-band × channel wiring

`src/dsp/chain.rs:445-527` explicitly computes envelope times for each band on left and right, then sets delay/feedback/mix on six combs through 18 setter calls. `src/lib.rs:151-215` also manually constructs each flat band value from individual params. Adding or changing a band property requires touching multiple lists and both channel paths; a missed assignment can silently desynchronize stereo.

**Remedy:** deepen one fixed-size band module with paired `BandValues`/`BandState`, then process three explicit bands through the same rule. Keep arrays stack-resident; no dynamic dispatch or allocation in the audio path. Do not extract thin helpers that still take separate Low/Mid/High arguments.

### MEDIUM — GUI page module remains oversized and state-heavy

`src/gui/mod.rs` is 1,311 lines. `SpectralOrgasmEditor` owns preset selection, text entry, disclosure state, crossover drag state, GUI menu state and settings (`:53-80`); `ui()` coordinates all sections (`:132-230`); section functions run through `:1309`. `widgets.rs` is 1,117 lines. This is mostly pre-existing debt: the selected recent range adds only six lines to `gui/mod.rs`, so it is not a recent regression.

**Remedy:** deepen a real section module such as preset interaction or the GUI-scale menu so it owns its small state and exposes one focused interface. Do not split every draw helper into a one-function module. The architecture report describes the deletion test.

### MEDIUM — Mono and stereo output paths duplicate finalization rules

`src/dsp/chain.rs:530-595` has separate stereo and mono implementations of wet/reference selection, output gain, finite guard, optional safety clip and final ±2 clamp. The paths must remain behaviorally aligned; current tests cover both hostile modes, but implementation changes can diverge in stage order.

**Remedy:** consider sharing a small sample-finalization function for one sample while retaining per-channel processor state and stereo handling. Only do this if it deletes duplicated decisions and remains inlineable; do not add a generic channel abstraction that complicates the hot path.

### MEDIUM — Formatter check fails and CI does not enforce rustfmt

This review’s `cargo fmt --all -- --check` exited 1 with diffs across multiple source and test files. `.github/workflows/ci.yml:1-34` runs build, test, bench compile and clippy but not rustfmt. `cargo clippy --all-targets -- -D warnings` passed. The tree is therefore lint-clean but not format-clean.

**Remedy:** format in a dedicated code-change pass and add `cargo fmt --all -- --check` to CI. The formatter output was not applied in this read-only review.

### MEDIUM — Active branch is excluded from push-triggered CI

The workflow triggers pushes only for `main` and `hardening` (`.github/workflows/ci.yml:1-6`), while the current branch is `gui-neon`. Pull requests and `workflow_dispatch` still run it, but pushes to the current branch do not.

**Remedy:** include the maintained release/development branch in the push filter, or require a PR into a covered branch before merging.

### LOW — Preset format parsing/apply paths are concentrated in a large file

`src/presets.rs` is 869 lines and grew by 458 in the review range. It contains the preset model, file operations, parameter serialization/apply, and extensive compatibility tests (`src/presets.rs:1-839`). This is below 1k and test coverage is useful; no split is mandatory yet. Watch for the next feature pushing it across the threshold. If split, give format compatibility a deep module rather than relocating helpers mechanically.

## RT and plugin-specific observations

- No allocation, lock acquisition, logging, I/O, or `unwrap()` is visible in `SpectralOrgasm::process()` (`src/lib.rs:137-234`). The host sample iterator is input-block bounded; per-band loops are fixed-size. The analyzer ring is GUI-side and has fixed 8192 capacity (`src/lib.rs:58,221-231`).
- The DSP path sanitizes non-finite input/state/output, flushes denormals, ramps gains and mode transitions, and handles sample-rate changes in `activate()` (`src/lib.rs:120-135`; `src/dsp/chain.rs:401-441,530-601`; `Cargo.toml:14`). Static and event-aligned block invariance, gain automation, hostile inputs, and allocations are tested (`tests/dsp_correctness.rs:1283-1460`; `tests/rt_alloc.rs:110-304`).
- Crossovers update coefficients per block rather than morphing; audible automation behavior is not proven (`src/dsp/chain.rs:445-455`; `knowledge/04 - Development/Known Bugs and Technical Debt.md:151-`).
- Both formats use the same parameter IDs and plugin implementation, and the vendored CLAP state fix is covered by recorded validation. VST3 host project state and host automation parity remain **UNVERIFIED** (`src/lib.rs:86-104,236-257`; `src/params.rs:65-327`; `docs/hardening/HANDOFF_PHASE0.md:48-56`; `MANUAL_TESTS.md:50-90`). No explicit latency report was found; oversampling remains a proposal.
- The latest note’s “33 passing tests” is historical. This review ran 71 passing and 3 ignored. Current tests are broad on DSP correctness but do not render the GUI, test the full host wrapper’s allocations, measure Web-clear duration, or exercise VST3 in a host.

## Oxlint skill result

**N/A: Rust-only repo.** No `package.json`, JavaScript/TypeScript sources, ESLint config, or Oxlint config was found in the source tree. The installed migration skill does not apply. Current lint setup is `.github/workflows/ci.yml:1-34` with `cargo clippy --all-targets -- -D warnings`; local clippy passed. `cargo fmt --all -- --check` failed and is absent from CI. A practical lint gap is rustfmt enforcement; a separate `cargo check --all-targets` CI step is also not explicit, though build/test/clippy exercise much of that surface.
