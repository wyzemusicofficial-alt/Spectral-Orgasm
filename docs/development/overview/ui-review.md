# Plugin GUI review

## Scope and limits

Reviewed the active egui editor and its widgets, analyzer, and settings source: `src/gui/mod.rs`, `src/gui/widgets.rs`, `src/gui/analyzer.rs`, `src/gui/theme.rs`, and `src/gui/settings.rs`. Framework is native `nice-plug-egui 0.4` + egui 0.36, with custom rectangle layout and procedural drawing. This is not a web/React interface. The UI has a 1180×820 logical base size, host resize/scale support, and vertical scrolling (`src/gui/mod.rs:20-27,132-230`; `src/gui/settings.rs`).

I loaded the transferable skills `review-animations`, `animation-performance`, `break-ui`, `emil-design-eng`, `better-layout`, `better-ui`, and `better-accessibility`, including the animation standards and worst-case catalog. From Jakub Krehel’s repo I selected `better-layout`, `better-ui`, and `better-accessibility`; from Emil Kowalski’s repo I selected `review-animations`, `animation-performance`, `break-ui`, and `emil-design-eng`. I used the principle checks that translate to egui drawing and pointer controls, not the web tooling.

**Runtime limit:** no preview window or FL Studio session was rendered during this review. Source supports the interaction findings below; clipping, contrast ratios, text shaping, and actual frame-time findings are **UNVERIFIED**. The requested `break-ui` worst-case workflow normally builds a dev-only fixture/toggle and renders it; this read-only review did not modify the app to add that instrumentation.

## Skill inventories

Installed skill names in the repositories as present under the user’s skill folder:

- **jakubkrehel/skills (17):** `afk`, `better-accessibility`, `better-colors`, `better-interface`, `better-layout`, `better-motion`, `better-typography`, `better-ui`, `better-writing`, `break`, `build-design`, `explain-interface`, `interface-review`, `state-machine`, `upskill`, `variant`, `viewport-audit`.
- **emilkowalski/skills (23):** `animate`, `animate-expo`, `animation-performance`, `animation-vocabulary`, `apple-design`, `ask-emil`, `ask-sonner`, `break-ui`, `choreograph`, `emil-design-eng`, `find-animation-opportunities`, `fix-layout-shift`, `gestures`, `improve-animations`, `interrupt-ui`, `learn-taste`, `mobile-native`, `pick-ui-library`, `prototype`, `remove-animations`, `review-animations`, `ui-research`, `write-swift`.

I skipped the web-specific `animate-expo`, `write-swift`, `viewport-audit`, `build-design` (Figma workflow), and skills focused on CSS, browser DOM, React, safe areas, browser zoom and web routing. I did not treat CSS GPU-property requirements as egui requirements. `better-colors` contrast measurement was not applied because there was no rendered color sample; contrast is unverified rather than guessed.

## Findings

