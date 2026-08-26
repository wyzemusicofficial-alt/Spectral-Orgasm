use std::error::Error;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::PhysicalSize;
use nice_plug::editor::{Editor, EditorHandle, HostMethods, ParentWindowHandle, SpawnedEditor};
use plotters::prelude::*;
use realfft::{num_complex::Complex, RealFftPlanner, RealToComplex};
use ringbuf::HeapConsumer;
use rwh_06 as rwh06;
use slint::{Rgb8Pixel, SharedPixelBuffer};
use slint_baseview::{
    HasRawWindowHandle as HasRawWindowHandle05, SlintWindow, WindowOpenOptions, WindowScalePolicy,
};

use crate::params::SpectralOrgasmParams;

slint::include_modules!();

const WINDOW_WIDTH: f64 = 1080.0;
const WINDOW_HEIGHT: f64 = 940.0;

const SPECTRUM_DRAIN_CHUNK: usize = 2048;
const SPECTRUM_MAX_CHUNKS_PER_TICK: usize = 8;

const FFT_SIZE: usize = 2048;
const SPECTRUM_BANDS: usize = 128;
const PLOT_WIDTH: u32 = 1028;
const PLOT_HEIGHT: u32 = 220;
const MIN_FREQ: f32 = 20.0;
const MAX_FREQ: f32 = 20_000.0;
const DB_FLOOR: f32 = -90.0;
const DB_CEIL: f32 = 6.0;
const RENDER_INTERVAL: Duration = Duration::from_millis(33);

/// Bridges nice-plug's raw-window-handle 0.6 parent handles to the
/// raw-window-handle 0.5 trait that `slint-baseview`/`baseview` consume.
struct ParentHandle(rwh06::RawWindowHandle);

// SAFETY: The handle is just a plain integer/pointer wrapper, and baseview only
// reads it on the thread `open_parented()` is called from.
unsafe impl Send for ParentHandle {}

impl ParentHandle {
    fn new(parent: ParentWindowHandle) -> Self {
        let raw = match parent {
            ParentWindowHandle::Win32Hwnd(hwnd) => {
                rwh06::RawWindowHandle::Win32(rwh06::Win32WindowHandle::new(hwnd))
            }
            _ => panic!("Unsupported platform window handle"),
        };

        Self(raw)
    }
}

unsafe impl HasRawWindowHandle05 for ParentHandle {
    fn raw_window_handle(&self) -> raw_window_handle::RawWindowHandle {
        match self.0 {
            rwh06::RawWindowHandle::Win32(h) => {
                let mut out = raw_window_handle::Win32WindowHandle::empty();
                out.hwnd = h.hwnd.get() as *mut core::ffi::c_void;
                out.hinstance = h
                    .hinstance
                    .map_or(std::ptr::null_mut(), |v| v.get() as *mut core::ffi::c_void);
                raw_window_handle::RawWindowHandle::Win32(out)
            }
            _ => panic!("Unsupported platform window handle"),
        }
    }
}

#[derive(Debug)]
pub struct SlintEditorError;

impl std::fmt::Display for SlintEditorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the editor operation is not supported")
    }
}

impl Error for SlintEditorError {}

pub struct SpectralOrgasmEditor {
    params: Arc<SpectralOrgasmParams>,
}

impl SpectralOrgasmEditor {
    pub fn new(params: Arc<SpectralOrgasmParams>) -> Self {
        Self { params }
    }
}

macro_rules! bind_float_callback {
    ($ui:expr, $callback:ident, $params:expr, $ctx:expr, $param:ident) => {{
        let params = $params.clone();
        let ctx = $ctx.clone();
        $ui.$callback(move |v| {
            let setter = ctx.param_setter();
            setter.begin_set_parameter(&params.$param);
            setter.set_parameter(&params.$param, v);
            setter.end_set_parameter(&params.$param);
        });
    }};
}

macro_rules! bind_bool_callback {
    ($ui:expr, $callback:ident, $params:expr, $ctx:expr, $param:ident) => {{
        let params = $params.clone();
        let ctx = $ctx.clone();
        $ui.$callback(move |v| {
            let setter = ctx.param_setter();
            setter.begin_set_parameter(&params.$param);
            setter.set_parameter(&params.$param, v);
            setter.end_set_parameter(&params.$param);
        });
    }};
}

