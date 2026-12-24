# Plan: move the block snapshot out of `process()`

Status: **proposal, awaiting owner approval.** Terms: `GLOSSARY.md`.

## Interface

New private module `src/snapshot.rs`, declared `mod snapshot;` in `src/lib.rs`:

```rust
/// Reads every parameter once and converts it to the units the DSP uses.
pub(crate) fn read(params: &SpectralOrgasmParams) -> ProcessingValues
```

What the caller may rely on:

- Safe on the audio thread: no allocation, lock, I/O or panic path.
- Call once per block and use the same result for `prepare_block` and every sample.
- Values are the parameters' current values, not smoothed (as today).
- `bands`, `solo` and `bypass` are in low, mid, high order.
- Input and output gain treat -24 dB as true silence. Band gains do not.
- Percentages become 0.0..=1.0; `stereo_mode` and `oversample` are limited to 0..=2.

It hides every unit conversion and which parameter feeds which field.

Behind the seam: only the translation (`src/lib.rs:146-224` today). Latency reporting, the
sample loop and the analyzer feed stay in `process()`. No trait: there is one implementation.

## What will not change

- Sound, look, reported latency, bus layouts, plugin IDs, name and vendor.
- Parameter IDs, ranges, defaults and mappings; preset and project state formats.
- `src/dsp/`, `src/params.rs`, `src/gui/`, `src/presets/`, `ProcessingValues`.
- `Cargo.toml` (no new dependency), `vendor/`, `installer.iss`, `relics/`.
- Existing tests and golden hashes. Tests are only added; none is deleted or moved.

## Gates (after every step, run one at a time)

1. `cargo fmt --all -- --check`
2. `cargo test` (baseline 121 passed, 0 failed, 4 ignored, plus the new tests)
3. `cargo clippy --all-targets -- -D warnings`
4. `cargo bench --no-run`
5. `cargo xtask bundle spectral_orgasm --release`
6. clap-validator (baseline 44 run, 33 passed, 0 failed, 0 warnings, 11 skipped)

## Steps (one commit each)

### 1. Characterisation tests through the real `process()`

No production edits.

- `tests/common/plugin_host.rs`: stand-in host contexts and a render helper. Builds a fresh
  `SpectralOrgasm`, calls `activate`, sets parameters through `param_map()`, processes in blocks.
- `tests/golden_dsp.rs`: new test with its **own** file `tests/golden/plugin_hashes.golden`.
  `hashes.golden` is not touched.
  - **One parameter at a time:** all 57, from a base setting where each is audible
    (48 kHz, 512-sample blocks, stereo drum-like bursts). Fails if a change has no effect.
  - **Scenarios:** defaults; low and high range ends (gains kept above mute); each stereo
    mode; Web off/on; delta off/on; oversampling off/2x/4x; parameters changed mid-render;
    mono.
  - Scenarios run at 44.1/48/96 kHz, in blocks of 1, 64, 512, 2048 and irregular sizes, with
    impulse, step, sine sweep, seeded noise, drum-like bursts and silence-then-burst. This
    full cross is the intended set; if it makes `cargo test` noticeably slow, it is trimmed
    and the subset that runs is listed in the test file.
- `tests/rt_alloc.rs`: the real `process()` allocates nothing after `activate`, including
  mid-render parameter changes. Update the file's "coverage limit" header to match.
- `tests/dsp_oversampling.rs`: the host is told the latency only when it changes.

Proof the tests can fail, each reverted afterwards: swap the mid and high attack lines in
`lib.rs`; make a tiny temporary DSP change. Both must turn the new tests red.

`activate` through a stand-in context has not been compiled yet. If it cannot be done without
editing production code, **stop** and propose the smallest change.

If a test finds the plugin itself allocating or panicking today, log it, do not fix it, and
**stop** to report.

### 2. Move the translation

- Create `src/snapshot.rs` with `read`; move the expression as it is, changing only
  `self.params` to `params` and the import paths. No tidy-ups.
- `process()` becomes `let vals = snapshot::read(&self.params);`.
- Remove the imports `lib.rs` no longer uses.
- Every hash from step 1 must be unchanged. If one differs, undo and investigate.

### 3. Tests at the new interface

`#[cfg(test)]` in `src/snapshot.rs`:

- Default parameters give the expected snapshot, field by field.
- Changing each of the 57 parameters changes its own field and no other. A test helper lists
  every field with no `..`, so a new DSP field fails to compile until it is listed.
- Conversions: the -24 dB mute rule for input/output against band gains, percentages, dB to
  linear for band gains and the clip curve.

No derives are added to DSP types for this.

### 4. Documentation

- ADR-0018 (block snapshot module), with the ADR index.
- Module map section in `AGENTS.md`.
- Vault notes that describe the mapping as living in `process()`, plus Codebase Architecture
  and Project Status; tech debt #5 narrowed.
- `docs/architecture/PROGRESS.md` and a session handoff.

Then verify, report bundle paths and SHA-256, and give the FL Studio checklist (owner runs it).

## Side effect to know about

Creating the plugin in a test creates the user preset folder and `Clean.json` if missing, as
opening the plugin does. It never overwrites a file.
