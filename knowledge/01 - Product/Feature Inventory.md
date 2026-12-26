---
title: Feature Inventory
role: product
verification: verified
verified_on: 2026-12-22
sources: [src/lib.rs, src/params.rs, src/dsp/, src/gui/, src/presets/, src/gui/widgets/toggles.rs]
---

# Feature Inventory

Every user-facing feature, checked against source on 2026-12-22. "Where" points at the
code that implements it. Status uses vault conventions ([[Vault Conventions]]): all entries
below are `verified` unless marked otherwise.

## Audio processing

| Feature | Detail (verified) | Where |
|---|---|---|
| 3-band split | LR4 Linkwitz-Riley crossover; low default 200 Hz (20–500), high default 4 kHz (1k–16k); low band carries a high-split all-pass so the neutral sum is flat (D5) | `src/dsp/crossover.rs`, `src/dsp/biquad.rs` |
| Per-band transient shaping | independent Attack (−24…+24 dB) and Sustain (−24…+24 dB) per band | `src/dsp/transientshaper.rs` |
| Per-band output gain | −24…+24 dB, applied after shaping | `src/dsp/chain.rs` |
| Envelope timing | base Attack 0.1–100 ms (default 5), Release 10–500 ms (default 50) | `src/params.rs` |
| Per-band envelope multipliers | 12 params, 0.1–10× (fast default 1.0, slow default 4.0) — exposed in the ENVELOPE SHAPING accordion (one column per band) | `src/params.rs`, `src/dsp/chain.rs`, `src/gui/mod.rs` |
| Global envelope shaping | `env_time_scale` (0.25–4×, default 1) scales all follower times, `env_slow_scale` (0.5–4×, default 1) scales slow attack/release only, `env_curve` (0–1, default 0) blends exponential one-pole to linear slew; block-quantised (no smoothers); defaults bit-identical | `src/params.rs`, `src/dsp/chain.rs`, `src/dsp/transientshaper.rs` |
| Per-band solo / bypass | 6 bools; solo is non-exclusive, bypass passes the raw crossover band at unity; 15 ms click-free crossfade; all-off is bit-identical | `src/params.rs`, `src/dsp/chain.rs` |
| Web mode comb network | per-band feedback comb (delay 0.1–50 ms, feedback ±0.95, mix 0–100 %), toggled by `web_mode`; 10 ms toggle fade and one-time buffer clear (D2) | `src/dsp/combfilter.rs`, `src/dsp/chain.rs` |
| Delta monitoring | output = wet − ordered raw band reference (D4) | `src/dsp/chain.rs` |
| Dry/wet mix | 0–100 % (default 100), linear crossfade against the phase-matched raw band reference (D4) | `src/dsp/chain.rs` |
| Input / Output gain | −24…+24 dB each; exact minimum true mute (`-inf` text), shared 10 ms linear ramp (D6) | `src/lib.rs`, `src/params.rs`, `src/dsp/chain.rs` |
| Invalid-sample recovery | non-finite/overflow input×gain sanitized before DC; filter states reset/guarded per sample (D1) | `src/dsp/chain.rs`, `src/dsp/biquad.rs`, `src/dsp/combfilter.rs`, `src/dsp/transientshaper.rs` |
| DC Blocker (opt-in) | one-pole ~20 Hz cutoff on the dry path | `src/dsp/chain.rs` |
| Safety Clip (opt-in) | master enable after output gain; default is hard ±1.0 fs clamp, optional memoryless soft-knee curve via `clip_soft` with Threshold/Knee/Ceiling ([-36…0 dBFS, 0…12 dB, -36…0 dBFS]); knee 0 equals hard clamp bit-exactly | `src/dsp/chain.rs`, `src/params.rs` |
| Safety ceiling | final output bounded to ±2.0 (host helper after decimation on the oversampled path; internal loop uses 1.8 only while oversampling, then ±2.0 after decimation) | `src/dsp/chain.rs` |
| Oversampling (opt-in) | `oversample` 0 Off (default, bit-identical, 0 latency) / 1 2x / 2 4x; two cascaded linear-phase Kaiser half-band FIRs (65/33 taps) run the whole per-channel chain at `fs × factor`; latency **32 / 40** host samples reported only on change; internal rate capped at 768 kHz (4x ≤ 192 kHz host, 2x ≤ 384 kHz host, lower fallback); non-automatable | `src/dsp/oversample.rs`, `src/dsp/chain.rs`, `src/params.rs`, `src/lib.rs` |
| Stereo detection modes | `stereo_mode` 0 Independent (default, untouched bit-exact L/R path) / 1 Linked (shared mid detector; audio stays L/R; `stereo_link` 0–100 % blends `own` and `mid` envelopes per band) / 2 Mid-Side (encode L/R → M/S, process the two processors, decode wet + raw reference before clip/clamp); mode + link are block-quantised; invalid mode > 2 falls back to independent; `stereo_link` inert outside Linked; mono ignores mode/link | `src/params.rs`, `src/dsp/chain.rs`, `src/dsp/transientshaper.rs` |
| Mono + stereo | stereo uses two channel chains (independent, linked detection, or mid/side by `stereo_mode`); mono uses the left chain only and ignores the stereo params | `src/lib.rs`, `src/dsp/chain.rs` |
| Silence-safe envelopes | envelopes keep decaying during silence so the first hit after silence is detected | `src/dsp/transientshaper.rs` |

## Editor / GUI

