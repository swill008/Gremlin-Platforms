// SPDX-License-Identifier: GPL-3.0-only

//! J3: the program's single instances of the owners the binding pages, Scripts, the Viewer,
//! Feedback, the Device Library and the Device Mapping Editor wait on, made once by [`build`]
//! over what the runtime already holds (the module store, OSC's file owner, the notice hub, the
//! engine):
//!
//! - the Logical Device's rows (`core::logical_device::LogicalDeviceRows`, Python
//!   `gremlin.logical_device.LogicalDevice()` with `logical_device_file`),
//! - OSC's rows (`core::osc_device::OscDevice`, Python `OscDevice().rows` with
//!   `osc_device_file`), over the one OSC file owner the runtime made (`OscFiles`), which now
//!   also holds the rows for `save_if_dirty`,
//! - the one program key table and key layout (Python's `keyboard.key_from_code` tables and
//!   the Windows layout): `os_win`'s `WinKeyLayout` in every mode (D-J3-TEST-KEY-LAYOUT; reading
//!   the layout asks no key press), through `program_key_layout::key_layout`, which the engine and History read too.
//!
//! The Logical Device and OSC read their file again when the module store replaced it as a
//! whole (`store._reload_internal`: Restore, Import, Undo, History Restore); the Logical
//! Device first, then OSC. Both are filled from their files here, as Python's `Backend`
//! fills them when the profile opens (the profile's open reads them again).
//!
//! The device-change and run-time owners (the engine's own `wiring::LogicalDevice` the Run
//! reads, OSC's run-time rows `osc_host`) are not these: they stay the engine's.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::burst::Turns;
use gremlin_core::device_pack;
use gremlin_core::device_zip::MODULE_JSON;
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_store::{LogicalFile, LogicalFileHooks, WHO as LOGICAL_WHO};
use gremlin_core::module_folders;
use gremlin_core::modules::{DeviceContext, UUID_OSC};
use gremlin_core::notices::NoticeHub;
use gremlin_core::osc_device::{DevicePorts, DeviceState, OscDevice};
use gremlin_core::osc_files::{OscError, OscResult};
use gremlin_core::osc_rows::IdSource;
use gremlin_core::owners::{ModuleStoreOwner, OscFilesOwner};
use gremlin_core::sync::lock;
use gremlin_core::trace;
use gremlin_os_win::osc_discovery::HostInfo;
use gremlin_os_win::osc_traffic::OscTraffic;

use crate::osc_files_env::uuid4_hex;
use crate::profile_host::ProfileHost;
use crate::program_key_layout::key_layout;
use crate::runtime::Runtime;
use crate::test_mode::Engine;

/// What the OSC rows ask of the open profile.
pub(crate) trait OscProfile: Send + Sync {
    /// `ui.osc_device_model.has_actions`: the open profile has actions on this OSC input in
    /// any mode (its type can't change then). The profile owner always has one open.
    fn has_osc_actions(&self, input_type: InputType, input_id: i64) -> bool;
}

impl OscProfile for ProfileHost {
    fn has_osc_actions(&self, input_type: InputType, input_id: i64) -> bool {
        self.with_open(|profile| device_pack::has_actions(profile, UUID_OSC, input_type, input_id))
    }
}

/// What the program makes once, for the installs that wait on it.
pub(crate) struct ProgramOwners {
    /// The Logical Device's rows (Logical layout, Scripts, Feedback's picker, Device Library
    /// import, the Viewer's names).
    pub(crate) logical: Arc<LogicalDeviceRows>,
    /// OSC's rows (the OSC page, Scripts, the Viewer's OSC uids, Device Map pairing, Device
    /// Library import).
    pub(crate) osc: Arc<OscDevice>,
    /// The program's one key table (`g_scan_code_to_key` and what the layout taught it).
    pub(crate) keys: Arc<Mutex<KeyTables>>,
    /// The program's one keyboard layout.
    pub(crate) key_layout: Arc<dyn KeyLayout + Send + Sync>,
    /// What reading the Logical Device and OSC files at start-up warned of, told once when
    /// the window is up (`Backend.__init__`'s `QTimer.singleShot(0, _tell_load_warnings)`).
    pub(crate) start_warnings: Mutex<Option<(Vec<String>, Vec<String>)>>,
}

