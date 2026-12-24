// src/gui/resize.rs
//
// Keeps the GUI scale and the window size in step. The page is always laid out at
// BASE_WIDTH x BASE_HEIGHT points; only the zoom factor changes, so it scales and never
// reflows.
//
// `egui-baseview` answers every zoom change by resizing the window by the same ratio, one
// pass after the change was requested. Each pass that applies a new zoom therefore sends one
// `InnerSize` command saying what the window should really be. There are two cases:
//
//   chosen (grip, menu, keyboard, new window)  the window takes the page's shape at that zoom
//   fitted (the host resized the window)       the window stays as it is, the page follows
//
// Sizes called "window units" are DPI-logical pixels (points x zoom). Unlike points, they do
// not change meaning while the zoom changes.

use egui::{CornerRadius, Pos2, Rect, Sense, Vec2, ViewportCommand};

use super::settings::UiSettings;
use super::theme as th;
use super::{BASE_HEIGHT, BASE_WIDTH};

const BASE: Vec2 = Vec2::new(BASE_WIDTH, BASE_HEIGHT);

/// Smallest zoom difference worth following: below this it is only pixel rounding.
const FIT_EPSILON: f32 = 0.002;

/// Corner-grip resolution, about 3 px of window width per step.
const GRIP_STEP: f32 = 0.0025;

/// Side of the painted corner grip, in points.
const GRIP_SIZE: f32 = 20.0;

/// Smallest side of the grip's grab area, in window units, so it does not shrink with the GUI.
const GRIP_HIT: f32 = 24.0;

/// Zoom at which the whole page fits inside `window`.
fn fit_zoom(window: Vec2) -> f32 {
    UiSettings::clamp_scale((window.x / BASE.x).min(window.y / BASE.y))
}

/// Zoom after the grip has travelled `travel` window units, measured along the page diagonal.
fn grip_zoom(start_zoom: f32, travel: Vec2) -> f32 {
    let zoom = start_zoom + travel.dot(BASE) / BASE.length_sq();
    UiSettings::clamp_scale((zoom / GRIP_STEP).round() * GRIP_STEP)
}

/// Where the page goes inside a window of any shape: centred, never off the top or left.
pub(super) fn page_rect(window: Rect) -> Rect {
    let origin = window.min + ((window.size() - BASE) * 0.5).max(Vec2::ZERO);
    Rect::from_min_size(origin, BASE)
}

struct GripDrag {
    start_zoom: f32,
    /// Where the button went down, in window units.
    press: Vec2,
}

/// Per-window state: start from `default()` for every new window.
#[derive(Default)]
pub(super) struct ResizeState {
    /// Zoom applied during the previous pass; `None` until a window has had its first pass.
    last_zoom: Option<f32>,
    /// Zoom that was in effect when this pass's pointer events were converted to points.
    event_zoom: f32,
    /// The requested zoom follows a window resize, so the window must keep its size.
    fitting: bool,
    drag: Option<GripDrag>,
}

impl ResizeState {
    /// Call first in every pass with the current window size. Returns the window in points.
    pub(super) fn begin_pass(&mut self, ctx: &egui::Context, window: Vec2) -> Rect {
        let zoom = ctx.zoom_factor();
        self.event_zoom = self.last_zoom.unwrap_or(zoom);
        let changed = self.last_zoom != Some(zoom);
        let chosen = changed && !self.fitting;

        if changed {
            let size = if chosen { BASE } else { window / zoom };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            self.fitting = false;
        }
        // A chosen zoom has not reached the window yet, so there is nothing to fit to.
        if !chosen {
            self.fit(ctx, window);
        }
        self.last_zoom = Some(zoom);

        Rect::from_min_size(Pos2::ZERO, window / zoom)
    }

    fn fit(&mut self, ctx: &egui::Context, window: Vec2) {
        // While the grip is held it decides the size, not the other way round.
        if self.drag.is_some() {
            return;
        }
        let target = fit_zoom(window);
        if (target - ctx.zoom_factor()).abs() > FIT_EPSILON {
            ctx.set_zoom_factor(target);
            self.fitting = true;
        }
    }

