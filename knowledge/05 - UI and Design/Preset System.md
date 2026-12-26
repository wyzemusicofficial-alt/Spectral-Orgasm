---
title: Preset System
role: ui
verification: verified
verified_on: 2026-12-27
sources: [src/presets/preset.proto, src/presets/, src/gui/preset_bar.rs, src/gui/mod.rs]
---

# Preset System

Backend (`src/presets/`: `mod.rs`, `format.rs`, `factory.rs`, `library.rs`) + UI
(`PresetBarState` in `src/gui/preset_bar.rs`, OS dialogs in `src/gui/desktop.rs`), verified
2026-12-25. File-based `.sopreset` presets - independent from host/session state saving.

## Format (verified)

A `.sopreset` file is one protobuf `Preset` message (`src/presets/preset.proto`,
[[ADR-0023 Protobuf Preset Files]]):

| Field | Number | Meaning |
|---|---|---|
| `version` | 1 | `PRESET_VERSION = 1` |
| `name` | 2 | shown in the list |
| `description` | 3 | optional |
| `params` | 4 | parameter ID to `int_value`, `float_value` or `bool_value` |
| `param_count` | 5 | number of `params` entries; required |

- The loader rejects a newer version, a missing version or blank name, and a `param_count` that
  is absent or wrong (a file cut short). Non-finite floats are dropped.
- Unknown fields are skipped, so fields can be added. Never reuse or renumber one.
- Saves and factory seeding write a temporary file, then rename it over the target.
- JSON is only read: folder conversion and IMPORT of presets from earlier versions.
- Keys are exactly the `#[id = …]` parameter IDs ([[Parameter Architecture]]) —
  renaming a param ID silently orphans it from existing presets. `stereo_mode` and
  `oversample` are written as integers (`0`/`1`/`2`); `stereo_link` is a float (0–100 %).
- Binary: not hand-editable or diffable.
- Since 2026-12-24 both directions walk `param_map()` (`typed_params` in `format.rs`), so a
  new float/bool/int parameter needs no preset code. Loading sends floats, then bools, then
  ints, in declaration order ([[ADR-0019 Preset Mapping From The Parameter Map]]).
- `Preset::from_params` snapshots all 60 params; `Preset::apply` (P1, 2026-12-18) emits one
  balanced `begin_set_parameter` / `set_parameter` / `end_set_parameter` for **all 60**
  parameters: the declared factory default when a key is absent or has the wrong value type,
  otherwise the preset value. A float also accepts a `ParamValue::Int` (whole-number
  floats from converted JSON cast to `f32`); an int reads `ParamValue::Int` only.
  This makes recall deterministic regardless of the host's prior parameter state
  ([[ADR-0011 Phase 0 DSP Correctness Hardening]]).
- The legacy `tests/fixtures/clean-v1.json` fixture has 41 keys and is unchanged; loading it
  restores the six solo/bypass bools, the four `clip_*` parameters (`clip_soft` false,
  threshold/knee/ceiling 0.0), the three `env_*` controls (`env_time_scale` 1.0,
  `env_slow_scale` 1.0, `env_curve` 0.0) and the three later controls (`stereo_mode` 0 =
  Independent, `stereo_link` 0.0, `oversample` 0 = Off) to their defaults via P1.
- `env_time_scale`, `env_slow_scale` and `env_curve` round-trip through presets
  (`env_shaping_settings_are_saved_and_round_trip`); Phase 9 adds `stereo_mode`/`stereo_link`
  round-trip coverage (integer mode, partial-preset overlay/reset) and Phase 10 adds
  `oversample_setting_is_saved_and_round_trips` (integer key, old key-less preset resets to
  Off); `PRESET_VERSION` stays 1 ([[ADR-0015 Stereo Detection Modes]],
  [[ADR-0016 Oversampling and Latency Reporting]]).

## Storage (verified)

- Directory: `ProjectDirs::from("com", "Wyz3Music", "Spectral Orgasm").data_dir()/presets`
  (platform-appropriate; e.g. `%APPDATA%\Wyz3Music\Spectral Orgasm\data\presets` family
  on Windows — exact path per `directories` crate semantics).
- Files: `<sanitized name>.sopreset`; `sanitize_filename` keeps alnum/space/`-`/`_`,
  replaces others with `_`, trims (unit-tested).
- **Legacy conversion (2026-12-27):** `PresetLibrary::open` first converts each `.json` in the folder
  (same no-replace rules as import) and renames it to `.json.bak`, numbered if taken. An
  unreadable file is left alone.
- **Shipped presets:** "Clean" (built from `SpectralOrgasmParams::default()`, so it always
  matches declared defaults) and nine partial presets in `src/presets/factory/`, listed in
  `factory.rs`.
- **Seeding (2026-12-27):** each shipped preset is added **once**. Its name is recorded in
  `seeded-presets.txt`, beside the preset folder, so a deleted one stays deleted and one added by
  a later version still arrives. Deleting the record brings them all back. A file that still
  matches what an earlier version shipped (`factory/previous/`) is updated; a changed file is
  never replaced (unit-tested).
