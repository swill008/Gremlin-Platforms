// SPDX-License-Identifier: GPL-3.0-only

//! What the module layer (`gremlin_core::modules`) asks the program for, in test mode:
//! the connected devices with their twin names, aliases and vJoy names as the store
//! knows them (`store._twin_names`, `device_aliases`), the older calibration data, the
//! trace's and Input Monitor's device and control names (the one naming rule, 02 S151, through
//! the namer the engine sets: [`ModuleSources::set_namer`]), the OSC rows' input uids and the notices
//! the layer sends (`signal.display_error`, `signal.cantSendChanged`). In the program the
//! notices go through the notice hub ([`Told::set_hub`]); without one (the engine's own tests)
//! they are only kept.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::config::{Config, Value as ConfigValue};
use gremlin_core::event::InputType;
use gremlin_core::modules::{
    guid_key, stored_guid_key, CalibrationFallback, ConnectedDevice, Curve, GateSources, Kind,
    Notice, NoticeSink,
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

use crate::test_mode::{device_name, guid_text, vjoy_ids};

/// `device_initialization.TWIN_SETTING`: {id key: twin name}.
const TWIN_SETTING: (&str, &str, &str) = ("global", "internal", "twin-device-names");
/// `device_aliases`: [[id key, name], ...].
const ALIAS_SETTING: (&str, &str, &str) = ("devices", "display", "aliases");

/// A device's name by the one naming rule (02 S151) from its id, for a screen with no
/// holding profile (the engine's [`crate::test_mode::Engine::device_name`] with `held` "").
pub type Namer = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The user's name for an axis of the device with this id ("" when none).
pub type AxisNamer = Arc<dyn Fn(&str, u32) -> String + Send + Sync>;

/// The program's notices after which a shown device name may differ: a setting (the user's
/// names, twin names), the open profile (its stored names) and the device names' owner (a
/// rename, Reset name).
const NAME_TRIGGERS: [Topic; 3] = [
    Topic::ConfigChanged,
    Topic::ProfileChanged,
    Topic::DeviceNamesChanged,
];

/// The names shown so far, per device. `generation` moves on at each clearing, so a name
/// asked before a clearing is not kept after it.
#[derive(Default)]
struct ShownNames {
    names: HashMap<DeviceKey, String>,
    generation: u64,
}

/// The settings and the open profile as the module layer reads them; clones share them.
#[derive(Clone)]
pub struct ModuleSources {
    devices: Arc<Mutex<Vec<DeviceSummary>>>,
    config: Arc<Config>,
    /// The open profile's `settings.vjoy_as_input`.
    as_input: Arc<Mutex<BTreeSet<u32>>>,
    /// The one naming rule, set once by the engine.
    namer: Arc<OnceLock<Namer>>,
    /// The user's axis names, from the claims in memory; set once by the engine.
    axis_namer: Arc<OnceLock<AxisNamer>>,
    /// The rule's answers, kept until a name can change ([`Self::forget_names`]): an input
    /// event's label takes only this lock, never the profile's (the namer reads it).
    shown: Arc<Mutex<ShownNames>>,
}

impl ModuleSources {
    pub fn new(devices: Vec<DeviceSummary>, config: Arc<Config>) -> Self {
        Self {
            devices: Arc::new(Mutex::new(devices)),
            config,
            as_input: Arc::default(),
            namer: Arc::default(),
            axis_namer: Arc::default(),
            shown: Arc::default(),
        }
    }

    /// The one naming rule the device names come from; the first call wins.
    pub fn set_namer(&self, namer: Namer) {
        let _ = self.namer.set(namer);
        self.forget_names();
    }

    /// Where the user's axis names come from; the first call wins.
    pub fn set_axis_namer(&self, namer: AxisNamer) {
        let _ = self.axis_namer.set(namer);
    }

    /// The names shown so far are asked of the rule again (a device list re-read, the
    /// open profile's owner set).
    pub fn forget_names(&self) {
        let mut shown = lock(&self.shown);
        shown.names.clear();
        shown.generation = shown.generation.wrapping_add(1);
    }

    /// The program's notices after which a name may differ ([`NAME_TRIGGERS`]) forget the
    /// names shown so far, on the sender's thread.
    pub fn follow_name_changes(&self, hub: &Arc<dyn NoticeHub>) {
        for topic in NAME_TRIGGERS {
            let sources = self.clone();
            hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |_| sources.forget_names()),
            );
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The settings as a shared owner, for `test.paths`' folder lookups (13 S137).
    pub fn config_shared(&self) -> Arc<Config> {
        Arc::clone(&self.config)
    }

    /// The open profile's vJoy numbers read back as an input.
    pub fn set_vjoy_as_input(&self, ids: BTreeSet<u32>) {
        *lock(&self.as_input) = ids;
        self.forget_names();
    }

    /// A device-change event of the joystick driver: the device list follows it.
    pub fn device_changed(&self, device: DeviceSummary, action: u8) {
        self.forget_names();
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
                vjoy_ids()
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
            match vjoy_ids()
                .iter()
                .find(|&&id| vjoy_guid(id) == summary.device_guid)
            {
                Some(&id) => {
                    sources.vjoy_names.insert(id, device_name(summary));
                    sources.vjoys.push((id, guid));
                }
                None => {
                    let count = usize::try_from(summary.axis_count).unwrap_or(0);
                    sources.axis_ids.insert(
                        gremlin_core::modules::guid_key(&guid),
                        summary
                            .axis_map
                            .iter()
                            .take(count)
                            .map(|map| map.axis_index)
                            .collect(),
                    );
                    sources.counts.insert(
                        gremlin_core::modules::guid_key(&guid),
                        (
                            summary.button_count as usize,
                            summary.axis_count as usize,
                            summary.hat_count as usize,
                        ),
                    );
                    sources.sticks.push(ConnectedDevice {
                        guid,
                        name: device_name(summary),
                    });
                }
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

    /// The name every screen shows for a device (the Input Monitor, Input Tester and Trace):
    /// the one naming rule's answer (02 S151), else (no namer set, or a fake's "") the id.
    /// The rule is asked once per device until a name can change ([`Self::forget_names`]):
    /// the Input Monitor and Trace label every input event, on the input thread. No lock of
    /// these sources is held while the namer runs.
    pub fn shown_name(&self, device: DeviceKey) -> String {
        let generation = {
            let shown = lock(&self.shown);
            if let Some(name) = shown.names.get(&device) {
                return name.clone();
            }
            shown.generation
        };
        let guid = trace::uuid_text(device);
        let name = self
            .namer
            .get()
            .map(|namer| namer(&guid))
            .unwrap_or_default();
        let name = name.trim();
        let name = if name.is_empty() {
            guid
        } else {
            name.to_owned()
        };
        let mut shown = lock(&self.shown);
        if shown.generation == generation {
            shown.names.insert(device, name.clone());
        }
        name
    }

    /// An axis as Trace and the Input Monitor name it: the user's own name, else the one
    /// table's ("X Axis"; 02 S150).
    pub fn axis_label(&self, guid: &str, axis: u32) -> String {
        let own = self
            .axis_namer
            .get()
            .map(|namer| namer(guid, axis))
            .unwrap_or_default();
        if own.is_empty() {
            gremlin_core::references::control_word(guid, "axis", &axis.to_string())
        } else {
            own
        }
    }

    /// `trace.control_label`: the short device name plus "X Axis" / "Button n" / "Hat n".
    pub fn control_label(&self, device: DeviceKey, kind: trace::Kind, index: u32) -> String {
        let id = trace::uuid_text(device);
        let control = if kind == trace::Kind::Axis {
            self.axis_label(&id, index)
        } else {
            gremlin_core::references::control_word(&id, kind.text(), &index.to_string())
        };
        format!("{} {control}", self.shown_name(device))
    }

    /// The OSC rows' `uid_of(input_type, number)` over OSC's module file `doc`
    /// (`osc_rows.OscRows.uid_of`), for `Claim::friendly_with`.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "the vJoy picker (qt build) reads it; Health reads vJoy claims"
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
/// The can't-send change is signalled once per burst of asks, on the main thread's next
/// turn (the can't-send notice: a zero-interval single-shot timer). Test mode has no such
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

    /// The sink for `Wiring::set_error_sink` (a failing vJoy driver): the program's error box.
    pub fn wiring_error_sink(self: &Arc<Self>) -> gremlin_core::wiring::NoticeFn {
        let sink = self.sink();
        Arc::new(move |title: &str, detail: &str| {
            sink(&Notice::Error {
                title: title.to_owned(),
                detail: detail.to_owned(),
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
    /// next turn; with no turn set it is sent at once, as when there is no Qt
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_mode::VJOY_IDS;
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
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 02 S151 (user 11a): the Monitor's, Tester's and Trace's device name is the one rule's
    /// answer (the namer, asked with the id as text), trimmed; with none (or "") the id, the
    /// rule's last step: never "Unknown device", never a "vJoy n" of its own.
    #[test]
    fn control_names_are_the_rules_name_and_the_input() {
        let (s, dir) = sources("labels", None);
        let stick = guid_text(&stick_guid());
        let vjoy = guid_text(&vjoy_guid(1));
        assert_eq!(
            s.control_label(0xABCD, trace::Kind::Axis, 1),
            format!("{} X Axis", trace::uuid_text(0xABCD)),
            "no namer yet: the id"
        );
        let (named, vjoy_id) = (stick.clone(), vjoy.clone());
        s.set_namer(Arc::new(move |guid: &str| {
            if guid == named {
                " Pilot ".to_owned()
            } else if guid == vjoy_id {
                "vJoy Device 1".to_owned()
            } else {
                String::new()
            }
        }));
        assert_eq!(s.shown_name(key_of(&stick.to_uppercase())), "Pilot");
        assert_eq!(
            s.control_label(key_of(&stick), trace::Kind::Axis, 3),
            "Pilot Z Axis"
        );
        let axis_stick = stick.clone();
        s.set_axis_namer(Arc::new(move |guid: &str, axis| {
            if guid.eq_ignore_ascii_case(&axis_stick) && axis == 3 {
                "Throttle".to_owned()
            } else {
                String::new()
            }
        }));
        assert_eq!(
            s.control_label(key_of(&stick), trace::Kind::Axis, 3),
            "Pilot Throttle",
            "the user's own name first"
        );
        assert_eq!(
            s.control_label(key_of(&stick), trace::Kind::Axis, 4),
            "Pilot X Rotation"
        );
        assert_eq!(
            s.control_label(key_of(&vjoy), trace::Kind::Button, 4),
            "vJoy Device 1 Button 4"
        );
        assert_eq!(
            s.control_label(0xABCD, trace::Kind::Hat, 1),
            format!("{} Hat 1", trace::uuid_text(0xABCD))
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A namer that counts how often it is asked; it answers "Pilot".
    fn counted(s: &ModuleSources) -> Arc<AtomicUsize> {
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&asked);
        s.set_namer(Arc::new(move |_: &str| {
            counter.fetch_add(1, Ordering::SeqCst);
            "Pilot".to_owned()
        }));
        asked
    }

    /// The Input Monitor and Trace label every input event on the input thread: the rule
    /// (which reads the open profile under its lock) is asked once per device, not per event.
    #[test]
    fn the_rule_is_asked_once_per_device_not_per_event() {
        let (s, dir) = sources("cache", None);
        let asked = counted(&s);
        let stick = key_of(&guid_text(&stick_guid()));
        for index in 0..100 {
            assert_eq!(
                s.control_label(stick, trace::Kind::Button, index),
                format!("Pilot Button {index}")
            );
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1, "one ask for 100 events");
        s.shown_name(key_of(&guid_text(&vjoy_guid(1))));
        assert_eq!(asked.load(Ordering::SeqCst), 2, "each device once");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// After each change that can rename a device, the next label asks the rule again.
    #[test]
    fn a_device_or_vjoy_read_back_change_asks_the_rule_again() {
        let (s, dir) = sources("cache-clear", None);
        let asked = counted(&s);
        let stick_summary = FakeJoystickSource::with_vjoy(&VJOY_IDS)
            .devices()
            .into_iter()
            .find(|d| d.device_guid == stick_guid())
            .unwrap();
        let stick = key_of(&guid_text(&stick_guid()));
        s.shown_name(stick);
        s.device_changed(stick_summary, DEVICE_DISCONNECTED);
        s.shown_name(stick);
        assert_eq!(asked.load(Ordering::SeqCst), 2, "a driver device event");
        s.set_vjoy_as_input(BTreeSet::from([1]));
        s.shown_name(stick);
        assert_eq!(
            asked.load(Ordering::SeqCst),
            3,
            "the profile's vJoy read-back"
        );
        s.forget_names();
        s.shown_name(stick);
        s.shown_name(stick);
        assert_eq!(asked.load(Ordering::SeqCst), 4, "a device list re-read");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A setting, the open profile and a rename (or Reset name) through the device names'
    /// owner reach the names through the program's hub.
    #[test]
    fn the_programs_name_notices_ask_the_rule_again() {
        let hub: Arc<dyn NoticeHub> = Arc::new(gremlin_core::notices::hub::Hub::new(Arc::new(
            crate::runtime::main_jobs::MainJobs::default(),
        )));
        let (s, dir) = sources("cache-hub", None);
        let asked = counted(&s);
        s.follow_name_changes(&hub);
        let stick = key_of(&guid_text(&stick_guid()));
        s.shown_name(stick);
        for (i, topic) in [
            Topic::ConfigChanged,
            Topic::ProfileChanged,
            Topic::DeviceNamesChanged,
        ]
        .into_iter()
        .enumerate()
        {
            hub.send(HubNotice::Plain(topic), Origin::Rust);
            s.shown_name(stick);
            assert_eq!(asked.load(Ordering::SeqCst), i + 2, "{topic:?}");
        }
        hub.send(HubNotice::Plain(Topic::BindingsChanged), Origin::Rust);
        s.shown_name(stick);
        assert_eq!(
            asked.load(Ordering::SeqCst),
            4,
            "a notice that renames nothing"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A name the rule gave before a clearing is not kept after it (the clearing came while
    /// the rule was being asked).
    #[test]
    fn a_name_asked_across_a_clearing_is_not_kept() {
        let (s, dir) = sources("cache-race", None);
        let asked = Arc::new(AtomicUsize::new(0));
        let (counter, inner) = (Arc::clone(&asked), s.clone());
        s.set_namer(Arc::new(move |_: &str| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                inner.forget_names();
            }
            "Pilot".to_owned()
        }));
        let stick = key_of(&guid_text(&stick_guid()));
        s.shown_name(stick);
        s.shown_name(stick);
        assert_eq!(
            asked.load(Ordering::SeqCst),
            2,
            "the first answer was not kept"
        );
        s.shown_name(stick);
        assert_eq!(asked.load(Ordering::SeqCst), 2, "the second was");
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
        // No turn set: sent at once (no Qt application).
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
}
