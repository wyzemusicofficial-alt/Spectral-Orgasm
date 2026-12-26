---
title: Dependencies and Compatibility
role: architecture
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, Cargo.lock, xtask/Cargo.toml]
---

# Dependencies and Compatibility

Declared dependencies (`Cargo.toml`) with locked versions (`Cargo.lock`, 2026-11-10).
**Do not bump these casually** — see compatibility notes per crate.

## Runtime dependencies

| Crate | Declared | Locked | Role | Compatibility notes (verified/known) |
|---|---|---|---|---|
| `nice-plug` | 0.3 | 0.3.0 | plugin framework (nih-plug **derivative**: params, CLAP/VST3 export, host context) | API resembles nih-plug but is a distinct codebase — verify against the crate, not upstream docs (repo instruction file). Pulls `nice-plug-core` 0.3.0 and transitive `baseview` 0.3.2. |
| `nice-plug-egui` | 0.4 | 0.4.0 | egui editor host (`create_egui_editor`, `EguiEditorState`, `RepaintNotifier`, `EguiWindow` for preview) | Ties the editor to a specific `egui` minor version + `baseview`; upgrade both together. Re-exports `baseview` used by `preview.rs`. |
| `egui` | 0.36 (`default_fonts`) | 0.36.1 | immediate-mode GUI primitives | All GUI code uses egui 0.36 APIs (`CornerRadius`, `StrokeKind`, `Frame::new()`); an egui bump is a code-migration. |
| `realfft` | 3.5 | 3.5.0 | real-valued FFT (`RealFftPlanner`, 2048) for the analyzer | GUI-thread only. |
| `atomic_float` | 1.1 | 1.1.0 | `AtomicF32` — shared sample rate (and usable for RT-safe floats) | Lock-free by design. |
| `rtrb` | 0.3.3 | 0.3.5 | SPSC ring buffer audio→GUI (8192 slots) | **The** cross-thread channel; lock-free, drop-on-full. |
| `num-complex` | 0.4 | 0.4.6 | `Complex<f32>` bins for FFT output | Version must stay compatible with realfft's `num-complex` major. |
| `directories` | 5.0 | 5.0.1 | platform data dir for presets (`com.Wyz3Music.Spectral Orgasm`) | Preset path depends on it — changing major moves the user's preset folder. |
| `rfd` | 0.14 | 0.14.1 | native file dialog (preset import) | GUI thread only (blocking dialog is fine there). |
| `serde` + `serde_json` | 1.0 / 1.0 | 1.0.228 / 1.0.145 | `ui.json` and reading legacy JSON presets | No longer writes presets. |
| `prost` | 0.14 | 0.14.6 | `.sopreset` encode/decode | Passively maintained upstream (bug and security fixes only). Wire compatibility is set by `src/presets/preset.proto` ([[ADR-0023 Protobuf Preset Files]]). |
| `anyhow` | 1.0 | 1.0.104 | error plumbing in presets/preview | |

## Dev dependencies / tooling

| Crate | Locked | Role |
|---|---|---|
| `criterion` | 0.8.2 | `benches/dsp_benchmarks.rs` (`harness = false`) |
| `prost-build` | 0.14.6 | build dependency: Rust types from the preset schema |
| `protox` | 0.10.0 | build dependency: compiles `.proto` in Rust, so no `protoc` install |
| `xtask` (separate crate, no deps) | — | bundler CLI, own `Cargo.lock`/`target/` |

**Notable absences (verified):** no `assert_no_alloc` (older notes claim it — stale),
no `ringbuf` (replaced by `rtrb`), no `plotters`/`spectrum-analyzer` (analyzer draws with
raw egui), no `slint*` anywhere. See [[Documentation Discrepancy Log]].

## Profiles (verified from `Cargo.toml`)

```toml
[profile.release]   lto = "thin", strip = "symbols"
[profile.profiling] inherits = "release", debug = true, strip = "none"
```

- `release` — shipping builds (bundle + installer use it).
- `profiling` — same optimization but with symbols for perf tools; select via
  `cargo xtask bundle --profiling` or `cargo build --profile profiling`.

## Toolchain & targets

- Edition 2021; MSVC toolchain implied by the Windows VST3/CLAP artifacts
  (`x86_64-pc-windows-msvc`). README claims Rust stable 1.70+ (unverified here;
  installed toolchain on this machine: 1.99.1).
- macOS cross-targets used by the bundler: `aarch64-apple-darwin`,
  `x86_64-apple-darwin` (universal via `lipo`), see [[macOS CLAP Build]].
- Transitive windowing: `baseview` 0.3.2, `raw-window-handle` 0.6.2 (locked) — any
  `raw-window-handle` 0.5/0.6 mismatch between baseview and editor crates is a known
  class of breakage in this stack; the older dual-handle bridge mentioned in
  `Spectral_Orgasm_MEMORY.md` belonged to the previous Slint stack (gone now).

## Framework compatibility rules (constraints)

1. `nice-plug` and `nice-plug-egui` are version-paired with the export macros
   (`nice_export_clap!`/`nice_export_vst3!`) and the editor type — bump as a set, rebuild,
   and re-verify bundling (`nih-plug-build-inspired-export-instructions.md`).
2. Because one `cdylib` serves both formats, a framework bump affects **both** CLAP and
   VST3 simultaneously ([[ADR-0005 Single cdylib for CLAP and VST3]]).
3. Keep `crate-type = ["cdylib", "rlib"]` — benches and `bin/preview` link the rlib.
4. Preset IDs (`#[id = …]`) are part of the **on-disk preset format** — never rename
   casually ([[Parameter Architecture]]).

## Related

[[Codebase Architecture]] · [[Build Guide]] · [[ADR-0001 nice-plug Framework]] ·
[[Testing Overview]]
