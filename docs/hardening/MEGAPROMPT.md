# Hardening megaprompt

> **PENDING PASTE.** The owner will paste the full original hardening megaprompt here.
> Until then, treat this file plus `AGENTS.md`, `READOUT_VERIFICATION.md`, `PROGRESS.md`
> and `Logs.MD` as the current instructions. Re-read this file at the start of every phase.

## Known contradiction to flag (from the owner's course corrections)

`AGENTS.md` §1/§2 and the older vault notes say `assert_no_alloc` is in use. It is **not**
in `Cargo.toml`. The current RT-allocation guard is `tests/rt_alloc.rs` (a thread-local
counting allocator), added on branch `hardening`. Treat any statement that
`assert_no_alloc` is a dependency as stale until the vault is corrected.

## Constraints (restated)

- Work only inside `spectral_orgasm/` including `xtask/`, CI, docs and `knowledge/`.
- Do not touch sibling projects (`ResoVoid...`, `Bit-Melt...`).
- Parameter IDs never change; preset JSON v1 still loads; new parameters are additive
  with defaults that preserve old behaviour.
- Audio thread stays allocation-free, lock-free and panic-free.
- Tier A fixes must be bit-identical (golden hashes unchanged).
- Never invent APIs; read the pinned crate sources.
- No new runtime dependencies unless essential and licence-compatible.
- Re-run criterion after DSP changes; explain any regression > 5 %.
- No in-DAW claims; put those in `MANUAL_TESTS.md`.
- Maintain `PROGRESS.md`; blockers go in `BLOCKERS.md`.
