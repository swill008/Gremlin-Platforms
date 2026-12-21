// SPDX-License-Identifier: GPL-3.0-only

//! WIRE-SCRIPTS: the program's side of Options > Scripts and of a script's OSC. One
//! [`ScriptList`] (the open profile's scripts and their variables, Python `profile.ScriptManager`
//! and `user_script.Script`) over the program's one `ProfileHost`, the scripts crate's loader,
//! the Logical Device's rows, OSC's rows and the program's key table; the Scripts page's
//! backend over it ([`install_program`]); and OSC's targets for a Run's `osc.send` from the
//! program's OSC file owner.
//!
//! The list starts every script again when another profile became the open one (a load, a new
//! profile, a Restore: [`follow_profile`] on the profile's `profileChanged`, as Python's
//! `_profile_change_handler` called `scripts_changed`) and shows the page's rows again after
//! every `profileChanged`. A Run's own scripts (`scripts::load`) are the engine's, not this
//! list's.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::osc_device::OscDevice;
use gremlin_core::osc_files::OscResult;
use gremlin_core::owners::Doc;
use gremlin_core::script_list::{
    LogicalRefs, OscRefs, ScriptList, ScriptLoader, ScriptProfile, TableKeys,
};
use gremlin_scripting::ScriptDeclarer;
use gremlin_ui::backends::scripts::owner::DeviceLabels;
use gremlin_ui::backends::scripts::{IdentifierObjects, RustScriptsBackend, ScriptsParts};
use gremlin_ui::main_window::device::{DeviceFacts, DeviceInfo};
use gremlin_ui::main_window::{hosts, MainError};

use crate::profile_host::ProfileHost;

/// What the Scripts page's list is made over (the program's one of each).
pub(crate) struct ListParts {
    pub profile: Arc<dyn ScriptProfile>,
    /// What a script file declares (the scripts crate's loader in the program).
    pub loader: Arc<dyn ScriptLoader>,
    pub logical: Arc<dyn LogicalRefs>,
    pub osc: Arc<dyn OscRefs>,
    pub keys: Arc<Mutex<KeyTables>>,
    pub key_layout: Arc<dyn KeyLayout + Send + Sync>,
}

/// The Scripts page's list and its key lookup.
pub(crate) fn make_list(parts: ListParts) -> (ScriptList, Arc<TableKeys>) {
    let keys = Arc::new(TableKeys::new(parts.keys, parts.key_layout));
    let list = ScriptList::new(
        parts.profile,
        parts.loader,
        parts.logical,
        parts.osc,
        Arc::clone(&keys) as _,
    );
    (list, keys)
}

/// The list over the program's owners: the loader reads keys through the program's one table
/// and layout, as `app::scripts` and the Keyboard page do.
pub(crate) fn program_list(
    profile: &Arc<ProfileHost>,
    logical: &Arc<LogicalDeviceRows>,
    osc: &Arc<OscDevice>,
    keys: &Arc<Mutex<KeyTables>>,
    key_layout: &Arc<dyn KeyLayout + Send + Sync>,
) -> (ScriptList, Arc<TableKeys>) {
    make_list(ListParts {
        profile: Arc::clone(profile) as _,
        loader: Arc::new(ScriptDeclarer::new(
            Arc::clone(key_layout),
            Arc::clone(keys),
        )),
        logical: Arc::clone(logical) as _,
        osc: Arc::clone(osc) as _,
        keys: Arc::clone(keys),
        key_layout: Arc::clone(key_layout),
    })
}

/// The Scripts page's backend over `list` (`RustScriptsBackend::from_parts`).
pub(crate) fn backend_over(
    list: &ScriptList,
    keys: Arc<TableKeys>,
    facts: Arc<dyn DeviceFacts + Send + Sync>,
    identifiers: Arc<dyn IdentifierObjects>,
) -> Arc<RustScriptsBackend> {
    RustScriptsBackend::from_parts(ScriptsParts {
        list: list.clone(),
        labels: Arc::new(DeviceLabels::new(facts)),
        keys,
        identifiers,
    })
}

/// The main window's installed identifier facts, read at every call: the label of a physical
/// input variable's input is the one an `InputIdentifier` shows (the facts the main window
/// installs, whatever they are by then).
pub(crate) struct InstalledFacts;

impl DeviceFacts for InstalledFacts {
    fn osc_label(
        &self,
        input_type: gremlin_core::event::InputType,
        input_id: i64,
    ) -> Result<String, MainError> {
        hosts::facts().identifier().osc_label(input_type, input_id)
    }
    fn shown_name(&self, guid: &str) -> Result<String, MainError> {
        hosts::facts().identifier().shown_name(guid)
    }
    fn input_label(
        &self,
        input_type: gremlin_core::event::InputType,
        input_id: &gremlin_core::references::IdKey,
        guid: &str,
    ) -> Result<String, MainError> {
        hosts::facts()
            .identifier()
            .input_label(input_type, input_id, guid)
    }
    fn device_info(&self, guid: &str) -> Result<DeviceInfo, MainError> {
        hosts::facts().identifier().device_info(guid)
    }
    fn load_mapping(&self, guid: &str) -> Result<(), MainError> {
        hosts::facts().identifier().load_mapping(guid)
    }
}

