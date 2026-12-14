---
title: ADR-0009 Vendored nice-plug for CLAP state fixes
type: adr
status: accepted
date: 2026-12-14
supersedes: []
verification: verified
verified_on: 2026-12-14
sources: [Cargo.toml, Cargo.lock, vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs, vendor/nice-plug-0.3.0/PATCHES.md, docs/hardening/clap_validation_after.md]
---

# ADR-0009: Vendored nice-plug for CLAP state fixes

## Context

`clap-validator 0.4.1` failed five host-level tests and warned on one:

- `state-invalid-random` aborted the process (`0xc0000409`);
- `state-reproducibility-{basic,binary,buffered}` failed;
- `param-conversions` failed;
- `process-audio-denormals` warned (13.65× slower).

The state defects are in the CLAP wrapper, not in plugin code. `ext_state_load`
(`vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs:3636-3698`) trusted an 8-byte length
prefix, allocated it without a ceiling, and did not ask the host to re-read parameter
values after restoring state. `Plugin` code cannot intercept either path.

## Decision

Vendor `nice-plug 0.3.0` at `vendor/nice-plug-0.3.0` and wire it via
`[patch.crates-io]`. Apply three minimal changes, documented in
`vendor/nice-plug-0.3.0/PATCHES.md`:

1. Reject state lengths above 256 MiB (same constant as nice-plug 0.4.2) and return
   `false`; allocate with `try_reserve_exact`; read into spare capacity sliced to the
   declared length; `set_len` only after a successful read.
2. Schedule `Task::RescanParamValues` after a successful `state.load`.
3. Enable the existing `unsafe_flush_denormals` feature so `process_wrapper` sets FTZ
   (`vendor/.../wrapper/util.rs:193-290`).

The parameter-text failure was fixed in plugin code instead:
`with_value_to_string(value_formatter(n))` for every float parameter
(`src/params.rs:11-13`).

## Consequences

- ✅ Corrupt state returns `false` instead of taking the host down; restored state is
  visible to the host.
- ✅ Host-level validator is green: 33 success / 0 failed / 0 warnings / 11 skipped.
- ⚠️ The project now carries a patched dependency. Upstreaming the two state changes and
  dropping `vendor/` is an ongoing obligation; see `PATCHES.md`.
- ⚠️ `Cargo.lock` no longer records a crates.io source/checksum for `nice-plug`
  (expected with `[patch.crates-io]`).
- ℹ️ Direct DSP tests do not run with FTZ; the host-level denormal test is the proof.

## Alternatives considered

- **Only document the upstream bugs** — rejected: the plugin still crashes FL Studio on a
  corrupt project file.
- **Fork and bump to nice-plug 0.4.2** — rejected for this phase: it changes the plugin
  trait (`initialize` → `activate`, `EguiState` → `EguiEditorState`) and the editor stack
  (`nice-plug-egui 0.6`), which is a migration, not a hardening fix.
- **Hand-written FTZ in `process()`** — rejected: the wrapper already has a scoped,
  cross-platform implementation guarded by a feature flag.

## Related

[[ADR Index]] · [[ADR-0001 nice-plug Framework]] · [[Threading and Real-Time Safety]] ·
`docs/hardening/clap_validation_baseline.md`, `docs/hardening/clap_validation_after.md`
