# Spectral Orgasm - Comprehensive Refactoring Analysis

## Executive Summary

Your NIH-plug project has solid technical foundations with good DSP implementation, but suffers from architectural bloat in two areas:

1. **`lib.rs`** (~800 lines): Conflates plugin lifecycle, parameter definition, and audio processing in one god-object
2. **`gui.rs`** (~1200 lines): UI code is repetitive, lacks abstraction for common patterns, and mixes concerns

The refactoring will improve maintainability, testability, and scalability without sacrificing real-time safety or changing observable behavior.

---

## Part 1: Current Architecture Analysis

### 1.1 Data Flow & Responsibilities

#### `lib.rs` (Main Plugin)
**Current Structure:**
- `SpectralOrgasmParams`: Parameter struct with 28 parameters (3 responsibilities mixed)
- `SpectralOrgasm`: Plugin struct managing 6 transient processors + 6 comb filters + 2 crossovers
- `process()`: Complex audio pipeline with 150+ lines

**Responsibilities:**
1. Parameter definition & validation (currently inline)
2. Plugin initialization & lifecycle (initialize, reset, editor)
3. Audio DSP orchestration (crossover → transient shaping → comb filtering → mixing)
4. Ring buffer visualization (implicit dependency on gui)
5. Output safety (DC blocking, safety clamping, delta mode logic)

**Issues:**
- No clear separation between what parameters *are* vs what they *do*
- Plugin struct is tightly coupled to specific DSP configuration (6 transient processors assumes stereo + 3 bands)
- `process()` contains nested stereo/mono branches with duplicated logic
- State scattered across multiple unrelated fields (dc_l, dc_r, crossover_left/right)
- Mode flags (web_mode, delta, safety_clip) embedded in processing logic
- No clear signal flow documentation

#### `gui.rs` (Editor UI)
**Current Structure:**
- 50+ layout/color constants (well-organized)
- `SpectrumState`: Holds UI state + spectrum visualization data
- 30+ drawing functions (mostly low-level egui drawing)
- `draw_editable_value()`: Attempts generic parameter editing but duplicated in multiple places

**Responsibilities:**
1. Visual theme and styling
2. Layout orchestration (sections, spacing)
3. Spectrum analysis and visualization
4. Parameter control widgets
5. Real-time spectrum display from ring buffer

**Issues:**
- Heavy code duplication in parameter sliders + editable value boxes (~500 lines of boilerplate)
- No reusable parameter widget abstraction
- Spectrum visualization decoupled from DSP but tightly coupled to UI (Hann windowing, FFT analysis happens in UI thread)
- Color/layout constants are well-organized but still hard-coded
- Each band section duplicates the same 3-parameter pattern (attack/sustain, delay/feedback/mix)
- No clear separation between "display concerns" and "data flow"

### 1.2 Real-Time Safety Assessment

✅ **Strengths:**
- All DSP on audio thread (no locks acquired in audio loop)
- Ring buffer producer is lock-free (checked with `.free_len()`)
- No allocations in hot path
- Proper denormal protection (clamping < 1e-20)
- DC blocker uses one-pole IIR (very safe)

⚠️ **Concerns (minor):**
- Ring buffer *write* checked for space but no handling if full (implicit drop)
- Editor reads from `Arc<Mutex<>>` on UI thread (correct, but worth documenting)
- DC blocker state (`dc_l`, `dc_r`) scattered as loose tuples (no invariant safety)
- Safety clamping happens twice (once at -1..1, again at -2..2) — unclear intent

---

## Part 2: Proposed Module Structure

### 2.1 Target Architecture

