# Lessons: nice-plug 0.3 / nice-plug-egui 0.4 / egui 0.36

Every row below was checked against the pinned source in this repository or the cargo registry
during the hardening work. Paths are relative to the crate root unless they start with
`C:\Users\...\.cargo\registry`, which is the local cargo cache. Nothing here is copied from the
nice-plug 0.4.2 skill without re-verification; where 0.4.2 differs, the row says so.

## 1. Versions and exports

| Fact | Evidence | Consequence |
|---|---|---|
| This plugin pins `nice-plug 0.3`, `nice-plug-egui 0.4`, `egui 0.36`. | `Cargo.toml:14-16`; `Cargo.lock` resolves `egui 0.36.1`. | The installed nice-plug skill documents 0.4.2 / nice-plug-egui 0.6. Treat it as a hint, then check the 0.3 source. |
| `EnumParam` and `IntParam` both exist in 0.3 and are re-exported by the prelude. | `vendor/nice-plug-0.3.0/src/prelude.rs:33` (`EnumParam`), `:37` (`IntParam`); constructor `nice-plug-core-0.3.0/src/params/enums.rs:342`. | An enum-style proposal can use `EnumParam`; if the GUI has no enum widget, `IntParam` with 0/1/2 is the fallback. |
| `Plugin::editor` returns an associated type in 0.3, not `Box<dyn Editor>`. | `nice-plug-core-0.3.0/src/plugin.rs:129-133,182`; `src/lib.rs:109-120`. | GUI code is written against the 0.3 trait; nih-plug examples with `Box<dyn Editor>` do not compile. |

## 2. CLAP state is an unframed byte stream

| Fact | Evidence | Consequence |
|---|---|---|
| `state.load` reads an 8-byte little-endian payload length, then trusts it. | `vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs:3643-3652`. | Random or corrupt state can request an enormous allocation. The vendored patch rejects lengths above 256 MiB and returns `false`. |
| `read_stream` reads until its slice is full. | `vendor/.../wrapper/clap/util.rs` (`read_stream`). | Pass a slice of exactly the declared length, not the whole spare capacity. The vendored patch slices `spare_capacity_mut()[..length]`. |
| nice-plug 0.4.2 uses the same 256 MiB ceiling. | `nice-plug-0.4.2/src/wrapper/clap/wrapper.rs` (`MAX_STATE_BYTES = 268_435_456`). | The chosen constant and behaviour match the newer upstream, which makes the local patch easy to drop later. |
| `state.load` must tell the host to re-read parameter values. | host path `vendor/.../wrapper.rs:3686-3691`; GUI path already does it at `:1846`. | Without `Task::RescanParamValues`, `clap-validator`'s `state-reproducibility-*` tests fail even though the values were restored. |
| The state serializer is crate-private. | `vendor/nice-plug-0.3.0/src/wrapper/state.rs:94` (`pub(crate) unsafe fn serialize_json`). | Plugin unit tests cannot call it. State round-trip must be proven at host level (clap-validator) or by testing the plugin's own preset format. |

## 3. Parameters and smoothing

| Fact | Evidence | Consequence |
|---|---|---|
| `FloatParam` text conversion goes through `normalized_value_to_string` / `string_to_normalized_value`. | trait `nice-plug-core-0.3.0/src/params.rs:165,168`; float impl `params/float.rs:157,175`. | Text must survive value → text → value → text. Default `f32` `Display` does not for skewed ranges, so all floats use `with_value_to_string(value_formatter(n))` (`nice-plug-core-0.3.0/src/params/float.rs:378`). |
| `with_smoother` only declares a style; the plugin must call `next_step()` to use it. | declarations `src/params.rs:160-326`; `process` reads `.value()` directly at `src/lib.rs:143-191` with no `next_step()` call. | Every parameter is block-quantised today. Do not describe the declared smoothers as active, and do not write a proposal that assumes a smooth ramp unless it adds one in the processor. |
| The round-trip test is cheap and catches formatter drift. | `src/params.rs:338-359` (41 params × 101 steps). | Keep it when adding parameters; it is the only local guard for CLAP `param-conversions`. |

## 4. Editor lifetime

| Fact | Evidence | Consequence |
|---|---|---|
| nice-plug calls `plugin.editor(...)` exactly once, during wrapper construction, and stores the result. | `vendor/.../wrapper/clap/wrapper.rs:774-777`; `.editor(` appears nowhere else in that file. | `self.initial_editor.take().unwrap()` in `src/lib.rs:116` is safe on the first (and only) call. Reopening the GUI reuses the stored editor; it does not call `editor()` again. |
| `create_egui_editor` moves the app into an `Arc<Mutex<A>>` and returns `Option<EguiEditor<A>>`. | `nice-plug-egui-0.4.0/src/lib.rs:39-50`. | The app cannot be kept outside the editor after hand-off. Build it once at construction, move it in, and keep only the editor handle in the plugin. |

## 5. Real-time details

| Fact | Evidence | Consequence |
|---|---|---|
| `ChannelSamples` exposes `len()` and `get_mut(index) -> Option<&mut f32>`, but no immutable `get`. | `nice-plug-core-0.3.0/src/buffer/samples.rs:123-152`. | Index with `get_mut` and match the `Option`; `unwrap()` is a panic path on the audio thread. |
| FTZ is only active when the `unsafe_flush_denormals` feature is enabled, and only inside `process_wrapper`. | `vendor/.../wrapper/util.rs:193-204` (enable), `:208-290` (scoped FTZ + restore); feature in `Cargo.toml:14`. | Enabling the feature fixes host-side denormal cost without DSP changes, but direct DSP tests never run with FTZ, so they cannot prove it. Use `clap-validator`'s `process-audio-denormals` as the host-level gate. |
| The GUI task queue can reject a task. | `schedule_gui` returns a bool; `vendor/.../wrapper.rs:3690-3691` asserts it. | `RescanParamValues` is best-effort under a full queue. Do not treat a dropped rescan as a plugin bug without checking the queue capacity. |

## 6. egui 0.36

| Fact | Evidence | Consequence |
|---|---|---|
| `Context::style_mut` does not exist in egui 0.36; use `all_styles_mut` (both themes) or `style_mut_of(theme, ..)`. | `egui-0.36.1/src/context.rs:2210` (`all_styles_mut`), `:2234` (`style_mut_of`); no `style_mut` definition. | Porting 0.2x/0.3x snippets that call `style_mut` fails to compile. |
| egui 0.36 is what `nice-plug-egui 0.4` builds against. | `Cargo.toml:16`; `Cargo.lock` (`egui 0.36.1`). | Do not copy widget code written for egui 0.31/0.32 without checking signatures. |

## 7. Working rules learned here

1. **Read the wrapper, not just the plugin trait.** Both CLAP defects fixed in this phase live in
   `vendor/nice-plug-0.3.0/src/wrapper/clap/wrapper.rs`; no amount of plugin-side code can fix
   them. Vendor + `[patch.crates-io]` was the smallest safe change.
2. **A host-level validator is part of the test suite.** `cargo test` cannot exercise
   `state.load`, parameter rescans or denormal behaviour through the wrapper.
3. **Verify version-specific claims before repeating them.** The 0.4.2 skill's
   `create_egui_editor(state, repaint_notifier, settings, app)` shape matches 0.4.0 here, but its
   dependency versions and `bundle` command do not.
4. **Prefer a static check to a comment.** The parameter-count assertion and the 101-step text
   round-trip test caught real regressions; a comment would not have.