    /// Serum-style grip in the window's bottom-right corner: drag it to change the GUI scale.
    ///
    /// Not a Tab stop: the title's scale menu is the keyboard and single-click way to do this.
    pub(super) fn grip(&mut self, ui: &mut egui::Ui, window: Rect) {
        let hit = GRIP_HIT / ui.ctx().zoom_factor().min(1.0);
        let resp = ui.interact(
            Rect::from_min_max(window.max - Vec2::splat(hit), window.max),
            ui.id().with("ui_scale_grip"),
            Sense::DRAG,
        );
        let hot = resp.hovered() || resp.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }
        self.drag_grip(ui, &resp);
        paint_grip(ui.painter(), window, hot);
    }

    /// Turn the grip's drag into a zoom change.
    ///
    /// Works from the distance travelled since the button went down, not from per-frame
    /// deltas: the same physical pointer position has different point coordinates at every
    /// zoom, so accumulating point deltas feeds each zoom step back into the next one.
    fn drag_grip(&mut self, ui: &egui::Ui, grip: &egui::Response) {
        let ctx = ui.ctx();
        if grip.drag_started() {
            if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
                self.drag = Some(GripDrag {
                    start_zoom: ctx.zoom_factor(),
                    press: press.to_vec2() * self.event_zoom,
                });
                self.fitting = false;
            }
        }

        if grip.dragged() || grip.drag_stopped() {
            // Only fresh positions: an old one was converted with an older zoom.
            let moved = ui.input(|i| {
                i.events.iter().rev().find_map(|event| match event {
                    egui::Event::PointerMoved(pos) => Some(pos.to_vec2()),
                    _ => None,
                })
            });
            if let (Some(drag), Some(pos)) = (&self.drag, moved) {
                let target = grip_zoom(drag.start_zoom, pos * self.event_zoom - drag.press);
                if (target - ctx.zoom_factor()).abs() > GRIP_STEP * 0.5 {
                    ctx.set_zoom_factor(target);
                }
            }
            ctx.request_repaint();
        }

        if !grip.dragged() {
            self.drag = None;
        }
    }
}

