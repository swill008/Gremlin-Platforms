// SPDX-License-Identifier: GPL-3.0-only

//! The aliases' port over fakes: the settings are a real `Config` in a temporary folder, the
//! device list and the module store are fakes that record what they are asked.

use std::path::PathBuf;
use std::sync::Mutex;

use gremlin_core::burst::{Job, Turns};
use gremlin_core::clock::VirtualClock;
use gremlin_core::device_aliases::DeviceAliases;
use gremlin_core::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC, UUID_XBOX_TAB};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::sync::lock;

use super::*;

const STICK: &str = "ABCDEF01-2345-6789-ABCD-EF0123456789";
const VJOY: &str = "11111111-1111-4111-8111-111111111111";

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-alias-port-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(tag: &str) -> Arc<Config> {
    Arc::new(Config::open(
        temp_dir(tag).join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ))
}

#[derive(Default)]
struct Devices {
    asked: Mutex<Vec<String>>,
}

impl AliasDevices for Devices {
    fn device_name(&self, guid: &str) -> String {
        lock(&self.asked).push(format!("name {guid}"));
        if guid == STICK {
            "Stick".to_owned()
        } else {
            String::new()
        }
    }

    fn shown_name(&self, guid: &str) -> String {
        lock(&self.asked).push(format!("shown {guid}"));
        match guid {
            STICK => "Stick (2)".to_owned(),
            VJOY => "vJoy Device 3".to_owned(),
            other => other.to_owned(),
        }
    }

    fn is_virtual(&self, guid: &str) -> Option<bool> {
        lock(&self.asked).push(format!("virtual {guid}"));
        match guid {
            STICK => Some(false),
            VJOY => Some(true),
            _ => None,
        }
    }

    fn joystick_guids(&self) -> Vec<String> {
        vec![STICK.to_owned(), VJOY.to_owned()]
    }
}

#[derive(Default)]
struct Store {
    calls: Mutex<Vec<String>>,
    refuse: bool,
}

impl AliasStore for Store {
    fn rename_device_dir(&self, name: &str, uid: &str, shown: &str) -> (bool, String) {
        lock(&self.calls).push(format!("rename {name}|{uid}|{shown}"));
        if self.refuse {
            (false, "a file is open".to_owned())
        } else {
            (true, String::new())
        }
    }

    fn sync_dir_name(&self, name: &str, uid: &str) {
        lock(&self.calls).push(format!("sync {name}|{uid}"));
    }
}

fn port(tag: &str, store: Arc<Store>) -> (Arc<AppAliasPort>, Arc<Devices>, Arc<Config>) {
    let devices = Arc::new(Devices::default());
    let config = config(tag);
    let port = AppAliasPort::new(
        Arc::clone(&config),
        Arc::clone(&devices) as Arc<dyn AliasDevices>,
        store as Arc<dyn AliasStore>,
    );
    (port, devices, config)
}

#[test]
fn the_alias_list_is_registered_stored_and_read_back_as_json() {
    let (port, _, config) = port("list", Arc::default());
    assert!(!port.exists().unwrap());
    port.register().unwrap();
    assert!(port.exists().unwrap());
    assert_eq!(port.value().unwrap(), json!([]));
    let rows = json!([[STICK, "Mine"], ["keyboard", "K"]]);
    port.set(&rows).unwrap();
    assert_eq!(port.value().unwrap(), rows);
    // Not exposed: Options does not list it (the old program: expose False).
    assert!(!config.expose(SECTION, GROUP, NAME).unwrap());
}

#[test]
fn the_input_names_setting_is_null_until_it_can_be_read() {
    let (port, _, config) = port("names", Arc::default());
    assert_eq!(port.input_names(), Json::Null);
    let (s, g, n) = DISPLAY_MODE;
    config
        .register(
            s,
            g,
            n,
            PropertyType::Selection,
            Value::Text("Numerical".to_owned()),
            "",
            serde_json::from_value(json!({"valid_options": ["Numerical", "Label"]})).unwrap(),
            true,
        )
        .unwrap();
    assert_eq!(port.input_names(), json!("Numerical"));
}

