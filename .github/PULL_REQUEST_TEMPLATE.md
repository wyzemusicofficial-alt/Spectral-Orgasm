## Summary

Describe the change and why it is needed.

## Testing

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo xtask bundle spectral_orgasm --release` (for source/DSP/GUI changes)
- [ ] Tested in a DAW (if applicable — mention DAW, OS, format and sample rate)

## Real-time safety

- [ ] No allocation, locks, I/O or logging added to the audio `process()` path
- [ ] Audio-to-GUI communication still uses the lock-free ring buffer / atomics

## Notes

Anything else reviewers should know.
