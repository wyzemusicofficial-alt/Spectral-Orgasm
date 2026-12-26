# Final report — hardening Phases 3.5-8

- Date: 2026-12-14
- Branch: `gui-neon` (hardening Phases 0-3 + GUI neon + this work)
- Base commit at start: `8d9f3eb`
- Final commit: see `git log --oneline 8d9f3eb..HEAD`
- Machine: Intel Core i9-10850K, Windows 11 Pro, `rustc 1.99.1`

## 5-line summary

1. CLAP host validation is now clean: **33 success / 0 failed / 0 warnings / 11 skipped**,
   up from 27/5/1/11, with corrupt state, state reproducibility, parameter text and
   denormal cost all fixed.
2. Two of those were framework defects; nice-plug 0.3.0 is vendored with three documented
   patches (bounded state read, post-load parameter rescan, FTZ feature), and the
   parameter-text fix is in plugin code.
3. Five Tier C design proposals and a cited `LESSONS_NICE_PLUG.md` are written; nothing in
   them is implemented and no existing parameter ID, range or default changed.
4. All gates pass on the final tree: clippy `-D warnings`, 35 tests, benches, bundle,
   preview launch, clap-validator.
5. Known gaps: no FL Studio hand test, `MEGAPROMPT.md` is still a placeholder, and the
   vendored patch should be upstreamed.

## What changed

### Phase 3.5 — CLAP failures

| Test (baseline) | Cause | Fix | After |
|---|---|---|---|
| `state-invalid-random` (crash `0xc0000409`) | `state.load` trusted an 8-byte length and allocated it | Reject > 256 MiB, `try_reserve_exact`, read exactly `length` bytes, `set_len` last | success |
| `state-reproducibility-{basic,binary,buffered}` | No `CLAP_PARAM_RESCAN_VALUES` after restore | Schedule `Task::RescanParamValues` on successful load | success |
| `param-conversions` | Default `f32` text does not round-trip for skewed ranges | Fixed-decimal `with_value_to_string` formatters | success |
| `process-audio-denormals` (warning, 13.65×) | No FTZ on the process thread | Enable `unsafe_flush_denormals` | success |

The state and rescan defects are unreachable from plugin code, hence the vendored crate;
see `vendor/nice-plug-0.3.0/PATCHES.md` and `knowledge/08 - Decisions/ADR-0009 ...`.

### Phase 4 — proposals (docs only)

`docs/proposals/README.md` indexes five additive designs: envelope multipliers,
per-band solo/bypass, soft clip/limiter, oversampling, stereo mid/side. Each has problem,
new IDs, DSP sketch, RT/CPU notes, preset compatibility, test plan and risks. No `src/`
change, no new parameter.

### Phase 5 — gates

`docs/bench_after.md` records the final run. `tests/fixtures/clean-v1.json` is a
pre-hardening `Clean` preset generated from `Preset::clean()` at a tree where
`src/presets.rs` and all defaults match `pre-hardening` (only display formatters changed
later); `presets::tests::pre_hardening_clean_preset_loads_and_round_trips` loads it,
checks all 41 keys, equality with current defaults and JSON round-trip.

### Phase 6 — adversarial review

`docs/hardening/ADVERSARIAL_REVIEW.md`. Two code findings fixed:

- `unwrap()` on channel access in `Plugin::process` → guarded `get_mut` (no behaviour
  change, removes a panic path).
- Vendored `read_stream` was given the whole spare capacity → sliced to the declared
  length (avoids an over-read if the allocator returns extra capacity).

Documentation finding fixed: `Logs.MD` said 16 web hashes at "96 kHz"; the golden matrix
is 44.1/48 kHz and the correct count is **32** (`tests/golden_dsp.rs:16,104`).

### Phase 7 — lessons

`LESSONS_NICE_PLUG.md`, 20+ facts with file:line evidence, including: 0.3 vs 0.4.2 API
differences, CLAP state framing, `with_smoother` being inert unless `next_step()` is
called, the editor being constructed exactly once, `ChannelSamples` having no immutable
`get`, FTZ scope, and egui 0.36 having `all_styles_mut` but no `Context::style_mut`.

### Phase 8 — housekeeping

`PROGRESS.md` 16 → 32; `Logs.MD` corrected and appended; ADR-0009 added and indexed;
Project Status and Threading notes updated; `docs/hardening/HANDOFF.md` rewritten.

## Evidence (commands run in this session)

| Command | Result |
|---|---|
| `cargo check --all-targets` | pass |
| `cargo clippy --all-targets -- -D warnings` | pass, no warnings |
| `cargo test` | 35 passed / 0 failed / 2 ignored |
| `cargo bench --bench dsp_benchmarks` | stereo 452.51 ns, web 472.08 ns, full chain 169.79 ns (pre-hardening: 481.70 / 496.60 / 183.00) |
| `cargo xtask bundle spectral_orgasm --release` | pass; CLAP and VST3 both timestamped 2026-12-14 23:03 |
| `clap-validator validate --json` | 33 success / 0 failed / 0 warnings / 11 skipped |
| `cargo build --release --bin preview` + launch | window process stayed alive |

## Commits in this phase

```
215e1ca docs(hardening): record CLAP validation baseline
d8ea59d fix(clap): harden state load and flush denormals
7fad267 fix(params): make value text round-trip stable
ae1af11 docs(hardening): record post-fix CLAP validation and handoff
6d34844 test(presets): load and round-trip a pre-hardening Clean preset
65bbb82 docs(proposals): add five Tier C design proposals and index
d06ac0e fix(rt): remove unwrap from the audio thread channel access
fa9c6c0 fix(clap): bound the state read to the declared length
```

## Known gaps and unverified assumptions

1. **`docs/hardening/MEGAPROMPT.md` is still "PENDING PASTE".** The owner has not pasted
   the original megaprompt; Phase 4-8 scope was taken from the task brief and repo docs.
   Its content was not invented.
2. **No DAW run.** FL Studio was not available in this environment. The hand tests below
   are mandatory before release.
3. **Host state for IDs absent from old state** is untested. JSON presets are proven by
   the fixture test; CLAP/VST3 host state restoration of new IDs is an assumption stated
   in the proposals.
4. **The vendored patch is local.** Upstreaming both state fixes and dropping `vendor/`
   remains an obligation; the crates.io checksum is absent from `Cargo.lock` by design.
5. **Proposal CPU/latency/tap figures are estimates**, labelled as such.
6. **Bench percentages move several percent between runs**; the conservative claim is
   "no regression vs pre-hardening", not the exact final percentage.

## FL Studio hand tests (required)

1. **Save/load project**: set non-default values, save, close, reopen; every control and
   the sound must restore. This exercises `state.save`/`state.load` in the real host.
2. **Reopen editor**: close and reopen the plugin window several times; no crash.
3. **Undo/redo and automation**: automate attack, mix, output gain; reload the project;
   automation lanes must still show/apply the restored values.
4. **Bypass**: toggle the plugin bypass on/off while audio plays; no click or stuck gain.
5. **Preset**: save a user preset, load it after a restart, and load the built-in "Clean".
6. **Corrupt state (optional)**: load a project whose plugin state was truncated; the
   plugin should load with defaults or report failure, never crash the DAW.

## Unchanged / untouched

- No parameter ID, range or default changed; 41 IDs before and after.
- `installer.iss`, `Graphical Assets/` and `opencode.jsonc` were not modified or committed.
- No blanket `cargo fmt`; no forced debug toggles (none exist in `SpectralOrgasmEditor::new`).
