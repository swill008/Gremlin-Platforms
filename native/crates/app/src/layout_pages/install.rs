// SPDX-License-Identifier: GPL-3.0-only

//! The one call that installs the four binding pages (WIRE-PAGES): [`install_program`].

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::keys::{KeyLayout as CoreKeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Topic};
use gremlin_core::osc_device::OscDevice;
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::store_host::StoreHost;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::backends::hardware_layout::{
    self, AnnouncedInputs, HardwarePageParts, HardwareSink, ProfileNotes,
};
use gremlin_ui::backends::keyboard_layout::{self, KeyboardPageParts, KeyboardSink};
use gremlin_ui::backends::layout_profile::RustLayoutProfile;
use gremlin_ui::backends::logical_layout::{self, LogicalPageEnv, LogicalPageParts, OscRefs};
use gremlin_ui::backends::osc_feedback::StatefulActions;
use gremlin_ui::backends::osc_layout::{self, Notices, OscPageParts};
use gremlin_ui::binding_pages::osc_layout::OscNotice;
use gremlin_ui::binding_pages::qt_base::EventQueue;
use gremlin_ui::control_layout_model::deliver_notice;
use gremlin_ui::layout_pages::{
    install as install_makers, HardwareMade, KeyboardMade, LayoutPageMakers, LogicalMade, OscMade,
};
use gremlin_ui::main_thread_qt::QtMainThread;
use gremlin_ui_shim::app_ffi::app_shim;

use super::{
    follow_source, AppHardwareDevices, AppLayoutFiles, AppLogicalEnv, AppOscActions, AppOscEnv,
    AppOscRefs, AppOscRuntime, HostModels, InputNamesPort, SharedFacts,
};
use crate::layout_world::AppLayoutWorld;
use crate::profile_host::ProfileHost;
use crate::runtime::Runtime;
use gremlin_ui::binding_pages::page_restore::RedrawNotice;

/// What the program holds that the four pages need.
pub(crate) struct LayoutPagesParts<'a> {
    pub runtime: &'a Runtime,
    /// The program's one open profile.
    pub profile: Arc<ProfileHost>,
    pub notices: Arc<dyn NoticeHub>,
    pub config: Arc<Config>,
    pub clock: Arc<dyn Clock>,
    /// The Logical Device rows' owner (the program's one, `app::program_owners`).
    pub logical: Arc<LogicalDeviceRows>,
    /// OSC's rows and their file (the program's one OSC device, `app::program_owners`).
    pub osc: Arc<OscDevice>,
    /// The program's key tables and the Windows key layout (test mode: the fake layout).
    pub keys: Arc<Mutex<KeyTables>>,
    pub key_layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    /// The device database's input names (DEV-DB); `None` until it is merged.
    pub input_names: Option<InputNamesPort>,
    /// The same names for the pages' world (Options > Input names in the sequences); `None`:
    /// the pages show plain input names.
    pub world_names: Option<Arc<crate::device_names::AppInputNames>>,
    /// the highlighting suspend; `None`: never held.
    pub highlight_held: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

/// The places' "the saved layout changed" notices, one each for the program: they outlive every
/// page model, so an Undo played while a page is unloaded still reaches the page that loads
/// next (B1).
#[derive(Default)]
struct Redraws {
    hardware: RedrawNotice,
    keyboard: RedrawNotice,
    logical: RedrawNotice,
    osc: RedrawNotice,
}

