---
title: ADR-0022 Per-Band Pump
type: adr
status: accepted
date: 2026-12-25
supersedes: []
verification: verified
verified_on: 2026-12-25
sources: [src/dsp/transientshaper.rs, src/params.rs, src/gui/mod.rs, tests/dsp_pump.rs]
---

# ADR-0022: Per-Band Pump

## Context

The owner compared the plugin with Kilohearts Transient Shaper, whose Pump attenuates the sound
directly after a transient, and asked for Pump in place of the band Gain knobs.

## Decision

- New `low_pump`, `mid_pump`, `high_pump`, 0-100 %, default 0, declared after `oversample`.
- The dip is how far the transient ratio has fallen from a held recent value, smoothed over
  8 ms; up to 18 dB; the hold follows half the band's slow release.
- The band cards show Attack, Sustain, Pump. The `*_gain` parameters stay, with sliders in
  ENVELOPE SHAPING, so existing projects and presets are unchanged.

## Consequences

- ✅ At 0 % the output is bit-identical; every earlier golden hash is unchanged.
- ✅ Measured on a test hit at 100 %: -0.1 dB at the onset, about -15 dB 70 ms later, recovered
  by 500 ms; steady tones move 0.2 dB at most.
- ⚠️ Parameter count 57 → 60; preset reference files gained the three keys.
- ⚠️ Pump has no control of its own for length; Release and the band's Slow Rel change it.

## Alternatives considered

- Remove the gain parameters: would change the sound of saved projects and presets.
- Keep the gain sliders hidden: a setting that acts but cannot be seen.

## Related

[[ADR Index]] · [[Parameter Architecture]] · [[Preset System]]
