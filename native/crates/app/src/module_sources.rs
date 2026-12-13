// SPDX-License-Identifier: GPL-3.0-only

//! What the module layer (`gremlin_core::modules`) asks the program for, in test mode:
//! the connected devices with their twin names, aliases and vJoy names as Python's store
//! knows them (`store._twin_names`, `device_aliases`), the older calibration data, the
//! trace's control names (`trace.control_label`), the OSC rows' input uids and the notices
//! the layer sends (`signal.display_error`, `signal.cantSendChanged`). In the program the
//! notices go through the notice hub ([`Told::set_hub`]); without one (the engine's own tests)
//! they are only kept.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Value as ConfigValue};
use gremlin_core::event::{InputType, UUID_KEYBOARD, UUID_VIRTUAL};
use gremlin_core::modules::{
    guid_key, stored_guid_key, CalibrationFallback, ConnectedDevice, Curve, GateSources, Kind,
    Notice, NoticeSink, UUID_OSC,
};
use gremlin_core::notices::{
    Delivery, Notice as HubNotice, NoticeHub, Origin, SubscriptionId, Topic,
};
use gremlin_core::sync::lock;
use gremlin_core::trace::{self, DeviceKey};
use gremlin_drivers::abi::DeviceSummary;
use gremlin_drivers::events::{DEVICE_CONNECTED, DEVICE_DISCONNECTED};
use gremlin_drivers::fakes::vjoy_guid;
use serde_json::Value as Json;

use crate::test_mode::{device_name, guid_text, VJOY_IDS};

/// `device_initialization.TWIN_SETTING`: {id key: twin name}.
const TWIN_SETTING: (&str, &str, &str) = ("global", "internal", "twin-device-names");
/// `device_aliases`: [[id key, name], ...].
const ALIAS_SETTING: (&str, &str, &str) = ("devices", "display", "aliases");

/// The settings and the open profile as the module layer reads them; clones share them.
#[derive(Clone)]
pub struct ModuleSources {
    devices: Arc<Mutex<Vec<DeviceSummary>>>,
    config: Arc<Config>,
    /// The open profile's `settings.vjoy_as_input`.
    as_input: Arc<Mutex<BTreeSet<u32>>>,
}

