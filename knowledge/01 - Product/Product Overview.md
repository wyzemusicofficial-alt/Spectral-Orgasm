---
title: Product Overview
role: product
verification: verified
verified_on: 2026-11-10
sources: [Cargo.toml, src/lib.rs, src/gui/mod.rs]
---

# Product Overview

**Spectral Orgasm** is a real-time audio effect plugin for DAWs, distributed as **VST3 and
CLAP** for Windows (plus a macOS CLAP build path). It splits the incoming audio into three
frequency bands and reshapes each band's transient (attack) and sustain content
independently — a **3-band transient shaper** — with an optional comb-filter "Web mode"
network for tone-colouring.

## Identity (verified from `Cargo.toml` / `src/lib.rs`)

| Field | Value |
|---|---|
| Crate | `spectral_orgasm` v0.1.0, edition 2021 |
| License | GPL-3.0-only |
| Author / vendor | Wyz3Music (`wyzemusicofficial@gmail.com`) |
| Homepage | https://www.youtube.com/@wyzemusic_official |
| CLAP ID | `com.wyz3music.spectral-orgasm` |
| VST3 class ID | `SpecOrgasmPlugin` (ASCII, 16 bytes) |
| CLAP features | AudioEffect, Stereo, Mono |
| VST3 subcategory | Fx |
| Cargo description | "a plugin that makes you feel orgasm from any sound by using this effect" |
| CLAP description | "A 3-band transient shaper" |
| UI subtitle | "3-Band Transient Shaper • by Wyz3Music" |

> [!note] Product vision
> The only authoritative statement of intent is the Cargo/CLAP description quoted above.
> The vault does **not** invent further marketing claims, target genres or positioning —
> anything beyond this is `proposal` and marked as such.

## Positioning in one sentence (derived)

A dark-themed studio effect for shaping the punch/sustain balance of drums, buses or full
mixes band-by-band, with a live spectrum view where crossover points are dragged directly.

## What the user gets (verified from source)

1. Three band cards (LOW / MID / HIGH) each with **Attack**, **Sustain** and **Gain** knobs.
2. A **live FFT spectrum** panel with the three crossover response curves drawn on top and
   **draggable crossover handles** (low: 20–500 Hz, high: 1–16 kHz).
3. Envelope time controls (Attack 0.1–100 ms, Release 10–500 ms) with hidden per-band
   multiplier overrides in the parameter list (see [[Parameter Architecture]]).
4. Output section: Input Gain, Output Gain, Dry/Wet Mix.
5. **WEB** toggle: enables a per-band comb-filter network (delay/feedback/mix per band,
   collapsible "WEB MODE CONTROLS" panel).
6. **Δ (Delta)** toggle: outputs *wet − dry* only, for listening to what the plugin changes.
7. **Advanced** panel: Safety Clip (±1 fs hard clip) and DC Blocker (~20 Hz) toggles.
8. **Presets**: save / load / delete / import JSON presets, with a built-in "Clean"
   factory preset that restores defaults.
9. Mono and stereo operation; processing is per-channel (L/R run identical, independent
   DSP chains).

## Formats & requirements (verified)

- Windows 10/11 x86_64 primary target; macOS universal CLAP build available via
  `cargo xtask bundle-macos` or the GitHub Actions workflow. See [[macOS CLAP Build]].
- Rust stable toolchain (README states 1.70+; unverified in this session).
- Host must support VST3 or CLAP (FL Studio, Ableton, Reaper mentioned in README).

## Related

[[Feature Inventory]] for the exhaustive feature list · [[Project Status]] for what is
actually built · [[Current Priorities]] for where development is heading.