fn register_callbacks(params: &Arc<SpectralOrgasmParams>, ui: &Main, gui_context: &GuiContext) {
    bind_float_callback!(ui, on_low_freq_changed, params, gui_context, low_freq);
    bind_float_callback!(ui, on_high_freq_changed, params, gui_context, high_freq);
    bind_float_callback!(ui, on_low_attack_changed, params, gui_context, low_attack);
    bind_float_callback!(ui, on_low_sustain_changed, params, gui_context, low_sustain);
    bind_float_callback!(ui, on_mid_attack_changed, params, gui_context, mid_attack);
    bind_float_callback!(ui, on_mid_sustain_changed, params, gui_context, mid_sustain);
    bind_float_callback!(ui, on_high_attack_changed, params, gui_context, high_attack);
    bind_float_callback!(ui, on_high_sustain_changed, params, gui_context, high_sustain);
    bind_float_callback!(ui, on_attack_time_changed, params, gui_context, attack_time);
    bind_float_callback!(ui, on_release_time_changed, params, gui_context, release_time);
    bind_float_callback!(ui, on_input_gain_changed, params, gui_context, input_gain);
    bind_float_callback!(ui, on_output_gain_changed, params, gui_context, output_gain);
    bind_float_callback!(ui, on_mix_changed, params, gui_context, mix);
    bind_bool_callback!(ui, on_web_mode_changed, params, gui_context, web_mode);
    bind_bool_callback!(ui, on_delta_changed, params, gui_context, delta);
    bind_float_callback!(ui, on_web_low_delay_changed, params, gui_context, web_low_delay);
    bind_float_callback!(ui, on_web_low_feedback_changed, params, gui_context, web_low_feedback);
    bind_float_callback!(ui, on_web_low_mix_changed, params, gui_context, web_low_mix);
    bind_float_callback!(ui, on_web_mid_delay_changed, params, gui_context, web_mid_delay);
    bind_float_callback!(ui, on_web_mid_feedback_changed, params, gui_context, web_mid_feedback);
    bind_float_callback!(ui, on_web_mid_mix_changed, params, gui_context, web_mid_mix);
    bind_float_callback!(ui, on_web_high_delay_changed, params, gui_context, web_high_delay);
    bind_float_callback!(ui, on_web_high_feedback_changed, params, gui_context, web_high_feedback);
    bind_float_callback!(ui, on_web_high_mix_changed, params, gui_context, web_high_mix);
}

fn sync_params(params: &SpectralOrgasmParams, ui: &Main) {
    ui.set_low_freq_value(params.low_freq.value());
    ui.set_high_freq_value(params.high_freq.value());
    ui.set_low_attack_value(params.low_attack.value());
    ui.set_low_sustain_value(params.low_sustain.value());
    ui.set_mid_attack_value(params.mid_attack.value());
    ui.set_mid_sustain_value(params.mid_sustain.value());
    ui.set_high_attack_value(params.high_attack.value());
    ui.set_high_sustain_value(params.high_sustain.value());
    ui.set_attack_time_value(params.attack_time.value());
    ui.set_release_time_value(params.release_time.value());
    ui.set_input_gain_value(params.input_gain.value());
    ui.set_output_gain_value(params.output_gain.value());
    ui.set_mix_value(params.mix.value());
    ui.set_web_mode_value(params.web_mode.value());
    ui.set_delta_value(params.delta.value());
    ui.set_web_low_delay_value(params.web_low_delay.value());
    ui.set_web_low_feedback_value(params.web_low_feedback.value());
    ui.set_web_low_mix_value(params.web_low_mix.value());
    ui.set_web_mid_delay_value(params.web_mid_delay.value());
    ui.set_web_mid_feedback_value(params.web_mid_feedback.value());
    ui.set_web_mid_mix_value(params.web_mid_mix.value());
    ui.set_web_high_delay_value(params.web_high_delay.value());
    ui.set_web_high_feedback_value(params.web_high_feedback.value());
    ui.set_web_high_mix_value(params.web_high_mix.value());
}

/// Shared per-editor GUI state for the spectrum display.
#[derive(Default)]
struct SpectrumState {
    analyzer: Option<SpectrumAnalyzer>,
    last_render: Option<Instant>,
}

