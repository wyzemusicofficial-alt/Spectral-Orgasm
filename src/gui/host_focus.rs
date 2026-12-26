// src/gui/host_focus.rs
//
// Who gets the keyboard when the editor is embedded in a host on Windows.
//
// `baseview` 0.3.2 consumes every key message while its window has focus, whether or not the
// GUI used it, and a click anywhere in the editor gives it focus. So focus goes back to the
// host as soon as no text field needs it; otherwise Space and the DAW's shortcuts stay dead.
// It goes to whichever host window had it before, falling back to the top-level window.

use nice_plug_egui::baseview::PlatformHandle;

use super::widgets as w;

/// Call before the page is drawn: a click in the host does not always move focus away from
/// the editor, so report it as the window losing focus, which commits an open value box.
pub(super) fn begin_pass(ctx: &egui::Context, window: &PlatformHandle) {
    if let Some(other) = platform::focused_elsewhere(window) {
        ctx.data_mut(|d| d.insert_temp(previous_focus_key(), other));
    }
    // Only a press that starts outside: a text selection dragged out of the editor is not one.
    let down = platform::mouse_down();
    let was_down = ctx.data_mut(|d| {
        std::mem::replace(
            d.get_temp_mut_or_default::<bool>(mouse_was_down_key()),
            down,
        )
    });
    if down && !was_down && w::value_box::is_editing(ctx) && platform::cursor_is_elsewhere(window) {
        ctx.input_mut(|i| i.events.push(egui::Event::WindowFocused(false)));
    }
}

/// Call after the page is drawn.
pub(super) fn end_pass(ctx: &egui::Context, window: &PlatformHandle) {
    w::value_box::end_pass(ctx);
    if needs_keyboard(ctx, platform::mouse_down()) || !platform::is_embedded_and_focused(window) {
        return;
    }
    // A knob or slider must not keep a focus ring for keys it will no longer receive.
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    let previous = ctx.data(|d| d.get_temp::<usize>(previous_focus_key()));
    platform::focus_host_soon(window, previous);
}

fn mouse_was_down_key() -> egui::Id {
    egui::Id::new("host_focus_mouse_down")
}

fn previous_focus_key() -> egui::Id {
    egui::Id::new("host_focus_previous")
}

/// Text is being edited, or a gesture that started in the editor is still going.
///
/// `mouse_down` is the system's button state. egui's is not used: `egui-baseview` drops a
/// release that follows the pointer leaving the window, and egui then stays "down".
fn needs_keyboard(ctx: &egui::Context, mouse_down: bool) -> bool {
    w::value_box::is_editing(ctx)
        || ctx.text_edit_focused()
        || mouse_down
        || ctx.input(|i| {
            i.keys_down.contains(&egui::Key::Enter) || i.keys_down.contains(&egui::Key::Escape)
        })
}

#[cfg(windows)]
mod platform {
    use std::cell::Cell;
    use std::ffi::c_void;

