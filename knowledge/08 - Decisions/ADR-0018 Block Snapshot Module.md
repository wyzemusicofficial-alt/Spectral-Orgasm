---
title: ADR-0018 Block Snapshot Module
type: adr
status: accepted
date: 2026-12-24
supersedes: []
verification: verified
verified_on: 2026-12-24
sources: [src/snapshot.rs, src/lib.rs, tests/golden_dsp.rs, tests/rt_alloc.rs, tests/dsp_oversampling.rs, tests/common/plugin_host.rs]
---

# ADR-0018: Block Snapshot Module

## Context

About 80 lines inside `SpectralOrgasm::process()` turned the 57 parameters into
`ProcessingValues`. No test ran them, so swapping two bands' parameters would have passed
every test.

## Decision

The translation lives in the private module `src/snapshot.rs`:
`pub(crate) fn read(params: &SpectralOrgasmParams) -> ProcessingValues`.

- It is the only module that knows both the parameters and the DSP settings. `src/dsp/` and
  `src/params.rs` do not depend on each other because of it.
- Latency reporting, the sample loop and the analyzer feed stay in `process()`.
- No trait: there is one implementation.

## Consequences

- ✅ Each parameter's wiring is tested field by field; a new DSP field does not compile in the
  tests until it is listed.
- ✅ Tests in `tests/` drive the real `process()` through a stand-in host, pinned by
  `tests/golden/plugin_hashes.golden`.
- ⚠️ A new parameter must be added to `snapshot::read` and to the wiring table in its tests.
- ⚠️ Plugin-level tests create the user preset folder and `Clean.json` if missing.
- ⚠️ A deliberate change to sound or wiring now also needs `plugin_hashes.golden`
  regenerated, with the reason in the commit message.

## Alternatives considered

- Move the latency rule too: needs remembered state for a few lines.
- Move nearly all of `process()`: mostly relocates host-buffer code.
- Put it in `params.rs` or `dsp/chain.rs`: adds a dependency in the wrong direction.

## Related

[[ADR Index]] · [[Codebase Architecture]] · [[Parameter Architecture]] · [[Audio Signal Flow]]
