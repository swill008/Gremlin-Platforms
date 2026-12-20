// SPDX-License-Identifier: GPL-3.0-only

//! The program side's snapshot hooks for `test.snapshot` / `test.restore` (13 S82): the open
//! profile in the main window and the tool windows. The engine's own hooks (settings, run,
//! devices, outputs) are in `test_mode/rig_calls.rs`; these two need the main window, so they
//! are added here, where the window is known, and run their work on the main thread.
//!
//! - `profile`: `take` keeps the open profile's file path; `put_back` (the files are back by
//!   then) opens that file again through the window's own load, or a new, empty profile when
//!   none was saved. Unsaved edits are not kept: the snapshot's files are what comes back
//!   (the profile file as it was saved), and the reloaded profile counts as saved.
//! - `windows`: `before_restore` closes every tool window but the main one (their titles are
//!   the answer's `windows_closed`); nothing is opened again.

use std::sync::{Arc, Weak};
use std::time::Duration;

use serde_json::{json, Value};

use super::profile_calls::Window;
use crate::test_mode::snapshots::{SnapshotOwner, Taken};
use crate::test_mode::Engine;

/// How long one hop to the main thread may take.
const HOP_LIMIT: Duration = Duration::from_secs(30);

/// Runs a job on the program's main thread and brings its answer back.
pub(crate) trait OnMain: Send + Sync {
    fn run(&self, job: Box<dyn FnOnce() -> Result<Value, String> + Send>) -> Result<Value, String>;
}

/// Qt's main thread.
pub(crate) struct QtMain;

impl OnMain for QtMain {
    fn run(&self, job: Box<dyn FnOnce() -> Result<Value, String> + Send>) -> Result<Value, String> {
        use gremlin_core::notices::MainThread as _;
        let main = gremlin_ui::main_thread_qt::QtMainThread;
        if main.is_main() {
            return job();
        }
        let (send, answer) = std::sync::mpsc::channel();
        main.post(Box::new(move || {
            let _ = send.send(job());
        }));
        answer
            .recv_timeout(HOP_LIMIT)
            .map_err(|_| "the main thread did not answer in time".to_owned())?
    }
}

/// Closes the tool windows (on the main thread); the titles that closed.
pub(crate) type CloseWindows = Arc<dyn Fn() -> Result<Vec<String>, String> + Send + Sync>;

/// Adds the two hooks; the real main thread. `closer` closes the tool windows.
pub(crate) fn add(engine: &Arc<Engine>, window: Arc<dyn Window>, closer: CloseWindows) {
    add_over(engine, window, closer, Arc::new(QtMain));
}

/// The same over any main thread (the tests').
pub(crate) fn add_over(
    engine: &Arc<Engine>,
    window: Arc<dyn Window>,
    closer: CloseWindows,
    main: Arc<dyn OnMain>,
) {
    let hooks: [Arc<dyn SnapshotOwner>; 2] = [
        Arc::new(WindowsHook {
            closer,
            main: Arc::clone(&main),
        }),
        Arc::new(ProfileHook {
            engine: Arc::downgrade(engine),
            window,
            main,
        }),
    ];
    for hook in hooks {
        if let Err(error) = engine.add_snapshot_hook(hook) {
            log::error!(target: "system", "Test mode: {error}");
        }
    }
}

struct WindowsHook {
    closer: CloseWindows,
    main: Arc<dyn OnMain>,
}

impl SnapshotOwner for WindowsHook {
    fn owner(&self) -> &'static str {
        "windows"
    }

    fn take(&self) -> Result<Taken, String> {
        Ok(Box::new(()))
    }

    fn before_restore(&self) -> Result<Vec<String>, String> {
        let closer = Arc::clone(&self.closer);
        let closed = self
            .main
            .run(Box::new(move || closer().map(|c| json!(c))))?;
        Ok(closed
            .as_array()
            .map(|titles| {
                titles
                    .iter()
                    .filter_map(|t| t.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn put_back(&self, _taken: &Taken) -> Result<(), String> {
        Ok(())
    }
}

struct ProfileHook {
    // Held so a hook never keeps the program alive.
    engine: Weak<Engine>,
    window: Arc<dyn Window>,
    main: Arc<dyn OnMain>,
}

impl ProfileHook {
    fn ask(&self, name: &'static str, args: Value) -> Result<Value, String> {
        let window = Arc::clone(&self.window);
        self.main.run(Box::new(move || {
            window.call(name, &args).map_err(|e| e.text)
        }))
    }
}

impl SnapshotOwner for ProfileHook {
    fn owner(&self) -> &'static str {
        "profile"
    }

    fn take(&self) -> Result<Taken, String> {
        let path = self.ask("profile_path", json!([]))?;
        Ok(Box::new(path.as_str().unwrap_or_default().to_owned()))
    }

    fn put_back(&self, taken: &Taken) -> Result<(), String> {
        let path = taken
            .downcast_ref::<String>()
            .ok_or("the snapshot's state is not this owner's")?
            .clone();
        if path.is_empty() || !std::path::Path::new(&path).is_file() {
            self.ask("new_profile", json!([]))?;
        } else {
            self.ask("load_profile", json!([path.clone()]))?;
            let now = self.ask("profile_path", json!([]))?;
            if now.as_str().unwrap_or_default() != path {
                return Err(format!("the profile '{path}' did not open again"));
            }
        }
        // The Run's engine follows the window's new profile (as `profile.load` waits for).
        if let Some(engine) = self.engine.upgrade() {
            let _ = engine.wait_input(Duration::from_secs(10));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
