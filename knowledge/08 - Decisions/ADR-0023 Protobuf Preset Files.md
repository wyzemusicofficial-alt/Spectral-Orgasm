---
title: ADR-0023 Protobuf Preset Files
type: adr
status: accepted
date: 2026-12-27
supersedes: []
verification: verified
verified_on: 2026-12-27
sources: [src/presets/preset.proto, src/build.rs, src/presets/, tests/preset_mapping.rs]
---

# ADR-0023: Protobuf Preset Files

## Context

Presets were pretty-printed JSON files. The owner chose to replace the preset file format with a
`.sopreset` format based on [protobuf](https://protobuf.dev/).

## Decision

A `.sopreset` file is one `Preset` message from `src/presets/preset.proto`. `prost` encodes it, and
`src/build.rs` compiles the schema with `protox`, so no `protoc` install is needed.

- JSON presets are converted when the folder is opened and kept as `.json.bak`. IMPORT reads
  both formats.
- Factory presets are checked in as `.sopreset` files.
- `param_count` is written last and required. Protobuf can parse a message cut off between two
  fields, which would silently reset the missing parameters.
- Saves write a temporary file and rename it over the target.
- `tests/preset_mapping.rs` compares decoded presets, not bytes: protobuf serialization is
  [not canonical](https://protobuf.dev/programming-guides/serialization-not-canonical/).

## Consequences

- ✅ Fields can be added without breaking existing files.
- ⚠️ Preset files, including factory presets, are no longer readable or diffable.
- ⚠️ Earlier versions of the plugin cannot read `.sopreset` files.
- ⚠️ `prost` is passively maintained: bug and security fixes, no new features.
- ⚠️ `serde_json` stays for legacy presets and `ui.json`.

## Alternatives considered

- `postcard`: keeps the Rust struct as the only schema and needs no build step, but is not
  self-describing, so adding a field to the file needs explicit versioned structs.
- `bincode`: unmaintained ([RUSTSEC-2025-0141](https://rustsec.org/advisories/RUSTSEC-2025-0141.html)).

## Related

[[ADR Index]] · [[Preset System]] · [[ADR-0019 Preset Mapping From The Parameter Map]]
