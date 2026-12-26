---
title: ADR Index
role: decisions
verification: verified
verified_on: 2026-12-22
---

# Architecture Decision Record Index

Decisions that shaped the codebase. Statuses: `accepted` (in force) · `superseded`
(replaced - kept for history) · `proposed` (not decided). New ADRs go in this folder
using [[Architecture Decision Record]] (next number = 0024).

| ADR | Decision | Status | Date |
|---|---|---|---|
| [[ADR-0001 nice-plug Framework]] | Build on `nice-plug` (nih-plug derivative) instead of upstream nih-plug | accepted | pre-vault (inferred) |
| [[ADR-0002 egui Editor Replacing Slint]] | Editor stack is `egui` via `nice-plug-egui`; Slint removed | accepted | 2025 (inferred from artifacts/docs) |
| [[ADR-0003 Lock-Free rtrb Analyzer Bridge]] | Audio→GUI spectrum data via `rtrb` SPSC ring, FFT on GUI thread | accepted | pre-vault (inferred) |
| [[ADR-0004 Explicit Rectangle GUI Layout]] | Fixed-rect manual layout instead of nested egui auto-layout | accepted | pre-vault (inferred from code comments) |
| [[ADR-0005 Single cdylib for CLAP and VST3]] | One `spectral_orgasm.dll` exports both formats | accepted | pre-vault (inferred) |
| [[ADR-0006 Preallocated Comb Delay Buffers]] | Fixed 10 000-sample comb buffers, integer delay, no interpolation | superseded by ADR-0008 | pre-vault (inferred) |
| [[ADR-0007 GUI Scale via Zoom Factor]] | GUI scaling via `egui` zoom factor + `ui.json` default, not window resize | accepted | 2026-11-12 |
| [[ADR-0008 Interpolated Smoothed Comb Delay]] | 19 201-sample comb buffers, fractional interpolated delay, 20 ms glide | accepted | 2026-12-12 |
| [[ADR-0009 Vendored nice-plug for CLAP state fixes]] | Vendor nice-plug 0.3.0 to bound/repair CLAP state load and enable FTZ | accepted | 2026-12-14 |
| [[ADR-0010 Per-Band Solo and Bypass Routing]] | Six additive bools, 15 ms routing crossfade, S/B chips; all-off bit-identical | accepted | 2026-12-15 |
| [[ADR-0011 Phase 0 DSP Correctness Hardening]] | Flat all-pass sum, phase-matched Mix/Delta, true-mute gain + 10 ms ramp, preset P1 recall; golden regen | accepted | 2026-12-18 |
| [[ADR-0012 O(1) Comb History Invalidation]] | Comb valid-length counter replaces full-buffer clear after Web fade-out | accepted | 2026-12-19 |
| [[ADR-0013 Soft Clip Limiter Stage]] | Opt-in memoryless soft-knee safety clip (`clip_soft`/threshold/knee/ceiling) behind `safety_clip`; defaults bit-identical | accepted | 2026-12-21 |
| [[ADR-0014 Global Envelope Shaping]] | Additive global time/slow scales + follower curve; ENVELOPE SHAPING accordion exposes them and the 12 multipliers; defaults bit-identical | accepted | 2026-12-21 |
| [[ADR-0015 Stereo Detection Modes]] | `stereo_mode` as `IntParam` (independent/linked/mid-side) + `stereo_link` 0-100 %; shared mid detector; M/S encode/decode; defaults bit-identical | accepted | 2026-12-22 |
| [[ADR-0016 Oversampling and Latency Reporting]] | `oversample` `IntParam` (off/2x/4x, non-automatable); two-stage Kaiser half-band FIRs (32/40-sample latency); internal 1.8 ceiling + host ±2.0; 768 kHz cap; third vendored CLAP latency patch | accepted | 2026-12-22 |
| [[ADR-0017 Window-Derived GUI Scale]] | host window size drives the zoom; fixed-size page; corner grip uses total pointer travel (amends ADR-0007) | accepted | 2026-12-22 |
| [[ADR-0018 Block Snapshot Module]] | Parameter-to-DSP translation moves out of `process()` into private `src/snapshot.rs` (`snapshot::read`); plugin-level golden and allocation tests | accepted | 2026-12-24 |
| [[ADR-0019 Preset Mapping From The Parameter Map]] | Preset save/load walk `param_map()` instead of hand lists; floats, bools, ints gesture order | accepted | 2026-12-24 |
| [[ADR-0020 Preset Library Module]] | One `PresetLibrary` owns the folder, list and selection; no lock | accepted | 2026-12-25 |
| [[ADR-0021 Band Parameter View]] | `params.bands()` groups the flat per-band parameters for the snapshot and editor | accepted | 2026-12-25 |
| [[ADR-0022 Per-Band Pump]] | Three Pump parameters replace Gain on the cards; off is bit-identical | accepted | 2026-12-25 |
| [[ADR-0023 Protobuf Preset Files]] | Presets are protobuf `.sopreset` files; JSON is converted and only read | accepted | 2026-12-27 |

> [!note] Provenance
> These ADRs were written **retroactively** during the 2026-11-10 vault establishment,
> from code and repo evidence — dates marked "inferred" were not recorded by the original
> decision-makers. The *facts* cited are source-verified; the "why" beyond what code
> comments state is marked `derived` in each ADR.

## When to write a new ADR

- Changing/adding a dependency with architectural weight (framework, GUI stack, FFT, IPC).
- Changing RT-safety strategy, threading model, or parameter/preset format.
- Changing build/bundle/export pipeline or supported formats.
- Any decision a future agent could reasonably undo and break the project.

Not ADR material: routine bug fixes, visual tweaks, doc updates (just edit the notes).