```
src/
├── lib.rs                          (Main plugin entry point, ~150 lines)
├── gui.rs                          (Existing, minimal refactoring needed)
├── params/
│   ├── mod.rs                      (Parameter definitions)
│   ├── schema.rs                   (Parameter validation rules)
│   └── serialization.rs            (Optional: custom serde logic)
├── audio/
│   ├── mod.rs                      (Audio pipeline orchestration)
│   ├── processor.rs                (Main audio processor)
│   ├── pipeline.rs                 (Signal flow composition)
│   └── modes.rs                    (Delta, Web, Normal mode logic)
├── dsp/
│   ├── mod.rs                      (Existing modules)
│   ├── biquad.rs                   (Existing)
│   ├── crossover.rs                (Existing)
│   ├── transientshaper.rs          (Existing)
│   ├── combfilter.rs               (Existing)
│   └── effects.rs                  (New: DC blocker, safety clipping)
└── state/
    ├── mod.rs                      (Persistent plugin state)
    └── dc_blocker.rs               (DC blocker state container)
```

### 2.2 Responsibility Breakdown

**`params/schema.rs`** — Define parameter groups with semantic meaning
```rust
pub struct CrossoverParams {
    pub low_freq: FloatParam,
    pub high_freq: FloatParam,
}

pub struct BandParams {
    pub attack: FloatParam,
    pub sustain: FloatParam,
}

pub struct EnvelopeParams {
    pub attack_time: FloatParam,
    pub release_time: FloatParam,
}
```

**`audio/processor.rs`** — Coordinate the signal chain
```rust
pub struct AudioProcessor {
    crossovers: [ThreeBandCrossover; 2],
    transients: [[TransientProcessor; 3]; 2],  // [channel][band]
    combs: [[CombFilter; 3]; 2],
    dc_blockers: [DcBlockerState; 2],
}

impl AudioProcessor {
    pub fn process(&mut self, sample_l: f32, sample_r: f32, params: &Params) -> (f32, f32) {
        // Orchestrate the signal chain
    }
}
```

**`audio/modes.rs`** — Encapsulate mode-specific logic
```rust
pub enum OutputMode {
    Normal { mix: f32 },
    Delta,
}

pub fn apply_output_mode(
    dry: f32,
    wet: f32,
    mode: OutputMode,
    safety_clip: bool,
) -> f32 { ... }
```

**`state/dc_blocker.rs`** — Make DC blocker state explicit
```rust
pub struct DcBlockerState {
    x_prev: f32,
    y_prev: f32,
}
```

---

## Part 3: Detailed Findings & Recommendations

### 3.1 Code Duplication (High Priority)

#### Finding: Parameter Slider Boilerplate (~500 lines in gui.rs)

**Location:** Lines ~1300-1600 (envelope section, output section, comb controls)

**Pattern:**
```rust
ui.label(RichText::new("Attack Time")...);
ui.horizontal(|ui| {
    let mut attack_time = params.attack_time.value();
    let initial_attack = attack_time;
    let response = ui.add(Slider::new(&mut attack_time, 0.1..=100.0)
        .logarithmic(true).show_value(false));
    if (attack_time - initial_attack).abs() > 0.01 {
        setter.begin_set_parameter(...);
        setter.set_parameter(...);
        setter.end_set_parameter(...);
    }
    if response.secondary_clicked() { /* reset */ }
    draw_editable_value(ui, state, setter, ...);
});
```

**Recommendation:**
Create a reusable `ParameterWidget` abstraction:
```rust
pub struct ParameterControlBuilder {
    label: String,
    param: &FloatParam,
    range: std::ops::RangeInclusive<f32>,
    unit: String,
    logarithmic: bool,
}

impl ParameterControlBuilder {
    pub fn draw(self, ui: &mut egui::Ui, setter: &ParamSetter, state: &mut SpectrumState) {
        ui.label(...);
        ui.horizontal(|ui| {
            // All the boilerplate logic goes here once
            // Automatically handles: slider, editable value, reset
        });
    }
}
```

**Why:** Reduces gui.rs from 1200 → 800 lines, eliminates 6+ instances of identical logic, makes parameter control behavior consistent.

---

#### Finding: Band Section Duplication

