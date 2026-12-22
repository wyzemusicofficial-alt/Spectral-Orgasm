# Vendored nice-plug 0.3.0 — local patches

This directory is a copy of the `nice-plug` 0.3.0 crate from crates.io (ISC licence,
see `LICENSE`). It is wired in through `[patch.crates-io]` in the workspace
`Cargo.toml`.

Three CLAP wrapper defects cannot be reached from plugin code, so they are patched here:

## 1. `state.load()` must reject oversized length prefixes

File: `src/wrapper/clap/wrapper.rs`, `Wrapper::ext_state_load`.

The CLAP state stream is a byte stream with no framing, so the first eight bytes are
trusted as a little-endian payload length. The unpatched code does
`Vec::with_capacity(length as usize)` and later `set_len(length as usize)`. A corrupt
project file (or random bytes) can therefore request an enormous allocation and abort
the host process; `clap-validator`'s `state-invalid-random` test reproduces this as exit
code `0xc0000409`.

The patch:

* rejects lengths above `MAX_STATE_BYTES` (256 MiB, the same ceiling used by
  nice-plug 0.4.2) and returns `false`;
* allocates with `try_reserve_exact()` so allocation failure is reported instead of
  aborting;
* reads into spare capacity sliced to exactly the declared length (allocators may hand
  back more capacity than requested, and `read_stream` would otherwise read past the
  payload);
* only calls `set_len()` after `read_stream()` has successfully filled the buffer.

CLAP requires `state.load()` to return `false` for invalid data; it must never panic or
take the host down.

## 2. `state.load()` must ask the host to rescan parameter values

File: `src/wrapper/clap/wrapper.rs`, `Wrapper::ext_state_load`.

`set_state_inner()` updates the plugin's parameter values but, on the CLAP
`state.load()` path, only queued `Task::StateChanged` (a GUI notification). Hosts cache
parameter values and are only required to re-read them after a
`CLAP_PARAM_RESCAN_VALUES` callback. The GUI `set_state()` path already schedules
`Task::RescanParamValues`; the host state-load path did not.

The patch schedules `Task::RescanParamValues` after a successful load. This is what
`clap-validator`'s `state-reproducibility-*` tests check: after loading a saved state,
the host must either observe the restored values or be told to rescan them.

## 3. `host_latency.changed` must only be called from `activate()`

File: `src/wrapper/clap/wrapper.rs`, `Task::LatencyChanged` handler.

CLAP only permits `clap_host_latency::changed()` inside `clap_plugin::activate()`.
When latency changed while the plugin was deactivated, the handler called
`host_latency.changed()` immediately from its GUI-thread task; `clap-validator` fails
the `param-set-events`, `param-set-no-cookies` and `param-fuzz-sample-accurate` tests
with "Must only be called within 'clap_plugin::activate'". This is reachable whenever
a plugin reports latency from `ProcessContext::set_latency_samples` after a parameter
change and the host deactivates before the GUI task runs (Phase 10 oversampling
revealed it).

The patch always records `latency_changed = true`; the existing check at the top of
the wrapper's `clap_plugin::activate` then calls `host_latency.changed()` there. An
activated plugin still requests a restart as before.

## Applying upstream

All three changes are small and should be reported upstream to the nice-plug project.
If a future nice-plug release fixes them, remove this directory and the
`[patch.crates-io]` entry and bump the dependency.
