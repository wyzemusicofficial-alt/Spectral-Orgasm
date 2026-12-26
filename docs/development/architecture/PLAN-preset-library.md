# Plan: preset library module (candidate 2) and list scrolling

The owner asked for both at once (2026-12-25), so there was no separate grilling or approval
stop. Design and reasons: ADR-0020.

| Step | What | Commit |
|---|---|---|
| 1 | Pin the preset bar through simulated clicks | `d6065a2` |
| 2 | `PresetLibrary`, `desktop.rs`, one button helper; no behaviour or look change | `554e4b4` |
| 3 | Feature: the list scrolls | follows step 2 |

Unchanged: parameter IDs and state, preset file format, DSP, latency, plugin identity.