fn paint_grip(painter: &egui::Painter, window: Rect, hot: bool) {
    let rect = Rect::from_min_size(
        window.max - Vec2::splat(GRIP_SIZE + 2.0),
        Vec2::splat(GRIP_SIZE),
    );
    let color = if hot { th::ACCENT } else { th::TEXT_MUTED };
    painter.rect_filled(rect, CornerRadius::same(th::HUD_RADIUS), th::BG_INSET);
    painter.rect_stroke(
        rect,
        CornerRadius::same(th::HUD_RADIUS),
        egui::Stroke::new(
            1.0,
            if hot {
                th::ACCENT.linear_multiply(0.6)
            } else {
                th::NEON_BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    let corner = rect.right_bottom() - Vec2::splat(3.0);
    let mut w = 4.0;
    while w <= GRIP_SIZE - 4.0 {
        painter.line_segment(
            [
                Pos2::new(corner.x - w, corner.y),
                Pos2::new(corner.x, corner.y - w),
            ],
            egui::Stroke::new(1.2, color),
        );
        w += 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    /// Stands in for `egui-baseview` on a 96-DPI display: pointer positions are converted to
    /// points with the applied zoom, a zoom change resizes the window by the same ratio, and
    /// an `InnerSize` command overrides that.
    struct FakeWindow {
        ctx: egui::Context,
        state: ResizeState,
        /// Window size in window units.
        size: Vec2,
        /// Zoom the window layer last saw.
        zoom_seen: f32,
        events: Vec<Event>,
    }

    impl FakeWindow {
        fn open(size: Vec2, zoom: f32) -> Self {
            let ctx = egui::Context::default();
            ctx.set_zoom_factor(zoom);
            Self {
                ctx,
                state: ResizeState::default(),
                size,
                zoom_seen: zoom,
                events: Vec::new(),
            }
        }

        fn pass(&mut self) {
            let points = self.size / self.zoom_seen;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, points)),
                events: std::mem::take(&mut self.events),
                ..RawInput::default()
            };
            let (state, size) = (&mut self.state, self.size);
            let mut output = self.ctx.run_ui(input, |ui| {
                let window = state.begin_pass(ui.ctx(), size);
                state.grip(ui, window);
            });
            // Nothing is painted here.
            output.textures_delta.clear();

            let zoom = self.ctx.zoom_factor();
            let mut new_size = None;
            if zoom != self.zoom_seen {
                self.zoom_seen = zoom;
                new_size = Some(points * zoom);
            }
            for command in &output.viewport_output[&egui::ViewportId::ROOT].commands {
                if let ViewportCommand::InnerSize(size) = command {
                    new_size = Some(*size * zoom);
                }
            }
            if let Some(size) = new_size {
                self.resize(size);
            }
        }

        fn resize(&mut self, size: Vec2) {
            self.size = size.round();
        }

        fn settle(&mut self) {
            for _ in 0..4 {
                self.pass();
            }
        }

        fn move_pointer(&mut self, window_pos: Vec2) {
            let pos = (window_pos / self.ctx.zoom_factor()).to_pos2();
            self.events.push(Event::PointerMoved(pos));
        }

        fn button(&mut self, window_pos: Vec2, pressed: bool) {
            self.move_pointer(window_pos);
            self.events.push(Event::PointerButton {
                pos: (window_pos / self.ctx.zoom_factor()).to_pos2(),
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            });
        }

        fn assert_window_matches_page(&self) {
            let expected = BASE * self.ctx.zoom_factor();
            assert!(
                (self.size - expected).abs().max_elem() <= 1.0,
                "window {:?} does not match the page at zoom {}",
                self.size,
                self.ctx.zoom_factor()
            );
        }
    }

    #[test]
    fn grip_drag_tracks_the_pointer_and_every_frame_fits() {
        let mut window = FakeWindow::open(BASE, 1.0);
        window.settle();

        let start = BASE - Vec2::splat(12.0);
        window.button(start, true);
        window.pass();

        let mut zoom = 1.0;
        for step in 1..=40 {
            window.move_pointer(start + BASE * (step as f32 * 0.01));
            window.pass();
            let now = window.ctx.zoom_factor();
            assert!(now >= zoom, "zoom went backwards: {zoom} -> {now}");
            zoom = now;
            window.assert_window_matches_page();
        }
        window.pass();
        assert!((window.ctx.zoom_factor() - 1.4).abs() < 0.005);

        // A resting mouse must leave the size alone.
        let resting = window.size;
        window.settle();
        assert_eq!(window.size, resting);

        window.button(start + BASE * 0.4, false);
        window.settle();
        assert_eq!(window.size, resting);
        window.assert_window_matches_page();
    }

    #[test]
    fn grip_drag_back_and_forth_returns_to_the_start() {
        let mut window = FakeWindow::open(BASE, 1.0);
        window.settle();

        let start = BASE - Vec2::splat(12.0);
        window.button(start, true);
        window.pass();
        for travel in [-0.1, -0.3, -0.8, 0.2, 2.0, 0.0] {
            window.move_pointer(start + BASE * travel);
            window.settle();
            let expected = UiSettings::clamp_scale(1.0 + travel);
            assert!((window.ctx.zoom_factor() - expected).abs() < 0.005);
            window.assert_window_matches_page();
        }
    }

    #[test]
    fn host_resize_scales_the_page_and_keeps_the_window() {
        let mut window = FakeWindow::open(BASE, 1.0);
        window.settle();

        for (size, zoom) in [
            (BASE * 1.5, 1.5),
            (Vec2::new(2000.0, 820.0), 1.0),
            (Vec2::new(590.0, 900.0), 0.5),
        ] {
            window.resize(size);
            // One pass to notice the new size, one to apply the new scale.
            window.pass();
            window.pass();
            assert!((window.ctx.zoom_factor() - zoom).abs() < FIT_EPSILON);
            window.settle();
            assert_eq!(window.size, size);
        }
    }

    #[test]
    fn continuous_host_drag_rescales_on_every_pass() {
        let mut window = FakeWindow::open(BASE, 1.0);
        window.settle();

        for step in 1..=20 {
            let size = (BASE * (1.0 + step as f32 * 0.02)).round();
            window.resize(size);
            window.pass();
            // The page is never more than the one 2 % step behind the window.
            let behind = fit_zoom(size) - window.ctx.zoom_factor();
            assert!(behind.abs() < 0.021, "page lags by {behind}");
            assert_eq!(window.size, size, "the window was pushed back");
        }
    }

    #[test]
    fn grip_can_be_grabbed_at_the_smallest_scale() {
        let mut window = FakeWindow::open(BASE * 0.5, 0.5);
        window.settle();

        let start = BASE * 0.5 - Vec2::splat(20.0);
        window.button(start, true);
        window.pass();
        window.move_pointer(start + BASE * 0.25);
        window.settle();
        assert!((window.ctx.zoom_factor() - 0.75).abs() < 0.005);
    }

    #[test]
    fn chosen_scale_gives_the_window_the_page_shape() {
        let mut window = FakeWindow::open(BASE, 1.0);
        window.settle();
        window.resize(Vec2::new(2000.0, 820.0));
        window.settle();

        window.ctx.set_zoom_factor(1.25);
        window.settle();
        assert_eq!(window.ctx.zoom_factor(), 1.25);
        window.assert_window_matches_page();
    }

    #[test]
    fn reopening_with_a_stale_size_keeps_the_scale() {
        let mut window = FakeWindow::open(BASE * 1.8, 1.5);
        window.settle();
        assert_eq!(window.ctx.zoom_factor(), 1.5);
        window.assert_window_matches_page();
    }
}