**Location:** Lines ~360-450 (LOW/MID/HIGH band controls)

**Pattern:** Three identical `draw_band_section()` calls with only title/color/params different.

**Current:**
```rust
draw_band_section(ui, setter, state, "LOW", LOW_BAND_ACCENT, LOW_BAND_BG, 
                  &params.low_attack, &params.low_sustain);
draw_band_section(ui, setter, state, "MID", MID_BAND_ACCENT, MID_BAND_BG, 
                  &params.mid_attack, &params.mid_sustain);
draw_band_section(ui, setter, state, "HIGH", HIGH_BAND_ACCENT, HIGH_BAND_BG, 
                  &params.high_attack, &params.high_sustain);
```

**Recommendation:**
```rust
const BANDS: &[(
    &str,
    egui::Color32,
    egui::Color32,
)] = &[
    ("LOW", LOW_BAND_ACCENT, LOW_BAND_BG),
    ("MID", MID_BAND_ACCENT, MID_BAND_BG),
    ("HIGH", HIGH_BAND_ACCENT, HIGH_BAND_BG),
];

// In draw_three_band_controls:
for (i, (title, accent, bg)) in BANDS.iter().enumerate() {
    let (attack, sustain) = match i {
        0 => (&params.low_attack, &params.low_sustain),
        1 => (&params.mid_attack, &params.mid_sustain),
        _ => (&params.high_attack, &params.high_sustain),
    };
    draw_band_section(ui, setter, state, title, *accent, *bg, attack, sustain);
}
```

**Why:** Makes the 3-band structure explicit, easier to extend to 4+ bands, centralizes band metadata.

---

### 3.2 Complex/Unclear Functions (Medium Priority)

#### Finding: `lib.rs::process()` is doing too much (150+ lines)

**Location:** Lines ~590-760

**Issues:**
1. **Nested stereo/mono branches** with identical logic (lines ~650-700 and ~700-750)
   - Both paths: input gain → DC block → crossover → transient shaping → comb filter → mixing
   - Code is copy-pasted with minimal differences

2. **Mode logic buried in DSP** (lines ~670-685, ~740-755)
   - Delta vs Normal mode decision happens inline
   - Hard to understand what delta mode *means*
   - Unclear whether `left_gained` is the right reference for dry signal

3. **Safety concerns scattered**
   - DC blocking is conditional (enabled by param) but not abstracted
   - Safety clamping happens at lines ~696, ~732, ~756 (three times!)
   - Unclear if double-clamping is intentional or bug

**Recommendation 1: Extract stereo/mono processing into helper**
```rust
pub fn process_stereo_sample(
    left: f32,
    right: f32,
    processor: &mut AudioProcessor,
    params: &AudioParams,
    dc_blocker_enabled: bool,
) -> (f32, f32) {
    // Unified logic for stereo path
}

pub fn process_mono_sample(
    input: f32,
    processor: &mut AudioProcessor,
    params: &AudioParams,
    dc_blocker_enabled: bool,
) -> f32 {
    // Unified logic for mono path (reuses most of stereo)
}

// In process():
for mut channel_samples in buffer.iter_samples() {
    let (output_l, output_r) = match channel_samples.len() {
        2 => process_stereo_sample(...),
        1 => (process_mono_sample(...), 0.0),
        _ => (0.0, 0.0),
    };
    // write output
}
```

**Recommendation 2: Encapsulate mode logic**
```rust
pub enum OutputMode {
    Normal { mix: f32 },
    Delta,
}

pub fn mix_output(
    dry: f32,
    wet: f32,
    mode: OutputMode,
    output_gain: f32,
    safety_clip: bool,
) -> f32 {
    let raw = match mode {
        OutputMode::Normal { mix } => dry * (1.0 - mix) + wet * mix,
        OutputMode::Delta => wet - dry,
    };
    
    let gained = raw * output_gain;
    
    if safety_clip {
        gained.clamp(-1.0, 1.0)
    } else {
        gained
    }
    // Note: Remove outer clamp at -2.0..2.0 — it's redundant
}
```

