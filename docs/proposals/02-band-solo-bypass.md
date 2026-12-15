# Proposal 02 - Per-Band Solo and Bypass

**Status:** **implemented 2026-12-15** (commit `feat(ui): add per-band solo and bypass`).
The design below is kept as the original proposal; see §10 for what shipped and where it
deviates. Implemented alongside [[ADR-0010 Per-Band Solo and Bypass Routing]].

**Summary.** Add six additive `BoolParam`s — `low_solo`, `mid_solo`, `high_solo`, `low_bypass`,
`mid_bypass`, `high_bypass`, defaulting to `false` — so any band can be auditioned alone or taken
out of the shaper without disturbing its knobs. All-off is bit-for-bit current output; the flags
become smoothed gates inside the existing parallel sum, adding no blocks, buffers or allocations.

## 1. Problem

A 3-band transient shaper is tuned band by band, yet only per-band Attack / Sustain / Gain
(`src/gui/mod.rs:923-927`) and global `delta`/`mix` exist. Auditioning a band means zeroing knobs
and restoring them from memory, and "what does this band do?" is guesswork. **Solo** answers that
without touching a knob; **bypass** answers it for the whole chain (shaper + gain + comb) for A/B.

## 2. Current behaviour

- Crossover: two cascaded LR4 splits — low = LP4(input), then mid = LP4(rest), high = HP4(rest)
  (`src/dsp/crossover.rs:22-26`; LR4 in `src/dsp/biquad.rs:204-210`).
- Per band: shaper then gain (`src/dsp/chain.rs:145-157`); gain is `-24..+24 dB`
  (`src/params.rs:46-53`, `254-267`), converted once per block (`src/lib.rs:153-155`).
- `web_mode` inserts one post-gain comb per band (`src/dsp/chain.rs:159-164`), then bands sum into
  `wet` (`src/dsp/chain.rs:166`); `delta`/`mix` act only in the output stage
  (`src/dsp/chain.rs:307-313`; mono `334-341`).
- Values are read once per block (`src/lib.rs:143-191`) and the declared `FloatParam` smoothers are
  never consumed (no `next_step()`), so changes are block-quantized — new smoothing must live in
  the processor. `TransientProcessor::process` still ticks envelopes in near-silence
  (`src/dsp/transientshaper.rs:146-151`).

## 3. Proposed additive parameters

| Rust field    | `#[id]`       | Type        | Range | Default |
|---------------|---------------|-------------|-------|---------|
| `low_solo`    | `low_solo`    | `BoolParam` | —     | `false` |
| `mid_solo`    | `mid_solo`    | `BoolParam` | —     | `false` |
| `high_solo`   | `high_solo`   | `BoolParam` | —     | `false` |
| `low_bypass`  | `low_bypass`  | `BoolParam` | —     | `false` |
| `mid_bypass`  | `mid_bypass`  | `BoolParam` | —     | `false` |
| `high_bypass` | `high_bypass` | `BoolParam` | —     | `false` |

Built like the existing switches (`src/params.rs:237-238, 248-249`); no ID collides with the 41
existing parameters. Solo is **non-exclusive**: several solos means the union is audible (low+high
solo = low and high, mid silent). `mix` stays global, so solo does not force it to 100 %.

**Bypass ≠ gain -24 dB.** `low_gain = -24 dB` still runs the shaper and sums the band at ×0.0631 —
attenuated, not removed. Bypass passes the raw crossover band at unity, ignoring gain and shaper,
and zeroes that band's `delta` contribution; the stored gain returns on release.

## 4. Truth table

Per band, with `any_solo = low_solo | mid_solo | high_solo`:

