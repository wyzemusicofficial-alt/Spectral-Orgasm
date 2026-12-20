# Manual tests

Checks that cannot be automated in this environment (no DAW, no VST3/CLAP host, no
listening rig). Run after a bundled release build:
`cargo xtask bundle spectral_orgasm --release`.

Record host + format + sample rate + result. An automated `cargo test` pass does **not**
imply any of these pass.

## FL Studio release-gate run (2026-12-19)

- **Result:** **PASS** for tested build `3b7e950` (bundle `2026-12-19T11:02:32Z`, 7,742,464 B).
- **Host:** FL Studio 26.2.1, [64-bit], Windows 11.
- **Format tested:** VST3 (CLAP **UNVERIFIED**).
- **Sample rate / buffer:** 44.1 kHz and 48 kHz; 2048-sample buffer.
- **Coverage:** lifecycle, scale/resize, Web delay/toggle, DC blocker/clip, mono/stereo,
  Phase 0 gain/mix/crossover, solo/bypass, state save/restore, automation, reopened
  project. Result: all passed; no audible clicks/dropouts/stale echoes, no crashes.
- **`-inf` entry:** done through the host parameter text field, not the plugin editor
  (editor badges are read-only display, not text inputs).
- **Post-test delta:** current HEAD `55faeac` / bundle `2026-12-19T12:15:39Z` includes
  post-test commits `03af6b9`, `c04327a`, `8345f60`; manual FL verification for that
  bundle is **UNVERIFIED pending delta retest**.
- **Shorthand:** `PASS` on an item below means the tested build/host/format/rates/buffer
  recorded above. Anything not covered by that run is marked **UNVERIFIED**.

## Preset IMPORT crash fix retest (FL Studio 26, 2026-12-20)