**Recommendation 3: Make DC blocker state explicit**
```rust
pub struct DcBlockerState {
    x_prev: f32,
    y_prev: f32,
    coeff: f32, // = 0.997
}

impl DcBlockerState {
    pub fn process(&mut self, input: f32) -> f32 {
        let y = input - self.x_prev + self.coeff * self.y_prev;
        let y = if y.abs() < 1e-20 { 0.0 } else { y };
        self.x_prev = input;
        self.y_prev = y;
        y
    }
}
```

**Why:** Dramatically improves readability, makes intent clearer, easier to test mode logic independently, eliminates copy-paste bugs.

---

#### Finding: `gui.rs::draw_editable_value()` is fragile (~100 lines)

**Location:** Lines ~155-220

**Issues:**
1. **Too many parameters** (9 arguments!): `ui`, `state`, `setter`, `param`, `min`, `max`, `speed`, `suffix`, `decimals`, `size`
   - Hard to use correctly, easy to get arguments wrong
   - No validation that `min < max`

2. **Complex state machine** for edit mode
   - Two rendering paths (edit vs display mode)
   - Relies on persistent UI ID to track which field is being edited
   - No clear documentation of edge cases (e.g., what if user edits both a slider and box simultaneously?)

3. **Parsing is naive** (line ~185)
   - `trim_end_matches(suffix.trim())` can fail with unexpected input
   - No error handling for parse failures
   - Silently ignores invalid input instead of giving user feedback

**Recommendation:**
```rust
pub struct ParameterEditBox {
    param: &FloatParam,
    min: f32,
    max: f32,
    unit: &str,
    decimals: usize,
}

impl ParameterEditBox {
    pub fn show(
        self,
        ui: &mut egui::Ui,
        state: &mut EditorState,
        setter: &ParamSetter,
    ) -> egui::Response {
        // Better structured, easier to test
        // Reduced parameter count
    }
}
```

**Why:** Improves usability (better error messages), reduces cognitive load, makes it easier to extend with features like undo/redo.

---

### 3.3 Hidden Invariants & Assumptions (High Priority)

#### Finding 1: Parameter groups are implicit

**Current:** 28 parameters scattered in `SpectralOrgasmParams` with no grouping.

**Invariants that should be explicit:**
- `low_freq < high_freq` (enforced by parameter ranges, but not documented)
- `attack_time >= 0.1` and `release_time >= 10.0` (enforced in transient shaper, not in params)
- Crossover frequencies must be between 20Hz and 16kHz (implicit in ranges)

**Recommendation:** Create parameter group structs
```rust
pub struct CrossoverParams {
    pub low_freq: FloatParam,   // 20Hz-500Hz
    pub high_freq: FloatParam,  // 1kHz-16kHz
}

pub struct BandParams {
    pub low: SingleBandParams,
    pub mid: SingleBandParams,
    pub high: SingleBandParams,
}

pub struct SingleBandParams {
    pub attack: FloatParam,  // -24dB to +24dB
    pub sustain: FloatParam, // -24dB to +24dB
}

// In SpectralOrgasmParams:
crossover: CrossoverParams,
bands: BandParams,
envelope: EnvelopeParams,
output: OutputParams,
modes: ModeParams,
web_mode_controls: WebModeParams,
```

**Why:** Documents parameter relationships, makes it clear which parameters are related, easier to handle parameter changes together, cleaner extraction of parameter subsets.

---

#### Finding 2: Web Mode parameters are "hidden" and decoupled

**Current:** `web_*_delay`, `web_*_feedback`, `web_*_mix` are defined as individual parameters but only used when `web_mode` is true.

**Issue:** No compile-time guarantee that web mode parameters are initialized before comb filters use them.