- **Import (2026-12-24):** never replaces a different preset; a taken name gets a number
  (`Punchy 2`). Identical presets and files already in the folder are not copied again.
- Listing sorts case-insensitively by name; corrupt/unreadable files are skipped
  (`if let Ok(preset)`), not fatal.

## Preset library (verified 2026-12-25)

`PresetLibrary` (`src/presets/library.rs`) owns the folder, the sorted list and the selection:
`load`, `save`, `delete_selected`, `import`, `rescan` ([[ADR-0020 Preset Library Module]]). Every change
refreshes the list. It is owned and called by the GUI thread only, with no lock, and the audio
thread never reaches it ([[Threading and Real-Time Safety]]). File I/O is brief and on click.

If the folder cannot be opened (`PresetLibrary::open().ok()`), the editor still opens and the
strip is drawn disabled.

`PresetBarState` holds the library, the open-list flag, the name text, the window handle and the
`ImportDialog`. `build()` sets the handle; `editor_closed()` would clear it and forget a pending
import, but nice-plug-egui never calls it (known bug 16).

## UI: `PresetBarState::show` (`src/gui/preset_bar.rs`, rect supplied by the 48 px header row)

Layout L→R: **dropdown (170 px)** → name field (140 px) → **SAVE (52)** → **DELETE (56)**
→ … **RESCAN (64)** → **FOLDER (64)** → **IMPORT (64, right-aligned)**.

- RESCAN (2026-12-27, owner request; a circular-arrow icon with a tooltip): converts any `.json`
  in the folder, re-reads it, and clears a selection whose file is gone.
- FOLDER (2026-12-24, owner request; a folder icon with a tooltip since 2026-12-25): opens the preset directory in the file manager
  (`explorer` / `open` / `xdg-open`, not waited on); disabled without a library.

- Dropdown: click toggles; the list is a foreground `egui::Area`, so it overlays later
  sections for both painting and clicks (a foreground painter alone does not win clicks). It
  shows as many whole rows as fit in the viewport and scrolls to the rest (wheel or the
  floating scrollbar, edge fade off). Outside-press or bar-click closes it; clicking an entry
  selects it and applies it with `Preset::apply`.
- Save: button click → `Preset::from_params` → save → clears the name and the selection,
  refreshes the list. Enter in the field saves too.
- DELETE: enabled only when a preset is selected **and** the library exists; refreshes list.
- IMPORT: click spawns a background thread (`ImportDialog`) that opens an `rfd::FileDialog` (starting in the preset directory; filter
  `*.sopreset` and `*.json`, parented to the editor window when available). The frame polls a channel for
  the result (`try_recv`, non-blocking), then runs `PresetLibrary::import` (validate + copy into
  the preset dir) and refreshes the list. While a dialog is pending the button shows `...`
  and ignores clicks. This keeps the modal dialog off the egui/baseview UI callback; a
  synchronous dialog there re-entered `ui()` through the host message loop and deadlocked
  the `nice-plug-egui` editor mutex (FL Studio 26, 2026-12-20; owner manual retest PASS for
  VST3 and CLAP on the latest `6b86cb7` bundle — plugin works with no issues and IMPORT
  neither crashes nor freezes plugin or host). Cancel or a disconnected worker just clears
  the pending state.
- All buttons use accent-tinted hover states; disabled state uses `BG_INSET` + `TEXT_DIM`;
  the dropdown hover uses `BG_INSET_HOT`; idle borders are `NEON_BORDER`. A missing
  library also dims the dropdown text and the SAVE label (not just the borders).
- List rows are opaque and keep the rounded first/last corners; the accent border is
  painted **after** the rows so the fills cannot cover it. Preset names in the dropdown
  and list are single-line ellipsized to the 170 px field (`paint_text_truncated`), so a
  long name cannot spill over neighbouring controls. The name `TextEdit` uses `FONT_BODY`
  and scrolls/clips horizontally inside its own rect; the stock widget palette comes from
  `theme::apply_visuals`.

**Layout note:** the bar occupies an explicit rect computed by `header` on the shared
48 px row (no cursor math; tech-debt #12 is resolved).

## Verified tests

`src/presets/{format,library,factory}.rs` unit tests cover: round-trips through `.sopreset`
(routing, clip, envelope, stereo and oversample settings), rejection of foreign, newer, unnamed
and cut-short files, legacy JSON conversion and import, filename sanitization, Clean == factory
defaults, seed-once/never-overwrite, deterministic recall of the legacy JSON fixture, and
partial-preset overlay/reset of omitted keys.

`src/gui/preset_bar.rs` drives the strip with simulated clicks over a scratch folder (load,
save, delete, import results, closing the list, scrolling, clicks over later controls).

`tests/preset_mapping.rs` pins saved contents, per-parameter save and load wiring, and the full
load gesture sequence.

## Related

[[UI Overview]] · [[Parameter Architecture]] · [[Testing Overview]] ·
[[Feature Inventory]]
