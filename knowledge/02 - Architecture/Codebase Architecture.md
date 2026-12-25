---
title: Codebase Architecture
role: architecture
verification: verified
verified_on: 2026-12-22
sources: [Cargo.toml, src/lib.rs, src/dsp/mod.rs, src/dsp/band.rs, src/gui/mod.rs, src/presets/, xtask/src/main.rs]
---

# Codebase Architecture

Module map of the `spectral_orgasm` crate, verified against source 2026-12-22.
Single crate (no workspace); `xtask/` is a separate helper crate with its own lockfile.

## Top-level layout

```
spectral_orgasm/
├── Cargo.toml            # crate: cdylib + rlib, deps, profiles, bench registration
├── Cargo.lock
├── .cargo/config.toml    # alias: cargo xtask → run xtask/Cargo.toml
├── installer.iss         # Inno Setup (Windows installer)
├── installer_output/     # built Setup.exe artifacts
├── benches/dsp_benchmarks.rs   # criterion (harness = false)
├── src/                  # the plugin (see below)
├── xtask/                # bundler CLI: `cargo xtask bundle|bundle-macos`
├── target/               # build artifacts, bundled/, criterion/, mac_exports/
├── knowledge/            # this vault
├── AGENTS.md             # agent instructions
└── *.md                  # legacy notes (some stale — see Documentation Discrepancy Log)
```

## `src/` module tree

| Module | File(s) | Responsibility |
|---|---|---|
| crate root | `lib.rs` | `SpectralOrgasm` plugin impl: plugin metadata, I/O layouts, editor lifecycle, `process()` block loop, CLAP/VST3 export macros |
| `snapshot` (private) | `snapshot.rs` | `read(&SpectralOrgasmParams) -> ProcessingValues`: the block snapshot, the only place that maps parameters to DSP settings ([[ADR-0018 Block Snapshot Module]]) |
| `params` | `params.rs` | `SpectralOrgasmParams` (`#[derive(Params)]`) - all 60 host parameters (47 `FloatParam` + 11 `BoolParam` + 2 `IntParam`) + range/smoother/text-format helpers; `bands()` returns `BandParams` for low, mid, high ([[ADR-0021 Band Parameter View]]) |
| `dsp` | `dsp/mod.rs` | declares the seven DSP modules below | |
| `dsp::band` | `dsp/band.rs` | `BANDS`/`LOW`/`MID`/`HIGH`, `CombParams`, `BandValues` (per-band block snapshot), `BandState` (per-channel transient shaper + comb) |
| `dsp::chain` | `dsp/chain.rs` | `SpectralProcessor` (L/R owner + preallocated `LinkedDetector` + fixed-state `Oversampler`), `ChannelProcessor` (per-channel chain, `bands: [BandState; 3]`, shared `preprocess_input`/`process_preprocessed` used by linked mode), `ProcessingValues` (per-block value snapshot incl. `stereo_mode: u8` / `stereo_link: f32` / `oversample: u8`; re-exports `BandValues`/`CombParams`), `ClipParams`, private mid/side encode/decode helpers, `finalize_sample_at` (`safety_clip_sample`) + host `finalize_oversampled` |
| `dsp::oversample` | `dsp/oversample.rs` | `Oversampler` / `ChannelOversampler`, `HalfbandDesign`/`HalfbandUp`/`HalfbandDown` (65-tap and 33-tap Kaiser half-bands, polyphase rings), `Factor` resolution against the 768 kHz cap, latency constants 32/40 |
| `dsp::crossover` | `dsp/crossover.rs` | `ThreeBandCrossover` — two `LinkwitzRileyFilter` stages |
| `dsp::biquad` | `dsp/biquad.rs` | `BiquadCoeffs` (RBJ LP/HP), `BiquadFilter` (TDF-II), `LinkwitzRileyFilter` (LR4 cascade) |
| `dsp::transientshaper` | `dsp/transientshaper.rs` | `EnvelopeFollower` (one-pole, optional linear-slew curve), `TransientProcessor` (fast/slow envelope → attack/sustain gain) |
| `dsp::combfilter` | `dsp/combfilter.rs` | `CombFilter` — per-instance interpolated feedback delay line sized from the real rate (grown in `new()`/`activate()`), 20 ms glide |
| `spectrum` | `spectrum.rs` | `SpectrumAnalyzer` — GUI-thread FFT (realfft 2048, Hann) over the rtrb consumer |
| `presets` | `presets/` (`mod.rs`, `format.rs`, `factory.rs`, `library.rs`) | `Preset` JSON format, shipped presets, `PresetLibrary` (folder, list, selection; GUI thread only) |
| `gui` | `gui/mod.rs` | `SpectralOrgasmEditor` — section order, header, rack, accordions, footer |
| `gui::preset_bar` | `gui/preset_bar.rs` | `PresetBarState` - draws the preset strip and passes clicks to `PresetLibrary` |
| `gui::desktop` | `gui/desktop.rs` | `ImportDialog` (file window on its own thread) and `open_folder` |
| `gui::scale_menu` | `gui/scale_menu.rs` | `ScaleMenuState` — GUI-scale menu state + drawing |
| `gui::theme` | `gui/theme.rs` | palette, band identities, spacing constants, frames, text helpers |
| `gui::widgets` | `gui/widgets/` | knobs (`knob.rs`), sliders + columns (`slider.rs`), toggles + accordion header + integer `segmented()` selector (`toggles.rs`), badges (`badge.rs`), band card (`band_card.rs`); shared helpers re-exported from `mod.rs` |
| `gui::analyzer` | `gui/analyzer.rs` | spectrum plot, LR curve overlay, draggable crossover handles |
| bin `preview` | `bin/preview.rs` | standalone editor window with synthetic signal (dev harness) |