#[test]
fn ids_reach_the_device_list_as_it_keys_them() {
    let (port, devices, _) = port("ids", Arc::default());
    let lower = STICK.to_lowercase();
    assert_eq!(port.shown_name(&lower).unwrap(), "Stick (2)");
    assert_eq!(port.device_name(&format!("{{{STICK}}}")).unwrap(), "Stick");
    assert_eq!(port.is_virtual(&VJOY.to_lowercase()).unwrap(), Some(true));
    assert_eq!(port.is_virtual(STICK).unwrap(), Some(false));
    assert_eq!(port.is_virtual("no-such-device").unwrap(), None);
    // Text that is no id goes on as it is (`_uid`).
    assert_eq!(port.shown_name("keyboard").unwrap(), "keyboard");
    assert_eq!(
        *lock(&devices.asked),
        [
            format!("shown {STICK}"),
            format!("name {STICK}"),
            format!("virtual {VJOY}"),
            format!("virtual {STICK}"),
            "virtual no-such-device".to_owned(),
            "shown keyboard".to_owned(),
        ]
    );
}

#[test]
fn the_sticks_are_listed_by_their_lower_case_ids() {
    let (port, _, _) = port("sticks", Arc::default());
    assert_eq!(
        port.joystick_uids().unwrap(),
        [STICK.to_lowercase(), VJOY.to_owned()]
    );
}

#[test]
fn only_the_built_in_devices_have_a_fixed_id() {
    let (port, _, _) = port("fixed", Arc::default());
    for fixed in [UUID_KEYBOARD, UUID_OSC, UUID_LOGICAL_DEVICE, UUID_XBOX_TAB] {
        assert!(port.is_fixed_id(fixed).unwrap(), "{fixed}");
        assert!(port.is_fixed_id(&fixed.to_uppercase()).unwrap());
        assert!(port.is_fixed_id(&format!("{{{fixed}}}")).unwrap());
    }
    assert!(!port.is_fixed_id(STICK).unwrap());
    assert!(!port.is_fixed_id("keyboard").unwrap());
    assert!(!port.is_fixed_id("").unwrap());
}

#[test]
fn the_folder_calls_go_to_the_module_store_and_never_raise() {
    let store = Arc::new(Store::default());
    let (port, _, _) = port("folders", Arc::clone(&store));
    assert_eq!(
        port.rename_device_dir("Stick", STICK, "Mine").unwrap(),
        Ok((true, String::new()))
    );
    assert_eq!(port.sync_dir_name("Stick", STICK).unwrap(), Ok(()));
    assert_eq!(
        *lock(&store.calls),
        [
            format!("rename Stick|{STICK}|Mine"),
            format!("sync Stick|{STICK}")
        ]
    );
    let refusing = Arc::new(Store {
        refuse: true,
        ..Store::default()
    });
    let (port, _, _) = self::port("folders-refused", refusing);
    assert_eq!(
        port.rename_device_dir("Stick", STICK, "Mine").unwrap(),
        Ok((false, "a file is open".to_owned()))
    );
}

#[test]
fn listening_to_the_scans_is_noted_for_the_switch() {
    let (port, _, _) = port("listen", Arc::default());
    assert!(!port.listens_to_scans());
    assert_eq!(port.connect_device_change(), Ok(()));
    assert!(port.listens_to_scans());
}

struct NoApp;

impl Turns for NoApp {
    fn has_app(&self) -> bool {
        false
    }
    fn is_main(&self) -> bool {
        true
    }
    fn next_turn(&self, job: Job) {
        job();
    }
    fn to_main(&self, job: Job) {
        job();
    }
}

#[derive(Default)]
struct Sent(Mutex<Vec<Notice>>);

impl NoticeHub for Sent {
    fn subscribe(&self, _t: Topic, _d: Delivery, _h: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _id: SubscriptionId) {}
    fn send(&self, notice: Notice, _origin: Origin) {
        lock(&self.0).push(notice);
    }
}

#[test]
fn the_owner_over_this_port_renames_the_folder_stores_the_alias_and_announces_it() {
    let store = Arc::new(Store::default());
    let (port, _, config) = port("owner", Arc::clone(&store));
    let hub = Arc::new(Sent::default());
    let aliases = DeviceAliases::new(
        Arc::clone(&port) as Arc<dyn AliasPort>,
        Arc::clone(&hub) as Arc<dyn NoticeHub>,
        Arc::new(NoApp),
    );
    assert_eq!(aliases.set_alias(STICK, "Mine").unwrap(), "");
    assert_eq!(lock(&store.calls).len(), 1);
    assert!(
        lock(&store.calls)[0].starts_with("rename "),
        "{:?}",
        lock(&store.calls)
    );
    assert_eq!(
        config.value(SECTION, GROUP, NAME).unwrap(),
        Value::Json(json!([[STICK, "Mine"]]))
    );
    assert!(lock(&hub.0)
        .iter()
        .any(|n| matches!(n, Notice::Plain(Topic::DeviceNamesChanged))));
    assert_eq!(aliases.display_name(STICK, "x").unwrap(), "Mine");
}
