# Contributing to Spectral Orgasm

Thanks for your interest in improving Spectral Orgasm. Bug reports, feature ideas and
pull requests are welcome.

## Getting Started

1. Fork the repository and create a branch from `main`.
2. Install the [Rust](https://rustup.rs/) stable toolchain. On Windows, install Visual
   Studio Build Tools with the C++ workload and Windows SDK.
3. Build and test locally:

```shell
cargo xtask bundle spectral_orgasm --release
cargo test
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

The standalone editor preview is useful for UI work without a DAW:

```shell
cargo run --release --bin preview
```

## Real-Time Safety

The audio `process()` path is strictly real-time safe:

- No heap allocation, locks, file/network I/O, logging or panics per sample or block.
- Audio-to-GUI communication goes only through the lock-free `rtrb` ring buffer and
  parameter atomics. Never introduce a mutex shared with the audio thread.
- Keep block setup in the snapshot/parameter mapping path; `src/dsp/` does not depend on
  `nice_plug` or UI code.

The `tests/rt_alloc.rs` tests guard allocation behaviour in the processor.

## Making Changes

- Keep changes focused and preserve the existing module structure:
  - `src/params.rs` — parameter declarations and `bands()` grouping
  - `src/snapshot.rs` — parameter-to-DSP mapping for each block
  - `src/dsp/` — signal processing
  - `src/gui/` — egui editor and widgets
  - `src/presets/` — preset format, factory presets and library
  - `src/spectrum.rs` — GUI-thread FFT analyzer
- Add or update tests when behaviour changes. Regression tests live under `tests/`; inline
  unit tests live next to the code with `#[cfg(test)]`.
- Never report a plugin change as done from `cargo build` alone. Run
  `cargo xtask bundle spectral_orgasm --release` and confirm `target/bundled/` updated.
- Update documentation when you change DSP stages, parameters, signal flow, build
  commands or UI behaviour. The living documentation is in `knowledge/` (Obsidian-style
  vault; start at `knowledge/00 - Dashboard/Home.md`). The docs index is in
  `docs/README.md`.
- Record significant architectural decisions as an ADR in
  `knowledge/08 - Decisions/` using the existing template.

## Submitting a Pull Request

- Describe what changed and why, including how you tested it.
- Mention DAW/OS/format details if you tested the plugin in a host.
- Ensure CI checks pass (format, build, test, clippy).
- Keep unrelated changes out of the PR.

## Reporting Bugs

Use the issue templates on GitHub and include:

- OS and DAW/version
- Plugin format (VST3 or CLAP), sample rate and buffer size
- Steps to reproduce, expected and actual behaviour
- Any relevant logs, screenshots or a minimal preset that triggers the issue

## License

By contributing, you agree that your contributions are licensed under
**GPL-3.0-only**, the same license as the project (see [LICENSE](LICENSE)).
