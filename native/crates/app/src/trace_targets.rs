// SPDX-License-Identifier: GPL-3.0-only

//! What the Trace tab reads from the program: the
//! connected joystick devices (not the keyboard), then the devices not plugged in that still
//! have trace settings (01 S146 (3), through [`tree_devices`]), and, for one device, where each
//! control goes in the open profile, from its Map to vJoy actions in any mode.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use gremlin_core::dest_text;
use gremlin_core::profile_xml::Profile;
use gremlin_core::pytext;
use gremlin_core::references::control_word;
use gremlin_core::sync::lock;
use gremlin_core::trace::{parse_uuid, Tracer};
use gremlin_core::usages::walk_actions;
use gremlin_ui::trace_window::Device;

use crate::monitor_tap::Dest;
use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;

/// When the Device Library last saw each of the uids, one answer per uid in their order
/// ("YYYY-MM-DDTHH:MM:SS", local; the Library's `seen_at`, one read of its file for all of
/// them): the last-seen time of a device the device history never saw.
pub(crate) type LibrarySeen = Arc<dyn Fn(&[String]) -> Vec<Option<String>> + Send + Sync>;

static LIBRARY_SEEN: OnceLock<Mutex<Option<LibrarySeen>>> = OnceLock::new();

/// Where the last-seen times read the Device Library from, from now on (set once the Library
/// is made; until then only the device history gives them).
pub(crate) fn set_library_seen(source: LibrarySeen) {
    *lock(LIBRARY_SEEN.get_or_init(Mutex::default)) = Some(source);
}

/// When the Device Library last saw each of `uids` (one answer per uid); none before the
/// Library is told.
fn library_seen(uids: &[String]) -> Vec<Option<String>> {
    // The guard is a statement of its own: the Library is asked with the slot free.
    let source = lock(LIBRARY_SEEN.get_or_init(Mutex::default)).clone();
    source.map_or_else(|| vec![None; uids.len()], |read| read(uids))
}

/// The Trace tab's port over the device list, the engine (its open profile, the names) and the
/// tracer (which devices not plugged in still have trace settings), with the last-seen times of
/// those devices kept for the set they were read for.
pub(crate) struct ProgramTraceTargets {
    devices: Arc<DeviceList>,
    engine: Weak<Engine>,
    tracer: Tracer,
    seen: LastSeen,
    library: LibrarySeen,
}

impl ProgramTraceTargets {
    pub(crate) fn new(devices: Arc<DeviceList>, engine: &Arc<Engine>, tracer: Tracer) -> Self {
        let seen = LastSeen::default();
        // A last-seen time that arrives later makes the open tab build its list again.
        let changed = tracer.clone();
        seen.on_ready(Arc::new(move || changed.notify_changed()));
        Self {
            devices,
            engine: Arc::downgrade(engine),
            tracer,
            seen,
            library: Arc::new(library_seen),
        }
    }
}

/// `targets(device_uuid)` over `profile`: `{(kind, id): "→ label, label"}`, the labels in the
/// order first found, each once; `label` names a Map to vJoy's destination ("" skips it).
pub(crate) fn targets_in(
    profile: &Profile,
    device: &str,
    label: &dyn Fn(&gremlin_core::profile_xml::Element) -> String,
) -> HashMap<(String, i32), String> {
    let wanted = parse_uuid(device);
    let mut order: Vec<(String, i32)> = Vec::new();
    let mut found: HashMap<(String, i32), Vec<String>> = HashMap::new();
    for item in &profile.inputs {
        if wanted.is_none() || parse_uuid(&item.device_id) != wanted {
            continue;
        }
        let kind = match item.input_type.as_str() {
            "axis" => "axis",
            "button" => "button",
            "hat" => "hat",
            _ => continue,
        };
        let Ok(id) = item.input_id.trim().parse::<i32>() else {
            continue;
        };
        let key = (kind.to_owned(), id);
        for binding in &item.bindings {
            let Some(root) = profile.action(&binding.root_action) else {
                continue;
            };
            for action in walk_actions(profile, root) {
                if action.attribute("type") != Some("map-to-vjoy") {
                    continue;
                }
                let text = label(action);
                if text.is_empty() {
                    continue;
                }
                let labels = found.entry(key.clone()).or_insert_with(|| {
                    order.push(key.clone());
                    Vec::new()
                });
                if !labels.contains(&text) {
                    labels.push(text);
                }
            }
        }
    }
    order
        .into_iter()
        .filter_map(|key| {
            let labels = found.remove(&key)?;
            Some((key, format!("→ {}", labels.join(", "))))
        })
        .collect()
}

/// A library action's `<property>` value as an integer.
fn int_property(action: &gremlin_core::profile_xml::Element, name: &str) -> Option<i64> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| {
            p.child("name")
                .and_then(gremlin_core::profile_xml::Element::text)
                .as_deref()
                == Some(name)
        })
        .and_then(|p| {
            p.child("value")
                .and_then(gremlin_core::profile_xml::Element::text)
        })
        .and_then(|t| t.trim().parse().ok())
}