/// What follows the profile: the list starts again after another profile opened, the page's
/// models show their rows after every change.
pub(crate) struct ProfileFollow {
    /// Which profile is open now (`ProfileHost::serial`).
    pub serial: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// `ScriptList::reload`.
    pub reload: Arc<dyn Fn() + Send + Sync>,
    /// `scripts_model::changed` (Python's `scripts_changed`).
    pub refresh: Arc<dyn Fn() + Send + Sync>,
}

/// `_profile_change_handler`'s `scripts_changed`, on `profileChanged`: the scripts of a
/// profile that just became the open one start again (after the profile's lock is let go: the
/// notice is sent after the change); the page shows its rows again every time. The profile
/// open now is the one the list starts from (the caller reloads once).
pub(crate) fn follow_profile(hub: &dyn NoticeHub, follow: ProfileFollow) -> SubscriptionId {
    let seen = AtomicU64::new((follow.serial)());
    hub.subscribe(
        Topic::ProfileChanged,
        Delivery::Direct,
        Arc::new(move |_| {
            let now = (follow.serial)();
            if seen.swap(now, Ordering::SeqCst) != now {
                (follow.reload)();
            }
            (follow.refresh)();
        }),
    )
}

/// The `follow_profile` parts over the program's profile owner and `list` (weak: the hub
/// outlives neither).
#[cfg(feature = "qt")]
fn follow_of(profile: &Arc<ProfileHost>, list: &ScriptList) -> ProfileFollow {
    let host: std::sync::Weak<ProfileHost> = Arc::downgrade(profile);
    ProfileFollow {
        serial: Arc::new(move || host.upgrade().map_or(0, |host| host.serial())),
        reload: Arc::new({
            let list = list.clone();
            move || list.reload()
        }),
        refresh: Arc::new(gremlin_ui::scripts_model::changed),
    }
}

/// OSC's targets as `(id, name)` from the program's OSC file owner (`read_targets`: the
/// module file's targets, the one "Default" target when it has none; none when it can't be
/// read, as a send to a name that is not there).
pub(crate) fn owner_targets(
    read: Arc<dyn Fn() -> OscResult<Vec<Doc>> + Send + Sync>,
) -> crate::script_osc::Targets {
    let text = |doc: &Doc, key: &str| {
        doc.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Arc::new(move || match read() {
        Ok(rows) => rows
            .iter()
            .map(|row| (text(row, "id"), text(row, "name")))
            .collect(),
        Err(error) => {
            ::log::warn!(target: "system", "Scripts: OSC's targets not read: {error}");
            Vec::new()
        }
    })
}

/// The program's owners the install needs.
#[cfg(feature = "qt")]
pub(crate) struct ScriptsWiringParts<'a> {
    pub runtime: &'a crate::runtime::Runtime,
    /// The program's one open profile.
    pub profile: Arc<ProfileHost>,
    pub notices: Arc<dyn NoticeHub>,
    pub logical: Arc<LogicalDeviceRows>,
    pub osc: Arc<OscDevice>,
    pub keys: Arc<Mutex<KeyTables>>,
    pub key_layout: Arc<dyn KeyLayout + Send + Sync>,
}

/// Installs the Scripts page's backend over the program's owners, makes the list follow the
/// open profile (it starts the open profile's scripts now), gives the engine the list as the
/// owner of each script's load error and OSC's targets from the program's file owner. Main thread.
#[cfg(feature = "qt")]
pub(crate) fn install_program(parts: ScriptsWiringParts<'_>) {
    use gremlin_core::owners::OscFilesOwner as _;
    let (list, keys) = program_list(
        &parts.profile,
        &parts.logical,
        &parts.osc,
        &parts.keys,
        &parts.key_layout,
    );
    let backend = backend_over(
        &list,
        keys,
        Arc::new(InstalledFacts),
        Arc::new(gremlin_ui::input_identifier_model::QtIdentifiers),
    );
    gremlin_ui::backends::scripts::install(&backend);
    // The control API's `scripts.*` calls read and edit the same list.
    crate::shell::data_calls::set_program_scripts(list.clone());
    // The profile open now (a new one, or one the shell already read) starts its scripts.
    list.reload();
    // The subscription lives as long as the hub (the program).
    let _ = follow_profile(&*parts.notices, follow_of(&parts.profile, &list));
    // A Run reads each script's load error from this list and writes its own failures to it.
    if let Some(engine) = parts.runtime.engine() {
        engine.set_script_errors(Arc::new(list.clone()));
    }
    if let (Some(engine), Some(files)) = (parts.runtime.engine(), parts.runtime.osc_files()) {
        let files = Arc::clone(files);
        engine.set_script_targets(owner_targets(Arc::new(move || files.read_targets())));
    }
}

#[cfg(test)]
mod tests;
