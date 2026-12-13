// SPDX-License-Identifier: GPL-3.0-only

//! The worlds the action editors' families need from the program (ACT-WORLDS; page 14): the
//! app's adapters over the Rust owners for the Condition, Macro, Response Curve, Map to
//! Keyboard, Reference / Merge Axis (selection lists) and identifier families, the rule of
//! `output.first_claimed_output`, and what a new action takes from the program
//! (`ProfileEnv::vjoy_first`, `logical_first`, `osc_first_target`).
//!
//! [`install_editors`] builds the worlds, registers every family's calls (`editor_world::install`)
//! and wires what `install` returns: Macro's recorder is bound to its tag, the Condition's
//! notices follow the device names. What has no owner in the app yet is a trait the switch
//! passes: [`objects::EditorObjects`] (the Qt objects; [`objects::QtEditorObjects`] is the
//! program's), [`macro_world::RecorderHooks`] (keyboard, mouse and virtual-button feeds, the
//! mouse hook, input highlighting) and [`macro_world::OscRecording`].

use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::osc_device::OscDevice;
use gremlin_ui::action_editor_backend::condition::ConditionCalls;
use gremlin_ui::action_editor_backend::RustEditorBackend;
use gremlin_ui::action_editor_host::Handle;
use gremlin_ui::profile_qml::ProfilePort;

use crate::editor_world::{install, EditorSources, SwitchWorlds};

pub(crate) mod claims;
pub(crate) mod condition_world;
pub(crate) mod creation;
pub(crate) mod curve_world;
pub(crate) mod feed;
pub(crate) mod lists;
pub(crate) mod macro_world;
pub(crate) mod objects;
pub(crate) mod picker;
#[cfg(test)]
pub(crate) mod testkit;

use condition_world::{AppConditionEnv, ConditionSources, InputNamesPort};
use curve_world::AppCurveWorld;
use feed::EventFeed;
use lists::{AppIdentifiers, AppLists};
use macro_world::{AppMacroWorld, MacroSources, OscRecording, RecorderHooks};
use objects::EditorObjects;
use picker::AppPickerSource;

/// The program's one key layout as the Map to Keyboard editor reads it
/// (`SharedLayout`: a [`KeyLayout`] that can go to the key sender's thread).
pub(crate) struct ProgramKeyLayout(pub(crate) Arc<dyn KeyLayout + Send + Sync>);

impl KeyLayout for ProgramKeyLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        self.0.scan_to_virtual(value)
    }

    fn virtual_to_scan(&self, virtual_code: u32) -> u32 {
        self.0.virtual_to_scan(virtual_code)
    }

    fn vk_key_scan(&self, character: char) -> i16 {
        self.0.vk_key_scan(character)
    }

    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        self.0.to_unicode(virtual_code)
    }
}

/// What the worlds read besides [`EditorSources`] (which has the open profile's host, the
/// settings, OSC's file, the health facts, the Logical Device rows and the output claims).
pub(crate) struct WorldInputs {
    /// The open profile as the editors' models read it (Response Curve's input).
    pub(crate) profile: Arc<dyn ProfilePort>,
    /// OSC's rows.
    pub(crate) osc: Arc<OscDevice>,
    /// `get_mapping_by_uuid(..)` and its input names.
    pub(crate) names: Arc<dyn InputNamesPort>,
    /// `device_aliases.shown_name`.
    pub(crate) shown_name: Arc<dyn Fn(&str) -> String + Send + Sync>,
    /// `output.vjoy_module_name`.
    pub(crate) vjoy_module_name: Arc<dyn Fn(u32) -> String + Send + Sync>,
    /// The program's one key table and layout (`program_owners`).
    pub(crate) keys: Arc<std::sync::Mutex<KeyTables>>,
    pub(crate) layout: Arc<dyn KeyLayout + Send + Sync>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) objects: Arc<dyn EditorObjects>,
    /// The engine's input path ([`EventFeed::follow`] made it follow the engine).
    pub(crate) feed: Arc<EventFeed>,
    pub(crate) osc_recording: Arc<dyn OscRecording>,
    pub(crate) hooks: Arc<dyn RecorderHooks>,
}

/// The Condition editor's notices: what the program tells the open editors.
pub(crate) struct ConditionNotices {
    calls: Arc<ConditionCalls>,
    backend: Arc<RustEditorBackend>,
}

impl ConditionNotices {
    /// `signal.deviceNamesChanged`: each open Joystick condition's editor follows the names.
    pub(crate) fn device_names_changed(&self) {
        self.calls.device_names_changed(&self.backend);
    }

