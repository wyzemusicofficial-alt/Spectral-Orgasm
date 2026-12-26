//! A stand-in host that drives the real `SpectralOrgasm` plugin: `activate`, parameter
//! changes through `param_map()`, and `process()` on host-style buffers.
//!
//! Creating the plugin creates the user preset folder and adds any shipped preset not yet added.

#![allow(dead_code)]

use std::cell::RefCell;

use nice_plug::context::PluginApi;
use nice_plug::prelude::*;
use spectral_orgasm::SpectralOrgasm;

struct Host {
    transport: Transport,
    latency_reports: RefCell<Vec<u32>>,
}

impl ProcessContext<SpectralOrgasm> for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute_background(&self, _task: ()) {}
    fn execute_gui(&self, _task: ()) {}
    fn transport(&self) -> &Transport {
        &self.transport
    }
    fn next_event(&mut self) -> Option<PluginNoteEvent<SpectralOrgasm>> {
        None
    }
    fn send_event(&mut self, _event: PluginNoteEvent<SpectralOrgasm>) {}
    fn set_latency_samples(&self, samples: u32) {
        self.latency_reports.borrow_mut().push(samples);
    }
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

impl ActivateContext<SpectralOrgasm> for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _task: ()) {}
    fn set_latency_samples(&self, samples: u32) {
        self.latency_reports.borrow_mut().push(samples);
    }
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

pub struct HostedPlugin {
    plugin: SpectralOrgasm,
    host: Host,
    params: Vec<(String, ParamPtr, String)>,
}

impl HostedPlugin {
    /// A fresh plugin, activated for `channels` (1 or 2) at `sample_rate`.
    pub fn new(sample_rate: f32, channels: u32) -> Self {
        let mut plugin = SpectralOrgasm::default();
        let params = plugin.params().param_map();
        let mut host = Host {
            transport: Transport::new(sample_rate),
            // Reserved up front so a report inside `process()` does not allocate here.
            latency_reports: RefCell::new(Vec::with_capacity(64)),
        };
        let layout = SpectralOrgasm::AUDIO_IO_LAYOUTS
            .iter()
            .find(|layout| {
                layout
                    .main_input_channels
                    .is_some_and(|n| n.get() == channels)
            })
            .expect("supported channel count");
        let config = BufferConfig {
            sample_rate,
            min_buffer_size: None,
            max_buffer_size: 4096,
            process_mode: ProcessMode::Realtime,
        };
        assert!(plugin.activate(layout, &config, &mut host));
        plugin.reset();

        Self {
            plugin,
            host,
            params,
        }
    }

    pub fn param_ids(&self) -> Vec<String> {
        self.params.iter().map(|(id, _, _)| id.clone()).collect()
    }

    fn ptr(&self, id: &str) -> ParamPtr {
        self.params
            .iter()
            .find(|(name, _, _)| name == id)
            .unwrap_or_else(|| panic!("unknown parameter {id}"))
            .1
    }

    pub fn is_toggle(&self, id: &str) -> bool {
        matches!(self.ptr(id), ParamPtr::BoolParam(_))
    }

    pub fn normalized(&self, id: &str) -> f32 {
        // SAFETY: the pointer refers to parameters owned by `self.plugin`.
        unsafe { self.ptr(id).modulated_normalized_value() }
    }

    pub fn set_normalized(&mut self, id: &str, normalized: f32) {
        // SAFETY: the pointer refers to parameters owned by `self.plugin`, and no other
        // thread touches them.
        unsafe {
            self.ptr(id)._internal_set_normalized_value(normalized);
        }
    }

    /// Set a parameter by its plain value (dB, Hz, ms, %, mode index, 0/1 for toggles).
    pub fn set(&mut self, id: &str, plain: f32) {
        // SAFETY: as in `set_normalized`.
        let normalized = unsafe { self.ptr(id).preview_normalized(plain) };
        self.set_normalized(id, normalized);
    }

    /// Run one `process()` call in place. `before` and `after` bracket only that call.
    pub fn process_bracketed(
        &mut self,
        channels: &mut [&mut [f32]],
        before: impl FnOnce(),
        after: impl FnOnce(),
    ) {
        let samples = channels[0].len();
        let mut buffer = Buffer::default();
        // SAFETY: every slice is exactly `samples` long and outlives `buffer`.
        unsafe {
            buffer.set_slices(samples, |slices| {
                slices.clear();
                for channel in channels.iter_mut() {
                    slices.push(&mut **channel);
                }
            });
        }
        let mut aux = AuxiliaryBuffers {
            inputs: &mut [],
            outputs: &mut [],
        };
        before();
        let status = self.plugin.process(&mut buffer, &mut aux, &mut self.host);
        after();
        assert!(matches!(status, ProcessStatus::Normal));
    }

    pub fn process(&mut self, channels: &mut [&mut [f32]]) {
        self.process_bracketed(channels, || {}, || {});
    }

    pub fn latency_reports(&self) -> Vec<u32> {
        self.host.latency_reports.borrow().clone()
    }
}