impl ModuleSources {
    pub fn new(devices: Vec<DeviceSummary>, config: Arc<Config>) -> Self {
        Self {
            devices: Arc::new(Mutex::new(devices)),
            config,
            as_input: Arc::default(),
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The open profile's vJoy numbers read back as an input (`_vjoy_as_input_ids`).
    pub fn set_vjoy_as_input(&self, ids: BTreeSet<u32>) {
        *lock(&self.as_input) = ids;
    }

    /// A device-change event of the joystick driver: the device list follows it.
    pub fn device_changed(&self, device: DeviceSummary, action: u8) {
        let mut devices = lock(&self.devices);
        match action {
            DEVICE_CONNECTED => {
                if !devices.iter().any(|d| d.device_guid == device.device_guid) {
                    devices.push(device);
                }
            }
            DEVICE_DISCONNECTED => devices.retain(|d| d.device_guid != device.device_guid),
            _ => {}
        }
    }

    /// The devices the driver lists now (`dill`'s list as its device events left it).
    pub fn devices(&self) -> Vec<DeviceSummary> {
        lock(&self.devices).clone()
    }

    /// Whether the driver lists the device now (`hardware.device_connected`: dill's
    /// `device_exists`); any spelling of the GUID matches.
    pub fn listed(&self, guid: &str) -> bool {
        let wanted = guid_key(guid);
        lock(&self.devices)
            .iter()
            .any(|d| guid_key(&guid_text(&d.device_guid)) == wanted)
    }

    /// `device_initialization.input_devices`, each with its axis numbers in the driver's
    /// order (`dev.axis_map[i].axis_index`): the sticks, and the vJoy devices the open
    /// profile reads back as an input.
    pub fn input_axes(&self) -> Vec<(String, Vec<u32>)> {
        let as_input = lock(&self.as_input).clone();
        lock(&self.devices)
            .iter()
            .filter(|summary| {
                VJOY_IDS
                    .iter()
                    .find(|&&id| vjoy_guid(id) == summary.device_guid)
                    .is_none_or(|id| as_input.contains(id))
            })
            .map(|summary| {
                let count = usize::try_from(summary.axis_count).unwrap_or(0);
                let axes = summary
                    .axis_map
                    .iter()
                    .take(count)
                    .map(|map| map.axis_index)
                    .collect();
                (guid_text(&summary.device_guid), axes)
            })
            .collect()
    }

    /// The driver's summary of the connected device with this trace key (stick or vJoy).
    pub fn summary_of(&self, device: DeviceKey) -> Option<DeviceSummary> {
        lock(&self.devices)
            .iter()
            .find(|s| trace::parse_uuid(&guid_text(&s.device_guid)) == Some(device))
            .copied()
    }

    /// The connected devices for the input modules: the sticks, and the vJoy devices dill
    /// lists (`device_initialization.physical_devices` / `vjoy_devices`), with their twin
    /// names, aliases and the driver's names for the vJoys.
    pub fn gate_sources(&self) -> GateSources {
        let mut sources = GateSources::default();
        for summary in lock(&self.devices).iter() {
            let guid = guid_text(&summary.device_guid);
            match VJOY_IDS
                .iter()
                .find(|&&id| vjoy_guid(id) == summary.device_guid)
            {
                Some(&id) => {
                    sources.vjoy_names.insert(id, device_name(summary));
                    sources.vjoys.push((id, guid));
                }
                None => sources.sticks.push(ConnectedDevice {
                    guid,
                    name: device_name(summary),
                }),
            }
        }
        sources.vjoy_as_input = lock(&self.as_input).clone();
        sources.twins = self.twins();
        sources.aliases = self.aliases();
        sources
    }

    /// `store._twin_names`: {id key: twin name}; none before the setting is registered.
    fn twins(&self) -> HashMap<String, String> {
        let (section, group, name) = TWIN_SETTING;
        if !self.config.exists(section, group, name) {
            return HashMap::new();
        }
        match self.config.value(section, group, name) {
            Ok(ConfigValue::Json(Json::Object(map))) => map
                .iter()
                .filter_map(|(key, name)| Some((stored_guid_key(key), name.as_str()?.to_owned())))
                .collect(),
            _ => HashMap::new(),
        }
    }

    /// `device_aliases._load`: {id key: alias}; a row with no key is left out.
    fn aliases(&self) -> HashMap<String, String> {
        let (section, group, name) = ALIAS_SETTING;
        if !self.config.exists(section, group, name) {
            return HashMap::new();
        }
        let Ok(ConfigValue::Json(Json::Array(rows))) = self.config.value(section, group, name)
        else {
            return HashMap::new();
        };
        rows.iter()
            .filter_map(|row| {
                let pair = row.as_array().filter(|p| p.len() >= 2)?;
                let key = pair[0].as_str()?.trim();
                let alias = pair[1].as_str()?.trim();
                (!key.is_empty()).then(|| (key.to_owned(), alias.to_owned()))
            })
            .collect()
    }

    /// The older program data's curves (`calibration._from_config`,
    /// `Configuration.get_calibration`: the default when none is stored).
    pub fn calibration_fallback(&self) -> CalibrationFallback {
        let config = Arc::clone(&self.config);
        Arc::new(move |device_guid: &str, axis: u32| {
            let (low, center_low, center_high, high, with_center) =
                config.get_calibration(device_guid, axis);
            Some(Curve {
                low,
                center_low,
                center_high,
                high,
                with_center,
            })
        })
    }

    /// `input_monitor.device_name`: the name every screen shows for a device (Keyboard,
    /// Virtual button, OSC; else the alias, the twin name, the stick's name, "vJoy n").
    pub fn shown_name(&self, device: DeviceKey) -> String {
        let is = |guid: &str| trace::parse_uuid(guid) == Some(device);
        if is(UUID_KEYBOARD) {
            return "Keyboard".to_owned();
        }
        if is(UUID_VIRTUAL) {
            return "Virtual button".to_owned();
        }
        if is(UUID_OSC) {
            return "OSC".to_owned();
        }
        let sources = self.gate_sources();
        let (guid, own) = match sources.vjoys.iter().find(|(_, guid)| is(guid)) {
            Some((id, guid)) => (guid.clone(), format!("vJoy {id}")),
            None => match sources.sticks.iter().find(|s| is(&s.guid)) {
                Some(stick) => (stick.guid.clone(), stick.name.clone()),
                None => return "Unknown device".to_owned(),
            },
        };
        let key = guid_key(&guid);
        let mut shown = own.clone();
        if let Some(twin) = sources
            .twins
            .iter()
            .find(|(k, _)| guid_key(k) == key)
            .map(|(_, v)| v)
        {
            if collapsed(strip_twin_number(twin)) == collapsed(&own) {
                shown = twin.clone();
            }
        }
        let alias = sources
            .aliases
            .iter()
            .find(|(k, _)| guid_key(k) == key)
            .map(|(_, v)| v.trim().to_owned())
            .unwrap_or_default();
        if alias.is_empty() {
            shown
        } else {
            alias
        }
    }

    /// `trace.control_label`: the short device name plus "Axis n" / "Button n" / "Hat n".
    pub fn control_label(&self, device: DeviceKey, kind: trace::Kind, index: u32) -> String {
        let word = match kind {
            trace::Kind::Axis => "Axis",
            trace::Kind::Button => "Button",
            trace::Kind::Hat => "Hat",
        };
        format!("{} {word} {index}", self.shown_name(device))
    }

    /// The OSC rows' `uid_of(input_type, number)` over OSC's module file `doc`
    /// (`osc_rows.OscRows.uid_of`), for `Claim::friendly_with`.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "only an OSC claim's names need it; Health reads vJoy claims"
        )
    )]
    pub fn osc_uid_of(doc: &Json) -> impl Fn(Kind, u32) -> Option<String> {
        let rows = doc
            .get("inputs")
            .map(|inputs| gremlin_core::osc_rows::load_inputs(inputs).rows)
            .unwrap_or_default();
        move |kind, number| {
            let wanted = match kind {
                Kind::Axis => InputType::JoystickAxis,
                Kind::Button => InputType::JoystickButton,
                Kind::Hat => InputType::JoystickHat,
                Kind::Key => return None,
            };
            rows.iter()
                .find(|r| r.input_type == wanted && r.id == i64::from(number))
                .and_then(|r| r.uid_text().map(str::to_owned))
        }
    }
}