/// Drains the scope ring buffer, computes an FFT magnitude spectrum and
/// renders it as a log-frequency chart with plotters into an RGB bitmap that
/// is blitted into the Slint UI.
struct SpectrumAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    history: Vec<f32>,
    band_edges: [usize; SPECTRUM_BANDS],
    pixels: Vec<u8>,
}

impl SpectrumAnalyzer {
    fn new(sample_rate: f32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        let mut window = vec![0.0f32; FFT_SIZE];
        for (k, w) in window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (core::f32::consts::TAU * k as f32 / (FFT_SIZE - 1) as f32).cos());
        }

        // Log-spaced band edges mapped to FFT bins (Nyquist-capped).
        let nyquist = sample_rate * 0.5;
        let mut band_edges = [0usize; SPECTRUM_BANDS];
        for (i, edge) in band_edges.iter_mut().enumerate() {
            let freq = MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf(i as f32 / SPECTRUM_BANDS as f32);
            *edge = ((freq.min(nyquist) / nyquist) * FFT_SIZE as f32 / 2.0) as usize;
        }

        Self {
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            fft,
            window,
            history: vec![0.0; FFT_SIZE],
            band_edges,
            pixels: vec![0u8; (PLOT_WIDTH * PLOT_HEIGHT * 3) as usize],
        }
    }

    fn drain(&mut self, consumer: &Mutex<Option<HeapConsumer<f32>>>) -> usize {
        let mut chunk = [0.0f32; SPECTRUM_DRAIN_CHUNK];
        let mut drained = 0usize;

        if let Ok(mut guard) = consumer.lock() {
            if let Some(cons) = guard.as_mut() {
                for _ in 0..SPECTRUM_MAX_CHUNKS_PER_TICK {
                    let n = cons.pop_slice(&mut chunk);
                    if n == 0 {
                        break;
                    }
                    drained += n;
                    if n >= FFT_SIZE {
                        self.history.copy_from_slice(&chunk[n - FFT_SIZE..n]);
                    } else {
                        self.history.rotate_left(n);
                        self.history[FFT_SIZE - n..].copy_from_slice(&chunk[..n]);
                    }
                }
            }
        }

        drained
    }

    fn analyze(&mut self) -> Vec<f32> {
        for (sample, input) in self.history.iter().zip(self.input.iter_mut()) {
            *input = sample * 0.5;
        }
        for (w, input) in self.window.iter().zip(self.input.iter_mut()) {
            *input *= w;
        }
        if self.fft.process(&mut self.input, &mut self.output).is_err() {
            return vec![-90.0; SPECTRUM_BANDS];
        }

        // Normalize by coherent gain of the Hann window (N/2), peak-pick per
        // log band, convert to dBFS.
        let norm = FFT_SIZE as f32 / 2.0;
        let mut bands = vec![DB_FLOOR; SPECTRUM_BANDS];
        for (i, band) in bands.iter_mut().enumerate() {
            let lo = self.band_edges[i].max(1);
            let hi = if i + 1 < SPECTRUM_BANDS {
                (self.band_edges[i + 1] + 1).min(FFT_SIZE / 2)
            } else {
                FFT_SIZE / 2
            };
            if hi <= lo {
                continue;
            }
            let peak = self.output[lo..hi]
                .iter()
                .map(|c| c.norm() / norm)
                .fold(0.0f32, f32::max);
            *band = (20.0 * (peak + 1e-9).log10()).clamp(DB_FLOOR, DB_CEIL);
        }
        bands
    }

    fn render(&mut self, bands: &[f32]) -> slint::Image {
        let root =
            BitMapBackend::with_buffer(&mut self.pixels, (PLOT_WIDTH, PLOT_HEIGHT))
                .into_drawing_area();
        root.fill(&RGBColor(0x06, 0x06, 0x0b)).unwrap();

        let mut chart = ChartBuilder::on(&root)
            .margin(4)
            .build_cartesian_2d(0..(SPECTRUM_BANDS as i32), DB_FLOOR..DB_CEIL)
            .unwrap();

        let area = chart.plotting_area();
        // Horizontal dB gridlines.
        for k in 1..6 {
            let y = DB_FLOOR + (DB_CEIL - DB_FLOOR) * k as f32 / 6.0;
            area.draw(&Rectangle::new(
                [(0i32, y), (SPECTRUM_BANDS as i32, y)],
                RGBColor(0x1a, 0x1a, 0x24).filled(),
            ))
            .unwrap();
        }
        // Vertical decade gridlines at 100 Hz, 1 kHz, 10 kHz.
        let span = (MAX_FREQ / MIN_FREQ).log10();
        for freq in [100.0f32, 1000.0, 10_000.0] {
            let x = ((freq / MIN_FREQ).log10() / span * SPECTRUM_BANDS as f32) as i32;
            area.draw(&Rectangle::new(
                [(x, DB_FLOOR), (x, DB_CEIL)],
                RGBColor(0x1a, 0x1a, 0x24).filled(),
            ))
            .unwrap();
        }

        let line: Vec<(i32, f32)> = bands
            .iter()
            .enumerate()
            .map(|(i, db)| (i as i32, *db))
            .collect();
        chart
            .draw_series(AreaSeries::new(
                line.iter().cloned(),
                DB_FLOOR,
                RGBColor(0x2e, 0xe6, 0xa8).mix(0.18),
            ))
            .unwrap();
        chart
            .draw_series(std::iter::once(PathElement::new(
                line,
                ShapeStyle::from(&RGBColor(0x8f, 0xd0, 0xea)).stroke_width(2),
            )))
            .unwrap();

        drop(chart);
        root.present().unwrap();
        drop(root);

        let mut image = SharedPixelBuffer::<Rgb8Pixel>::new(PLOT_WIDTH, PLOT_HEIGHT);
        {
            let dst = image.make_mut_bytes();
            for (i, &[r, g, b]) in self.pixels.as_chunks::<3>().0.iter().enumerate() {
                dst[i * 3] = r;
                dst[i * 3 + 1] = g;
                dst[i * 3 + 2] = b;
            }
        }
        slint::Image::from_rgb8(image)
    }
}