**Better design:**
```rust
pub struct WebModeParams {
    pub enabled: BoolParam,
    pub low: CombFilterParams,
    pub mid: CombFilterParams,
    pub high: CombFilterParams,
}

pub struct CombFilterParams {
    pub delay_ms: FloatParam,
    pub feedback: FloatParam,
    pub mix: FloatParam,
}

// In plugin initialization:
if params.web_mode.enabled {
    // Comb filters already have their params available
}
```

**Why:** Makes the feature structure explicit, easier to enable/disable entire feature groups, prevents accidental use of uninitialized parameters.

---

#### Finding 3: Crossover state duplication (6 DSP objects for stereo + 3 bands)

**Current:**
```rust
crossover_left: ThreeBandCrossover,
crossover_right: ThreeBandCrossover,
transient_low_left: TransientProcessor,
transient_low_right: TransientProcessor,
// ... 10 more fields
```

**Issue:** No clear way to abstract this pattern, makes code repetitive.

**Better design:**
```rust
pub struct StereoDspChain<T> {
    left: T,
    right: T,
}

pub struct BandedDspChain<T> {
    low: T,
    mid: T,
    high: T,
}

// In SpectralOrgasm:
crossovers: StereoDspChain<ThreeBandCrossover>,
transients: StereoDspChain<BandedDspChain<TransientProcessor>>,
combs: StereoDspChain<BandedDspChain<CombFilter>>,
```

**Why:** Reduces field count, makes the stereo + banded structure explicit, easier to add per-band effects later.

---

### 3.4 NIH-plug Best Practices & Violations

#### Issue 1: Parameter smoothing strategy is unclear

**Current:** All parameters use `SmoothingStyle::Linear(ms)` with varying smoothing times.

**Problem:** No documented reason for different smoothing times. Is it perceptually justified, or just arbitrary?

**Better practice:**
```rust
/// Smoothing times should be:
/// - Fast (20ms) for automation that needs responsiveness (gains, mix)
/// - Medium (50ms) for frequencies and time-based parameters
/// - Slow (100ms) for rarely-changed settings

// Example:
pub fn low_freq() -> FloatParam {
    FloatParam::new(...)
        .with_smoother(SmoothingStyle::Linear(50.0))  // ← Document why 50ms
}
```

**Recommendation:** Add comments explaining smoothing rationale.

---

#### Issue 2: No sample-accurate parameter changes

**Current:** `SAMPLE_ACCURATE_AUTOMATION: bool = true` but not leveraged.

**Problem:** 
- Crossover frequencies updated once per block (line ~586)
- Envelope times updated once per block (line ~590)
- But transient attack/sustain applied per-sample (line ~659)

**Better:** Either use block-level smoothing consistently, or implement true sample-accurate changes.

**Recommendation:**
```rust
// Document the choice:
// We use block-level parameter updates for:
// - Crossover frequencies (LR4 filters need stable cutoffs)
// - Envelope times (expensive to recompute per sample)
// But per-sample for:
// - Transient gains (small computational cost)
//
// This is a reasonable compromise between quality and performance.
```

---

#### Issue 3: Delta mode logic is not documented

**Current:** Lines ~674-677 and ~745-748 compute `wet - dry`.

**Questions:**
1. Should dry signal include DC blocking? (Currently yes, but is that intentional?)
2. Why is delta mode useful for a transient shaper? (No docstring)
3. Should delta mode bypass the DC blocker? (Unclear)

**Recommendation:**
```rust
/// Delta mode outputs only the difference (wet - dry).
/// 
/// Use case: Comparing the effect of processing independently.
/// 
/// Note: The dry reference includes DC blocking if enabled.
/// This means delta output includes DC-blocking artifacts if you later
/// compare it to the dry signal without DC blocking.
pub fn calculate_delta_output(wet: f32, dry: f32) -> f32 {
    wet - dry
}
```

---

#### Issue 4: Ring buffer for visualization is not real-time safe