static PROGRAM: std::sync::OnceLock<Arc<ProgramOwners>> = std::sync::OnceLock::new();

/// Keeps the program's owners (once): the main window's ports and the quit read them.
pub(crate) fn set_program(owners: Arc<ProgramOwners>) {
    // A test's owners are never the process's: other tests read `program()` for none.
    #[cfg(not(test))]
    let _ = PROGRAM.set(owners);
    #[cfg(test)]
    drop(owners);
}

/// The program's owners; `None` before the shell built them.
pub(crate) fn program() -> Option<Arc<ProgramOwners>> {
    PROGRAM.get().cloned()
}

/// What [`build`] is given besides the runtime.
pub(crate) struct OwnerInputs {
    /// The notice hub (the program's).
    pub(crate) notices: Arc<dyn NoticeHub>,
    /// The main thread's event loop (`QtTurns` in the Qt program): the rows' burst notice
    /// waits for its next turn.
    pub(crate) turns: Arc<dyn Turns>,
    /// The open profile (the program's one `ProfileHost`).
    pub(crate) profile: Arc<dyn OscProfile>,
    /// This PC's addresses (`osc.local_ipv4_addresses()`): the OSC page's "this PC" lines.
    pub(crate) host: Arc<dyn HostInfo>,
}

/// The Logical Device's file hooks: `logical_device_file.path()` and `_write_path()`.
struct AppLogicalFileHooks {
    modules: PathBuf,
    engine: Weak<Engine>,
    store: Arc<dyn ModuleStoreOwner>,
}

impl AppLogicalFileHooks {
    fn context(&self) -> DeviceContext {
        self.engine
            .upgrade()
            .map(|engine| engine.device_context())
            .unwrap_or_default()
    }
}

impl LogicalFileHooks for AppLogicalFileHooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(module_folders::device_dir(
            &self.modules,
            &self.context(),
            LOGICAL_WHO,
            UUID_LOGICAL_DEVICE,
        )
        .join(MODULE_JSON))
    }

    fn write_path(&self) -> OscResult<PathBuf> {
        self.store
            .ensure_device_dir(LOGICAL_WHO, UUID_LOGICAL_DEVICE)
            .map_err(|e| OscError::Hook(e.to_string()))?;
        self.path()
    }
}

/// OSC's rows owner asks the program for the profile's actions, the Monitor's traffic and this
/// PC's addresses.
struct AppDevicePorts {
    profile: Arc<dyn OscProfile>,
    traffic: OscTraffic,
    host: Arc<dyn HostInfo>,
}

impl DevicePorts for AppDevicePorts {
    fn has_actions(&self, input_type: InputType, input_id: i64) -> bool {
        self.profile.has_osc_actions(input_type, input_id)
    }

    /// `osc_traffic.recent()` as (direction, address), oldest first.
    fn traffic(&self) -> Vec<(String, String)> {
        self.traffic
            .recent()
            .into_iter()
            .map(|entry| (entry.direction.name().to_owned(), entry.address))
            .collect()
    }

    fn pc_addresses(&self) -> Vec<String> {
        self.host.local_ipv4_addresses()
    }
}

/// `uuid.uuid4().hex`: the source of new uids.
fn uid_source() -> IdSource {
    Arc::new(|| uuid4_hex().unwrap_or_default())
}

