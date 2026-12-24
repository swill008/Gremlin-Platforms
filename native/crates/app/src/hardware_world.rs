// SPDX-License-Identifier: GPL-3.0-only

//! Feature `qt`: what the Device Mapping Editor's hardware host asks of the program
//! (`gremlin_ui::backends::hardware_host::HardwareWorld`): the local time, the folders, the open
//! profile's action labels, the profile generation the chips key on, the photo maker and the
//! clipboard hook.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::dest_text::{self, DestFacts};
use gremlin_core::flow::FlowGraph;
use gremlin_core::notices::{Delivery, NoticeHub, Topic};
use gremlin_core::profile_xml::{Element, Profile};
use gremlin_core::trace::parse_uuid;
use gremlin_core::usages::reached_boxes_in;
use gremlin_ui::backends::hardware_host::{HardwareWorld, PrintMode};
use serde_json::{json, Value};

use crate::monitor_tap::Dest;
use crate::profile_host::ProfileHost;
use crate::program_owners::ProgramOwners;
use crate::test_mode::Engine;

/// The Device Mapping Editor's world over the program's owners.
pub(crate) struct ProgramHardwareWorld {
    engine: Weak<Engine>,
    profile: Arc<ProfileHost>,
    owners: Arc<ProgramOwners>,
    notices: Arc<dyn NoticeHub>,
    clock: Arc<dyn Clock>,
    install_root: PathBuf,
    export_dir: PathBuf,
    test_mode: bool,
    hooked: Once,
}

impl ProgramHardwareWorld {
    #[allow(clippy::too_many_arguments, reason = "the owners the editor reads")]
    pub(crate) fn new(
        engine: &Arc<Engine>,
        profile: Arc<ProfileHost>,
        owners: Arc<ProgramOwners>,
        notices: Arc<dyn NoticeHub>,
        clock: Arc<dyn Clock>,
        install_root: &Path,
        export_dir: PathBuf,
        test_mode: bool,
    ) -> Self {
        Self {
            engine: Arc::downgrade(engine),
            profile,
            owners,
            notices,
            clock,
            install_root: install_root.to_path_buf(),
            export_dir,
            test_mode,
            hooked: Once::new(),
        }
    }
}

/// A library action's `<property>` value (`util.read_property`), None when it has none.
fn prop(element: &Element, name: &str) -> Option<String> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .map(|p| p.child("value").and_then(Element::text).unwrap_or_default())
}

fn prop_int(element: &Element, name: &str) -> Option<i64> {
    prop(element, name)?.trim().parse().ok()
}

/// Every `<target-mode>` below the action, in order.
fn target_modes(element: &Element, out: &mut Vec<String>) {
    for child in element.elements() {
        if child.tag == "target-mode" {
            out.push(prop(child, "name").unwrap_or_default());
        }
        target_modes(child, out);
    }
}

/// `wiring.dest_label(action, short=True)` for Map to vJoy and Map to Xbox, by the action's
/// tag: where it sends, "" for any other tag (`dest_label`'s `except (TypeError, ValueError)`
/// reads as ""). The one feeder of the binding text's destination (07 G12): the chip labels
/// and the pool's output text both read it.
pub(crate) fn dest_label(facts: &dyn DestFacts, tag: &str, action: &Element) -> String {
    match tag {
        "map-to-vjoy" => {
            let input_type = prop(action, "vjoy-input-type")
                .and_then(|t| gremlin_core::event::InputType::from_name(&t).ok())
                .unwrap_or(gremlin_core::event::InputType::JoystickButton);
            dest_text::vjoy_dest_short(
                facts,
                prop_int(action, "vjoy-device-id").unwrap_or(0),
                gremlin_core::references::type_number(input_type),
                prop_int(action, "vjoy-input-id").unwrap_or(1),
            )
            .unwrap_or_default()
        }
        "map-to-xbox" => {
            // `MapToXboxData._from_xml`: a missing or unknown target is the default, `a`.
            let saved = prop(action, "xbox-target").unwrap_or_default();
            let key =
                gremlin_core::pytext::lower(gremlin_core::pytext::strip(&saved)).replace('-', "_");
            let target = if dest_text::xbox_short_name(&key).is_some() {
                key
            } else {
                "a".to_owned()
            };
            let pad = prop_int(action, "xbox-device-id").unwrap_or(1).clamp(1, 4);
            dest_text::xbox_dest_short(pad, &target)
        }
        _ => String::new(),
    }
}

