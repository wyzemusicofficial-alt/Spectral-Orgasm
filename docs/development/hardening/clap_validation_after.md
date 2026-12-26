# CLAP validation after hardening fixes

Date: 2026-12-13 · Branch: `gui-neon` · Bundle: `target/bundled/Spectral Orgasm.clap`
Tool: `clap-validator 0.4.1` (same binary as `clap_validation_baseline.md`).

Run:

```powershell
clap-validator validate --json "target/bundled/Spectral Orgasm.clap"
```

**Result: 44 tests run — 33 passed, 0 failed, 0 warnings, 11 skipped.**

Compare with the baseline (`clap_validation_baseline.md`): 27 passed, 5 failed,
1 warning, 11 skipped.

## Previously failing tests

| Test | Baseline | After | Fix |
|---|---|---|---|
| `state-invalid-random` | crashed (`0xc0000409`) | **success** | Vendored nice-plug patch: reject length prefixes > 256 MiB and use fallible allocation; corrupt state now returns `false`. |
| `state-reproducibility-basic` | failed | **success** | Vendored nice-plug patch: schedule `Task::RescanParamValues` after `state.load()`, so the host re-reads restored parameter values. |
| `state-reproducibility-binary` | failed | **success** | Same as above. |
| `state-reproducibility-buffered` | failed | **success** | Same as above. |
| `param-conversions` | failed | **success** | Fixed-decimal `value_to_string` formatters for all float parameters; the text → value → text cycle is now idempotent. |
| `process-audio-denormals` | warning (13.65× slower) | **success** | Enabled nice-plug's `unsafe_flush_denormals` feature; `process_wrapper` sets FTZ for the duration of `process()`. |

## Skipped tests (unchanged, not defects)

11 skipped: Unix-only `scan-rtld-now`; `clap.preset-discovery-factory/2` tests (factory
not implemented); 64-bit audio (not supported); `note-ports` (MIDI-less plugin);
`audio-ports-activation`; `configurable-audio-ports`.

## Reproduce / regression gate

The state and parameter checks are host-level CLAP behaviour and cannot be driven from
`cargo test` without embedding a CLAP host. The regression gate is therefore:

1. `cargo xtask bundle spectral_orgasm --release`
2. `clap-validator validate --json "target/bundled/Spectral Orgasm.clap"` — require
   0 failed and 0 warnings.

The renderer-level regression is `params::tests::param_text_conversion_is_stable`
(`src/params.rs`), which round-trips every float parameter at 101 normalized steps.
