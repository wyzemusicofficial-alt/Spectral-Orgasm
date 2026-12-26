# Adversarial review — Phase 6

Date: 2026-12-14 · Branch: `gui-neon` · Reviewer: lead agent (three lenses, read-only on
history; fixes applied separately and re-verified).

The three lenses are the ones named in the megaprompt: (A) audio-thread safety,
(B) changed sound / state / preset compatibility, (C) false or stale documentation and
unverified assumptions. Every finding below is either fixed in this session or explicitly
accepted with a reason.

## Findings

| ID | Lens | Severity | Finding | Evidence | Resolution |
|---|---|---|---|---|---|
| A1 | RT safety | High | `Plugin::process` used `get_mut(0/1).unwrap()` on the channel iterator. The buffer config makes failure impossible in practice, but an `unwrap` is a panic path on the audio thread. | `src/lib.rs:197-206` before fix | **Fixed**: `get_mut(..)` is matched and the sample is skipped if absent; no behaviour change. `tests/golden_dsp.rs`, `rt_alloc.rs` still pass. |
| A2 | RT safety / state | Medium | Vendored `state.load` passed `read_buffer.spare_capacity_mut()` directly to `read_stream`. Allocators may return more capacity than requested, and `read_stream` reads until the slice is full — a valid payload could be over-read and rejected. | `vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs:3670` before fix | **Fixed**: slice spare capacity to `[..length]`. Validator still 33/0/0/11. |
| A3 | RT safety | Low | `self.initial_editor.take().unwrap()` in `Plugin::editor` panics if the framework calls `editor()` twice. | `src/lib.rs:116` | **Accepted**: nice-plug calls `plugin.editor(...)` exactly once at wrapper construction (`vendor/.../wrapper.rs:774-777`, and it is the only `.editor(` call in that file). Not on the audio thread. |
| A4 | RT safety | Low | Parameter text formatters allocate a `String`. | `src/params.rs:11-13` | **Accepted**: `value_to_string` is only reached from host/GUI parameter interfaces, never `process()`. |
| B1 | Compatibility | Medium | `Logs.MD` said "16 web-on hashes changed … 96 kHz"; `PROGRESS.md` said 32. Both cannot be right, and the golden matrix actually uses 44.1 and 48 kHz. | `tests/golden_dsp.rs:16,104`; `Logs.MD:225`; `PROGRESS.md:51` | **Fixed**: verified 1 web config × 4 non-silent signals × 2 rates × 4 chunk sizes = 32; corrected `Logs.MD`; `PROGRESS.md` already 32. |
| B2 | Compatibility | Low | A stale count is exactly the kind of thing that hides a real hash change. Cross-checked `src/params.rs` against `pre-hardening`: only `with_value_to_string` lines and the round-trip test differ. | `git diff pre-hardening..HEAD -- src/params.rs` | **Accepted**: 41 `#[id]`s, identical ranges/defaults; preset fixture test loads and round-trips. |
| B3 | Compatibility | Low | `unsafe_flush_denormals` changes host output only for denormal inputs; the golden tests call DSP directly and never enable FTZ, so they cannot prove the host path. | `vendor/.../util.rs:193-282`; `tests/golden_dsp.rs` | **Accepted with evidence**: clap-validator `process-audio-denormals` changed from warning to success; this is the host-level proof. |
| C1 | Docs | Medium | `docs/hardening/MEGAPROMPT.md` is still a placeholder ("PENDING PASTE"), so upstream phase wording is unavailable. | `docs/hardening/MEGAPROMPT.md:3-5` | **Accepted as known gap**, recorded in `FINAL_REPORT.md`; content not invented. |
| C2 | Docs | Medium | No DAW test was run; FL Studio behaviour is unverified. | — | **Accepted**: explicit hand-test list in `FINAL_REPORT.md`. |
| C3 | Docs | Low | Proposal CPU/latency/tap figures are analytical estimates. | `docs/proposals/03`, `04`, `05` | **Accepted**: each is labelled as an estimate in its document. |
| C4 | Docs | Low | The proposal 01 draft claimed `FloatParam` smoothing is applied; this plugin never calls `next_step()` and reads `.value()` per block. | `src/lib.rs:143-191`; `src/params.rs:160-326` | **Fixed** before commit: section 4/5 and the parameter table now say block-quantised and no smoother is stepped. |
| C5 | Docs | Low | `clap_validation_after.md` states "44 tests run"; the JSON contains 33 success + 11 skipped = 44. | `%TEMP%\opencode\clap_final.json` | **Verified**, no change. |

## Checks that produced no finding

- **Parameter identity**: `Select-String '#\[id = '` → 41 before and after; no ID, range or default
  changed (`git diff pre-hardening..HEAD -- src/params.rs`).
- **Preset v1**: `tests/fixtures/clean-v1.json` loads, has all 41 keys, equals current defaults and
  round-trips; committed with the test.
- **Audio-thread allocation**: `tests/rt_alloc.rs` still reports zero allocations with the new
  bounds-checked channel access.
- **Forced debug toggles**: no `debug_*`, `force_*`, `todo!` or `unimplemented!` in
  `src/gui/mod.rs`; `SpectralOrgasmEditor::new` has no test-mode switches.
- **Remaining `unwrap`s** in `src/`: preset manager and settings (GUI thread), preview binary,
  unit tests, and the one-shot editor handle above. None is reachable from `process()`.

## Re-run gates after the fixes

| Command | Result |
|---|---|
| `cargo check --all-targets` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass, no warnings |
| `cargo test` | 35 passed / 0 failed / 2 ignored |
| `cargo bench --bench dsp_benchmarks` | table in `docs/bench_after.md`; stereo 452.5 ns vs 481.7 ns pre-hardening |
| `cargo xtask bundle spectral_orgasm --release` | pass, both artifacts refreshed 2026-12-14 23:03 |
| `clap-validator validate --json` | **33 success / 0 failed / 0 warnings / 11 skipped**; `state-invalid-random`, `state-reproducibility-{basic,binary,buffered}`, `param-conversions`, `process-audio-denormals` all `success` |
| `cargo build --release --bin preview` + launch | pass, window stayed alive |