| Feature | Detail (verified) | Where |
|---|---|---|
| Editor window | 1180×820 logical, resizable with that as minimum; egui via baseview | `src/lib.rs` |
| Live spectrum | FFT 2048, Hann window, −80…+12 dB bins, log-frequency plot 20 Hz–20 kHz | `src/spectrum.rs`, `src/gui/analyzer.rs` |
| Crossover response overlay | LR4 magnitude curves for the 3 bands drawn over the spectrum | `src/gui/analyzer.rs` |
| Draggable crossover handles | click-drag near a handle line sets `low_freq`/`high_freq`; guards keep low < high−100 Hz | `src/gui/analyzer.rs` |
| Band cards | three cards with 3 knobs each (Attack/Sustain/Pump; band Gain is in ENVELOPE SHAPING), live band-range subtitle, and S / B chips (solo / bypass) | `src/gui/mod.rs`, `src/gui/widgets/band_card.rs` |
| Utility rack | Envelope times, In/Out/Mix sliders, WEB + Δ toggles | `src/gui/mod.rs` |
| Web controls panel | collapsible; 3 columns × (Delay/Feedback/Mix) | `src/gui/mod.rs` |
| Envelope shaping panel | collapsible; row 1 Time Scale / Slow Scale / Curve; row 2 LOW/MID/HIGH BAND columns with Fast Atk / Fast Rel / Slow Atk / Slow Rel multipliers | `src/gui/mod.rs` |
| Advanced panel | collapsible, 124 px body; row 1 Safety Clip + DC Blocker; row 2 Soft Clip + Threshold/Knee/Ceiling sliders (disabled/dim while Safety Clip is off); row 3 STEREO DETECTION segmented selector (INDEPENDENT / LINKED / MID/SIDE) + Link slider (disabled/dim unless Linked); row 4 OVERSAMPLING segmented selector (OFF / 2X / 4X) + `Latency: N samples` readout | `src/gui/mod.rs`, `src/gui/widgets/toggles.rs` |
| Preset bar | dropdown load, name+SAVE, DELETE, IMPORT (native `rfd` dialog) | `src/gui/mod.rs` (`preset_bar`) |
| Knob interaction | drag = adjust (frame-rate independent), shift = fine, right/double-click = reset | `src/gui/widgets/knob.rs` |
| Keyboard / focus interaction | Tab or pointer-click reaches sliders, toggles, the segmented selector and accordion headers with a visible focus outline; sliders nudge with Arrow keys (1 % normalized, Shift 10 %), keep arrow keys on the focused slider (focus lock filter), and Home/End jump to range ends; toggles/headers activate with Space/Enter; `segmented` selects by click and steps with Arrow keys (±1 clamped) / Home / End | `src/gui/widgets/` |
| Footer hint | "DRAG TO ADJUST • DOUBLE-CLICK TO RESET • SHIFT FOR FINE TUNE" + version | `src/gui/mod.rs` |
| ~60 fps repaint | `request_repaint_after(16 ms)` while open | `src/gui/mod.rs` |

## Presets & persistence

| Feature | Detail (verified) | Where |
|---|---|---|
| JSON preset format | versioned (`version: 1`), pretty-printed, all 60 params as float/bool/int map (`stereo_mode` and `oversample` written as integers, `stereo_link` as a float; float knobs also accept integer-coded JSON); apply restores defaults first then overlays typed keys (P1, D3) | `src/presets/format.rs` |
| Storage location | `ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm")` → `data_dir()/presets` | `src/presets/library.rs` |
| Built-in "Clean" preset | seeded once; stays deleted if deleted, never overwritten if user replaced it | `src/presets/library.rs`, `src/presets/format.rs` |
| Import | copies arbitrary `.json` into the preset dir via file dialog | `src/presets/library.rs`, `src/gui/preset_bar.rs` |
| Version guard | refuses preset files newer than supported `PRESET_VERSION` | `src/presets/format.rs` |

## Distribution

| Feature | Detail (verified) | Where |
|---|---|---|
| Single-DLL dual format | one `spectral_orgasm.dll` installs as both `.clap` and `.vst3` | `xtask/src/main.rs`, `installer.iss` |
| Bundler | `cargo xtask bundle [spectral_orgasm] --release` → `target/bundled/` | `xtask/src/main.rs` |
| Windows installer | Inno Setup script → `installer_output/Spectral Orgasm Setup.exe` | `installer.iss` |
| macOS CLAP | `cargo xtask bundle-macos --release [--arch …]` (universal via `lipo`) | `xtask/src/main.rs` |
| CI | manual-dispatch GitHub Actions build of macOS CLAP artifact | `.github/workflows/build-macos.yml` |
| Standalone GUI preview | `cargo run --release --bin preview` (dev tool, not shipped) | `src/bin/preview.rs` |

## Not implemented (verified absence)

- No look-ahead limiter or stereo-linked *limiting*; linked detection only shares the
  transient-shaper envelopes. The opt-in soft-knee safety clip is memoryless, per-channel
  and sample-peak only (inter-sample overshoots remain); oversampling mitigates aliasing
  around the chain but its linear-phase FIRs add pre-ringing (owner listening check
  UNVERIFIED) and there is no minimum-phase option.
- No true-peak detection, no sidechain input and no external mid/side send/return (mid/side
  is an internal processing mode); `SysExMessage = ()`, no MIDI handling.
- No A/B states, undo history, or dashed-value/gesture UI beyond `ParamSetter` begin/set/end.
- The global envelope-shaping controls, per-band multipliers, stereo mode/link and
  `oversample` declare no smoothers: they are read once per block (block-quantised changes;
  no crossfade between stereo modes/oversampling factors; factor changes request a host
  restart for latency).
- In mid/side, Web-mode combs shape the M and S axes (they are per-channel state), not
  decoded L/R; mono hosts have `S == 0` and do not hear side processing.
