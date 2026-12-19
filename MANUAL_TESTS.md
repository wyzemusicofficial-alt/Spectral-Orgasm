# Manual tests

Checks that cannot be automated in this environment (no DAW, no VST3/CLAP host, no
listening rig). Run after a bundled release build:
`cargo xtask bundle spectral_orgasm --release`.

Record host + format + sample rate + result. An automated `cargo test` pass does **not**
imply any of these pass.

## 1. Editor lifecycle (A1)

- [ ] Open the plugin in a host, close the editor, reopen it 3×. No panic, no blank window.
- [ ] Open a second instance in the same session; both editors work.
- [ ] Reopen after changing GUI scale (75 % / 150 % / 200 %) in the plugin UI.

## 2. VST3 view resize (readout item 14, uncertain)

- [ ] VST3: change GUI scale in the plugin; the host view resizes or degrades gracefully.
      Some hosts ignore `resizeView` — document the host/version if it fails.

## 3. Web-mode comb delay sweep (B1, click audibility)

- [ ] Load a sustained pad/drum loop, enable WEB.
- [ ] Sweep each band's Delay slider 0.1 → 50 ms and back while audio plays.
      Expected: smooth pitch/colour sweep, no clicks or zipper. Old build stepped in
      integer samples.
- [ ] Set the host to 384 kHz (if supported) and repeat at 50 ms on all bands.
      Expected: no truncation/clamping artifacts; delay time matches 50 ms.
- [ ] Automate delay from the host (ramp) — same expectation.
- [ ] Compare against tag `pre-hardening` A/B if clicks are suspected; report the host,
      buffer size and rate.

## 4. Protection stages (A2)

- [ ] DC blocker toggle on a DC-offset signal: caption ("DC blocker at input • safety clip
      at output") matches perceived behaviour.
- [ ] Safety Clip at high output gain limits peaks at ±1.0 before the ±2.0 ceiling.

## 5. Preset bar layout (known-debt #12)

- [ ] Header height/scale changes do not break the preset bar hit area; presets load/save
      from the bar at 75 %, 100 %, 150 %, 200 % scale.

## 6. Mono / stereo

- [ ] Mono instance on a mono track: output matches the stereo instance's left channel
      with the same settings (host-dependent channel config).
- [ ] Stereo instance: no audible difference between L and R with identical input.

## 6b. Phase 0 DSP correctness (pending owner confirmation)

Marked **pending** untested by the owner in FL Studio; automated Rust tests cover the
corresponding DSP paths but cannot establish listening/DAW behaviour. Run at 48 kHz, low
monitoring level, FL Studio, both formats if available, buffers 64 and 512, mono and stereo:

- [ ] Neutral instance, sweep 20 Hz–20 kHz at −20 dBFS with splits 200/4000 then 500/1000;
      compare Mix 0/50/100% around 195, 200, 610, 1000, 4000 and 4182 Hz; neutral Delta
      should be silent and become nonzero after boosting Attack on drums.
- [ ] Web delays 50 ms, feedback and mixes 50%: hit, switch off, wait 2 s in silence, switch
      on (no replay); toggle repeatedly over a sustained tone and a drum loop and listen for
      ticks; try it during solo/bypass.
- [ ] DC blocker on: play, stop, seek, restart, change rate to 96 kHz and back; no stuck
      mute. (NaN/Inf injection stays in offline Rust tests.)
- [ ] Set solo/bypass, load a copy of the legacy Clean preset and verify the chosen P1/P2
      behaviour; save and recall a named preset; save, close and reopen the DAW project and
      check automation, flags and GUI state.
- [ ] Drag In to the bottom: badge readout `-inf` and silent; same for Out; drag down and up on
      playing audio and listen for clicks; in the host's parameter value field enter `-inf`
      (the editor badge is a read-only readout, not a text field); save, close and reopen the
      project with In or Out at the bottom and confirm it is still silent.
- [ ] Automate gains, Mix, crossovers and Web on a sustained tone and on transients; compare
      live playback with an offline bounce at both buffer sizes; record any glitches per
      control.

## 6a. Per-band solo / bypass (ADR-0010)

- [ ] Click each **S** chip in turn on a sustained full-range loop. Expected: only that
      band remains after ~15 ms, no click; multiple S chips give the union.
- [ ] With a band soloed, toggle its **B** chip. Expected: same band, but raw (no attack/
      sustain/gain/comb), again with no click.
- [ ] Toggle B on a band that is **not** soloed while another band is soloed. Expected:
      the bypassed band stays silent (solo wins).
- [ ] Clear all S/B chips. Expected: sound is identical to before any chip was touched.
- [ ] Save a preset with S/B set, restart the plugin, load it. Expected: the chips and the
      sound restore. Load an older v1 preset: expected flags stay off.
- [ ] With WEB on, bypass a band. Expected: that band loses its comb colour but the other
      bands keep theirs.
- [ ] Automate a solo flag from the host. Expected: block-quantized but click-free
      transitions, no stuck band after the automation ends.

## 7. NaN / hostile input (automated coverage exists; host sanity)

- [ ] Feed a deliberately hostile signal (e.g. a plugin that emits NaN before this one)
      while toggling modes. Expected: silence, no crash, meter recovers.
