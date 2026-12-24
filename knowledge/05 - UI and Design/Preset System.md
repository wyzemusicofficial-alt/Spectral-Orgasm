---
title: Preset System
role: ui
verification: verified
verified_on: 2026-12-22
sources: [src/presets/, src/gui/preset_bar.rs, src/gui/mod.rs]
---

# Preset System

Backend (`src/presets/`: `mod.rs`, `format.rs`, `manager.rs`) + UI (`PresetBarState`
in `src/gui/preset_bar.rs`), verified 2026-12-22. File-based JSON presets — independent
from host/session state saving.

## Format (verified)

```json
{
  "version": 1,
  "name": "My Preset",
  "description": null,
  "params": { "low_freq": 200.0, "web_mode": false, "stereo_mode": 0, "oversample": 0, … }   // all 57 param IDs
}
```

- `PRESET_VERSION = 1`; loader **rejects files with a newer version**
  ("newer than supported" → error), older/newer unknown fields: serde ignores extras
  (untagged `ParamValue`: `Int(i32)` listed **before** `Float(f32)` so whole-number JSON
  values decode as `Int`, then `Float`, then `Bool`).
- Keys are exactly the `#[id = …]` parameter IDs ([[Parameter Architecture]]) —
  renaming a param ID silently orphans it from existing presets. `stereo_mode` and
  `oversample` are written as JSON integers (`0`/`1`/`2`); `stereo_link` is a float (0–100 %).
- Pretty-printed (`to_string_pretty`) — human-editable and diffable.
- Since 2026-12-24 both directions walk `param_map()` (`typed_params` in `format.rs`), so a
  new float/bool/int parameter needs no preset code. Loading sends floats, then bools, then
  ints, in declaration order ([[ADR-0019 Preset Mapping From The Parameter Map]]).
- `Preset::from_params` snapshots all 57 params; `Preset::apply` (P1, 2026-12-18) emits one
  balanced `begin_set_parameter` / `set_parameter` / `end_set_parameter` for **all 57**
  parameters: the declared factory default when a key is absent or has the wrong value type,
  otherwise the preset value. A float also accepts a `ParamValue::Int` (whole-number
  floats from hand-edited/older JSON cast to `f32`); an int reads `ParamValue::Int` only.
  This makes recall deterministic regardless of the host's prior parameter state
  ([[ADR-0011 Phase 0 DSP Correctness Hardening]]).
- The legacy `tests/fixtures/clean-v1.json` fixture has 41 keys and is unchanged; loading it
  restores the six solo/bypass bools, the four `clip_*` parameters (`clip_soft` false,
  threshold/knee/ceiling 0.0), the three `env_*` controls (`env_time_scale` 1.0,
  `env_slow_scale` 1.0, `env_curve` 0.0) and the three later controls (`stereo_mode` 0 =
  Independent, `stereo_link` 0.0, `oversample` 0 = Off) to their defaults via P1.
- `env_time_scale`, `env_slow_scale` and `env_curve` round-trip through JSON presets
  (`env_shaping_settings_are_saved_and_round_trip`); Phase 9 adds `stereo_mode`/`stereo_link`
  round-trip coverage (integer mode, partial-preset overlay/reset) and Phase 10 adds
  `oversample_setting_is_saved_and_round_trips` (integer key, old key-less preset resets to
  Off); `PRESET_VERSION` stays 1 ([[ADR-0015 Stereo Detection Modes]],
  [[ADR-0016 Oversampling and Latency Reporting]]).

## Storage (verified)

- Directory: `ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm").data_dir()/presets`
  (platform-appropriate; e.g. `%APPDATA%\Wyz3Music\Spectral Orgasm\data\presets` family
  on Windows — exact path per `directories` crate semantics).
- Files: `<sanitized name>.json`; `sanitize_filename` keeps alnum/space/`-`/`_`,
  replaces others with `_`, trims (unit-tested).
- **"Clean" factory preset:** `ensure_clean_preset()` seeds `Clean.json` on every manager
  start **only if missing** — a user-replaced Clean file is never overwritten
  (unit-tested). `Preset::clean()` derives from `SpectralOrgasmParams::default()`, so it
  always matches declared defaults.
- **Factory presets (2026-12-24):** nine partial presets in `src/presets/factory/`, listed in
  `factory.rs`, seeded like "Clean" (only if missing; deleted ones return).
- **Import (2026-12-24):** never replaces a different preset; a taken name gets a number
  (`Punchy 2`). Identical presets and files already in the folder are not copied again.
- Listing sorts case-insensitively by name; corrupt/unreadable files are skipped
  (`if let Ok(preset)`), not fatal.