**Current:** Lines ~531-538 write to ring buffer only if space available, otherwise silently drop.

**Problem:** 
- Visualization may miss samples during buffer overflow
- No indication to user that samples are being dropped
- No way to debug if visualization looks wrong

**Better practice:**
```rust
// In plugin config:
const VIZ_BUFFER_SIZE: usize = 8192;

// In process():
if let Err(_) = self.sample_producer.push(sample) {
    // Ring buffer is full - this is OK, but log it in development builds
    #[cfg(debug_assertions)]
    eprintln!("Visualization ring buffer overflow");
}
```

**Why:** Maintains real-time safety, makes silent failures visible during development.

---

### 3.5 Safety & Correctness Issues

#### Issue 1: Double safety clamping

**Location:** Lines ~696, ~732, ~756

**Current:**
```rust
let (final_l, final_r) = if safety_clip {
    (output_l.clamp(-1.0, 1.0), output_r.clamp(-1.0, 1.0))
} else {
    (output_l, output_r)
};

// Then later:
*channel_samples.get_mut(0).unwrap() = final_l.clamp(-2.0, 2.0);
*channel_samples.get_mut(1).unwrap() = final_r.clamp(-2.0, 2.0);
```

**Problem:** 
- First clamp to -1..1 (safety_clip mode)
- Then always clamp to -2..2 (emergency fallback)
- Unclear intent: Is -2..2 emergency protection? Then safety_clip should be -2..2.
- If safety_clip is intentional -1..1, then outer clamp is never reached.

**Recommendation:**
```rust
let output = if safety_clip {
    output.clamp(-1.0, 1.0)  // User-controlled safety threshold
} else {
    output.clamp(-10.0, 10.0) // Emergency fallback for bugs
};

*channel_samples.get_mut(0).unwrap() = output;
```

**Why:** Clarifies the safety model, removes redundant clamps.

---

#### Issue 2: DC blocker state is not thread-safe

**Current:** `dc_l` and `dc_r` are tuples `(f32, f32)` updated directly on audio thread.

**Problem:** 
- If accessed from multiple threads (e.g., during `initialize()`), data race possible
- State should be reset during `reset()` but isn't explicitly (happens implicitly at plugin init)

**Better design:**
```rust
pub struct DcBlockerState {
    x_prev: f32,
    y_prev: f32,
}

impl DcBlockerState {
    pub fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

// In SpectralOrgasm:
dc_blocker_left: DcBlockerState,
dc_blocker_right: DcBlockerState,

// In reset():
self.dc_blocker_left.reset();
self.dc_blocker_right.reset();
```

**Why:** Makes state intent clear, ensures reset is called explicitly, easier to debug.

---

#### Issue 3: Envelope follower has internal safety but no external validation

**Location:** `transientshaper.rs` line ~65

**Current:**
```rust
let attack_samples = (self.attack_time_ms * 0.001 * self.sample_rate).max(1.0);
```