/// What a new page model is made of (the makers the models call, on the main thread).
struct AppPageMakers {
    redraw: Redraws,
    held: Arc<HeldLayouts>,
    files: Arc<dyn LayoutFiles>,
    /// Which controls a device has, plugged in or not (03 S151).
    controls: Arc<crate::known_controls::DeviceControls>,
    names: Option<InputNamesPort>,
    hub: Arc<dyn NoticeHub>,
    profile: Arc<ProfileHost>,
    facts: Arc<dyn UsageFacts + Send + Sync>,
    world: Arc<AppLayoutWorld>,
    follow: gremlin_ui::backends::keyboard_layout::FollowSource,
    keys: Arc<Mutex<KeyTables>>,
    key_layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    logical: Arc<LogicalDeviceRows>,
    logical_env: Arc<LogicalEnvMaker>,
    osc: Arc<OscDevice>,
    osc_files: Arc<dyn OscFilesOwner>,
    osc_runtime: Arc<AppOscRuntime>,
    stateful: Arc<dyn StatefulActions>,
    clock: Arc<dyn Clock>,
    /// OSC Feedback's backend (the OSC page asks it for the new row, the address check, ...).
    feedback: Arc<dyn gremlin_ui::osc_feedback_window::FeedbackBackend>,
}

/// What the Logical page's env is made from (the env itself is made per model: `Rc`).
struct LogicalEnvMaker {
    profile: Arc<ProfileHost>,
    store: Arc<StoreHost>,
    sources: Arc<dyn Fn() -> gremlin_core::modules::GateSources + Send + Sync>,
    keys: Arc<Mutex<KeyTables>>,
    layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    osc: Arc<OscDevice>,
    follow: gremlin_ui::backends::keyboard_layout::FollowSource,
}

impl LogicalEnvMaker {
    fn make(&self) -> Rc<dyn LogicalPageEnv> {
        Rc::new(AppLogicalEnv {
            profile: Arc::clone(&self.profile),
            store: Arc::clone(&self.store),
            sources: Arc::clone(&self.sources),
            keys: Arc::clone(&self.keys),
            layout: Arc::clone(&self.layout),
            osc: Arc::clone(&self.osc),
            follow: Arc::clone(&self.follow),
        })
    }
}

impl AppPageMakers {
    /// A page's profile questions for the device `guid`, and the same state as its host.
    fn profile(&self, guid: &str) -> (RustLayoutProfile, Arc<RustLayoutProfile>) {
        let own = RustLayoutProfile::new(
            Arc::clone(&self.world) as Arc<dyn gremlin_core::layout_world::LayoutWorld>,
            guid,
        );
        let host = Arc::new(own.clone());
        (own, host)
    }

    fn models(&self) -> Rc<dyn logical_layout::ProfileModels> {
        Rc::new(HostModels(Arc::clone(&self.profile)))
    }

    fn notes(&self) -> ProfileNotes {
        ProfileNotes::new(self.models(), Rc::new(SharedFacts(Arc::clone(&self.facts))))
    }
}

impl LayoutPageMakers for AppPageMakers {
    fn hardware(&self, queue: EventQueue, inputs: AnnouncedInputs) -> HardwareMade {
        let (profile, host) = self.profile("");
        let parts = HardwarePageParts {
            held: Arc::clone(&self.held),
            files: Arc::clone(&self.files),
            devices: Rc::new(AppHardwareDevices::new(
                Arc::clone(&self.controls),
                self.names.clone(),
            )),
            hub: Arc::clone(&self.hub),
            redraw: self.redraw.hardware.clone(),
        };
        hardware_layout::keep_restore(&profile, &parts);
        let backend =
            hardware_layout::install(&parts, profile, Box::new(self.notes()), queue, inputs);
        HardwareMade { backend, host }
    }

    fn keyboard(&self, queue: EventQueue) -> KeyboardMade {
        let (profile, host) = self.profile(logical_layout::KEYBOARD_GUID);
        let parts = KeyboardPageParts {
            held: Arc::clone(&self.held),
            keys: Arc::clone(&self.keys),
            layout: Arc::clone(&self.key_layout),
            follow: Arc::clone(&self.follow),
            redraw: self.redraw.keyboard.clone(),
        };
        keyboard_layout::keep_restore(&profile, &parts);
        let backend = keyboard_layout::install(&parts, profile, Box::new(self.notes()), queue);
        KeyboardMade { backend, host }
    }

