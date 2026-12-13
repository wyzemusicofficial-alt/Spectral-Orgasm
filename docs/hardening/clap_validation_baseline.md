# CLAP validation baseline

Date: 2026-12-12 · Branch: `gui-neon` · Bundle: `target/bundled/Spectral Orgasm.clap`
Tool: `clap-validator 0.4.1` (GitHub release `0.4.1-127-g152b982-windows.zip`,
SHA-256 verified; located at `%TEMP%\opencode\clap-validator\clap-validator.exe`).
Raw JSON: session temp `clap_baseline.json`.

Run: `clap-validator validate --json "<bundle>"`

**Result: 44 tests run — 27 passed, 5 failed, 1 warning, 11 skipped.**

This is the first host-level validation of the plugin. The GUI-only `gui-neon` changes
cannot affect these results (no parameter, state or DSP code was touched on that branch);
the findings are presumed pre-existing on `main`/`hardening` — **unverified until a
`pre-hardening` bundle is re-run**.

**Regression check (2026-12-12):** `git diff pre-hardening..gui-neon -- src/params.rs
src/presets.rs src/lib.rs src/dsp/ Cargo.toml` shows only `src/dsp/chain.rs` (NaN
sanitisation) and `src/dsp/combfilter.rs` (B1 delay) — neither touches state
serialisation. `params.rs`, `presets.rs`, `lib.rs` and `Cargo.toml` are byte-identical
to `pre-hardening`, so the state/param failures are **not a regression from the
hardening or neon sessions**; they predate them.

## Failures

| # | Test | Severity | Detail |
|---|---|---|---|
| 1 | `state-invalid-random` | 🟥 **crashed** — exit `0xc0000409` (Rust panic → fail-fast) | Feeding random garbage bytes to `state.load()` aborts the process instead of returning `false`. A corrupted host project could take the host down with it. |
| 2 | `state-reproducibility-basic` | 🟥 **failed** | After save → reload, **40 of 41 parameters** hold different values (e.g. `Mix` 100 % → 5.56 %, `Release Time` 50 ms → 237.3 ms, `Web Mid Feedback` 0.5 → 0.0256). Host state restore does not round-trip. |
| 3 | `state-reproducibility-binary` | 🟥 failed | Same as #2 (binary read/write path). |
| 4 | `state-reproducibility-buffered` | 🟥 failed | Same as #2 (byte-at-a-time read path). |
| 5 | `param-conversions` | 🟨 failed | `value → string → value → string` is not consistent for `Mid Fast Release Mult (112026420)`: `'0.4897404 x' → 0.010309279896318913 → '0.48974046 x'`. The value-to-string formatter does not emit enough precision to round-trip. |

## Warning

| Test | Detail |
|---|---|
| `process-audio-denormals` | Plugin took **13.65× longer** on denormal input. No flush-to-zero handling — RT-cost risk on silent/decaying passages. |

## Skipped (not applicable / not implemented)

11 skipped: Unix-only symbol tests, `clap.preset-discovery-factory/2` (not implemented),
64-bit audio (not supported), `note-ports` (MIDI-less plugin), `audio-ports-activation`,
`configurable-audio-ports`. These are informational, not defects.

## Assessment / next steps (proposal)

1. **Reproduce against `pre-hardening`** (bundle from tag `pre-hardening`) to confirm
   pre-existing vs. regression. Expected: pre-existing.
2. **`state-invalid-random` crash** — find the panic in the state-deserialization path
   (likely an `unwrap`/index on malformed input in nice-plug 0.3 or plugin `set_state`).
   CLAP requires `load()` to return `false` on invalid data.
3. **`state-reproducibility-*`** — root-cause the round-trip: check whether the CLAP
   wrapper serialises *plain* values but deserialises as *normalised* (or an offset/key
   mismatch in the `params` map), and whether a post-load rescan overwrites values.
   If it is a nice-plug 0.3 framework bug, document + consider upstream report.
4. **`param-conversions`** — bump the multiplier formatter's precision (or format from
   the normalised value with round-trip-safe digits).
5. **Denormals** — consider FTZ/DAZ on the audio thread (platform-specific) or a tiny
   noise floor in the DC blocker; measure with the criterion denormal case.

None of these were fixed in the neon restyle sessions — recorded here per the
hardening megaprompt ("blockers go in `BLOCKERS.md`" / Tier C proposals).
