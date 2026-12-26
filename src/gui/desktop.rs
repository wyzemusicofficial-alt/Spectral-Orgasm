// src/gui/desktop.rs
//
// What the editor asks of the operating system: a file window and the file manager.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;

use nice_plug_egui::baseview::PlatformHandle;

/// The native "import preset" window, run on its own thread.
#[derive(Default)]
pub(super) struct ImportDialog {
    /// Receives the chosen file while a window is open.
    pub(super) pending: Option<mpsc::Receiver<Option<PathBuf>>>,
}

impl ImportDialog {
    pub(super) fn is_open(&self) -> bool {
        self.pending.is_some()
    }

    /// Open the window in `start_dir`, owned by `parent` when there is one.
    pub(super) fn open(
        &mut self,
        parent: Option<PlatformHandle>,
        start_dir: PathBuf,
        egui_ctx: egui::Context,
    ) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            // Run the native dialog off the editor/UI thread. Opening it inside the
            // egui frame deadlocks (the baseview message loop re-enters ui() while
            // nice-plug-egui holds the editor mutex) and can crash the host.
            // `.json` stays selectable so presets saved by earlier versions can be imported.
            let mut dialog =
                rfd::FileDialog::new().add_filter("Spectral Orgasm preset", &["sopreset", "json"]);
            if let Some(parent) = parent.as_ref() {
                dialog = dialog.set_parent(parent);
            }
            let result = dialog.set_directory(start_dir).pick_file();
            let _ = tx.send(result);
            egui_ctx.request_repaint();
        });
    }

    /// The chosen file, once. Never blocks.
    pub(super) fn poll(&mut self) -> Option<PathBuf> {
        let result = match self.pending.as_ref()?.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return None,
            result => result,
        };
        self.pending = None;
        result.ok().flatten()
    }

    /// Ignore a window that is still open, so its late result is not applied.
    pub(super) fn forget(&mut self) {
        self.pending = None;
    }
}

/// Show `dir` in the platform's file manager. Best effort: a failure does nothing.
pub(super) fn open_folder(dir: &Path) {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // Not waited on: the editor must not block on another program.
    let _ = Command::new(program).arg(dir).spawn();
}