| Rank | Severity | Evidence | Finding | Action |
|---|---|---|---|---|
| 1 | Medium | `src/gui/widgets.rs:51,393-411`; `src/params.rs:23-40,330-343` | Input/Output minimum maps to exact silence in DSP and the host formatter returns `-inf`, but slider badges call `format_param_value()` which uses `format!("{:.2}", param.value())`. The plugin badge therefore presents the finite range endpoint as `-24.00`, not the semantically correct mute label. A user can hear silence while the editor reports finite attenuation. **Visible result not rendered; value path is source-confirmed.** | Give gain sliders a domain-aware formatter shared with `gain_db_formatter()` so the minimum is shown as `-inf` (or “Mute”) in the plugin UI too. Verify the host-format round trip and exact output silence remain intact. |
| 2 | Medium | `src/gui/widgets.rs:330-370` | The slider doc says clicking the track jumps to that position, but code handles only double-click reset and `response.dragged()`. A click/release without a drag does not call `set_normalized`; there is no `response.clicked()` update. | On click, map pointer x to the normalized value; retain drag handling. Add an egui interaction test for click, then verify drag and double-click still work. |
| 3 | Medium | `src/gui/widgets.rs:132-148,290-315,393-411,418-494` | Hover and drag states are painted for knobs, value pills and sliders; toggles paint hover and committed state. There is no explicit pointer-down visual state in these custom-painted controls. Controls that activate on release have no press feedback while held. Easing/duration is not applicable because there is no visible animated transition to tune. | Add a restrained held/pressed paint state only if it improves control feedback; if animated, use a short 100–160 ms press transition per `review-animations/STANDARDS.md`. Prefer instant state/color changes over adding decoration to every knob. |
| 4 | Medium | `src/gui/mod.rs:54-80,132-230,911-978,987-1073,1141-1199`; `knowledge/04 - Development/Current Priorities.md:54-66` | The 12 per-band envelope multipliers exist in host params and are read into `ProcessingValues`, but do not appear in the editor. They are automation-only and not discoverable from this GUI. This is a feature gap, not accidental clipping. | Expose them in an Advanced/disclosure area when proposal 01 is implemented, or make the host-only decision explicit in product docs. Keep the initial band view concise. |
| 5 | Low | `src/gui/widgets.rs:51,271-315,320-411`; `src/gui/mod.rs:716-721` | Numeric badges are painted readouts, not text editors; only preset name uses `TextEdit`. The checklist item “type -inf” cannot be performed in the plugin editor. The gain host parser does accept `-inf`, `-infinity`, `mute`, and `off` (`src/params.rs:45-61`). | Correct `MANUAL_TESTS.md` to distinguish host parameter entry from editor interaction in a later docs pass. Do not count editor typing as tested. |
| 6 | Low / unverified | `src/gui/mod.rs:132-141`; `src/gui/analyzer.rs:243-365`; `src/gui/widgets.rs:151-253` | The GUI processes FFT and redraws on a 16 ms cadence. The analyzer uses fixed 2048 bins/window buffers and knob paint builds a small fixed mesh each frame. There is no evidence of animation-driven per-frame state churn, but actual paint time and low-end host load were not profiled. | Keep motion absent unless it communicates state. If the always-on 60 Hz repaint proves costly, profile a representative host before changing cadence; do not guess from browser animation rules. |

## Worst-case and edge-state checks from source

| Input/state | Source behavior | Status |
|---|---|---|
| Gain minimum / true silence | DSP maps exact `-24 dB` range endpoint to `0.0`; ramps to mute and tests exact silence. Plugin numeric badge likely says `-24.00` due generic formatting. | DSP verified; badge render unverified. |
| Extreme crossover frequency | Params constrain low/high ranges; drag handles clamp low to `[20, high−100]` and high to `[low+100, 16000]` (`src/gui/analyzer.rs:445-486`, `src/params.rs:219-250`). | Source verified; visual labels at extremes not rendered. |
| Long values / localized labels | Most labels are fixed strings and text is painted into fixed rects; the preset name is single-line `TextEdit`. No pseudo-localization, long preset name, or 200% scale screenshot was run. | Unverified visually. |
| Empty analyzer / zero samples | Spectrum starts at -80 dB; no display update until 2048 samples are buffered (`src/spectrum.rs:14-91,116-134`). | Source and tests verify initial/underfilled state. |
| Very long audio backlog | Analyzer drains until `rtrb` is empty; producer ring capacity is fixed at 8192, so the GUI drain has a hard ceiling. | Source verified; frame-time not profiled. |
| Typed numeric input | No numeric `TextEdit` or numeric popup found; only preset-name text entry. | Source verified. |
| Knob input | Primary vertical drag is anchored to gesture start and frame-rate independent; Shift reduces sensitivity; right-click/double-click resets. Four tests cover basic drag/reset cases (`src/gui/widgets.rs:55-103,132-148,847-1117`). | Source and widget tests pass. |
| Color-only state / accessibility | Band identity and active states also use labels/chips, but keyboard traversal, accessible names, focus indicators, and screen-reader behavior were not tested on the native egui controls. | Unverified. |

## Motion and rendering verdict

No GUI animations or easing curves were found. The DSP uses smoothing ramps, but those are audio behavior, not interface animation. Thus there is no easing or duration defect to report and no reason to add motion solely for polish. Knob interaction is drag-based with anchored value updates; hover feedback exists; press feedback is absent in the custom paint logic. The GUI redraws at about 60 Hz by request, with FFT processing in the GUI thread and no dynamic per-sample GUI allocation path (`src/gui/mod.rs:132-141`; `src/spectrum.rs:14-91`). Actual CPU cost is unverified.

**Overall:** not a visual approval. Two actionable source-level interaction/display findings should be fixed before release. Narrow-width scaling, 200% zoom, press/focus states, long preset names, translated text, rendered color contrast and host-specific resizing need runtime verification. The 12 multipliers remain intentionally outside the visible editor pending the planned proposal.