## Threading model (verified)

`SharedPresetManager(Arc<Mutex<PresetManager>>)` — the Mutex is locked **only from the
GUI thread** (save/load/list/delete/import calls in the editor pass). Never touched by
the audio thread → does not violate [[Threading and Real-Time Safety]].
I/O is also GUI-thread-only (brief blocking file writes on click — acceptable, not RT).

Failure handling (verified): `SharedPresetManager::new().ok()` — if the data dir can't be
created the editor still opens; the preset bar degrades (disabled-looking controls,
`manager.is_none()` branches), per the "fail silently" requirement in the original task.

Editor wiring (remediation Phase 5): `PresetBarState` owns the manager, cached list,
dropdown/selection/save-name, editor `window_handle` and `import_pending` receiver.
`SpectralOrgasmEditor::new` constructs it; `build()` calls `set_window_handle(Some(handle))`
and `editor_closed()` calls `on_editor_closed()` (clears handle + pending import).

## UI: `PresetBarState::show` (`src/gui/preset_bar.rs`, rect supplied by the 48 px header row)

Layout L→R: **dropdown (170 px)** → name field (140 px) → **SAVE (52)** → **DELETE (56)**
→ … **FOLDER (64)** → **IMPORT (64, right-aligned)**.

- FOLDER (2026-12-24, owner request): opens the preset directory in the file manager
  (`explorer` / `open` / `xdg-open`, not waited on); disabled without a manager.

- Dropdown: click toggles; the list is a foreground `egui::Area`, so it overlays later
  sections for both painting and clicks (a foreground painter alone does not win clicks); height trimmed to remaining viewport (`clip_rect` logic) so long lists
  can't run off-screen; outside-press or bar-click closes it; clicking an entry loads it
  via `Preset::apply` and sets `PresetBarState::selected` (filename).
- Save: button click **or Enter in the focused field** → `Preset::from_params` → save →
  clears field + selection, refreshes list.
- DELETE: enabled only when a preset is selected **and** manager exists; refreshes list.
- IMPORT: click spawns a background thread that opens an `rfd::FileDialog` (starting in the preset directory; filter
  `*.json`, parented to the editor window when available). The frame polls a channel for
  the result (`try_recv`, non-blocking), then runs `import_preset` (validate + copy into
  the preset dir) and refreshes the list. While a dialog is pending the button shows `...`
  and ignores clicks. This keeps the modal dialog off the egui/baseview UI callback; a
  synchronous dialog there re-entered `ui()` through the host message loop and deadlocked
  the `nice-plug-egui` editor mutex (FL Studio 26, 2026-12-20; owner manual retest PASS for
  VST3 and CLAP on the latest `6b86cb7` bundle — plugin works with no issues and IMPORT
  neither crashes nor freezes plugin or host). Cancel or a disconnected worker just clears
  the pending state.
- All buttons use accent-tinted hover states; disabled state uses `BG_INSET` + `TEXT_DIM`;
  the dropdown hover uses `BG_INSET_HOT`; idle borders are `NEON_BORDER`. A missing
  manager also dims the dropdown text and the SAVE label (not just the borders).
- List rows are opaque and keep the rounded first/last corners; the accent border is
  painted **after** the rows so the fills cannot cover it. Preset names in the dropdown
  and list are single-line ellipsized to the 170 px field (`paint_text_truncated`), so a
  long name cannot spill over neighbouring controls. The name `TextEdit` uses `FONT_BODY`
  and scrolls/clips horizontally inside its own rect; the stock widget palette comes from
  `theme::apply_visuals`.

**Layout note:** the bar occupies an explicit rect computed by `header` on the shared
48 px row (no cursor math; tech-debt #12 is resolved).

## Verified tests

`src/presets/{format,manager}.rs` have 13 active unit tests (+1 ignored fixture generator): JSON
roundtrip, filename sanitization, Clean == factory defaults (param-by-param), the
pre-hardening v1 fixture load/round-trip, Clean JSON roundtrip, seed-once/never-overwrite,
solo/bypass flag persistence, clip settings JSON round-trip, env-shaping JSON round-trip +
legacy reset, stereo-mode/link JSON round-trip, oversample JSON round-trip + legacy Off
reset, deterministic P1 recall of the legacy fixture (57 balanced gestures, including clip,
env, stereo and oversample defaults), and partial-preset overlay/reset of omitted keys.

`tests/preset_mapping.rs` pins saved bytes, per-parameter save and load wiring, and the full
load gesture sequence.

## Related

[[UI Overview]] · [[Parameter Architecture]] · [[Testing Overview]] ·
[[Feature Inventory]]
