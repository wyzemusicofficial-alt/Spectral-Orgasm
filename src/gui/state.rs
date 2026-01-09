use nih_plug_egui::{egui, EguiState};
use ringbuf::{Consumer, HeapRb};
use std::sync::{Arc, Mutex};

use crate::params::SpectralOrgasmParams;

use super::style::{WINDOW_HEIGHT, WINDOW_WIDTH};

pub struct SpectrumState {
    pub consumer: Option<Consumer<f32, Arc<HeapRb<f32>>>>,
    pub input_buffer: Vec<f32>,
    pub spectrum: Vec<(f32, f32)>,
    pub prev_spectrum: Vec<(f32, f32)>,
    pub show_expert_settings: bool,

    // Fields for editable value state
    pub editing_id: Option<egui::Id>,
    pub editing_text: String,
}

impl SpectrumState {
    #[allow(clippy::type_complexity)]
    pub fn new(
        consumer_source: Arc<Mutex<Option<Consumer<f32, Arc<HeapRb<f32>>>>>>,
        _params: &Arc<SpectralOrgasmParams>,
    ) -> Self {
        let consumer = consumer_source.lock().unwrap().take();
        Self {
            consumer,
            input_buffer: Vec::with_capacity(4096),
            spectrum: Vec::new(),
            prev_spectrum: Vec::new(),
            show_expert_settings: false,
            editing_id: None,
            editing_text: String::new(),
        }
    }
}

pub fn default_state() -> Arc<EguiState> {
    EguiState::from_size(WINDOW_WIDTH, WINDOW_HEIGHT)
}
