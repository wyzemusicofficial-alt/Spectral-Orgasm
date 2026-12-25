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
- Revised 2026-12-25 after the owner's comparison: the first detector (fall of the transient
  ratio) reached only about 5 dB, and late, on a kick. Pump is now a **timed dip started by each
  hit**: 1 ms untouched, 45 ms fall to 15.5 dB, hold until 0.375 x R, linear (in dB) recovery to
  1.4 x R, where R is the band's slow release (200 ms by default).
- A hit is the fast envelope above twice its 30 ms average and above -50 dBFS, at most every 60 ms.
- The band cards show Attack, Sustain, Pump. The `*_gain` parameters stay, with sliders in
  ENVELOPE SHAPING, so existing projects and presets are unchanged.

## Consequences

- ✅ At 0 % the output is bit-identical; every earlier golden hash is unchanged.
- Measured against Kilohearts Transient Shaper (Pump 100 %, Speed at default) on the owner's kick
  loop, 29 hits, 10 ms windows: within about 2 dB from the hit to 260 ms. Steady tones are
  untouched.
- ⚠️ One dip per hit: hits closer than 60 ms do not restart it.
- ⚠️ Parameter count 57 → 60; preset reference files gained the three keys.
- ⚠️ Pump has no control of its own for length; Release and the band's Slow Rel change it.

## Alternatives considered

- Remove the gain parameters: would change the sound of saved projects and presets.
- Keep the gain sliders hidden: a setting that acts but cannot be seen.

## Related

[[ADR Index]] · [[Parameter Architecture]] · [[Preset System]]
