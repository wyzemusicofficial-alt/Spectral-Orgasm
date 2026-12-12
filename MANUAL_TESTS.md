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

## 7. NaN / hostile input (automated coverage exists; host sanity)

- [ ] Feed a deliberately hostile signal (e.g. a plugin that emits NaN before this one)
      while toggling modes. Expected: silence, no crash, meter recovers.
