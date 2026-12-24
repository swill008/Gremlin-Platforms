// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::profile_model::InputKey;
use gremlin_ui::backends::osc_layout::OscProfileActions;

use super::*;
use crate::profile_host::tests::world;

#[test]
fn an_empty_slot_holds_nothing_and_every_call_is_quiet() {
    let slot = HeldSlot::default();
    assert!(slot.get().is_none());
    assert!(!slot.has_pending());
    assert_eq!(slot.save_pending().expect("nothing to save"), 0);
    slot.discard_all();
    let held = slot.held_parts_of(std::path::Path::new("module.json"));
    assert!(held.is_empty());
    slot.drop_replaced(&held, None);
}

#[test]
fn the_osc_page_reads_the_open_profile_s_osc_inputs_only() {
    let w = world("layout-pages-osc", 0);
    let osc = InputKey::new(UUID_OSC, InputType::JoystickButton, 3, "Default");
    let other = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickButton,
        5,
        "Default",
    );
    w.host.with_open(|model| {
        model.get_or_create_input(&osc);
        model.get_or_create_input(&other);
    });
    let found = AppOscActions(Arc::clone(&w.host)).osc_inputs();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].kind, found[0].id), (InputType::JoystickButton, 3));
    assert!(found[0].actions.is_empty());
}

/// 16 S4: an OSC input lists the id of every box each of its starts reaches: a box two
/// connections deep and the boxes of a second start, not the start itself. Old code: it walked
/// `root_action`, which a start has not.
#[test]
fn the_osc_inputs_list_every_box_each_start_reaches() {
    let w = world("layout-pages-osc-reach", 0);
    let osc = InputKey::new(UUID_OSC, InputType::JoystickButton, 3, "Default");
    let toggle_env = w
        .host
        .create_env_for("smart-toggle", InputType::JoystickButton);
    let sound_env = w
        .host
        .create_env_for("play-sound", InputType::JoystickButton);
    // A Smart Toggle has an `out` point to connect on from; a Play Sound has none.
    let (a, b, c) = w.host.with_open(|model| {
        let first = model.add_start(&osc, InputType::JoystickButton).unwrap();
        let second = model.add_start(&osc, InputType::JoystickButton).unwrap();
        let (a, _) = model
            .add_box_after(&first, "out", "smart-toggle", &toggle_env)
            .unwrap();
        let (b, _) = model
            .add_box_after(&a, "out", "play-sound", &sound_env)
            .unwrap();
        let (c, _) = model
            .add_box_after(&second, "out", "play-sound", &sound_env)
            .unwrap();
        (a, b, c)
    });
    let found = AppOscActions(Arc::clone(&w.host)).osc_inputs();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].actions, [a, b, c]);
}

#[test]
fn the_host_models_give_the_pages_the_one_open_profile() {
    let w = world("layout-pages-models", 0);
    let models = HostModels(Arc::clone(&w.host));
    let mut seen = 0;
    models.with_profile(&mut |model| {
        seen += usize::from(model.is_some());
    });
    assert_eq!(seen, 1);
}

#[cfg(feature = "qt")]
#[test]
fn the_pages_world_names_inputs_as_options_input_names_ask() {
    use gremlin_core::layout_world::LayoutWorld;

    use crate::device_names::tests::{names, STICK};

    let w = world("layout-pages-names", 0);
    // The world `install_program` hands the pages: with the program's names it shows the
    // user's Options > Input names; without them (the old call, `AppLayoutWorld::new` alone)
    // it showed none, so the sequences fell back to plain names.
    let named = super::install::page_world(
        Arc::clone(&w.host),
        Some(names("layout-pages", Some("Label"))),
    );
    assert_eq!(
        named
            .input_name(STICK, InputType::JoystickButton, 1)
            .as_deref(),
        Some("Trigger")
    );
    let plain = super::install::page_world(Arc::clone(&w.host), None);
    assert_eq!(plain.input_name(STICK, InputType::JoystickButton, 1), None);
}

// ---- a device that isn't plugged in (03 S150, D-OFFLINE-EDIT) --------------------------

pub(crate) mod unplugged {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use gremlin_core::notices::hub::Hub;
    use gremlin_ui::binding_pages::hardware_layout::device_index;

    use crate::runtime::devices::{DeviceDriver, DeviceEnv, DeviceInfo, VJoySetup};

    use super::*;

    pub(crate) const STICK: &str = "7E570003-0003-7E57-7E57-000000000003";
    const NO_MODULE: &str = "7E570004-0004-7E57-7E57-000000000004";

    struct Drivers(Vec<DeviceInfo>);

    impl DeviceDriver for Drivers {
        fn devices(&self) -> Vec<DeviceInfo> {
            self.0.clone()
        }
    }

    impl VJoySetup for Drivers {
        fn ids(&self) -> Vec<u32> {
            Vec::new()
        }
        fn layout(&self, _vjoy_id: u32) -> (u32, u32, u32) {
            (8, 8, 4)
        }
        fn hats_continuous(&self, _vjoy_id: u32) -> bool {
            true
        }
        fn reset_vjoy(&self) {}
    }

