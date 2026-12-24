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
- **Post-test delta:** HEAD `55faeac` / bundle `2026-12-19T12:15:39Z` includes post-test
  commits `03af6b9`, `c04327a`, `8345f60`; that delta retest is superseded by the
  2026-12-20 manual PASS on the latest bundle below.
- **Shorthand:** `PASS` on an item below means the tested build/host/format/rates/buffer
  recorded above. Anything not covered by that run is marked **UNVERIFIED**.

## Preset IMPORT crash fix retest (FL Studio 26, 2026-12-20)

- **Result:** **PASS** for the latest 2026-12-20 bundle (`6b86cb7`, DLL 7,775,232 B,
  SHA-256 `1B1ED22F2BB91317…`, 22:32:14) as well as the earlier import-dialog fix build.
- **Host:** FL Studio 26 (latest, owner's install), Windows.
- **Formats:** VST3 and CLAP — both PASS.
- **Coverage:** owner manual retest of the latest build in FL Studio 26 — both VST3 and CLAP
  work perfectly fine with no issues reported, including preset **IMPORT** (no crash/freeze
  in plugin or host).
- **Owner manual pass builds:** PASS first recorded on the 2026-12-20 20:58 import-fix
  build; **reverified PASS on the 22:32 Phase 3/4 refactor build** (the build installed in
  `Program Files\Common Files\CLAP` and `...\VST3`).
- **Current-bundle state (2026-12-20 22:32):** after the Phase 3 test split and Phase 4 DSP
  refactor, HEAD `6b86cb7`; `target/release/spectral_orgasm.dll`,
  `target/bundled/Spectral Orgasm.clap` and `.../Spectral Orgasm.vst3` are all 7,775,232 B,
  SHA-256 `1B1ED22F2BB91317…`, timestamp 2026-12-20 22:32:14 (newer than the last source
  edit, 22:25:09). `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`
  and `cargo test` were re-run at this HEAD: 77 passed / 0 failed / 3 ignored.
  `clap-validator` was not re-run on this rebuild (not on PATH in this session; the
  33 success / 0 failed / 0 warnings / 11 skipped result belongs to the earlier 21:52
  bundle).
- **Installed copies refreshed (2026-12-20 23:06):**
  `C:\Program Files\Common Files\CLAP\Spectral Orgasm.clap` and
  `C:\Program Files\Common Files\VST3\Spectral Orgasm.vst3\Spectral Orgasm.vst3` now match
  the repo DLL byte-for-byte (7,775,232 B, SHA-256 `1B1ED22F2BB91317…`). Note: the installed
  VST3 is the flat file under the `.vst3` folder, while `installer.iss` targets
  `...\Contents\x86_64-win\Spectral Orgasm.vst3`.
- [x] **PASS (owner manual retest, FL Studio 26):** preset **IMPORT** in both VST3 and
      CLAP on the latest bundle (`6b86cb7`, `1B1ED22F…`) — no issues reported.

## Installer rebuild (2026-12-20)

- **Compile:** **PASS** — `installer.iss` compiled with the Inno Setup 6 CLI bundled at
  `C:\Users\AnonGamer1\AppData\Local\Programs\Antigravity IDE\resources\app\node_modules\innosetup\bin\ISCC.exe`
  (not on PATH) against `target\release\spectral_orgasm.dll` (7,775,232 B, 2026-12-20
  22:32:14, SHA-256 `1B1ED22F2BB91317…`). Output: `installer_output/Spectral Orgasm Setup.exe`,
  4,237,070 B, 2026-12-20 23:05:38; `installer_output/Spectral Orgasm Setup.zip` refreshed
  23:05:53 (3,757,421 B) with the same exe. The compile compressed the 22:32 DLL; no source
  or installer script changes.
- [ ] **UNVERIFIED (owner):** `installer.iss` header comment is still stale (mentions legacy
      `*_clap.dll` / `*_vst3.dll`); the project `opencode.jsonc` permission rule denies
      agent edits to `installer.iss`, so this needs an owner edit. `[Files]` already points
      at `target\release\spectral_orgasm.dll` (one cdylib for both formats).
- [ ] **UNVERIFIED (owner):** Install `installer_output/Spectral Orgasm Setup.exe` and verify
      CLAP + VST3 load and version 0.1.0. Not run by the agent: the installer requires
      admin rights and no host/DAW is available.

## GUI runtime checks - preview harness (2026-12-21)

**Not a DAW run.** `cargo build --release --bin preview`, editor in its own window at
1180x820 (100 %), synthetic spectrum fed through the ring buffer. Screenshots and synthetic
pointer/keyboard input were driven against the live window. The bundle was rebuilt after
these checks (see [[Project Status]]).

- [x] PASS: Gain In/Out at minimum show the `-inf` badge in the editor (In dragged to the
      bottom; badge read `-inf`).
- [x] PASS: Slider track single click jumps to the pointer (In clicked at ~25 % read
      `-11.96 dB`); drag to minimum works; double-click resets to `0.00` with the handle
      back at centre.
- [x] PASS: 200 % zoom via the title menu: window requested 2360x1421 px (height clamped
      by the OS on a 1440p screen); the ScrollArea scrolls to the footer
      (`DRAG TO ADJUST ...` + version) with no clipped widgets. The preset dropdown hit
      area still works at 200 % (opened by clicking the scaled position).
- [x] PASS: A 67-character preset name is ellipsized inside the 170 px dropdown/list
      field; a 60-character name typed into the preset name field scrolls/clips inside its
      own rect and does not overlap SAVE/DELETE. (Before the Phase 6 fix the list row and
      selected name ran across the band header and the wordmark.)
- [x] PASS: Hover / pressed / disabled visuals read clearly at 100 % and 150 %: knob
      rim+arc, pill border, slider fill+handle halo, mini toggle, `toggle_in` and
      accordion header all change on pointer-down; disabled DELETE does not react to
      hover or press.
- [x] PASS (qualitative): analyzer updates on the synthetic signal (two captures 500 ms
      apart differ across the plot). Preview CPU was ~48 % of one core (release build,
      110 MB working set) with the synthetic FFT + 60 Hz repaint; this is a preview-harness
      figure, not a host/audio measurement. Do not change the 16 ms cadence without
      profiling a representative host.
- [ ] **UNVERIFIED (owner):** interactive FL Studio pass on the Phase 6 build: audio
      listening, host-driven 200 % resize, and the editor `-inf` badge on the final
      bundle.
- [ ] **UNVERIFIED:** pressed states under a non-100 % system DPI (only preview zoom at
      100 % / 150 % / 200 % was exercised).

## Soft-clip GUI checks - preview harness (2026-12-21)

**Not a DAW run.** Release `preview.exe` rebuilt after Phase 7; synthetic spectrum only.
Checked at **100 %** (1180×900 physical client so the open Advanced body fits unscrolled)
and **150 %** (`ui.json` `{"scale": 1.5}`, 1770×1350 physical client; script restored
`ui.json` afterwards).

- [x] PASS: With SAFETY CLIP off, all four row-2 controls (SOFT CLIP, Threshold, Knee,
      Ceiling) paint dimmed and ignore clicks; screenshots after clicking SOFT CLIP and the
      Threshold track are identical to the initial disabled state.
- [x] PASS: Clicking SAFETY CLIP turns it ON and brightens the whole row-2 controls;
      clicking SOFT CLIP toggles `SOFT CLIP: ON`.
- [x] PASS: Threshold/Knee/Ceiling sliders respond to clicks and display
      `-24.44` / `4.74` / `-25.42` at the tested positions, with the 150 % layout showing
      the same values.
- [x] PASS: At both 100 % and 150 % row 1 (SAFETY CLIP, DC BLOCKER) keeps its original
      position and the row 2 labels/tracks/badges do not overlap. At the default 1180×820
      window the 64 px Advanced body pushes row 2 just below the fold; the page ScrollArea
      scrolls to it without clipping.
- [ ] **UNVERIFIED (owner):** interactive FL Studio pass on the Phase 7 bundle (see §6c).

## Envelope shaping GUI checks - preview harness (2026-12-22)

**Not a DAW run.** Release `preview.exe` rebuilt after the Phase 8 focus fix; synthetic
spectrum only, **100 %** scale, 1180×900 client. Script restored `ui.json` afterwards.

- [x] PASS: The ENVELOPE SHAPING accordion is closed by default; clicking its header opens
      row 1 (Time Scale / Slow Scale / Curve) and the 12 per-band multipliers grouped
      LOW/MID/HIGH (Fast Atk / Fast Rel / Slow Atk / Slow Rel).
- [x] PASS: Clicking the Time Scale track jumps to the pointer (`3.31`), paints the neon
      focus ring around the track (verified on a 4× crop), and keeps focus: ArrowLeft ×2
      steps to `3.25`, Home jumps to `0.25`, End to `4.00`; arrow keys adjust the focused
      slider instead of moving focus to a neighbouring control.
- [x] PASS: Clicking the Curve track jumps to `0.85`; clicking LOW Slow Atk jumps to `5.17`.
- [x] PASS: Mouse-wheel scroll reaches the bottom multiplier row and footer; scrolling back
      up restores the panel.
- [x] PASS: Clicking the accordion header (while open) closes it and retains focus; Space
      reopens it and a second Space closes it again (the script's `space_closed` /
      `space_reopened` screenshots are inverted relative to the actual state).
- [ ] **UNVERIFIED:** 150 % layout/focus ring for the new accordion (only 100 % exercised
      in this run).
- [ ] **UNVERIFIED (owner):** interactive FL Studio pass on the Phase 8 build — open and
      adjust all 15 controls in VST3 and CLAP, audition global time/slow scaling and curve
      character, confirm pointer-click + keyboard focus in the host window, save/reopen
      presets, automate the 3 new params, and recall an old v1 preset.

## Stereo detection modes checks - Phase 9 (2026-12-22)

Automated Rust tests cover the numeric behaviour (default bit-exactness, linked shared
gain, mid/side reduction, mono invariance, presets, robustness, zero allocations); no
interactive GUI or DAW audition run has been recorded for the Phase 9 build.

- [x] PASS (smoke only): `target/release/preview.exe` (rebuilt after Phase 9) launched and
      stayed alive > 8 s, then stopped cleanly. No visual inspection of the new row-3
      controls was recorded.
- [ ] **UNVERIFIED (owner):** Open the ADVANCED accordion at 100 % and 150 %: rows 1-2 keep
      their positions; row 3 shows `STEREO DETECTION` (`INDEPENDENT` / `LINKED` / `MID/SIDE`)
      + `Link`. `Link` is dimmed and ignores clicks in Independent and Mid/Side, and
      brightens/responds only in Linked. Click each segment, use Arrow keys / Home / End
      with focus, and check the focus ring.
- [ ] **UNVERIFIED (owner):** L-only transient on a percussive loop: in INDEPENDENT the
      transient pulls the image left; switch to LINKED and set Link to 100 % — per-band gain
      is shared so the image holds centre (audio amplitude stays L/R, not collapsed to mid).
      Sweep Link 0 → 100 % while playing and listen for clicks/zipper.
- [ ] **UNVERIFIED (owner):** Switch `INDEPENDENT` → `LINKED` → `MID/SIDE` while audio plays
      (VST3 and CLAP, 44.1/48 kHz); confirm no crash/NaN and note whether the abrupt mode
      switch clicks (mode/link changes are block-quantised, no crossfade).
- [ ] **UNVERIFIED (owner):** MID/SIDE on real stereo material (pads/drum loop): M and S
      are shaped separately; check the result is intentional, and that Web-mode combs shape
      the M/S axes (side comb delays can decorrelate the image). Switch the track/instance
      to mono (mono fold-down): `S == 0`, so side processing is not heard.
- [ ] **UNVERIFIED (owner):** Save a preset in LINKED at e.g. 65 % (`stereo_mode` written
      as integer `1`, `stereo_link` as float `65.0`), reload/reopen the project; values and
      sound restore. Load an old 41-key v1 preset: mode returns to Independent / Link
      0.00 %; load a hand-edited preset with integer-coded floats (e.g. `"mix": 100`) and
      confirm it still loads.
- [ ] **UNVERIFIED (owner):** Automate `stereo_mode` and `stereo_link` from the host;
      host text shows `Independent` / `Linked` / `Mid/Side` and `0.00 %`–`100.00 %`;
      `stereo_link` has no audible effect in Independent or Mid/Side.

## Oversampling + latency checks - Phase 10 (2026-12-22)

Automated coverage: `tests/dsp_oversampling.rs` (latency impulse 32/40, unknown value,
rate cap), ignored FFT aliasing gate (`docs/oversampling_measurement.md`), `rt_alloc`
factor-switch zero allocations, robustness matrices across factors, preset round-trip,
golden 1160 cases, clap-validator 33/0/0/11. No interactive GUI/DAW audition run has been
recorded for the Phase 10 build.

- [x] PASS (smoke only): release `target/release/preview.exe` launched after the Phase 10
      build and stayed alive > 6 s, then stopped cleanly (no visual inspection of row 4).
- [x] PASS (automated gate): `cargo test --release --test dsp_oversampling aliasing --
      --ignored --nocapture` — non-harmonic energy +17.04/+29.76 dB (safety clip) and
      +15.59/+25.95 dB (Web) at 2x/4x; see `docs/oversampling_measurement.md`.
- [ ] **UNVERIFIED (owner):** Open ADVANCED at 100 % and 150 %: rows 1-3 keep their
      positions; row 4 shows `OVERSAMPLING` (`OFF` / `2X` / `4X`) and `Latency: N samples`.
      Click each segment and use Arrow/Home/End with focus; confirm 0/32/40 samples at
      44.1/48 kHz and the expected cap at 192/384 kHz host rates.
- [ ] **UNVERIFIED (owner):** On loud content (drums/clipped material) switch OFF → 2X → 4X
      while playing in both VST3 and CLAP (44.1/48 kHz). Expect a brief host restart / audio
      interruption for the latency change (CLAP/VST3); confirm PDC stays aligned after
      restart and no stuck silence/crash. Check whether the 2x/4x half-band FIR pre-ringing
      is audible/objectionable on transients.
- [ ] **UNVERIFIED (owner):** Web mode feedback 0.95 + Input Gain +12 dB at 2x/4x: listen
      for reduced harshness/aliasing vs OFF; check safety-clip hard/soft behavior and that
      output never exceeds ±2.0 fs. Save a preset with `"oversample": 2` and reload/reopen
      the project (and a hand-edited preset with `"oversample": 1`); confirm the selector
      and latency restore. Load an old v1 preset: selector returns to OFF / 0 samples.
- [ ] **UNVERIFIED (owner):** Host text for `oversample` shows `Off` / `2x` / `4x` and
      automation is unavailable (non-automatable). Verify 4x at a high host rate (e.g.
      192 kHz) uses internal 768 kHz and 4x above 192 kHz falls back as documented; also
      test mono instances at 2x/4x.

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
- [x] PASS (preview harness, 2026-12-21): Plugin editor badge displays `-inf` at the gain
      minimum. Host FL Studio retest of the badge on the current bundle still not recorded
      (see the GUI runtime checks above).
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

## 6c. Soft clip / limiter (Proposal 03, ADR-0013)

No interactive DAW/audition run has been recorded for the Phase 7 build; automated Rust
tests cover the transfer curve, bounds, monotonicity, hard-path bit-identity, presets,
robustness and zero allocations.

- [ ] **UNVERIFIED (owner):** With SAFETY CLIP on and default row-2 values, confirm the
      sound and ±1.0 hard limiting match the previous build (hard-clamp baseline).
- [ ] **UNVERIFIED (owner):** Enable SOFT CLIP, lower Threshold/Ceiling (e.g. −12/−6 dBFS)
      and set a knee (e.g. 6 dB) on loud transients; confirm smoother limiting/less harsh
      harmonics than hard clip, no instability, and that the sliders/buttons are disabled
      when SAFETY CLIP is switched off.
- [ ] **UNVERIFIED (owner):** Automate the four `clip_*` parameters from the host and save,
      close and reopen the project; values and sound restore. Load an old v1 preset: clip
      controls return to defaults (SOFT CLIP off, threshold/knee/ceiling 0.0) and the
      hard-clip behaviour is unchanged.
- [ ] **UNVERIFIED (owner):** Check CLAP as well as VST3, and verify values above 0 dBFS
      cannot be entered and dB text round-trips to one decimal.

## 7. NaN / hostile input (automated coverage exists; host sanity)

- [ ] **UNVERIFIED:** Feed a deliberately hostile signal (e.g. a plugin that emits NaN
      before this one) while toggling modes. This step was not included in the FL Studio
      run record; automated Rust coverage exists in `tests/robustness.rs` and
      `tests/rt_alloc.rs`.

## Drag-to-resize checks - ADR-0017 (2026-12-22)

Automated: `cargo test --lib gui::resize` (7 tests, simulated window). Preview harness: window
resized programmatically; page scaled and stayed centred. Mouse dragging was not exercised.

FL Studio, VST3 and CLAP, each **UNVERIFIED**:

- [ ] Drag the corner grip slowly and quickly: the corner follows the pointer, no jumping.
- [ ] Drag the host window edge: the interface scales; other shapes show background, no clipping.
- [ ] Release both drags: the window does not snap or creep afterwards.
- [ ] Pick 50 % and 200 % from the title menu, then drag again.
- [ ] Close and reopen the editor: the scale is kept.

## Preset FOLDER button (2026-12-24)

- [ ] FOLDER sits left of IMPORT and does not overlap other controls at 50 %, 100 % and 200 %.
- [ ] Clicking it opens the preset folder in Explorer, showing `Clean.json` and saved presets.
- [ ] The DAW and the plugin window stay responsive.
- [ ] IMPORT opens its file window in the preset folder.
- [ ] The preset list shows the nine factory presets; each one sounds usable on a drum loop.
- [ ] Importing a different preset with an existing name adds `Name 2` and keeps the original.
- [x] Every preset row highlights and loads on click, including rows over knobs and the analyzer, without moving the control beneath. (Owner, 2026-12-25, VST3 and CLAP: clicked through the whole list.)
- [ ] With more presets than fit, the wheel and the scrollbar reach the last one; pressing the scrollbar keeps the list open.
- [ ] Preset bar buttons (SAVE, DELETE, FOLDER, IMPORT) look and behave as before.
- [ ] The folder icon is sharp at 50 %, 100 % and 200 %, shows "Open preset folder" on hover, and opens the folder. (Owner, 2026-12-25: the button works as intended; the three sizes were not specified.)
- [x] Typing a preset name and pressing Enter saves it. (Owner, 2026-12-25.)
- [ ] At the default size the footer is visible, there is no page scrollbar, and the analyzer looks right.

## Pump (2026-12-25)

- [ ] Pump at 0 sounds the same as before; turning it up on each band dips after hits on that band only.
- [ ] The nine factory presets sound distinct; none is too loud or choked.
- [ ] Band Gain sliders in ENVELOPE SHAPING work; an older preset with band gain still loads it.