- **Result:** **PASS** for the 2026-12-20 bundle (`src/gui/mod.rs` import-dialog threading fix).
- **Host:** FL Studio 26 (latest, owner's install), Windows.
- **Formats:** VST3 and CLAP — both PASS.
- **Coverage:** clicking **IMPORT** no longer crashes or freezes the plugin UI or the FL
  Studio host, in either format.
- **Current-bundle rebuild (2026-12-20 21:52):** `cargo xtask bundle spectral_orgasm --release`
  at HEAD `fd5f873` (source unchanged since `c851559`); `target/bundled/Spectral Orgasm.clap`
  and `.../Spectral Orgasm.vst3` are 7,777,792 B each, both newer than the last source edit
  (`src/gui/mod.rs`, 2026-12-20 20:59). clap-validator 0.4.1: **33 success / 0 failed /
  0 warnings / 11 skipped**.
- **Not covered here — owner checks still UNVERIFIED for this bundle (VST3 and CLAP):**
  - [ ] **UNVERIFIED:** Cancel the IMPORT file dialog (X / Esc) — button returns from `...`,
        nothing else changes.
  - [ ] **UNVERIFIED:** Import a valid preset `.json` — copied into the preset directory,
        preset list refreshes.
  - [ ] **UNVERIFIED:** Import a malformed `.json` — no crash, preset list unchanged.
  - [ ] **UNVERIFIED:** Repeat cancel / valid / malformed import checks in **both** VST3 and
        CLAP; record host, format and result rows.

## Installer rebuild (2026-12-20)

- **Compile:** **PASS** — `installer.iss` compiled with the Inno Setup 6 CLI bundled at
  `C:\Users\AnonGamer1\AppData\Local\Programs\Antigravity IDE\resources\app\node_modules\innosetup\bin\ISCC.exe`
  (not on PATH) against `target\release\spectral_orgasm.dll` (7,777,792 B, 2026-12-20
  21:52:18). Output: `installer_output/Spectral Orgasm Setup.exe`, 4,238,861 B, 2026-12-20
  21:57:20. The compile compressed the 21:52 DLL; no source or installer script changes.
- [ ] **UNVERIFIED (owner):** `installer.iss` header comment is still stale (mentions legacy
      `*_clap.dll` / `*_vst3.dll`); the project `opencode.jsonc` permission rule denies
      agent edits to `installer.iss`, so this needs an owner edit. `[Files]` already points
      at `target\release\spectral_orgasm.dll` (one cdylib for both formats).
- [ ] **UNVERIFIED (owner):** Install `installer_output/Spectral Orgasm Setup.exe` and verify
      CLAP + VST3 load and version 0.1.0. Not run by the agent: the installer requires
      admin rights and no host/DAW is available.

## 1. Editor lifecycle (A1)

- [x] PASS: Open the plugin in a host, close the editor, reopen it 3x. No panic, no blank window.
- [x] PASS: Open a second instance in the same session; both editors work.
- [x] PASS: Reopen after changing GUI scale (75 % / 150 % / 200 %) in the plugin UI.

## 2. VST3 view resize (readout item 14, uncertain)

- [x] PASS: VST3: change GUI scale in the plugin; the view resizes or degrades gracefully.
      (No resize failure reported on FL Studio 26.2.1.)

## 3. Web-mode comb delay sweep (B1, click audibility)

- [x] PASS: Load a sustained pad/drum loop, enable WEB.
- [x] PASS: Sweep each band's Delay slider 0.1-50 ms and back while audio plays.
      Expected: smooth pitch/colour sweep, no clicks or zipper.
- [ ] **UNVERIFIED:** Set the host to 384 kHz and repeat at 50 ms on all bands.
      Tested rates were 44.1 and 48 kHz only.
- [x] PASS: Automate delay from the host (ramp) - no clicks/artifacts reported.
- [x] N/A: Compare against tag `pre-hardening` A/B if clicks are suspected; none were
      suspected/reported in this run.

## 4. Protection stages (A2)

- [x] PASS: DC blocker toggle on a DC-offset signal: caption ("DC blocker at input,
      safety clip at output") matches perceived behaviour.
- [x] PASS: Safety Clip at high output gain limits peaks at +/-1.0 before the +/-2.0 ceiling.

## 5. Preset bar layout (known-debt #12)

- [x] PASS: Header height/scale changes do not break the preset bar hit area; presets
      load/save from the bar at 75 %, 100 %, 150 %, 200 % scale.

## 6. Mono / stereo

- [x] PASS: Mono instance on a mono track: output matched the stereo instance's left
      channel with the same settings.
- [x] PASS: Stereo instance: no audible difference between L and R with identical input.

## 6b. Phase 0 DSP correctness (FL Studio result recorded above)

The original instruction suggested 48 kHz, both formats, and buffers 64/512. The owner's
FL Studio run used VST3 at 44.1/48 kHz and buffer 2048; PASS marks apply to that
configuration and untested combinations are **UNVERIFIED**. Automated Rust tests cover
the corresponding DSP paths but cannot establish host/listening behaviour.

- [x] PASS: Neutral instance, sweep 20 Hz-20 kHz at -20 dBFS with splits 200/4000 then
      500/1000; compare Mix 0/50/100% around 195, 200, 610, 1000, 4000 and 4182 Hz;
      neutral Delta silent and becomes nonzero after boosting Attack on drums.
- [x] PASS: Web delays 50 ms, feedback and mixes 50%: hit, switch off, wait 2 s in
      silence, switch on (no replay); toggle repeatedly over a sustained tone and a drum
      loop (no ticks); tried during solo/bypass.
- [x] PASS: DC blocker on: play, stop, seek, restart; no stuck mute (at 44.1/48 kHz).
- [ ] **UNVERIFIED:** Change sample rate to 96 kHz and back with DC blocker on (not in
      the tested rate set).
- [x] PASS: Set solo/bypass, load a copy of the legacy Clean preset and verify P1 recall;
      save/recall a named preset; save, close and reopen the project and check
      automation, flags and GUI state.
- [x] PASS: In/Out dragged to bottom is silent; dragging down and up on playing audio
      produced no clicks; entering `-inf` in the host parameter text field worked; save,
      close and reopen kept In/Out silent.
- [ ] **UNVERIFIED:** Plugin editor badge displays `-inf` at the gain minimum. The tested
      build `3b7e950` predates the badge fix (`03af6b9`, current bundle manual retest
      pending).
- [x] PASS: Automate gains, Mix, crossovers and Web on a sustained tone and on transients;
      live playback matched offline bounce at buffer 2048, no glitches reported.
- [ ] **UNVERIFIED:** 64-sample and 512-sample buffer runs from the original checklist
      (only buffer 2048 was tested).

## 6a. Per-band solo / bypass (ADR-0010)

- [x] PASS: Click each **S** chip in turn on a sustained full-range loop. Expected: only that
      band remains after ~15 ms, no click; multiple S chips give the union.
- [x] PASS: With a band soloed, toggle its **B** chip. Expected: same band, but raw (no attack/
      sustain/gain/comb), again with no click.
- [x] PASS: Toggle B on a band that is **not** soloed while another band is soloed. Expected:
      the bypassed band stays silent (solo wins).
- [x] PASS: Clear all S/B chips. Expected: sound is identical to before any chip was touched.
- [x] PASS: Save a preset with S/B set, restart the plugin, load it. Expected: the chips and the
      sound restore. Load an older v1 preset: expected flags stay off.
- [x] PASS: With WEB on, bypass a band. Expected: that band loses its comb colour but the other
      bands keep theirs.
- [x] PASS: Automate a solo flag from the host. Expected: block-quantized but click-free
      transitions, no stuck band after the automation ends.

## 7. NaN / hostile input (automated coverage exists; host sanity)

- [ ] **UNVERIFIED:** Feed a deliberately hostile signal (e.g. a plugin that emits NaN
      before this one) while toggling modes. This step was not included in the FL Studio
      run record; automated Rust coverage exists in `tests/robustness.rs` and
      `tests/rt_alloc.rs`.
