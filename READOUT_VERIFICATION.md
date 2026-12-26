# Readout verification

Date: 2026-12-10
Branch: `hardening`
Baseline commit: `91aa7f3`

Every claim from the appended readout was checked against the source, the pinned
dependencies in `~/.cargo/registry`, or a command run on this machine. Claim status:

- **CONFIRMED** — reproduced in code / output.
- **REFUTED** — the readout's mechanism is not reachable as described.
- **UNCERTAIN** — could not be made certain in this environment.

---

## Phase 0 environment / command results

| Check | Result | Evidence |
|---|---|---|
| `cargo build` | pass | finished `dev` in 1m09s |
| `cargo test` | pass | **20 tests passed**, 0 failed; doc-tests 0 |
| `cargo bench --no-run` | pass | finished `bench` in 2m55s; benchmark executable built |
| `cargo xtask bundle spectral_orgasm --release` | pass | CLAP + VST3 bundles written to `target/bundled/` |
| `cargo bench --bench dsp_benchmarks` | pass | absolute baseline in `docs/bench_baseline.md` |
| Toolchain | `rustc 1.99.1`, stable MSVC | `rustc --version` |
| Git | branch `hardening` from dirty `main` | baseline checkpoint commit `91aa7f3` |

**Test-count inconsistency resolved:** actual count is **20**. The readout's “15 vs 20”
note refers to `knowledge/04 - Development/Current Priorities.md` (15, 2026-11-10) versus
`knowledge/00 - Dashboard/Project Status.md` (20, 2026-11-12). The source and `cargo test`
show 20.

**Benchmark baseline:** the readout's 463 / 484 / 1.8 / 17 / 9.8 ns figures are
directionally correct but from a different run. On this i9-10850K the untouched code
measures 481.7 / 496.6 / 2.15 / 17.9 / 10.6 ns. See `docs/bench_baseline.md`.

---

## Known-issues table

### A1. Editor reopen panic — **REFUTED**

Claim: `SpectralOrgasm::editor()` consumes a one-shot `initial_editor` with
`take().unwrap()`, so a host close/reopen would panic on the second call.

- The `take().unwrap()` is real: `src/lib.rs:109-117`, specifically line 116.
- The trait contract says it is called once. `nice-plug-core-0.3.0/src/plugin.rs:170-180`
  documents: *"Later the host may call `Editor::spawn()` to create an editor instance"* and
  *"Queried only once immediately after the plugin instance is created. This function takes
  `&mut self` to make it easier to move data into the `Editor` implementation."*
- `Editor::spawn()` is the per-open entry point: `nice-plug-core-0.3.0/src/editor.rs:208-244`
  says the returned handle *"will be dropped when the editor gets closed"* and *"The wrapper
  guarantees that a previous handle has been dropped before this function is called again."*
  `nice-plug-egui` implements that by spawning the egui window in `create_egui_editor`.
- The concrete call sites confirm construction-time use:
  - CLAP: `nice-plug-0.3/src/wrapper/clap/wrapper.rs:766-770` (`.plugin.lock().editor(...)`)
    inside wrapper construction.
  - VST3: `nice-plug-0.3/src/wrapper/vst3/inner.rs:381` (same construction-time call).
  - Standalone: `nice-plug-0.3/src/wrapper/standalone/wrapper.rs:246`.
- Reopening an editor uses the already-created `P::Editor` object: CLAP stores it in
  `editor: AtomicRefCell<Option<Mutex<P::Editor>>>` and creates `editor_window` on demand
  (`clap/wrapper.rs:131`, `2882-2978`); VST3 stores the same `editor` and wraps it in a
  `WrapperView` from `createView` (`vst3/wrapper.rs:733-755`).
- Therefore the host lifecycle described in the readout cannot reach a second `editor()`
  call. The `unwrap()` remains a latent footgun if a future maintainer calls `editor()`
  twice, but it is **not** a host-facing panic in this stack. Per the mission, refuted
  claims are dropped; no behaviour change was made for A1.

### A2. DC-blocker caption — **CONFIRMED**

- GUI text: `src/gui/mod.rs:1105` — “Protection stages, applied at the output.”
- DSP: `src/dsp/chain.rs:131-143` — the DC blocker runs on `dry` **before** the crossover;
  only Safety Clip is output-side (`chain.rs:319-323`).
- Text-only fix is safe.

### A3. Analyzer curves are LR2-shaped, labelled LR4 — **CONFIRMED**

- `src/gui/analyzer.rs:298-306`:
  - `lr4_db` low-pass uses `1 / (1 + r*r)`.
  - high-pass uses `r*r / (1 + r*r)`.
  - This is a second-order (LR2-like) magnitude, not the LR4 `1 / (1 + r^4)` family.
- Actual DSP is LR4: two cascaded 2nd-order Butterworth biquads
  (`src/dsp/biquad.rs:151-218`, `crossover.rs:22-26`).
- Visual-only, but the display can and should be derived from the actual coefficients.

### A4. `spectrum.rs` `Vec::remove(0)` per sample — **CONFIRMED**

- `src/spectrum.rs:62` — `self.sample_buffer.remove(0)` inside the drain loop.
- GUI-thread only; audio thread unaffected. Fix is low risk.

### A5. No CI for tests — **CONFIRMED**

- `.github/workflows/` contains only `build-macos.yml` (manual `workflow_dispatch`,
  macOS CLAP build).
