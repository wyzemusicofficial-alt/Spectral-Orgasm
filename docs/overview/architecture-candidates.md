# Architecture deepening candidates

**Explore scope:** `git log --oneline -20` puts recent DSP hardening, preset, GUI routing and tests first. The review range `65bbb82..HEAD` adds substantial logic in `src/dsp/chain.rs`, `src/params.rs`, `src/presets.rs`, and a 2,098-line DSP correctness test. I also inspected the 1,311-line editor module because it is a major current module.

`GLOSSARY.md` and `docs/adr/` do not exist. Domain vocabulary and decisions are in `knowledge/01 - Product/Feature Inventory.md` and `knowledge/08 - Decisions/`; relevant decisions include ADR-0002 (egui migration), ADR-0003 (rtrb analyzer bridge), ADR-0004 (explicit rectangle layout), ADR-0010 (solo/bypass), and ADR-0011 (DSP hardening). No candidate reverses those decisions.

The architecture skill requests its exact vocabulary; each candidate below describes a **module**, **interface**, **depth**, **seam**, **adapter**, **leverage**, and **locality**. Deletion test: an abstraction is worthwhile only if it deletes repeated decisions or exposes a smaller test surface; merely moving lines to helpers does not deepen a module.

## 1. Replace the Web-mode callback clear with O(1) history invalidation

**Strength: Strong.**

**Files:** `src/dsp/chain.rs:250-280`; `src/dsp/combfilter.rs:1-10,188-191`.

**Problem:** when Web fades to zero, each `ChannelProcessor` calls `clear_buffer()` three times. Each buffer has 19,201 floats, and stereo can clear all six in the same audio sample. That is allocation-free and bounded but introduces a large burst of memory writes on the audio thread.

**Deepening:** give the comb-history module a small interface that invalidates old samples in O(1), for example by generation tags/validity metadata or a reset epoch. Keep sample ownership and the comb’s feedback rules local to that module. Preserve the current “old echoes never replay after Web-off” behavior, with tests at 44.1/48/384 kHz and rapid toggles.

**Seam / adapter:** the channel processor should request “discard history”; the comb module owns how old samples become unreadable. There is one current comb implementation, so a second adapter would be hypothetical. Do not build a generic storage adapter just for this call.

**Leverage and locality:** removes a worst-case callback spike from the central real-time seam and makes the no-replay rule testable through one comb interface. The deletion test passes only if it eliminates full-buffer clearing from the sample path instead of wrapping `.fill(0)` in another method.

**Before / after:**

```text
Before: audio sample → fade reaches 0 → clear 3 × 19,201 floats per channel
After:  audio sample → fade reaches 0 → invalidate history in O(1)
        next comb reads observe only current-generation samples
```

## 2. Pair per-band parameters and DSP state behind one deep band module

**Strength: Strong.**

**Files:** `src/dsp/chain.rs:13-66,68-97,401-427,445-527`; `src/lib.rs:151-215`; `src/params.rs:65-141,217-328`.

**Problem:** Low/Mid/High each repeat attack/sustain/gain, four envelope multipliers, comb parameters, transient state, and comb state. `ProcessingValues` flattens the values, and `prepare_block()` spells out 18 comb setters and six envelope updates for left/right. The same band-by-band naming has to be maintained when reading params in `lib.rs`.

**Deepening:** model a `BandValues` value and a matching per-channel band state, with a fixed `[Band; 3]` indexed by a domain enum or constant. Keep the crossover output order explicit and keep all storage allocated at construction. Let the band module own per-band smoothing and comb configuration behind a narrow interface.

**Seam / adapter:** the three current bands share the same algorithm, so one interface for a band is real leverage; no runtime adapter or dynamic dispatch is needed. Avoid creating an adapter layer between every field and the processing loop.

**Leverage and locality:** per-band changes become local; mismatched left/right values and omitted bands become easier to test through a small interface. The deletion test: the new module should remove repeated per-band update blocks and flat fields, not bury those same lists in a tuple-conversion helper.

**Before / after:**

```text
Before: ProcessingValues.low_*, mid_*, high_* → six explicit channel/band update blocks
After:  [BandValues; 3] → [BandState; 3] per channel → one shared band update rule
```

## 3. Give editor sections and their state a deeper module boundary

**Strength: Worth exploring.**

**Files:** `src/gui/mod.rs:53-80,132-230,237-1309`; `src/gui/widgets.rs:1-835`; `src/gui/analyzer.rs:1-570`.

**Problem:** `src/gui/mod.rs` is 1,311 lines and owns editor lifecycle, preset state, GUI-scale popups, section layout, and Web/Advanced sections. `ui()` wires all those sections together. Some seams are already real: widgets and analyzer are separate modules; the page-level functions still mix layout with direct state mutation.

**Deepening:** extract cohesive editor modules only where a full section can own its local state and behavior (for example preset interaction or the settings menu), leaving the root editor module responsible for order and shared host handles. The interface should be smaller than each implementation and keep data flow explicit.

**Seam / adapter:** sections currently call the same `ParamSetter` and borrow shared params. There is not yet evidence for multiple editor backends, so avoid an editor adapter abstraction. Keep egui as the deliberate implementation per ADR-0002.

**Leverage and locality:** a focused section module makes future changes and tests local. The deletion test rejects splitting every drawing function into one-function files or introducing wrappers that add indirection without deleting editor state coupling.

**Before / after:**

```text
Before: editor module ── lifecycle + presets + layout + settings + disclosures
After:  editor shell ── section interfaces ── locally owned preset/settings state
        widgets and analyzer remain the existing shared drawing modules
```

## Top recommendation

Candidate 1 has the clearest real-time risk and strongest deletion test: the current implementation writes about 0.44 MiB of comb history on one stereo sample at fade completion. Measure it on a host before changing behavior, then replace the synchronous clear with an O(1) invalidation scheme and preserve the no-replay tests. Candidate 2 is the best broad maintainability improvement after the release gate. Candidate 3 should be incremental; a mechanical file split is not a win by itself.

## Repo vocabulary and decisions checked

No `GLOSSARY.md` or `docs/adr/` found. The product uses LOW/MID/HIGH, Web mode, Delta, and solo/bypass in `knowledge/01 - Product/Feature Inventory.md`. `knowledge/08 - Decisions/ADR-0002 egui Editor Replacing Slint.md`, ADR-0003, ADR-0004, ADR-0010, and ADR-0011 inform the candidates above. This review stops at listing candidates; no grilling loop or issue creation was performed.
