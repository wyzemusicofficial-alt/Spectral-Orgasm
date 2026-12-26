---
title: Home
role: dashboard
vault: spectral-orgasm
created: 2026-11-10
---

# 🏠 Spectral Orgasm — Knowledge Vault

**What this is:** a 3-band transient shaper audio plugin (VST3 + CLAP) in Rust, built on the
`nice-plug` framework with an `egui` editor. Crate: `spectral_orgasm` v0.1.0, GPL-3.0-only,
author Wyz3Music.

> [!info] Start here
> New session (human or AI)? Read [[Project Status]] first, then the note for your area.
> Contributors and agents should also read the repo-root `CONTRIBUTING.md`.

## 📍 Navigation

### Core
- [[Project Status]] — what is implemented, working, missing (verified 2026-11-10)
- [[Product Overview]] — what the plugin is and who it's for
- [[Feature Inventory]] — every user-facing feature, verified against code

### Engineering
- [[Codebase Architecture]] — modules, ownership, data flow of the Rust crate
- [[Audio Signal Flow]] — sample-by-sample processing chain
- [[Threading and Real-Time Safety]] — RT rules, locks, cross-thread channels
- [[Parameter Architecture]] - all 60 parameters, ranges, defaults, smoothing
- [[GUI Architecture]] — editor structure and lifecycle
- [[Dependencies and Compatibility]] — crate versions and compatibility constraints

### DSP
- [[DSP Research Index]] — map of algorithm notes
- [[Three-Band Crossover]] · [[Transient Shaper]] · [[Envelope Follower]]
- [[Web Mode Comb Filter]] · [[DC Blocker and Safety Clip]] · [[Spectrum Analyzer]]

### Doing work
- [[Development Workflow]] — how to build, test, verify changes
- [[Current Priorities]] — derived development focus
- [[Known Bugs and Technical Debt]] — open issues and suspects
- [[Documentation Discrepancy Log]] — stale repo docs vs. actual code
- `09 - AI Agent/Session Handoffs/` — where session handoffs live

### UI, quality, release
- [[UI Overview]] · [[Theme and Widgets]] · [[Analyzer Interaction]] · [[Preset System]]
- [[Testing Overview]] · [[Benchmarks]]
- [[Build Guide]] · [[Plugin Formats and Bundling]] · [[Installer and Distribution]] · [[macOS CLAP Build]]

### Governance
- [[ADR Index]] — Architecture Decision Records
- [[Agent Guide]] · [[Documentation Workflow]] · [[Vault Conventions]]
- Templates in `99 - Templates/` (task, bug, ADR, experiment, handoff, research)

## 🔖 Key facts at a glance

| Item | Value (verified) |
|---|---|
| Framework | `nice-plug` 0.3.0 (+ `nice-plug-egui` 0.4.0) |
| GUI | `egui` 0.36.1 — **not Slint** (older docs are stale) |
| Formats | VST3 + CLAP from one `cdylib` (`spectral_orgasm.dll`) |
| DSP core | LR4 3-band crossover → dual-envelope transient shaper per band → optional comb network → optional 2x/4x half-band oversampling (reported latency); stereo independent / linked / mid-side detection |
| RT bridge | `rtrb` ring buffer (8192) audio→GUI, `AtomicF32` sample rate |
| Build | `cargo xtask bundle spectral_orgasm --release` |
| Tests | inline unit tests + criterion benches (`cargo test`, `cargo bench`) |

## 📜 Conventions

Every note carries frontmatter with a `verification:` field — see [[Vault Conventions]]
for what `verified` / `derived` / `unverified` / `proposal` mean. When code and docs
disagree, code wins and the discrepancy is logged in [[Documentation Discrepancy Log]].