**Issue:** 
- `max(1.0)` ensures non-zero denominator, but what if `sample_rate` is 0?
- What if `attack_time_ms` is negative (shouldn't happen, but not checked)?

**Better:**
```rust
pub fn set_times(&mut self, attack_time_ms: f32, release_time_ms: f32) -> Result<(), &'static str> {
    if attack_time_ms < 0.0 || release_time_ms < 0.0 {
        return Err("Times must be non-negative");
    }
    if attack_time_ms < 0.01 {
        return Err("Attack time must be >= 0.01ms");
    }
    // ... rest of logic
    Ok(())
}
```

**Why:** Fail-fast on invalid input, easier to debug parameter issues.

---

### 3.6 Maintainability & Extensibility Issues

#### Issue 1: Hard to add new bands

**Current:** Assumes exactly 3 bands (LOW, MID, HIGH) at compile time.

**To add 4+ bands:** Must modify:
1. `SpectralOrgasmParams` (add new parameters)
2. `SpectralOrgasm` struct (add new crossovers, transient processors, comb filters)
3. `lib.rs::process()` (add processing logic)
4. `gui.rs` (add new UI section, band controls)

**Better design:** Use array-based approach
```rust
pub struct SpectralOrgasm {
    pub num_bands: usize,
    pub crossovers: Vec<ThreeBandCrossover>,  // Oversimplified; use better design
    pub transients: Vec<Vec<TransientProcessor>>,
    // etc.
}
```

**Recommendation for now:** Document the hard-coded 3-band assumption, and note that extending to 4+ bands requires refactoring the entire signal chain.

---

#### Issue 2: GUI is tightly coupled to specific band/parameter structure

**Current:** `draw_three_band_controls()` assumes exactly 3 bands with exactly 2 parameters each.

**To add web mode controls to main band section:** Must modify `draw_band_section()` and `draw_comb_controls()` separately.

**Better:** Parameterize band layout
```rust
struct BandUIConfig {
    title: &'static str,
    accent: egui::Color32,
    params: &[ParameterConfig],  // Generic parameter specs
}

fn draw_band_ui(ui: &mut egui::Ui, config: &BandUIConfig, ...) {
    // Automatically draws all params in config
}
```

---

## Part 4: Refactoring Plan (Priority Order)

### Phase 1: Parameter Organization (Low Risk, High Clarity)
**Goal:** Make parameter relationships explicit without changing code structure.
1. Create `params/schema.rs` with parameter group structs
2. Update `SpectralOrgasmParams` to use nested structs
3. Update all parameter access to use new paths (e.g., `params.crossover.low_freq` instead of `params.low_freq`)
4. Add doc comments explaining parameter ranges and relationships

**Estimate:** 2-3 hours
**Risk:** Low (pure refactoring, can verify by comparing before/after parameter smoothing)

---

### Phase 2: Audio Processing Abstraction (Medium Risk, High Value)
**Goal:** Separate audio DSP orchestration from plugin lifecycle.
1. Create `audio/processor.rs` with unified `AudioProcessor` struct
2. Extract DSP state management (crossovers, transients, combs, DC blockers)
3. Implement `process_sample()` that takes structured params
4. Extract stereo/mono branching into separate functions
5. Add tests for edge cases (silence, extreme gains, etc.)

**Estimate:** 4-5 hours
**Risk:** Medium (significant refactoring, must test thoroughly)

---

### Phase 3: Mode Encapsulation (Low Risk, High Clarity)
**Goal:** Make delta/normal/web mode logic explicit and testable.
1. Create `audio/modes.rs` with `OutputMode` enum
2. Extract mode-specific logic into pure functions
3. Update `lib.rs::process()` to use new mode logic
4. Add unit tests for each mode

**Estimate:** 2-3 hours
**Risk:** Low (isolated logic, easy to test)

---

### Phase 4: UI Widget Abstraction (Medium Risk, High Maintainability)
**Goal:** Eliminate parameter slider boilerplate.
1. Create parameter widget builder patterns
2. Extract `ParameterControlBuilder` for common slider + editable value pattern
3. Replace ~500 lines of duplication with ~150 lines of widget definitions
4. Test that all parameters still respond correctly

**Estimate:** 3-4 hours
**Risk:** Medium (GUI changes, need to verify all controls work)

---

### Phase 5: Documentation & Comments (Low Risk, High Understanding)
**Goal:** Explain invariants, design decisions, edge cases.
1. Add doc comments to public API
2. Document parameter smoothing rationale
3. Document delta mode behavior
4. Add module-level comments explaining signal flow
5. Add "gotchas" section for future maintainers

**Estimate:** 2-3 hours
**Risk:** None (pure documentation)

---

## Part 5: Quick Wins (Can be Done Immediately)

1. **Rename `EditableValue` to `ParameterEditBox`** (lib.rs line ~155)
   - Makes intent clearer
   - 5 minutes

2. **Extract magic constants to named constants** (lib.rs line ~586)
   - `const DC_FILTER_COEFF: f32 = 0.997;`
   - 10 minutes

3. **Add explicit `DcBlockerState` struct** (minimal change)
   - Replace `(f32, f32)` tuples with named struct
   - Makes code self-documenting
   - 20 minutes

4. **Remove redundant outer safety clamp** (lib.rs line ~756)
   - Choose between -1..1 or -2..2, not both
   - 5 minutes

5. **Add band metadata table** (gui.rs line ~330)
   - Extract BANDS constant for DRY principle
   - 15 minutes

6. **Document web mode parameters** (lib.rs line ~120)
   - Add doc comment explaining when they're used
   - 10 minutes

**Total for quick wins:** ~65 minutes

---

## Part 6: NIH-plug Best Practices to Adopt

1. **Use `#[must_use]` on DSP constructors**
   - Prevents accidental silent failures
   ```rust
   #[must_use]
   pub fn new(sample_rate: f32) -> Self { ... }
   ```

2. **Implement `fmt::Debug` on plugin state**
   - Helps with debugging in DAW logs
   ```rust
   impl fmt::Debug for SpectralOrgasm {
       fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
           f.debug_struct("SpectralOrgasm")
               .field("sample_rate", &self.sample_rate)
               .finish()
       }
   }
   ```

3. **Add BYPASS_PROCESSING constant for plugin metadata**
   - Some DAWs use this to optimize silent plugin chains

4. **Document latency** (currently 0, which is correct for IIR, but should be explicit)
   ```rust
   const LATENCY_SAMPLES: u32 = 0;  // All IIR filters, no lookahead needed
   ```

5. **Consider adding metadata to parameter names**
   - Instead of "Low Attack", use "Low Band: Attack"
   - Helps DAW automation lists stay organized

---

## Part 7: Summary of Key Improvements

| Aspect | Current | After Refactoring | Benefit |
|--------|---------|------|---------|
| **Code Organization** | 2 monolithic files | 7 focused modules | Easier to find code, modify features independently |
| **Parameter Logic** | 28 loose params | 8 grouped param structs | Document relationships, prevent invalid combinations |
| **GUI Boilerplate** | 500 lines duplicated | 150 lines using builders | Easier to maintain, consistent behavior |
| **Audio Processing** | Inline in `process()` | Separate `AudioProcessor` | Testable, reusable, easier to understand |
| **Mode Logic** | Scattered in DSP | Encapsulated in `modes.rs` | Testable, easy to add new modes |
| **Safety Clamping** | Double clamp (unclear) | Single semantic clamp | Clearer intent, easier to reason about |
| **DC Blocker State** | Loose tuple `(f32, f32)` | Explicit `DcBlockerState` | Type-safe, self-documenting |
| **Documentation** | Minimal | Detailed (invariants, gotchas) | Fewer bugs, easier onboarding |

---

## Part 8: Estimated Timeline

- **Phase 1** (Parameters): 2-3 hours
- **Phase 2** (Audio DSP): 4-5 hours
- **Phase 3** (Modes): 2-3 hours
- **Phase 4** (GUI Widgets): 3-4 hours
- **Phase 5** (Documentation): 2-3 hours
- **Quick Wins** (parallel): 1 hour

**Total: 14-19 hours** (spread across sprints to minimize risk)

**Recommended approach:** Do Quick Wins first (66 min), then Phase 1-2, then test thoroughly before Phase 3-4.

---

## Conclusion

Your codebase has **solid DSP foundations** and **good real-time safety practices**. The refactoring is about **clarity, maintainability, and reducing cognitive load** — not fixing bugs. The proposed changes will make the code significantly easier to extend, test, and reason about without sacrificing performance or behavior.

**Start with Quick Wins to build momentum, then tackle Phase 1-2 for maximum impact on code organization.**