    /// `AbstractCondition._changed`: the condition `key` of the editor `handle` changed
    /// outside the editor (`what`: "comparator", "states" or "logical-input").
    // TEMP (TMP-481): removed at J3 (the Condition model's own change notice calls it)
    #[allow(dead_code, reason = "the Condition model calls it at the switch (J3)")]
    pub(crate) fn condition_changed(&self, handle: Handle, key: i64, what: &str) {
        self.calls
            .condition_changed(&self.backend, handle, key, what);
    }
}

/// What [`install_editors`] made.
pub(crate) struct InstalledEditors {
    // TEMP (TMP-481): removed at J3 (the Condition model's own change notice reads it)
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the Condition model calls it at the switch (J3)")
    )]
    pub(crate) notices: Arc<ConditionNotices>,
    subscriptions: Vec<SubscriptionId>,
    hub: Arc<dyn NoticeHub>,
}

impl InstalledEditors {
    /// Program end: the notices stop reaching the editors.
    pub(crate) fn close(&self) {
        for subscription in &self.subscriptions {
            self.hub.unsubscribe(*subscription);
        }
    }
}

/// Builds the worlds over the program, registers every family's calls with the backend,
/// installs it and wires Macro's recorder and the Condition's notices through what `install`
/// returned.
pub(crate) fn install_editors(
    src: Arc<EditorSources>,
    inputs: WorldInputs,
    notices: &Arc<dyn NoticeHub>,
) -> InstalledEditors {
    let objects = Arc::clone(&inputs.objects);
    let condition = Arc::new(AppConditionEnv::new(ConditionSources {
        logical: Arc::clone(&src.logical),
        osc: Arc::clone(&inputs.osc),
        claims: Arc::clone(&src.claims),
        facts: Arc::clone(&src.facts),
        names: inputs.names,
        shown_name: inputs.shown_name,
        vjoy_module_name: inputs.vjoy_module_name,
        keys: Arc::clone(&inputs.keys),
        layout: Arc::clone(&inputs.layout),
        objects: Arc::clone(&objects),
    }));
    let macro_world = Arc::new(AppMacroWorld::new(MacroSources {
        logical: Arc::clone(&src.logical),
        osc: inputs.osc,
        claims: Arc::clone(&src.claims),
        facts: Arc::clone(&src.facts),
        keys: inputs.keys,
        layout: Arc::clone(&inputs.layout),
        config: Arc::clone(&src.config),
        clock: inputs.clock,
        objects: Arc::clone(&objects),
        feed: Arc::clone(&inputs.feed),
        osc_recording: inputs.osc_recording,
        hooks: inputs.hooks,
    }));
    let worlds = SwitchWorlds {
        condition,
        macro_world: Arc::clone(&macro_world) as _,
        curve: Arc::new(AppCurveWorld::new(
            inputs.profile.clone(),
            inputs.feed,
            Arc::clone(&objects),
        )),
        layout: Arc::new(ProgramKeyLayout(inputs.layout)),
        lists: Arc::new(AppLists::new(Arc::clone(&objects))),
        ids: Arc::new(AppIdentifiers::new(
            Arc::clone(&objects),
            Arc::new(AppPickerSource::new(
                Arc::clone(&src.host),
                Arc::clone(&src.logical),
            )),
        )),
    };
    let (backend, registered) = install(inputs.profile, src, worlds);
    macro_world.bind(&registered.macro_tag);
    let wired = Arc::new(ConditionNotices {
        calls: Arc::clone(&registered.condition),
        backend: Arc::clone(&backend),
    });
    let again = Arc::clone(&wired);
    let mut subscriptions = vec![notices.subscribe(
        Topic::DeviceNamesChanged,
        Delivery::Auto,
        Arc::new(move |_| again.device_names_changed()),
    )];
    // Map to Logical Device's control picker follows the Logical Device's controls and what
    // can't be sent (`ControlPicker.__init__`'s two connections).
    for topic in [Topic::LogicalDeviceModified, Topic::CantSendChanged] {
        let objects = Arc::clone(&objects);
        subscriptions.push(notices.subscribe(
            topic,
            Delivery::Auto,
            Arc::new(move |_| objects.pickers_changed()),
        ));
    }
    InstalledEditors {
        notices: wired,
        subscriptions,
        hub: Arc::clone(notices),
    }
}

#[cfg(test)]
mod tests;