/// What the module layer told the program (the app has no window in test mode).
///
/// Python sends `signal.cantSendChanged` once per burst of asks, on the main thread's next
/// turn (`_CantSendNotice`: a zero-interval single-shot timer). Test mode has no such
/// thread: the asks only set a flag and wake the turn ([`Told::set_turn`]); the pump thread
/// runs [`Told::turn`] after each pass, which sends the one notice for all asks since.
#[derive(Default)]
pub struct Told {
    errors: Mutex<Vec<(String, String)>>,
    /// The notices the wiring raised (the Logical Device Loop one): (title, text).
    shown: Mutex<Vec<(String, String)>>,
    cant_send: AtomicUsize,
    asked: AtomicBool,
    wake: Mutex<Option<TurnWake>>,
    /// The program's notice hub: what the layer tells is sent on through it (`showError`,
    /// `showNotification`, `cantSendChanged`). None in the engine's own tests.
    hub: OnceLock<Arc<dyn NoticeHub>>,
}

/// The topics `_CantSendNotice.listen` follows for what decides "can't be sent" (the device
/// change is the hot-plug's own call).
const CANT_SEND_TRIGGERS: [Topic; 6] = [
    Topic::ConfigChanged,
    Topic::ProfileChanged,
    Topic::OscServerSettingsChanged,
    Topic::OscDeviceReloaded,
    Topic::LogicalDeviceModified,
    Topic::LogicalDeviceReloaded,
];

/// `_CantSendNotice.listen`: each of the program's own notices that decides what can't be
/// sent calls `ask` (the output module's `notify_cant_send`, which sends one
/// `cantSendChanged` per burst on the next turn).
pub fn follow_cant_send_triggers(
    hub: &Arc<dyn NoticeHub>,
    ask: Arc<dyn Fn() + Send + Sync>,
) -> Vec<SubscriptionId> {
    CANT_SEND_TRIGGERS
        .into_iter()
        .map(|topic| {
            let ask = Arc::clone(&ask);
            hub.subscribe(topic, Delivery::Auto, Arc::new(move |_| ask()))
        })
        .collect()
}

/// What makes the next turn happen (the engine wakes its pump thread).
pub type TurnWake = Arc<dyn Fn() + Send + Sync>;