    impl DeviceEnv for Drivers {
        fn is_own_pad(&self, _device: &DeviceInfo) -> bool {
            false
        }
        fn saved_twins(&self) -> BTreeMap<String, String> {
            BTreeMap::new()
        }
        fn save_twins(&self, _twins: &BTreeMap<String, String>) {}
        fn file_bound_guid(&self, _name: &str) -> String {
            String::new()
        }
        fn has_module_file(&self, _name: &str, _guid: &str) -> bool {
            true
        }
        fn profile_names(&self) -> BTreeMap<String, String> {
            BTreeMap::new()
        }
        fn forget_aliases(&self, _device_gone: &dyn Fn(&str) -> bool) {}
        fn forget_hidhide(&self, _label_gone: &dyn Fn(&str) -> bool) {}
        fn follow_layouts(&self, _devices: &[DeviceInfo]) {}
        fn sync_dir_name(&self, _name: &str, _guid: &str) {}
        fn trace_event(&self, _text: &str) {}
        fn log(&self, _level: log::Level, _text: &str) {}
    }

    struct Here;

    impl MainThread for Here {
        fn is_main(&self) -> bool {
            true
        }
        fn post(&self, job: Box<dyn FnOnce() + Send>) {
            job();
        }
    }

    fn live() -> DeviceInfo {
        DeviceInfo {
            guid: STICK.to_owned(),
            name: "Pilot".to_owned(),
            vendor_id: 0x7E57,
            product_id: 3,
            axes: vec![1, 2, 3],
            axis_lookup: DeviceInfo::lookup_of_listed(&[1, 2, 3]),
            button_count: 6,
            hat_count: 1,
            vjoy_id: -1,
        }
    }

    /// The page's device answers over a modules folder holding the stick's module (selected controls with
    /// gaps, no stored counts) and a list that has the stick or not.
    pub(crate) fn rig(tag: &str, plugged: bool) -> (Arc<DeviceControls>, PathBuf) {
        let modules =
            std::env::temp_dir().join(format!("gremlin-offline-bind-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&modules);
        let dir = modules.join("Pilot");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("device.json"),
            serde_json::json!({"format": 1, "id": STICK, "name": "Pilot"}).to_string(),
        )
        .unwrap();
        std::fs::write(
            dir.join("module.json"),
            serde_json::json!({"kind": "control.hardware", "device": "Pilot",
                "claim": {"axes": [2, 5], "buttons": [3, 17], "hats": [1]}})
            .to_string(),
        )
        .unwrap();
        let drivers = Arc::new(Drivers(if plugged { vec![live()] } else { Vec::new() }));
        let main: Arc<dyn MainThread> = Arc::new(Here);
        let list = crate::runtime::devices::DeviceList::new(
            drivers.clone(),
            drivers.clone(),
            drivers,
            Arc::new(Hub::new(Arc::clone(&main))),
            main,
        );
        list.initialize().unwrap();
        let controls = DeviceControls::new(
            list,
            modules.clone(),
            Arc::new(gremlin_core::modules::DeviceContext::default),
        );
        (controls, modules)
    }

    fn devices_of(controls: &Arc<DeviceControls>) -> AppHardwareDevices {
        AppHardwareDevices::new(Arc::clone(controls), None)
    }

    /// The page reads the module's selected controls for a stick that isn't in the list: every selected
    /// control has an index (axes by their ids, buttons and hats by their numbers, with gaps),
    /// and the id is the stick's own, in the form a live stick has. Fails on the old code,
    /// which answered `None` for any stick not in the list.
    #[test]
    fn an_unplugged_stick_is_answered_from_its_module() {
        let (controls, modules) = rig("module", false);
        let devices = devices_of(&controls);
        let facts = devices.device(&STICK.to_lowercase()).expect("answered");
        assert_eq!(facts.uuid.as_deref(), Some(STICK.to_lowercase().as_str()));
        let info = facts.info;
        assert_eq!(info.axis_indices, [2, 5]);
        let indices: Vec<i64> = [
            ("axis", 2),
            ("axis", 5),
            ("button", 3),
            ("button", 17),
            ("hat", 1),
        ]
        .iter()
        .map(|(kind, id)| device_index(&info, kind, *id))
        .collect();
        assert!(
            indices.iter().all(|i| *i >= 0),
            "every selected control: {indices:?}"
        );
        let mut unique = indices.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), indices.len(), "one place each: {indices:?}");
        // The braces form of the id asks the same device.
        assert!(devices.device(&format!("{{{STICK}}}")).is_some());
        let _ = std::fs::remove_dir_all(modules);
    }

    /// A stick with no module that is not plugged in has nothing to edit; a stick that is plugged
    /// in is answered from the list, as before.
    #[test]
    fn no_module_and_not_plugged_in_is_no_device_and_a_plugged_stick_is_unchanged() {
        let (controls, modules) = rig("none", false);
        let devices = devices_of(&controls);
        assert!(devices.device(NO_MODULE).is_none());
        assert!(devices.device("").is_none());
        let _ = std::fs::remove_dir_all(modules);
        let (controls, modules) = rig("live", true);
        let devices = devices_of(&controls);
        let info = devices.device(STICK).unwrap().info;
        assert_eq!(info.axis_indices, [1, 2, 3]);
        assert_eq!((info.button_count, info.hat_count), (6, 1));
        assert_eq!(device_index(&info, "button", 6), 3 + 5);
        let _ = std::fs::remove_dir_all(modules);
    }
}
