# Plan: drive preset save and load from the parameter map

Status: **proposal, awaiting owner approval.**

## Interface

Unchanged: `Preset::from_params`, `Preset::apply`, `Preset::clean`. What shrinks is the cost of
using the module: a new float, bool or int parameter needs no preset code.

Behind it, one private function in `src/presets/format.rs`:

```rust
/// Every declared parameter, typed, in declaration order.
fn typed_params(params: &SpectralOrgasmParams) -> Vec<(String, TypedParam<'_>)>
// enum TypedParam<'a> { Float(&'a FloatParam), Bool(&'a BoolParam), Int(&'a IntParam) }
```

- It holds the only `unsafe`: turning `ParamPtr` into a reference that lives no longer than the
  borrow of `params` (owner decision 2).
- It allocates, so it is for the editor only. Save and load never run on the audio thread.

Kept exactly: defaults are restored for absent or wrong-typed keys; a whole number is accepted
for a float; unknown keys are ignored; each parameter gets one begin/set/end; all floats are
sent first, then all bools, then all ints.

**Agreed difference (owner decision 1):** among the bools, the six solo/bypass switches are now
sent before `safety_clip`, `dc_blocker` and `clip_soft`. Final values are identical.

A parameter kind other than float, bool or int (an enum) is skipped at run time and makes a
test fail.

## What will not change

- Preset file bytes, keys, version and `ParamValue`; how old files load.
- Parameter IDs, ranges, defaults and declaration order.
- `src/params.rs`, `src/dsp/`, `src/gui/`, `src/presets/manager.rs`, audio processing.
- `Cargo.toml`, `vendor/`, `installer.iss`, `relics/`.
- Existing tests and fixtures. Tests are only added.

## Gates (after every step, run one at a time)

`cargo fmt --all -- --check`, `cargo test` (baseline 128 passed, 0 failed, 5 ignored, plus new
tests), `cargo clippy --all-targets -- -D warnings`, `cargo bench --no-run`,
`cargo xtask bundle spectral_orgasm --release`, clap-validator (44 run, 33 passed, 0 failed,
0 warnings, 11 skipped).

## Steps (one commit each)

### 1. Characterisation tests

New file `tests/preset_mapping.rs`, no production edits:

- Saved bytes for defaults and for a preset with all 57 values changed, against new fixtures.
- Saved keys equal the parameter IDs.
- The full ordered gesture log (begin/set/end, parameter ID, value) for loading: the
  all-changed file, the old 41-key `clean-v1.json` over changed settings, and a file with
  wrong-typed, whole-number-float and unknown keys.

Check they can fail with temporary edits to `format.rs`, then revert.

### 2. Save by walking the parameters

Add `typed_params`; `from_params` uses it. All step 1 results unchanged.

### 3. Load by walking the parameters

`apply` uses it, in three passes (float, bool, int). The only test expectation edited is the
order of the nine switches in the recorded gesture logs, in this same commit, so the difference
is visible in its diff. Saved bytes and every loaded value stay identical.

### 4. Documentation

ADR-0019 and index, `AGENTS.md` module map, Preset System and Parameter Architecture notes,
testing overview, `PROGRESS.md`, session handoff. Then verify, report bundle paths and SHA-256,
and give the FL Studio checklist (owner runs it).

## Note

The saved-bytes fixtures list every parameter, so adding one later means updating them on
purpose. That is a test update, not a preset code change.