| `any_solo` | `band_solo` | `band_bypass` | Band output                          |
|:----------:|:-----------:|:-------------:|--------------------------------------|
| 0          | 0           | 0             | shaped × gain (today's behaviour)    |
| 0          | 0           | 1             | raw band, unity gain                 |
| 1          | 1           | 0             | shaped × gain (audible solo)         |
| 1          | 1           | 1             | raw band, unity gain (audible solo)  |
| 1          | 0           | 0             | silent (not soloed)                  |
| 1          | 0           | 1             | silent (solo wins over bypass)       |

So **solo decides audibility, bypass decides content**: a bypassed band can still be soloed (heard
clean), a non-soloed band is silent even with bypass off, and there is no hidden third state.

## 5. DSP sketch

Extend `ProcessingValues` with two `[bool; 3]` masks (solo, bypass) and per-channel smoothed state,
e.g. `band_gate: [f32; 3]` and `band_mix: [f32; 3]`. Per sample, per band, **always** run the
existing chain — crossover, shaper, gain, comb — so envelope and comb state stay warm; only the
output is selected:

```
s   = band_gate[b]                 // 1.0 audible, 0.0 silent
m   = band_mix[b]                  // 1.0 processed, 0.0 raw
out = (raw_b + (processed_b - raw_b) * m) * s
wet = out_low + out_mid + out_high
```

`delta`, `mix`, `output_gain`, the NaN guard and clipping stay where they are
(`src/dsp/chain.rs:307-331`), now fed a gated `wet`. `web_mode` needs no special case: the comb is
part of `processed_b`, so bypass skips it while still advancing its delay line. `input_gain` and the
DC blocker stay pre-crossover, so `dry` — and hence `delta`/`mix` — are unaffected.

Targets are computed once per block; smoothing is a linear ~15 ms per-sample ramp whose increment is
derived from `sample_rate`, snapping exactly to the endpoint so settled values are `1.0`/`0.0`.

## 6. Real-time safety and CPU

No allocation, locks, `Vec`, `Box` or `String`: the only new state is two `f32` triples and two
`bool` triples per `ChannelProcessor`, stored inline. `BoolParam::value()` is the same atomic read
used for `delta` (`src/lib.rs:188`). Per stereo sample the extra work is ~6 mul-adds plus six
branchless ramp updates; envelopes and biquads remain dominant. All-false must keep today's exact
expression sequence so codegen and output stay identical.

## 7. Preset compatibility

`Preset::params` is a `BTreeMap<String, ParamValue>` (`src/presets.rs:32`) and `apply` only writes
keys it finds (`src/presets.rs:129-148`), so older presets leave the six parameters at `false` —
current sound. `PRESET_VERSION` (`src/presets.rs:17`) need not change. However `from_params`/`apply`
(`src/presets.rs:45-113`, `150-194`) must gain six `add_bool!`/`apply_bool!` lines or the flags are
never saved. Host state is ID-based, so old DAW sessions behave the same.

## 8. Test plan

1. **Routing truth table** (unit, `chain.rs`): drive all six mask combinations and assert band
   presence; `low_solo && high_solo` must leave mid silent.
2. **Golden hash unchanged**: fixed noise/impulse render with all masks `false`, 44.1/48/96 kHz,
   before vs after — bit-identical.
3. **Click test**: toggle each flag over a sustained sine for 1 s; max sample-to-sample delta under
   threshold, final sample exactly at the settled target.
4. **RT-allocation test**: `assert_process_allocs` with masks toggling every block must not allocate.
5. **Param bookkeeping**: `src/params.rs:342` asserts `param_map.len() == 41`; bump to 47 and re-run
   the text round-trip test.
6. **Preset round-trip**: pre-change JSON loads with flags `false`; save/reload with flags set.

## 9. Risks / open questions

- **UI placement unresolved.** Band cards hold exactly three rows (`src/gui/mod.rs:923-927`); adding
  toggles must not move existing controls, so it needs a separate design decision (e.g. header
  buttons).
- **Solo vs global `mix`:** at 50 % mix a soloed band still blends full-band dry signal; proposal is
  to keep it (predictable, `delta`/`mix` stay global) and revisit if auditioning feels confusing.
- **Crossfade dip / LR4:** raw-vs-processed blending can briefly notch (ramp time 10–25 ms is the
  knob), and with all bands bypassed the sum is the crossover sum — today's `delta` behaviour, not
  a regression, but worth an impulse test.
- **Unverified:** whether hosts caching parameter enumeration need a rescan for six new IDs, and
  whether the generated "Clean" preset (`src/presets.rs:115-126`, built from defaults) picks up the
  new fields automatically.

## 10. Implementation notes (2026-12-15)

Shipped as designed, with these concrete choices:

- **Params:** six `BoolParam`s after `delta`; `param_map.len()` is 47. `Preset::from_params` /
  `apply` carry them; `PRESET_VERSION` stays `1`, so v1 files load with all flags `false`.
  The `clean-v1.json` fixture test now checks 41 old keys against current defaults and asserts the
  six new keys are absent (hence false).
- **DSP:** `ProcessingValues` carries `solo` / `bypass` as `[bool; 3]`. `ChannelProcessor` owns
  `band_gate` / `band_mix` (`f32` triples), the targets, a `routing_step` and `routing_active`.
  `prepare_block` calls `set_routing`, which stays inactive while targets and current values are
  all neutral. `process` advances a 15 ms linear ramp (`ROUTING_RAMP_MS`, ~662 samples at 44.1 kHz)
  and uses `blend_band`, whose `mix == 1.0` / `0.0` branches keep the settled endpoints exact.
  The default branch remains the original `p_low + p_mid + p_high`.
- **GUI:** the unresolved placement question was answered with two 18×15 chips (`S`, `B`) in the
  top-right of each band-card header, painted by `widgets::mini_toggle`. Existing rows and control
  positions did not move.
- **Tests:** truth table for all 8 solo masks, bypass/solo precedence, ramp endpoint snapping,
  click bound over a solo transition, preset flag round-trip, RT-allocation with masks toggling
  every block, and two new golden configs. Existing golden hashes are unchanged (80 added lines,
  0 modified). `cargo test`: 41 passing / 2 ignored.
- **Remaining risk:** the "Clean" preset is rebuilt at manager start; an existing `Clean.json`
  written by an older build is **not** overwritten (by design), so it keeps 41 keys until the user
  resets it. Loading it sets only the old keys, leaving the new flags at their current session
  values - the same backward-compatibility rule as any v1 preset.