    fn logical(&self, queue: EventQueue) -> LogicalMade {
        let (profile, host) = self.profile(gremlin_core::event::UUID_LOGICAL_DEVICE);
        let parts = LogicalPageParts {
            rows: Arc::clone(&self.logical),
            profile: self.models(),
            osc: Rc::new(AppOscRefs(Arc::clone(&self.osc))) as Rc<dyn OscRefs>,
            env: self.logical_env.make(),
            hub: Arc::clone(&self.hub),
            redraw: self.redraw.logical.clone(),
        };
        logical_layout::keep_restore(&profile, &parts);
        let backend = logical_layout::install(&parts, profile, queue);
        LogicalMade { backend, host }
    }

    fn osc(&self, queue: EventQueue, notices: Notices) -> OscMade {
        let (profile, host) = self.profile(UUID_OSC);
        let parts = OscPageParts {
            device: Arc::clone(&self.osc),
            files: Arc::clone(&self.osc_files),
            feedback: Arc::clone(&self.feedback),
            runtime: Arc::clone(&self.osc_runtime) as Arc<dyn osc_layout::OscRuntime>,
            actions: Rc::new(AppOscActions(Arc::clone(&self.profile))),
            stateful: Arc::clone(&self.stateful),
            env: Rc::new(AppOscEnv {
                follow: Arc::clone(&self.follow),
                main: Arc::new(QtMainThread),
            }),
            clock: Arc::clone(&self.clock),
            clipboard: Arc::new(QtClipboard),
            redraw: self.redraw.osc.clone(),
        };
        osc_layout::keep_restore(&profile, &parts);
        let backend = osc_layout::install(&parts, profile, queue, notices);
        OscMade { backend, host }
    }
}

/// The Qt clipboard (the OSC page's Copy for Companion).
struct QtClipboard;

impl gremlin_ui::backends::Clipboard for QtClipboard {
    fn set_text(&self, text: &str) {
        app_shim::app_clipboard_set_text(text);
    }
}

// ---- notices into the live models ----------------------------------------------------------

struct HardwareNotices;

impl HardwareSink for HardwareNotices {
    fn pending(&self, what: &str, guid: &str) {
        deliver_notice("_on_pending", what, guid);
    }
    fn input_changed(&self, index: i64) {
        deliver_notice("_on_input_changed", &index.to_string(), "");
    }
    fn config_changed(&self) {
        deliver_notice("_on_config_changed", "", "");
    }
}

struct KeyboardNotices;

impl KeyboardSink for KeyboardNotices {
    /// On the main thread, in order (a held change can be dropped from any thread).
    fn layout_reloaded(&self) {
        use gremlin_core::notices::MainThread;
        QtMainThread.post(Box::new(gremlin_ui::keyboard_layout_model::deliver_pending));
    }
}

fn osc_notice_text(notice: &OscNotice) -> (&'static str, String) {
    match notice {
        OscNotice::Modified => ("_on_external", String::new()),
        OscNotice::FeedbackChanged => ("_on_feedback_changed", String::new()),
        OscNotice::LogicalChanged => ("_on_logical_changed", String::new()),
        OscNotice::FileRead => ("_on_file_read", String::new()),
        OscNotice::Live(uid) => ("_on_live", uid.clone()),
    }
}

/// Connects the layout notices and the Logical hub: the hub's notices every page hears
/// (profile, modes, what can be sent) and the Logical Device's own, to every live model.
fn follow_hub(hub: &Arc<dyn NoticeHub>) {
    let say = |topic: Topic, f: Box<dyn Fn(&Notice) + Send + Sync>| {
        hub.subscribe(topic, Delivery::Auto, Arc::from(f));
    };
    say(
        Topic::ProfileChanged,
        Box::new(|_| deliver_notice("_on_profile", "", "")),
    );
    say(
        Topic::ModeRenamed,
        Box::new(|n| {
            if let Notice::ModeRenamed { old, new } = n {
                deliver_notice("_on_mode_renamed", old, new);
            }
        }),
    );
    say(
        Topic::ModeDeleted,
        Box::new(|n| {
            if let Notice::ModeDeleted(name) = n {
                deliver_notice("_on_mode_deleted", name, "");
            }
        }),
    );
    say(
        Topic::CantSendChanged,
        Box::new(|_| deliver_notice("_on_cant_send", "", "")),
    );
    // A box's settings dialog's edits turned (13 S58 (4)): every page passes it on as its
    // `settingsHaveEditsChanged` (the Sensitivity window's own page model too).
    say(
        Topic::SettingsHaveEditsChanged,
        Box::new(|_| deliver_notice("_on_settings_edits", "", "")),
    );
    // The Logical Device page's own: its store changed or was read again.
    say(
        Topic::LogicalDeviceModified,
        Box::new(|_| deliver_notice("_on_logical_external", "", "")),
    );
    say(
        Topic::LogicalDeviceReloaded,
        Box::new(|_| deliver_notice("_on_logical_reloaded", "", "")),
    );
}

