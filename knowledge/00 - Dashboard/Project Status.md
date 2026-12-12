---
title: Project Status
role: status
verification: verified
verified_on: 2026-11-12
sources: [Cargo.toml, src/lib.rs, src/dsp/, src/gui/, src/gui/settings.rs, target/release/, target/bundled/, benches/dsp_benchmarks.rs]
---

# Project Status

Snapshot of what exists in the repository, verified against source on **2026-11-12**.
Update this note whenever the implementation meaningfully changes.

## ✅ Implemented and present in source

- **Plugin shell** (`src/lib.rs`): `SpectralOrgasm` implements `Plugin`, `ClapPlugin`,
  `Vst3Plugin`; stereo (2→2) and mono (1→1) I/O layouts; exports via
  `nice_export_clap!` / `nice_export_vst3!`.
- **DSP chain** (`src/dsp/`): input gain → optional DC blocker → LR4 3-band crossover →
  per-band dual-envelope transient shaper + band gain → optional per-band comb filters
  ("Web mode") → wet/dry mix (or Delta) → output gain → optional safety clip → hard clamp.
  See [[Audio Signal Flow]].
- **Hot-path optimization (2026-11-10, output-identical):** `TransientProcessor` caches
  the dB→linear gains instead of calling `powf` per sample; `CombFilter` advances its
  write pointer with increment + compare instead of a runtime-divisor integer modulo.
  Bench (corrected methodology) puts the full stereo sample at **463 ns ≈ 2 % of a core
  at 44.1 kHz**, with the removed conversion estimated at ≈ 28 % of that path
  ([[Benchmarks]]). Tests green and bundle rebuilt after the change.
- **41 host parameters** (`src/params.rs`): crossovers, per-band Attack/Sustain/Gain,
  envelope base times + 12 per-band multipliers, in/out gain, mix, Web mode, Delta,
  3×3 comb controls, Safety Clip, DC Blocker. See [[Parameter Architecture]].
- **GUI** (`src/gui/`): custom `egui` editor with header + preset bar, three band cards,
  integrated spectrum/crossover analyzer with draggable handles, utility rack, collapsible
  Web-mode and Advanced sections. Clicking the title opens a **GUI-scale menu**
  (50–200 %, "Set N% as default"); the bottom-right **corner grip** scales continuously.
  See [[UI Overview]] and [[ADR-0007 GUI Scale via Zoom Factor]].
- **Spectrum** (`src/spectrum.rs`): FFT-2048 Hann-windowed `realfft` analyzer fed by a
  lock-free `rtrb` ring buffer; runs on the GUI thread only.
- **Presets** (`src/presets.rs`): JSON presets (save/load/delete/import, versioned `v1`,
  built-in "Clean" seeded into the platform data dir), `rfd` native file dialog import.
- **GUI preferences** (`src/gui/settings.rs`): `UiSettings` persists the GUI scale to
  `<platform data dir>/ui.json`, clamped to 75–200 %, best-effort I/O (a read-only data dir
  falls back to 100 %).
- **Standalone preview** (`src/bin/preview.rs`): `cargo run --release --bin preview`
  opens the real editor in its own window with a synthetic test signal.
- **Build pipeline**: `xtask` bundler (`cargo xtask bundle` / `bundle-macos`), Inno Setup
  `installer.iss`, GitHub Actions workflow for macOS CLAP. See [[Build Guide]].
- **Tests & benches**: inline `#[cfg(test)]` modules in `transientshaper`, `combfilter`,
  `biquad`, `presets`, `gui::widgets`, `gui::settings` — **20 tests, all passing on
  2026-11-12** (`cargo test` exit 0, Rust 1.99.1 / MSVC; re-run green after the GUI-scale
  change); criterion bench `benches/dsp_benchmarks.rs` — **7 cases measured 2026-11-10**
  with corrected `black_box` methodology, including full stereo `process()`; numbers in
  [[Benchmarks]]. See [[Testing Overview]].

## 📦 Build artifacts observed in repo (derived)

- `target/release/spectral_orgasm.dll` (+ `.pdb`, import libs) — release build exists
- `target/bundled/Spectral Orgasm.clap` and `target/bundled/…/Spectral Orgasm.vst3` — bundle exists
- `target/release/preview.exe` — preview harness has been built
- `installer_output/Spectral Orgasm Setup.exe` + `.zip` — installer has been produced
- `target/criterion/…` — criterion baselines/history from the 2026-11-10 runs ([[Benchmarks]])
- Legacy leftovers: `target/release/spectral_orgasm_{clap,vst3}.dll`,
  `target/release/standalone_ui.exe` — from older build systems, **not** produced by the
  current pipeline (xtask reports them as legacy/ignored)

## ❌ Not present / not verified

- **No automated test CI** — the only workflow (`.github/workflows/build-macos.yml`) builds
  the macOS CLAP on manual dispatch; nothing runs `cargo test` or `cargo bench`.
- **No automated RT-safety enforcement** — older notes claim `assert_no_alloc`; it is *not*
  in `Cargo.toml`. Allocation-freedom of `process()` is by construction/convention only
  (see [[Threading and Real-Time Safety]]).
- **No controlled multi-run in-DAW measurement** — the owner supplied a same-project A/B
  on 2026-11-11 (Spectral Orgasm 1.3 % / 150 µs vs kHs 0.7 % / 78 µs per block, ≈ 1.9×;
  buffer inferred as 512 @ 44.1 kHz), but it is one snapshot per plugin and no
  block-level `prepare_block` measurement exists — see [[Benchmarks]].
- **No DAW/plugin-load smoke test performed by an agent** — plugin load in FL Studio was
  only observed through owner-supplied performance-monitor screenshots (2026-11-10/11).
- **No product/marketing docs** beyond the Cargo description and the YouTube homepage link.
- **Git history unreadable in this environment** (no `git` binary) — history claims in this
  vault are derived from files, not commits.

## ⚠️ Known discrepancies (docs vs. code)

The repo's older Markdown (`README.md`, `Spectral_Orgasm_MEMORY.md`, prompt files) describes
a **Slint-based** UI stack, `build.rs`, `assert_no_alloc`, `ringbuf`, `plotters` — none of
which exist in the current `Cargo.toml`/`src/`. The code is on **egui + nice-plug-egui**.
Full list: [[Documentation Discrepancy Log]].

## 🧭 Suggested next steps (proposal, not commitments)

1. ✅ **DONE 2026-11-10** — benchmark methodology fixed (`black_box` dB args) and
   comb/full-`process()` coverage added; re-baselined ([[Benchmarks]]).
2. Fix or annotate the stale `README.md` GUI/Slint sections (requires owner approval).
3. Add a CI workflow that runs `cargo test` on push.
4. Investigate suspects in [[Known Bugs and Technical Debt]].
5. Optional: block-level/amortized `prepare_block` measurement and a controlled in-DAW A/B
   (see [[Benchmarks]] gaps).