(Backups like `gui/mod.rs.bak` and the empty root file `Spectral_Orgasm` are leftovers — see [[Known Bugs and Technical Debt]].)

## Ownership & object graph (verified from `lib.rs`)

```
SpectralOrgasm (plugin instance)
├── Arc<SpectralOrgasmParams>          → shared with host + editor (atomics inside)
├── SpectralProcessor                  → owned by plugin, used only on audio thread
│     ├── left:  ChannelProcessor       (crossover, bands: [BandState; 3], dc_state)
│     ├── right: ChannelProcessor
│     ├── linked_detector               (mid crossover + 6 followers; linked mode only)
│     └── oversampler                   (2-channel fixed polyphase half-band state; off skips it)
├── EguiEditorState + RepaintNotifier  → editor window state (nice-plug-egui)
├── rtrb::Producer<f32>                → audio→GUI sample stream (8192 slots)
├── Arc<AtomicF32>                     → sample rate for GUI frequency axis
└── Option<SpectralOrgasmEditor>       → taken once on first editor() call
      ├── Arc<SpectralOrgasmParams>
      ├── SpectrumAnalyzer (holds rtrb::Consumer + FFT state)
      ├── Option<GuiContext>           → captured in build(), dropped in editor_closed()
      ├── PresetBarState               → PresetLibrary (GUI thread only) + ImportDialog + name text
      └── ScaleMenuState               → scale menu open flag + persisted default
```

Key lifecycle facts (verified):
- The editor struct is created **once** in `Default::default()` and `take()`n by the first
  `editor()` call — `create_egui_editor(..., self.initial_editor.take().unwrap(), ...)`.
- `activate()` stores host sample rate (shared `AtomicF32` + comb capacity reservation +
  processor re-coefficients all DSP blocks); `reset()` clears all filter/delay/envelope
  state; `process()` reports host latency when the resolved oversampling factor changes.
- Plugin framework: `nice-plug` 0.3.0 — an **nih-plug derivative**; API details should be
  confirmed in the crate, not assumed from upstream nih-plug (per repo instructions).

## Build-time artifacts (verified)

- Crate types `["cdylib", "rlib"]` — rlib so `benches/` and `bin/preview` can link the DSP.
- `nice_export_clap!(SpectralOrgasm)` + `nice_export_vst3!(SpectralOrgasm)` → one DLL
  registers as both formats (see [[Plugin Formats and Bundling]]).
- **No `build.rs`, no `.slint`/asset files** — pure Rust sources; cargo's default
  file-watching is sufficient (confirmed by `nih-plug-build-inspired-export-instructions.md`
  §2 and absence in repo).

## Related

[[Audio Signal Flow]] for how samples move through the DSP modules ·
[[GUI Architecture]] for the editor internals · [[Dependencies and Compatibility]]
for the crate graph.
