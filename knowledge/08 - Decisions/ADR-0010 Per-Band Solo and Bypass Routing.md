---
title: ADR-0010 Per-Band Solo and Bypass Routing
type: adr
status: accepted
date: 2026-12-15
supersedes: []
verification: verified
verified_on: 2026-12-15
sources: [src/params.rs, src/dsp/chain.rs, src/gui/widgets.rs, src/gui/mod.rs, src/presets.rs, tests/golden/hashes.golden]
---

# ADR-0010: Per-Band Solo and Bypass Routing

## Context

The 3-band transient shaper had no way to audition one band: the only per-band controls
were Attack / Sustain / Gain, and "what does this band do?" required zeroing knobs and
restoring them from memory. There was also no per-band A/B against the unshaped crossover
signal. This was proposal 02 in `docs/proposals/` and the smallest of the five additive
designs.

Constraints carried over from the parameter contract:

- the 41 existing `#[id]`s, ranges and defaults may not change; preset v1 must keep loading;
- the audio thread must stay allocation- and lock-free;
- every new feature must be a no-op at its default so existing golden hashes stay valid;
- the GUI must not move existing controls.

## Decision

Add six additive `BoolParam`s, all default `false`:
`low_solo`, `mid_solo`, `high_solo`, `low_bypass`, `mid_bypass`, `high_bypass`
(`src/params.rs`). Parameter count is now 47 (37 float + 10 bool).

Routing semantics:

- **Solo decides audibility, bypass selects content.** Solo is non-exclusive; if any solo
  is active, only soloed bands are audible. A band can be soloed and bypassed at once
  (heard clean). A non-soloed band is silent even when bypassed.
- Bypass passes the **raw crossover band at unity**, ignoring shaper and band gain, and
  contributes nothing to the `delta` dry path (dry is unchanged).
- Every band's shaper, gain and comb still run while gated, so envelope/comb state stays
  warm and un-muting needs no re-prime.
- Targets are snapshotted per block; `ChannelProcessor` ramps them with a 15 ms linear
  per-sample crossfade (`ROUTING_RAMP_MS`) and snaps exactly on arrival. The declared
  `FloatParam` smoothers are not stepped by this plugin, so the ramp lives in the
  processor.
- **All-off is bit-identical.** `routing_active` is false while every target and current
  value is the neutral 1.0, which keeps the original `p_low + p_mid + p_high` expression.
  The default-output golden hashes are unchanged; two new configurations
  (`solo_low`, `bypass_mid`) add 80 golden cases.
- GUI: compact **S / B** chips in the top-right of each band-card header
  (`widgets::mini_toggle`), with tooltips. No existing control moved.
- Presets: `Preset::from_params` / `apply` carry the six IDs. A v1 preset omits them, so
  they load at `false`; `PRESET_VERSION` stays 1.

## Consequences

- ✅ Band auditioning and raw-vs-shaped A/B no longer require moving knobs.
- ✅ Default output and all pre-existing golden hashes are unchanged; RT-allocation test
  toggles the masks every block and still reports zero allocations.
- ⚠️ 47 host parameters (6 more automation lanes). The six flags are mainly useful from
  the GUI chips; hosts that cached the enumeration may need a rescan.
- ⚠️ Bypass with every band bypassed sums the raw crossover bands, which is not exactly
  the input (LR4 phase/allpass behaviour). This matches the existing `delta` behaviour and
  is an audition tool, not a true hard bypass.
- ⚠️ Crossfading between raw and shaped content can momentarily notch; the 15 ms ramp is
  the only control and is not exposed.
- ℹ️ Solo does not force `mix` to 100 %; `mix` and `delta` remain global.

## Alternatives considered

- **Mute-only (no bypass)** - rejected: bypass is what makes a band's contribution
  auditable against the raw split.
- **Exclusive solo (radio buttons)** - rejected: union solo is cheaper to express and
  lets low+high be isolated together; clearing the last solo restores all bands.
- **Per-sample parameter reads instead of a snapshot** - rejected: the plugin reads all
  parameters per block by design; the ramp is local state in the processor.
- **A global bypass button** - deferred: host bypass already exists and a global button
  would duplicate `mix = 0`, which is a different sound.

## Related

[[ADR Index]] · [[Parameter Architecture]] · [[Audio Signal Flow]] · [[UI Overview]] ·
`docs/proposals/02-band-solo-bypass.md` (design + original truth table)