impl gremlin_ui::backends::trace::TraceTargets for ProgramTraceTargets {
    fn connected_devices(&self) -> Vec<Device> {
        let engine = self.engine.upgrade();
        let mut found: Vec<Device> = self
            .devices
            .physical_devices()
            .into_iter()
            .map(|d| {
                let uid = d.guid.to_lowercase();
                let name = engine
                    .as_ref()
                    .map_or_else(|| d.name.clone(), |e| e.device_shown_name(&uid));
                let axes = d
                    .axes
                    .iter()
                    .map(|&a| {
                        let label = engine.as_ref().map_or_else(
                            || control_word(&uid, "axis", &a.to_string()),
                            |e| e.axis_label(&uid, a),
                        );
                        (i32::try_from(a).unwrap_or(0), label)
                    })
                    .collect();
                Device {
                    uid,
                    name,
                    axes,
                    buttons: i32::try_from(d.button_count).unwrap_or(0),
                    hats: i32::try_from(d.hat_count).unwrap_or(0),
                    connected: true,
                    last_seen: None,
                }
            })
            .collect();
        found.sort_by_key(|d| pytext::casefold(&d.name));
        let name_of = |uid: &str| {
            engine
                .as_ref()
                .map_or_else(String::new, |e| e.device_shown_name(uid))
        };
        tree_devices(&self.tracer, found, &name_of, &self.seen, &self.library)
    }

    fn targets(&self, device: &str) -> HashMap<(String, i32), String> {
        let Some(engine) = self.engine.upgrade() else {
            return HashMap::new();
        };
        let Some(profile) = engine.open_profile() else {
            return HashMap::new();
        };
        let output = engine.output_module();
        let facts = Dest(&output);
        targets_in(&profile, device, &|action| {
            // `wiring.dest_label(action, short=True)`: "" when it can't be read.
            let input_type = action
                .elements()
                .filter(|e| e.tag == "property")
                .find(|p| {
                    p.child("name")
                        .and_then(gremlin_core::profile_xml::Element::text)
                        .as_deref()
                        == Some("vjoy-input-type")
                })
                .and_then(|p| {
                    p.child("value")
                        .and_then(gremlin_core::profile_xml::Element::text)
                })
                .and_then(|t| gremlin_core::event::InputType::from_name(&t).ok());
            // The input type value; a missing type reads as a button (`dest_label`'s
            // default).
            let type_value = match input_type {
                Some(gremlin_core::event::InputType::Keyboard) => 1,
                Some(gremlin_core::event::InputType::JoystickAxis) => 2,
                Some(gremlin_core::event::InputType::JoystickHat) => 4,
                Some(gremlin_core::event::InputType::Mouse) => 5,
                Some(gremlin_core::event::InputType::VirtualButton) => 6,
                Some(gremlin_core::event::InputType::Invalid) => 7,
                Some(gremlin_core::event::InputType::JoystickButton) | None => 3,
            };
            dest_text::vjoy_dest_short(
                &facts,
                int_property(action, "vjoy-device-id").unwrap_or(0),
                type_value,
                int_property(action, "vjoy-input-id").unwrap_or(1),
            )
            .unwrap_or_default()
        })
    }
}

mod tree;
pub(crate) use tree::{tree_devices, LastSeen};

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";
    const OTHER: &str = "11111111-2222-3333-4444-555555555555";

    fn input(device: &str, kind: &str, id: &str, mode: &str, root: &str) -> String {
        format!(
            "<input><device-id>{device}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id><action-configuration>\
             <root-action>{root}</root-action><behavior>{kind}</behavior>\
             </action-configuration></input>"
        )
    }

    fn vjoy(id: &str, device: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id\
             </name><value>{device}</value></property></action>"
        )
    }

    fn root(id: &str, children: &[&str]) -> String {
        let ids: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!("<action id=\"{id}\" type=\"root\"><actions>{ids}</actions></action>")
    }

    #[test]
    fn each_control_lists_its_map_to_vjoy_destinations_once_in_any_mode() {
        let xml = format!(
            "<profile version=\"16\"><inputs>{}{}{}{}</inputs><library>{}{}{}{}{}{}</library>\
             <modes><mode>Default</mode><mode>Other</mode></modes></profile>",
            input(STICK, "axis", "1", "Default", "r1"),
            input(STICK, "axis", "1", "Other", "r2"),
            input(STICK, "button", "2", "Default", "r3"),
            input(OTHER, "button", "1", "Default", "r1"),
            root("r1", &["v1", "v2"]),
            root("r2", &["v1", "v3"]),
            root("r3", &["n1"]),
            vjoy("v1", "1"),
            vjoy("v2", "2"),
            vjoy("v3", "3"),
        )
        .replace("{}", "");
        let xml = xml.replace(
            "</library>",
            "<action id=\"n1\" type=\"map-to-vjoy\"/></library>",
        );
        let profile = gremlin_core::profile_xml::read(&xml).unwrap();
        let label = |a: &gremlin_core::profile_xml::Element| match int_property(a, "vjoy-device-id")
        {
            Some(d) => format!("vJoy {d}"),
            None => String::new(),
        };
        let found = targets_in(&profile, &STICK.to_uppercase(), &label);
        let mut got: Vec<_> = found.into_iter().collect();
        got.sort();
        assert_eq!(
            got,
            vec![(
                ("axis".to_owned(), 1),
                "→ vJoy 1, vJoy 2, vJoy 3".to_owned()
            )]
        );
        assert!(targets_in(&profile, "not a device", &label).is_empty());
    }
}