/// An input event of the Logical Device as the model reads it (`_LogicalRelay.on_input`).
fn logical_event_json(event: &gremlin_core::event::Event) -> Option<String> {
    use gremlin_core::event::{InputId, InputValue};
    let InputId::Index(id) = event.identifier else {
        return None;
    };
    let (value, pressed, centered) = match &event.value {
        InputValue::Axis(v) => (Some(gremlin_core::py_repr::float_repr(*v)), false, true),
        InputValue::Button(p) => (None, *p, true),
        InputValue::Hat(h) => (None, false, *h == gremlin_core::event::HatDirection::Center),
    };
    Some(
        serde_json::json!({
            "type": event.event_type.name(),
            "id": id,
            "value": value,
            "pressed": pressed,
            "hat_centered": centered,
            "synthetic": event.synthetic,
        })
        .to_string(),
    )
}

/// The pages' world over the open profile, naming inputs as Options > Input names ask (the
/// program builds it with the Logical Device's rows, `page_world_over`).
#[cfg(test)]
pub(crate) fn page_world(
    profile: Arc<ProfileHost>,
    names: Option<Arc<crate::device_names::AppInputNames>>,
) -> Arc<AppLayoutWorld> {
    page_world_over(profile, names, None)
}

/// [`page_world`] that also knows the Logical Device's rows (their controls' uids).
fn page_world_over(
    profile: Arc<ProfileHost>,
    names: Option<Arc<crate::device_names::AppInputNames>>,
    logical: Option<Arc<LogicalDeviceRows>>,
) -> Arc<AppLayoutWorld> {
    let mut world = AppLayoutWorld::new(profile);
    if let Some(names) = names {
        world = world.with_input_names(names);
    }
    if let Some(rows) = logical {
        world = world.with_logical_rows(rows);
    }
    Arc::new(world)
}