/// Makes the program's owners over the runtime, on the main thread (the Logical page's first
/// notice goes out here). `None` when the runtime has no engine, module store or OSC file
/// owner (the start has failed). Reads both files once.
pub(crate) fn build(runtime: &Runtime, inputs: OwnerInputs) -> Option<ProgramOwners> {
    let (Some(engine), Some(store), Some(store_host), Some(osc_files)) = (
        runtime.engine(),
        runtime.store(),
        runtime.store_host(),
        runtime.osc_files(),
    ) else {
        return None;
    };
    let logical = LogicalDeviceRows::new(
        uid_source(),
        Arc::new(LogicalFile::new(
            Arc::clone(store),
            Arc::clone(&inputs.notices),
            Arc::new(AppLogicalFileHooks {
                modules: engine.modules_dir(),
                engine: Arc::downgrade(engine),
                store: Arc::clone(store),
            }),
        )),
        Arc::clone(&inputs.notices),
        inputs.turns,
    );
    let state = DeviceState::new(uid_source());
    // OSC's file owner is the runtime's (one owner of the file); it saves these rows.
    if !osc_files.attach_rows(Arc::clone(&state) as _) {
        ::log::warn!(target: "system", "OSC's rows were given to the file owner already");
    }
    let osc = Arc::new(OscDevice::new(
        state,
        Arc::clone(osc_files) as Arc<dyn OscFilesOwner>,
        Arc::clone(&inputs.notices),
        trace::global().clone(),
        Arc::new(AppDevicePorts {
            profile: inputs.profile,
            traffic: engine.osc_manager().shared().traffic().clone(),
            host: inputs.host,
        }),
    ));
    // The running side reads the inputs from what the page holds, saved or not (09 S141, S172a).
    let page = Arc::downgrade(&osc);
    engine.osc_host().set_rows_source(Arc::new(move || {
        page.upgrade().map(|device| device.to_dict())
    }));
    // `store._reload_internal`: weak, so the store and the owners do not hold each other.
    let reload = |read: fn(&Path, &LogicalDeviceRows, &OscDevice)| {
        let (rows, device) = (Arc::downgrade(&logical), Arc::downgrade(&osc));
        Arc::new(move |path: &Path| {
            if let (Some(rows), Some(device)) = (rows.upgrade(), device.upgrade()) {
                read(path, &rows, &device);
            }
        })
    };
    store_host.on_file_replaced(reload(|path, rows, _| {
        rows.file_replaced(path);
    }));
    store_host.on_file_replaced(reload(|path, _, device| {
        device.file_replaced(path);
    }));
    // Python's `Backend` fills them at the profile's open; they are filled from the start.
    // A file that can't be read at all is logged and says nothing more (Python's
    // `_load_logical_device` / `_load_osc_device` returned no warnings then).
    let logical_warnings = logical.load_file().unwrap_or_else(|error| {
        ::log::error!(target: "system", "Could not read the Logical Device file\n{error}");
        Vec::new()
    });
    let osc_warnings = match osc.load_file() {
        Ok(_) => osc.load_warnings(),
        Err(error) => {
            ::log::error!(target: "system", "Could not read OSC's file\n{error}");
            Vec::new()
        }
    };
    // The first `watch()`: the Logical page's listener starts.
    logical.notify_rows();
    engine.set_logical_rows(Arc::clone(&logical));
    Some(ProgramOwners {
        logical,
        osc,
        keys: Arc::new(Mutex::new(KeyTables::new())),
        key_layout: key_layout(),
        start_warnings: Mutex::new(Some((logical_warnings, osc_warnings))),
    })
}

impl ProgramOwners {
    /// Program end (the Logical Device's notice stops listening).
    pub(crate) fn close(&self) {
        self.logical.close();
    }

    /// The start-up load warnings (Logical Device, OSC), once: the window's first turn tells
    /// them; a second call gets none.
    pub(crate) fn take_start_warnings(&self) -> (Vec<String>, Vec<String>) {
        lock(&self.start_warnings).take().unwrap_or_default()
    }

    /// The edits the rows hold that their files don't (`_internal_unsaved`: Save writes both).
    pub(crate) fn unsaved(&self) -> (bool, bool) {
        (self.logical.dirty(), self.osc.dirty())
    }
}

#[cfg(test)]
mod tests;