    use nice_plug_egui::baseview::PlatformHandle;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    type Hwnd = *mut c_void;
    type TimerProc = unsafe extern "system" fn(Hwnd, u32, usize, u32);

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetFocus() -> Hwnd;
        fn SetFocus(hwnd: Hwnd) -> Hwnd;
        fn GetAncestor(hwnd: Hwnd, flags: u32) -> Hwnd;
        fn IsChild(parent: Hwnd, hwnd: Hwnd) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn SetTimer(hwnd: Hwnd, id: usize, elapse_ms: u32, proc: Option<TimerProc>) -> usize;
        fn KillTimer(hwnd: Hwnd, id: usize) -> i32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn WindowFromPoint(point: Point) -> Hwnd;
    }

    const GA_ROOT: u32 = 2;
    const VK_LBUTTON: i32 = 1;
    const VK_RBUTTON: i32 = 2;
    /// Distinct from `baseview`'s frame timer (4242).
    const RELEASE_TIMER: usize = 0x534F;

    thread_local! {
        /// Window to focus when the pending timer fires. Only the focused editor schedules
        /// one, and a thread has one focused window.
        static TARGET: Cell<usize> = const { Cell::new(0) };
    }

    /// The window of this thread that has focus, unless it is the editor's own.
    pub(super) fn focused_elsewhere(window: &PlatformHandle) -> Option<usize> {
        let hwnd = hwnd(window)?;
        // Safety: plain window queries.
        unsafe {
            let focus = GetFocus();
            (!focus.is_null() && focus != hwnd && IsChild(hwnd, focus) == 0)
                .then_some(focus as usize)
        }
    }

    fn hwnd(window: &PlatformHandle) -> Option<Hwnd> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as Hwnd),
            _ => None,
        }
    }

    pub(super) fn mouse_down() -> bool {
        // Safety: no pointers involved.
        [VK_LBUTTON, VK_RBUTTON]
            .into_iter()
            .any(|key| unsafe { GetAsyncKeyState(key) } < 0)
    }

    pub(super) fn cursor_is_elsewhere(window: &PlatformHandle) -> bool {
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        let mut point = Point { x: 0, y: 0 };
        // Safety: `point` is a valid out pointer.
        unsafe { GetCursorPos(&mut point) != 0 && WindowFromPoint(point) != hwnd }
    }

    pub(super) fn is_embedded_and_focused(window: &PlatformHandle) -> bool {
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        // Safety: `hwnd` is the live editor window. A standalone window is its own root.
        unsafe { GetFocus() == hwnd && GetAncestor(hwnd, GA_ROOT) != hwnd }
    }

    pub(super) fn focus_host_soon(window: &PlatformHandle, previous: Option<usize>) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        TARGET.set(previous.unwrap_or(0));
        // `SetFocus` calls back into the window procedure at once, and `egui-baseview` is
        // borrowed while the GUI runs. A timer callback runs from the message loop instead.
        // Safety: the timer dies with the window.
        unsafe {
            SetTimer(hwnd, RELEASE_TIMER, 10, Some(focus_host));
        }
    }

    unsafe extern "system" fn focus_host(hwnd: Hwnd, _message: u32, id: usize, _time: u32) {
        // Safety: called by the system for the live window that owns the timer.
        unsafe {
            KillTimer(hwnd, id);
            if GetFocus() == hwnd && !mouse_down() {
                // A destroyed or hidden window is not visible.
                let previous = TARGET.get() as Hwnd;
                let target = if !previous.is_null() && IsWindowVisible(previous) != 0 {
                    previous
                } else {
                    GetAncestor(hwnd, GA_ROOT)
                };
                SetFocus(target);
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use nice_plug_egui::baseview::PlatformHandle;

    pub(super) fn mouse_down() -> bool {
        false
    }

    pub(super) fn cursor_is_elsewhere(_window: &PlatformHandle) -> bool {
        false
    }

    pub(super) fn focused_elsewhere(_window: &PlatformHandle) -> Option<usize> {
        None
    }

    pub(super) fn is_embedded_and_focused(_window: &PlatformHandle) -> bool {
        false
    }

    pub(super) fn focus_host_soon(_window: &PlatformHandle, _previous: Option<usize>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_is_needed_only_for_text_and_live_gestures() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut run = |events: Vec<egui::Event>, focus: bool| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut needed = false;
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.text_edit_singleline(&mut text);
                if focus {
                    response.request_focus();
                } else {
                    response.surrender_focus();
                }
                needed = needs_keyboard(ui.ctx(), false);
            });
            output.textures_delta.clear();
            needed
        };

        run(vec![], false);
        assert!(!run(vec![], false), "idle");
        assert!(run(vec![], true), "text field focused");
        assert!(!run(vec![], false), "text field left");
        assert!(needs_keyboard(&ctx, true), "gesture in progress");
    }
}