impl Told {
    /// What makes the next turn happen.
    pub fn set_turn(&self, wake: TurnWake) {
        *lock(&self.wake) = Some(wake);
    }

    /// The program's notice hub: the layer's errors, notifications and the can't-send notice
    /// go through it from now on (`signal.display_error`, `showNotification`,
    /// `cantSendChanged`).
    pub fn set_hub(&self, hub: Arc<dyn NoticeHub>) {
        if self.hub.set(hub).is_err() {
            log::warn!(target: "system", "The notice hub was handed over twice; the first stays.");
        }
    }

    /// Sends `notice` through the hub, when there is one.
    fn send(&self, notice: HubNotice) {
        if let Some(hub) = self.hub.get() {
            hub.send(notice, Origin::Rust);
        }
    }

    /// One turn of the main thread: the can't-send notice for the asks since the last one.
    pub fn turn(&self) {
        if self.asked.swap(false, Ordering::SeqCst) {
            self.cant_send.fetch_add(1, Ordering::SeqCst);
            self.send(HubNotice::Plain(Topic::CantSendChanged));
        }
    }

    /// The error notices shown so far: (title, detail).
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn errors(&self) -> Vec<(String, String)> {
        lock(&self.errors).clone()
    }

    /// The wiring's notices shown so far: (title, text).
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn shown(&self) -> Vec<(String, String)> {
        lock(&self.shown).clone()
    }

    /// The sink for `Wiring::set_notice_sink` (the Logical Device Loop notice): shown as the
    /// program's notification (`showNotification` through the hub), logged and kept for the
    /// tests.
    pub fn wiring_sink(self: &Arc<Self>) -> gremlin_core::wiring::NoticeFn {
        let told = Arc::clone(self);
        Arc::new(move |title: &str, text: &str| {
            log::info!(target: "system", "Notice shown: {title} {text}");
            lock(&told.shown).push((title.to_owned(), text.to_owned()));
            told.send(HubNotice::ShowNotification {
                title: title.to_owned(),
                text: text.to_owned(),
            });
        })
    }

    /// How many "what can't be sent changed" notices went out (one per burst).
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn cant_send_changes(&self) -> usize {
        self.cant_send.load(Ordering::SeqCst)
    }

    /// The sink for `OutputModule::set_notice_sink`: an error is shown as the program's
    /// error box (`signal.display_error`: `showError` through the hub) and logged, the
    /// can't-send notice is asked for (sent at the
    /// next turn; with no turn set it is sent at once, as Python does without a Qt
    /// application).
    pub fn sink(self: &Arc<Self>) -> NoticeSink {
        let told = Arc::clone(self);
        Arc::new(move |notice: &Notice| match notice {
            Notice::Error { title, detail } => {
                log::info!(target: "system", "Error shown: {title} {detail}");
                lock(&told.errors).push((title.clone(), detail.clone()));
                told.send(HubNotice::ShowError {
                    message: title.clone(),
                    details: detail.clone(),
                });
            }
            Notice::CantSendChanged => {
                told.asked.store(true, Ordering::SeqCst);
                let wake = lock(&told.wake).clone();
                match wake {
                    Some(wake) => wake(),
                    None => told.turn(),
                }
            }
        })
    }
}