impl Editor for SpectralOrgasmEditor {
    type Handle = SlintEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        _wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        _host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        // `slint-baseview`'s `open_parented()` always parents into an existing
        // window, which every plugin host provides.
        let Some(parent) = parent else {
            return Err("This editor requires a parent window".into());
        };

        let options = WindowOpenOptions::new()
            .with_title("Spectral Orgasm")
            .with_size(WINDOW_WIDTH, WINDOW_HEIGHT)
            .with_scale_policy(match fallback_scale_factor {
                Some(scale) => WindowScalePolicy::ScaleFactor(scale),
                None => WindowScalePolicy::SystemScaleFactor,
            })
            .with_gl_config(slint_baseview::default_gl_config());

        let parent_handle = ParentHandle::new(parent);
        let scope_consumer = crate::scope_consumer();

        let params_for_setup = Arc::clone(&self.params);
        let params_for_update = Arc::clone(&self.params);

        // The update handler is `Fn + Send + Sync`, so mutable analyzer state
        // lives behind an arc/mutex instead of being captured mutably.
        let spectrum_state = Arc::new(Mutex::new(SpectrumState::default()));
        let spectrum_state_setup = Arc::clone(&spectrum_state);

        let window_handle = SlintWindow::open_parented(
            &parent_handle,
            options,
            Main::new,
            move |handler, _window| {
                register_callbacks(&params_for_setup, handler.component(), &gui_context);
                *spectrum_state_setup.lock().unwrap() =
                    SpectrumState { analyzer: Some(SpectrumAnalyzer::new(crate::sample_rate())), last_render: None };
            },
            move |handler, _window| {
                let ui = handler.component();
                sync_params(&params_for_update, ui);

                let Ok(mut state) = spectrum_state.lock() else {
                    return;
                };
                let drained = match state.analyzer.as_mut() {
                    Some(analyzer) => analyzer.drain(scope_consumer),
                    None => return,
                };
                if drained == 0 {
                    return;
                }
                let now = Instant::now();
                if let Some(last) = state.last_render {
                    if now.duration_since(last) < RENDER_INTERVAL {
                        return;
                    }
                }
                state.last_render = Some(now);

                let Some(analyzer) = state.analyzer.as_mut() else {
                    return;
                };
                let bands = analyzer.analyze();
                ui.set_spectrum_image(analyzer.render(&bands));
            },
            |_, _| {},
        );