/// What the labels read besides the profile's XML: where a Map to vJoy / Xbox sends and a
/// keyboard key's name.
pub(crate) struct LabelFacts<'a> {
    pub(crate) dest: &'a dyn DestFacts,
    /// `Key.name` of a scan code (None: Windows has no key for it).
    pub(crate) key_name: &'a dyn Fn(u32, bool) -> Option<String>,
}

/// One action as `labels::profile_from_json` reads it.
fn action_json(facts: &LabelFacts<'_>, action: &Element) -> Value {
    let tag = action.attribute("type").unwrap_or("").to_owned();
    let keys: Vec<String> = if tag == "map-to-keyboard" {
        action
            .elements()
            .filter(|e| e.tag == "input")
            .filter_map(|key| {
                let scan = u32::try_from(prop_int(key, "scan-code")?).ok()?;
                let extended = matches!(
                    prop(key, "is-extended")
                        .unwrap_or_default()
                        .trim()
                        .to_lowercase()
                        .as_str(),
                    "true" | "1"
                );
                (facts.key_name)(scan, extended)
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut modes = Vec::new();
    if tag == "change-mode" {
        target_modes(action, &mut modes);
    }
    json!({
        "tag": tag,
        "description": prop(action, "description").unwrap_or_default(),
        "keys": keys,
        "dest_label": dest_label(facts.dest, &tag, action),
        "change_type": prop(action, "change-type").unwrap_or_default(),
        "target_modes": modes,
        "text": prop(action, "text").unwrap_or_default(),
    })
}

/// The profile's modes and `guid`'s inputs, the JSON of `labels::profile_from_json`
/// (`_ProfileHardwareBackend.label_profile`).
pub(crate) fn labels_json(profile: &Profile, guid: &str, facts: &LabelFacts<'_>) -> Value {
    let modes: Vec<Value> = profile
        .modes
        .iter()
        .map(|m| json!({"value": m.name, "parent": m.parent.clone().unwrap_or_default()}))
        .collect();
    let mut inputs = serde_json::Map::new();
    if let Some(wanted) = parse_uuid(guid) {
        let graph = FlowGraph::of(profile);
        let rows: Vec<Value> = profile
            .inputs
            .iter()
            .filter(|item| parse_uuid(&item.device_id) == Some(wanted))
            .map(|item| {
                let kind = match item.input_type.as_str() {
                    "button" => "btn",
                    "axis" => "axis",
                    "hat" => "hat",
                    _ => "other",
                };
                let sequences: Vec<Value> = item
                    .bindings
                    .iter()
                    .map(|binding| {
                        // The boxes the start reaches, in order; no root entry (16 S4).
                        Value::Array(
                            reached_boxes_in(&graph, profile, &binding.id)
                                .into_iter()
                                .map(|a| action_json(facts, a))
                                .collect(),
                        )
                    })
                    .collect();
                json!({
                    "mode": item.mode,
                    "kind": kind,
                    "input_id": item.input_id.trim().parse::<i64>().ok(),
                    "sequences": sequences,
                })
            })
            .collect();
        inputs.insert(guid.to_owned(), Value::Array(rows));
    }
    json!({"modes": modes, "inputs": inputs})
}

/// `datetime.now().isoformat(timespec="seconds")` in local time.
fn local_iso(clock: &dyn Clock) -> String {
    let now = clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let offset = gremlin_os_win::process_paths::local_offset(now).map_or(0, i64::from);
    let local = now + offset;
    let (year, month, day) = civil_from_days(local.div_euclid(86_400));
    let secs = local.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// The calendar date of a day number counted from 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { year + 1 } else { year }, month, day)
}

impl HardwareWorld for ProgramHardwareWorld {
    fn now(&self) -> String {
        local_iso(&*self.clock)
    }

    /// `os.path.normcase(_install_root())`: lower case, backslashes.
    fn install_root(&self) -> PathBuf {
        PathBuf::from(
            self.install_root
                .display()
                .to_string()
                .to_lowercase()
                .replace('/', "\\"),
        )
    }

    /// `Path.home()`.
    fn home(&self) -> PathBuf {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default()
    }

    fn pictures_location(&self) -> String {
        gremlin_ui_shim::app_ffi::app_shim::pictures_location()
    }

    fn export_dir(&self) -> PathBuf {
        self.export_dir.clone()
    }

    fn label_profile(&self, guid: &str) -> Value {
        let Some(engine) = self.engine.upgrade() else {
            return Value::Null;
        };
        let output = engine.output_module();
        let dest = Dest(&output);
        let key_name = |scan: u32, extended: bool| {
            gremlin_core::sync::lock(&self.owners.keys)
                .key_from_code(&*self.owners.key_layout, scan, extended)
                .ok()
                .map(|k| k.name().to_owned())
        };
        let facts = LabelFacts {
            dest: &dest,
            key_name: &key_name,
        };
        self.profile
            .with_open(|model| labels_json(model.document(), guid, &facts))
    }

    /// The chips' profile generation is [`profile_generation`]: it counts the notices a change
    /// of what drives what sends. Once.
    fn hook_profile_generation(&self) {
        self.hooked.call_once(|| {
            for topic in [
                Topic::ProfileChanged,
                Topic::ModesChanged,
                Topic::ActionsChanged,
                Topic::InputItemChanged,
                // Everything else that changes what drives what (Logical Device, OSC, Library
                // Swap): pairing's notice (D-01-OWNER-NOTICES).
                Topic::BindingsChanged,
            ] {
                self.notices.subscribe(
                    topic,
                    Delivery::Auto,
                    Arc::new(|_| {
                        PROFILE_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }),
                );
            }
        });
    }

    fn hook_clipboard(&self) {
        // Once: the callback slot refuses a second set.
        let _ = gremlin_ui_shim::app_ffi::clipboard_on_change(Box::new(
            gremlin_ui::hardware_profile_model::clipboard_changed,
        ));
    }

    fn want_device_photo(&self, device_name: &str, guid: &str) {
        let _ = gremlin_ui::device_photo_model::want(device_name, guid);
    }

    fn print_mode(&self) -> PrintMode {
        if self.test_mode {
            PrintMode::Answer(
                gremlin_ui_shim::window_tools_ffi::next_dialog_answer("print").map(PathBuf::from),
            )
        } else {
            PrintMode::Dialog
        }
    }
}

/// `hardware_profile._profile_generation`: counts the notices that change what drives what.
static PROFILE_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The chips' profile generation (the Device Map pairing's `profile_generation`).
pub(crate) fn profile_generation() -> u64 {
    PROFILE_GENERATION.load(std::sync::atomic::Ordering::SeqCst)
}

/// The hub's `bindingsChanged` and `configChanged` reach the Device Mapping Editor's models
/// (`install_device_map`): the editor's own, the mapped lists and the options.
pub(crate) fn follow_notices(notices: &Arc<dyn NoticeHub>) {
    notices.subscribe(
        Topic::BindingsChanged,
        Delivery::Auto,
        Arc::new(|_| {
            gremlin_ui::hardware_profile_model::bindings_changed();
            gremlin_ui::mapped_model::bindings_changed();
        }),
    );
    notices.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        Arc::new(|_| gremlin_ui::device_map_options_model::config_changed()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_ui::device_map::labels::{action_labels, profile_from_json};

    const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

    struct Quiet;
    impl DestFacts for Quiet {
        fn vjoy_module_name(&self, _vjoy_id: i64) -> String {
            String::new()
        }
        fn vjoy_claim(&self, _vjoy_id: i64) -> Value {
            Value::Object(serde_json::Map::new())
        }
    }

    fn property(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// An input with one binding start `start`, connected to each box of `to`, in order.
    fn input(kind: &str, id: &str, mode: &str, start: &str, to: &[&str]) -> String {
        let connects: String = to
            .iter()
            .map(|to| format!("<connect id=\"{start}:{to}\" to=\"{to}\"/>"))
            .collect();
        format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id><binding id=\"{start}\">\
             <behavior>{kind}</behavior>{connects}</binding></input>"
        )
    }

    fn profile() -> Profile {
        let key = format!(
            "<input>{}{}</input>",
            property("int", "scan-code", "30"),
            property("bool", "is-extended", "False")
        );
        let xml = format!(
            "<profile version=\"17\"><inputs>{}{}{}{}</inputs><library>\
             <action id=\"k1\" type=\"map-to-keyboard\">{key}</action>\
             <action id=\"c1\" type=\"change-mode\">{}<target-mode>{}</target-mode></action>\
             <action id=\"d1\" type=\"description\">{}</action>\
             </library><modes><mode>Default</mode><mode>Combat</mode></modes></profile>",
            input("button", "1", "Default", "r1", &["k1"]),
            input("button", "2", "Default", "r2", &["c1"]),
            input("button", "3", "Combat", "r3", &["d1"]),
            input("button", "4", "Default", "r4", &["k1", "d1"]),
            property("string", "change-type", "Switch"),
            property("string", "name", "Combat"),
            property("string", "description", "Gear up"),
        );
        gremlin_core::profile_xml::read(&xml).unwrap()
    }

    #[test]
    fn the_labels_read_as_python_read_them() {
        let dest = Quiet;
        let key_name = |scan: u32, _extended: bool| (scan == 30).then(|| "a".to_owned());
        let facts = LabelFacts {
            dest: &dest,
            key_name: &key_name,
        };
        let json = labels_json(&profile(), &STICK.to_uppercase(), &facts);
        assert_eq!(json["modes"][1], json!({"value": "Combat", "parent": ""}));
        let rows = &json["inputs"][STICK.to_uppercase()];
        assert_eq!(rows.as_array().map(Vec::len), Some(4));
        assert_eq!(rows[0]["kind"], "btn");
        assert_eq!(rows[0]["input_id"], 1);
        assert_eq!(rows[0]["sequences"][0][0]["keys"], json!(["a"]));
        assert_eq!(
            rows[1]["sequences"][0][0]["target_modes"],
            json!(["Combat"])
        );
        let profile = profile_from_json(&json);
        let got = action_labels(profile.as_ref(), STICK, "Default", true, false);
        assert!(
            got.contains(&("btn:1".to_owned(), "a".to_owned())),
            "{got:?}"
        );
        assert!(
            got.contains(&("btn:2".to_owned(), "→ Combat".to_owned())),
            "{got:?}"
        );
        let combat = action_labels(profile.as_ref(), STICK, "Combat", true, false);
        assert!(
            combat.contains(&("btn:3".to_owned(), "Gear up".to_owned())),
            "{combat:?}"
        );
        // Another device has no rows; no device id reads as none.
        let other = labels_json(&profile_of_none(), "not a device", &facts);
        assert_eq!(other["inputs"], json!({}));
    }

    /// 16 S4: a start sends the boxes it reaches in connection order, with no root entry first; a
    /// start with no connection sends an empty walk. Old code: no start (`root_action`), so the
    /// profile cannot be read as version 17 and the walks hold the old root entry first.
    #[test]
    fn a_start_with_two_connections_sends_its_boxes_in_connection_order() {
        let dest = Quiet;
        let key_name = |scan: u32, _extended: bool| (scan == 30).then(|| "a".to_owned());
        let facts = LabelFacts {
            dest: &dest,
            key_name: &key_name,
        };
        let json = labels_json(&profile(), STICK, &facts);
        let walk = &json["inputs"][STICK][3]["sequences"][0];
        assert_eq!(walk.as_array().map(Vec::len), Some(2), "{walk}");
        assert_eq!(walk[0]["tag"], "map-to-keyboard");
        assert_eq!(walk[1]["tag"], "description");
        let bare = "<profile version=\"17\"><inputs>".to_owned()
            + &input("button", "9", "Default", "s9", &[])
            + "</inputs><modes><mode>Default</mode></modes></profile>";
        let bare = gremlin_core::profile_xml::read(&bare).unwrap();
        let json = labels_json(&bare, STICK, &facts);
        assert_eq!(json["inputs"][STICK][0]["sequences"], json!([[]]));
    }

    fn profile_of_none() -> Profile {
        Profile::default()
    }
}