/// `store._collapsed`: runs of white space as one space, lower case.
fn collapsed(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `store._TWIN_NUMBER.sub("", twin)`: " (n)" at the end removed.
fn strip_twin_number(twin: &str) -> &str {
    if let Some(head) = twin.strip_suffix(')') {
        if let Some(at) = head.rfind(" (") {
            let number = &head[at + 2..];
            if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
                return &head[..at];
            }
        }
    }
    twin
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::VirtualClock;
    use gremlin_drivers::fakes::{stick_guid, FakeJoystickSource};
    use gremlin_drivers::source::JoystickSource;
    use serde_json::json;
    use std::path::PathBuf;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gremlin_module_sources_{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sources(tag: &str, settings: Option<Json>) -> (ModuleSources, PathBuf) {
        let dir = temp(tag);
        let file = dir.join("configuration.json");
        if let Some(settings) = settings {
            std::fs::write(&file, settings.to_string()).unwrap();
        }
        let config = Arc::new(Config::open(file, Arc::new(VirtualClock::starting_now())));
        let devices = FakeJoystickSource::with_vjoy(&VJOY_IDS).devices();
        (ModuleSources::new(devices, config), dir)
    }

    fn key_of(guid: &str) -> DeviceKey {
        trace::parse_uuid(guid).unwrap()
    }

    #[test]
    fn the_stick_and_vjoy_are_told_apart_with_their_driver_names() {
        let (s, dir) = sources("kinds", None);
        let gate = s.gate_sources();
        assert_eq!(gate.sticks.len(), 1);
        assert_eq!(gate.vjoys.len(), 1);
        assert_eq!(gate.vjoys[0].0, 1);
        assert_eq!(gate.sticks[0].name, "Test Stick");
        assert!(gate.vjoy_names.contains_key(&1));
        assert!(gate.twins.is_empty() && gate.aliases.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn twin_names_and_aliases_come_from_the_settings() {
        let stick = guid_text(&stick_guid());
        let (probe, dir) = sources("probe", None);
        let name = probe.gate_sources().sticks[0].name.clone();
        let _ = std::fs::remove_dir_all(dir);
        let settings = json!({
            "global": {"internal": {"twin-device-names": {
                "data_type": "dict", "value": {stored_guid_key(&stick): format!("{name} (2)")},
                "properties": {}, "expose": false}}},
            "devices": {"display": {"aliases": {
                "data_type": "list", "value": [[stick.to_uppercase(), " Pilot "], ["", "x"]],
                "properties": {}, "expose": false}}},
        });
        let (s, dir) = sources("settings", Some(settings));
        let gate = s.gate_sources();
        assert_eq!(
            gate.twins.get(&stored_guid_key(&stick)),
            Some(&format!("{name} (2)"))
        );
        assert_eq!(gate.aliases.len(), 1, "a row with no key is left out");
        assert_eq!(s.shown_name(key_of(&stick)), "Pilot");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn control_names_are_the_shown_name_and_the_input() {
        let (s, dir) = sources("labels", None);
        let stick = guid_text(&stick_guid());
        let name = s.gate_sources().sticks[0].name.clone();
        assert_eq!(
            s.control_label(key_of(&stick), trace::Kind::Axis, 3),
            format!("{name} Axis 3")
        );
        assert_eq!(
            s.control_label(key_of(&guid_text(&vjoy_guid(1))), trace::Kind::Button, 4),
            "vJoy 1 Button 4"
        );
        assert_eq!(
            s.control_label(key_of(UUID_KEYBOARD), trace::Kind::Hat, 1),
            "Keyboard Hat 1"
        );
        assert_eq!(
            s.control_label(0xABCD, trace::Kind::Axis, 1),
            "Unknown device Axis 1"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_device_change_updates_the_device_list() {
        let (s, dir) = sources("change", None);
        let stick = FakeJoystickSource::with_vjoy(&VJOY_IDS)
            .devices()
            .into_iter()
            .find(|d| d.device_guid == stick_guid())
            .unwrap();
        s.device_changed(stick, DEVICE_DISCONNECTED);
        assert!(s.gate_sources().sticks.is_empty());
        s.device_changed(stick, DEVICE_CONNECTED);
        s.device_changed(stick, DEVICE_CONNECTED);
        assert_eq!(s.gate_sources().sticks.len(), 1, "never listed twice");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_calibration_fallback_is_the_stored_curve_else_the_default() {
        let (s, dir) = sources("fallback", None);
        let fallback = s.calibration_fallback();
        assert_eq!(
            fallback("7e570001-0001-7e57-7e57-000000000001", 1),
            Some(Curve::default())
        );
        s.config()
            .init_calibration("7e570001-0001-7e57-7e57-000000000001", 1)
            .unwrap();
        s.config()
            .set_calibration(
                "7e570001-0001-7e57-7e57-000000000001",
                1,
                (-100, 0, 10, 200, true),
            )
            .unwrap();
        let curve = fallback("7e570001-0001-7e57-7e57-000000000001", 1).unwrap();
        assert_eq!((curve.low, curve.center_high, curve.high), (-100, 10, 200));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn osc_names_are_found_by_the_rows_input_uid() {
        let doc = json!({"inputs": [
            {"uid": "u-1", "type": "button", "id": 1, "label": "/a"}]});
        let uid_of = ModuleSources::osc_uid_of(&doc);
        assert_eq!(uid_of(Kind::Button, 1), Some("u-1".to_owned()));
        assert_eq!(uid_of(Kind::Button, 2), None);
        assert_eq!(uid_of(Kind::Axis, 1), None);
        let claim = gremlin_core::modules::Claim::read(
            json!({"claim": {"buttons": [1], "friendly": {"osc:u-1": " Fire "}}})
                .as_object()
                .unwrap(),
        );
        assert_eq!(claim.friendly_with(Kind::Button, 1, &uid_of), "Fire");
    }

    #[test]
    fn the_notice_sink_logs_errors_and_sends_one_cant_send_notice_per_burst() {
        let told = Arc::new(Told::default());
        let sink = told.sink();
        sink(&Notice::Error {
            title: "vJoy 1 is in use by another program.".into(),
            detail: "Its outputs won't move.".into(),
        });
        assert_eq!(told.errors().len(), 1);
        // No turn set: sent at once (Python without a Qt application).
        sink(&Notice::CantSendChanged);
        sink(&Notice::CantSendChanged);
        assert_eq!(told.cant_send_changes(), 2);
        // With a turn: the asks only wake it; the turn sends one notice for the burst.
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        told.set_turn(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        for _ in 0..5 {
            sink(&Notice::CantSendChanged);
        }
        assert_eq!(told.cant_send_changes(), 2, "nothing sent before the turn");
        assert_eq!(woken.load(Ordering::SeqCst), 5, "each ask wakes the turn");
        told.turn();
        assert_eq!(told.cant_send_changes(), 3, "one notice for five asks");
        told.turn();
        assert_eq!(told.cant_send_changes(), 3, "no ask, no notice");
    }

    #[test]
    fn the_notice_sinks_send_the_error_and_the_notification_through_the_hub() {
        let hub: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(Arc::new(
            crate::runtime::main_jobs::MainJobs::default(),
        )));
        let seen: Arc<Mutex<Vec<HubNotice>>> = Arc::default();
        for topic in [
            Topic::ShowError,
            Topic::ShowNotification,
            Topic::CantSendChanged,
        ] {
            let seen = Arc::clone(&seen);
            hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |n: &HubNotice| lock(&seen).push(n.clone())),
            );
        }
        let told = Arc::new(Told::default());
        told.set_hub(Arc::clone(&hub));
        (told.sink())(&Notice::Error {
            title: "vJoy 1 is in use by another program.".into(),
            detail: "Its outputs won't move until that program lets it go.".into(),
        });
        (told.wiring_sink())("Logical Device Loop", "A loop.");
        (told.sink())(&Notice::CantSendChanged);
        assert_eq!(
            *lock(&seen),
            [
                HubNotice::ShowError {
                    message: "vJoy 1 is in use by another program.".into(),
                    details: "Its outputs won't move until that program lets it go.".into(),
                },
                HubNotice::ShowNotification {
                    title: "Logical Device Loop".into(),
                    text: "A loop.".into(),
                },
                HubNotice::Plain(Topic::CantSendChanged),
            ]
        );
    }

    #[test]
    fn the_programs_own_notices_that_decide_what_cant_be_sent_ask_for_the_notice() {
        let hub: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(Arc::new(
            crate::runtime::main_jobs::MainJobs::default(),
        )));
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&asked);
        let ids = follow_cant_send_triggers(
            &hub,
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        assert_eq!(ids.len(), 6);
        for (i, topic) in [
            Topic::ConfigChanged,
            Topic::ProfileChanged,
            Topic::OscServerSettingsChanged,
            Topic::OscDeviceReloaded,
            Topic::LogicalDeviceModified,
            Topic::LogicalDeviceReloaded,
        ]
        .into_iter()
        .enumerate()
        {
            hub.send(HubNotice::Plain(topic), Origin::Rust);
            assert_eq!(asked.load(Ordering::SeqCst), i + 1, "{topic:?}");
        }
        hub.send(HubNotice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
        assert_eq!(
            asked.load(Ordering::SeqCst),
            6,
            "a topic that decides nothing"
        );
    }

    #[test]
    fn twin_numbers_are_stripped_only_at_the_end() {
        assert_eq!(strip_twin_number("Stick (2)"), "Stick");
        assert_eq!(strip_twin_number("Stick (x)"), "Stick (x)");
        assert_eq!(strip_twin_number("Stick (2) b"), "Stick (2) b");
    }
}