/// Installs the four binding pages: makes the one `HeldLayouts` (also the module store's,
/// the profile's and Discard's, through `runtime.held()`), gives the page models their makers
/// and routes the program's notices, device changes, key events and OSC's live state to the
/// live models. Call after Calibration / OSC Server / OSC Feedback (WIRE-6: the OSC page
/// reuses Feedback's backend) and before `Main.qml` loads. False (logged) when the runtime has
/// no engine, module store or device list.
pub(crate) fn install_program(parts: LayoutPagesParts<'_>) -> bool {
    let LayoutPagesParts {
        runtime,
        profile,
        notices,
        config,
        clock,
        logical,
        osc,
        keys,
        key_layout,
        input_names,
        world_names,
        highlight_held,
    } = parts;
    let (Some(engine), Some(store), Some(devices), Some(osc_files)) = (
        runtime.engine(),
        runtime.store_host(),
        runtime.devices(),
        runtime.osc_files(),
    ) else {
        log::error!(target: "system", "The binding pages are not installed: the runtime has no engine, module store, device list or OSC file owner");
        return false;
    };
    let Some(feedback) = gremlin_ui::osc_feedback_window::backend() else {
        log::error!(target: "system", "The binding pages are not installed: OSC Feedback's backend is not installed yet (install it first)");
        return false;
    };
    let modules = engine.modules_dir();
    let files: Arc<dyn LayoutFiles> =
        Arc::new(AppLayoutFiles::new(Arc::clone(store), modules.clone()));
    let held = Arc::new(HeldLayouts::new(
        Arc::clone(&files),
        Arc::clone(store) as Arc<dyn gremlin_core::owners::ModuleStoreOwner>,
        Arc::clone(&notices),
    ));
    if !runtime.held().set(Arc::clone(&held)) {
        log::error!(target: "system", "The binding pages are installed twice");
        return false;
    }
    let running_engine = Arc::clone(engine);
    let follow = follow_source(
        Arc::clone(&config),
        highlight_held.unwrap_or_else(|| Arc::new(|| false)),
        Arc::new(move || running_engine.run_active()),
    );
    let sources_engine = Arc::clone(engine);
    let logical_env = Arc::new(LogicalEnvMaker {
        profile: Arc::clone(&profile),
        store: Arc::clone(store),
        sources: Arc::new(move || sources_engine.gate_sources()),
        keys: Arc::clone(&keys),
        layout: Arc::clone(&key_layout),
        osc: Arc::clone(&osc),
        follow: Arc::clone(&follow),
    });
    // LG19: the map's Rename goes through the same owner, and an Undo of it redraws this page.
    let redraw = Redraws::default();
    super::set_control_names(Arc::new(
        gremlin_ui::backends::hardware_layout::ControlNames::new(
            Arc::clone(&held),
            redraw.hardware.clone(),
        ),
    ));
    let host = engine.osc_host();
    let makers = AppPageMakers {
        held: Arc::clone(&held),
        files,
        controls: engine.device_controls(Arc::clone(devices)),
        names: input_names,
        hub: Arc::clone(&notices),
        profile: Arc::clone(&profile),
        facts: engine.program_facts(),
        world: page_world_over(
            Arc::clone(&profile),
            world_names,
            Some(Arc::clone(&logical)),
        ),
        redraw,
        follow,
        keys,
        key_layout,
        logical,
        logical_env,
        osc,
        osc_files: Arc::clone(osc_files) as Arc<dyn OscFilesOwner>,
        osc_runtime: Arc::new(AppOscRuntime {
            host: Arc::clone(&host),
            clock: Arc::clone(&clock),
        }),
        stateful: Arc::new(crate::screen_ports::EngineFeedbackPorts::new(Arc::clone(
            engine,
        ))),
        clock,
        feedback,
    };
    install_makers(Arc::new(makers));

    // The notices every page and each page's own reach the live models.
    follow_hub(&notices);
    let _ = hardware_layout::follow(&*notices, &held, Arc::new(HardwareNotices));
    let _ = keyboard_layout::follow(&held, Arc::new(KeyboardNotices));
    let _ = osc_layout::follow(
        &notices,
        Arc::new(|notice| {
            let (name, first) = osc_notice_text(&notice);
            deliver_notice(name, &first, "");
        }),
    );
    // `device_change_event`: the Device Bindings page lists its device again.
    engine.follow_device_changes(Arc::new(|| deliver_notice("_on_devices_changed", "", "")));
    // `InputModuleRuntime().key_event`: each key of the Keyboard module's claim, queued to the
    // main thread in order, none merged.
    engine.follow_key_events(Arc::new(|ident, pressed, synthetic| {
        use gremlin_core::notices::MainThread;
        QtMainThread.post(Box::new(move || {
            gremlin_ui::keyboard_layout_model::deliver_key(ident, pressed, synthetic);
        }));
    }));
    // `InputModuleRuntime().event`: the Logical Device's own input events.
    let logical_key = gremlin_core::modules::guid_key(gremlin_core::event::UUID_LOGICAL_DEVICE);
    engine.follow_module_events(Arc::new(move |event| {
        if gremlin_core::modules::guid_key(&event.device_guid) != logical_key {
            return;
        }
        if let Some(json) = logical_event_json(event) {
            deliver_notice("_on_logical_input", &json, "");
        }
    }));
    // `OscRuntime().liveChanged(uid)`: an OSC input's live state changed.
    host.add_recorder(Arc::new(|uid, _| deliver_notice("_on_live", uid, "")));
    true
}