        Ok(SpawnedEditor {
            handle: SlintEditorHandle,
            window: window_handle,
        })
    }

    fn size(&self) -> PhysicalSize<u32> {
        PhysicalSize::new(WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32)
    }
}

/// Opens the editor UI in a standalone blocking baseview window with a
/// synthetic test tone, for debugging outside a plugin host.
#[doc(hidden)]
pub fn run_standalone() {
    let (mut producer, consumer) = ringbuf::HeapRb::<f32>::new(crate::SCOPE_RING_BUFFER_SIZE).split();
    *crate::scope_consumer().lock().unwrap() = Some(consumer);

    std::thread::spawn(move || {
        let mut phase = 0.0f32;
        loop {
            let mut chunk = [0.0f32; 512];
            for s in &mut chunk {
                phase += core::f32::consts::TAU * 1000.0 / 44100.0;
                *s = 0.5 * phase.sin();
            }
            producer.push_slice(&chunk);
            std::thread::sleep(Duration::from_millis(10));
        }
    });

    let params = Arc::new(crate::params::SpectralOrgasmParams::default());
    let spectrum_state = Arc::new(Mutex::new(SpectrumState::default()));
    let spectrum_state_setup = Arc::clone(&spectrum_state);
    let params_setup = Arc::clone(&params);
    let params_update = Arc::clone(&params);

    let options = WindowOpenOptions::new()
        .with_title("Spectral Orgasm (standalone)")
        .with_size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .with_scale_policy(WindowScalePolicy::SystemScaleFactor)
        .with_gl_config(slint_baseview::default_gl_config());

    SlintWindow::open_blocking(
        options,
        Main::new,
        move |handler, _window| {
            *spectrum_state_setup.lock().unwrap() = SpectrumState {
                analyzer: Some(SpectrumAnalyzer::new(44100.0)),
                last_render: None,
            };
            sync_params(&params_setup, handler.component());
        },
        move |handler, _window| {
            let ui = handler.component();
            sync_params(&params_update, ui);

            let Ok(mut state) = spectrum_state.lock() else {
                return;
            };
            let drained = match state.analyzer.as_mut() {
                Some(analyzer) => analyzer.drain(crate::scope_consumer()),
                None => return,
            };
            if drained == 0 {
                return;
            }
            let now = Instant::now();
            if let Some(last) = state.last_render {
                if now.duration_since(last) < RENDER_INTERVAL {
                    return;
                }
            }
            state.last_render = Some(now);

            let Some(analyzer) = state.analyzer.as_mut() else {
                return;
            };
            let bands = analyzer.analyze();
            ui.set_spectrum_image(analyzer.render(&bands));
        },
        |_, _| {},
    );
}

/// A handle to the spawned editor instance. This editor is fixed-size, so
/// host resize requests are rejected.
pub struct SlintEditorHandle;

impl EditorHandle for SlintEditorHandle {
    type Window = slint_baseview::WindowHandle;
    type Error = SlintEditorError;

    fn run_until_closed(window: Self::Window) -> Result<(), Self::Error> {
        while window.is_open() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(())
    }

    fn set_parent(
        &self,
        _parent: ParentWindowHandle,
        _window: &Self::Window,
    ) -> Result<(), Self::Error> {
        Err(SlintEditorError)
    }

    fn show(&self, _window: &Self::Window) -> Result<(), Self::Error> {
        // The baseview window is shown automatically when it is opened.
        Ok(())
    }

    fn hide(&self, _window: &Self::Window) -> Result<(), Self::Error> {
        Err(SlintEditorError)
    }

    fn set_size(
        &self,
        _new_size: PhysicalSize<u32>,
        _window: &Self::Window,
    ) -> Result<(), Self::Error> {
        Err(SlintEditorError)
    }

    fn host_main_thread_callback(&self, _window: &Self::Window) {}

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {}

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_analyze_render_smoke() {
        let mut analyzer = SpectrumAnalyzer::new(44100.0);
        for (i, s) in analyzer.history.iter_mut().enumerate() {
            *s = 0.5 * (i as f32 * 0.05).sin();
        }
        let bands = analyzer.analyze();
        assert_eq!(bands.len(), SPECTRUM_BANDS);
        assert!(bands.iter().any(|b| *b > DB_FLOOR), "expected non-silent bands");
        let _image = analyzer.render(&bands);
    }
}