- No `cargo test`, `cargo clippy`, or Windows build workflow.

### A6. Stale docs and hygiene — **CONFIRMED**

- `README.md:3` claims `Slint 1.16.1`, `slint-baseview 0.1`, `plotters`, 1216×220.
- `README.md:101-103` cites `src/gui.rs` and Slint files that do not exist.
- `Spectral_Orgasm_MEMORY.md:8,14-17,22` describes Slint, `build.rs`,
  `assert_no_alloc`, `ringbuf`, `standalone_ui`, and legacy `*_clap.dll` / `*_vst3.dll`.
- Junk present: `src/gui/mod.rs.bak` (untracked), empty 0-byte `Spectral_Orgasm`,
  `Previous Working build of the vst plugin/` (untracked binaries), `.claude/`.
- `preset_bar` magic offset confirmed at `src/gui/mod.rs:468` (`100.0 - 58.0`).

### B1. Comb-delay clicks / fixed 10k buffer — **CONFIRMED**

- `src/dsp/combfilter.rs:4-6`: `MAX_DELAY_MS = 50`, `MAX_DELAY_SAMPLES = 10_000`.
- `src/dsp/combfilter.rs:21`: `buffer: vec![0.0; MAX_DELAY_SAMPLES]`.
- `src/dsp/combfilter.rs:30-37`: integer sample count, truncating cast, no fractional delay.
- `src/dsp/combfilter.rs:59-92`: static integer read; no interpolation or smoothing.
- Arithmetic: 50 ms at 384 kHz = 19,200 samples > 10,000; the buffer cannot represent the
  maximum delay at 384 kHz. At 192 kHz it is 9,600, which fits.
- Delay changes are integer jumps, so a swept delay can click; audibility is unmeasured
  (requires DAW/listening).

### 🟨 4. Analyzer display curve — same as A3, **CONFIRMED**

### 🟨 5. No RT-safety enforcement — **CONFIRMED**

- No `assert_no_alloc` or equivalent in `Cargo.toml` / `src/`.
- `process()` is allocation-free by construction, but nothing enforces it.
- Phase 1 adds a counting-allocator test for the DSP chain; it cannot cover
  `SpectralOrgasm::process()` itself without a host `Buffer`/context.

### 🟦 9. Spectrum O(n) drain — same as A4, **CONFIRMED**

### 🟦 12. Preset bar magic constants — **CONFIRMED**

- `src/gui/mod.rs:468` derives the bar position from `ui.cursor().min.y - (100.0 - 58.0)`,
  coupled to the header backdrop at `src/gui/mod.rs:222,283`.

### 🟦 14. VST3 may ignore `resizeView` after GUI-scale change — **UNCERTAIN**

- The readout cites `nice-plug-0.3/src/wrapper/vst3/view.rs:275-281`; the path exists and
  the fallback behavior is described there, but this was **not reproduced in a host** in
  this session. It stays a manual test, not a code fix.

### Candidate hypotheses (not fixed)

- Crossover automation zipper: coefficients update once per block with no morph; unmeasured.
- Inter-sample overs after ±2.0 clamp: unmeasured.
- Mono leaves the right `ChannelProcessor` allocated but idle: true by construction,
  wasteful only; no functional issue.

---

## File-map verification

All paths in the readout file map exist in the crate and were read during this phase:

| Path | Status |
|---|---|
| `src/lib.rs` | CONFIRMED |
| `src/params.rs` | CONFIRMED |
| `src/dsp/chain.rs` | CONFIRMED |
| `src/dsp/transientshaper.rs` | CONFIRMED |
| `src/dsp/crossover.rs` | CONFIRMED |
| `src/dsp/biquad.rs` | CONFIRMED |
| `src/dsp/combfilter.rs` | CONFIRMED |
| `src/spectrum.rs` | CONFIRMED |
| `src/gui/mod.rs` | CONFIRMED |
| `src/gui/analyzer.rs` | CONFIRMED |
| `src/gui/widgets.rs` | CONFIRMED |
| `src/gui/theme.rs` | CONFIRMED |
| `src/gui/settings.rs` | CONFIRMED |
| `src/presets.rs` | CONFIRMED |
| `src/bin/preview.rs` | CONFIRMED |
| `xtask/src/main.rs` | CONFIRMED |
| `installer.iss` | CONFIRMED |
| `benches/dsp_benchmarks.rs` | CONFIRMED |
| `knowledge/` | CONFIRMED |

One readout statement about the file map is stale: `README.md` still points at
`src/gui.rs` and `ui/palette.slint`; those files do not exist. This is covered by A6.

---

## Net result

| Readout item | Verdict | Action |
|---|---|---|
| A1 editor reopen panic | **REFUTED** | none (documented) |
| A2 DC caption | CONFIRMED | text fix |
| A3 analyzer curves | CONFIRMED | derive from biquads + tests |
| A4 spectrum drain | CONFIRMED | ring buffer |
| A5 CI | CONFIRMED | add Windows CI |
| A6 docs/hygiene | CONFIRMED | refresh docs, remove verified junk |
| B1 comb delay / 384 kHz buffer | CONFIRMED | smoothed fractional delay + dynamic capacity |
| “15 vs 20 tests” | CONFIRMED inconsistency | actual 20 |
| Bench figures | CONFIRMED directionally | new baseline recorded |
| VST3 resize | UNCERTAIN | manual test only |
