// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy selector's rules against the old program's `OutputModuleDevices`
//! (`test/golden_files/output_module_devices_expected.json`, made by
//! saved answers, kept by hand): every step's signals, in order, and every
//! property.

use std::sync::Mutex;

use serde_json::{json, Map, Value};

use super::*;

const GOLDEN: &str =
    include_str!("../../../../../test/golden_files/output_module_devices_expected.json");

/// The world as the golden writes it: modules with their claim and the driver's ids
/// (`null`: the driver doesn't list the device).
struct World {
    modules: Mutex<Vec<Value>>,
    osc: Map<String, Value>,
}

impl OutputDevicesPort for World {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        let mut list: Vec<OutputModuleInfo> = self
            .modules
            .lock()
            .unwrap()
            .iter()
            .map(|m| {
                let mut doc = Map::new();
                doc.insert("claim".into(), m["claim"].clone());
                OutputModuleInfo {
                    vjoy_id: u32::try_from(m["vjoy_id"].as_u64().unwrap()).unwrap(),
                    name: m["name"].as_str().unwrap().to_owned(),
                    claim: Claim::read(&doc),
                }
            })
            .collect();
        list.sort_by_key(|m| m.vjoy_id);
        list
    }

    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        let modules = self.modules.lock().unwrap();
        let bucket = |m: &Value, name: &str| -> BTreeSet<u32> {
            m["driver"][name]
                .as_array()
                .map(|ids| {
                    ids.iter()
                        .map(|i| u32::try_from(i.as_u64().unwrap()).unwrap())
                        .collect()
                })
                .unwrap_or_default()
        };
        vjoy_ids
            .iter()
            .filter_map(|&id| {
                let m = modules
                    .iter()
                    .find(|m| m["vjoy_id"].as_u64() == Some(u64::from(id)))?;
                Some((
                    id,
                    DriverIds {
                        axes: bucket(m, "axes"),
                        buttons: bucket(m, "buttons"),
                        hats: bucket(m, "hats"),
                    },
                ))
            })
            .collect()
    }

    fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        self.osc
            .get(&format!("{}:{number}", kind.name()))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn osc_uids(&self) -> crate::output_devices::OscUids {
        let osc = self.osc.clone();
        Arc::new(move |kind, number| {
            osc.get(&format!("{}:{number}", kind.name()))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
    }
}

fn events_json(events: &[Event]) -> Value {
    Value::Array(
        events
            .iter()
            .map(|event| match event {
                Event::ChoicesChanged => json!(["choicesChanged", []]),
                Event::ValidTypesChanged => json!(["validTypesChanged", []]),
                Event::CurrentSelectionChanged(v, t, i) => {
                    json!(["currentSelectionChanged", [v, t, i]])
                }
                Event::CurrentValuesChanged(v, i) => json!(["currentValuesChanged", [v, i]]),
            })
            .collect(),
    )
}

fn props_json(devices: &OutputDevices) -> Value {
    json!({
        "vjoyDevices": devices.vjoy_devices(),
        "inputChoices": devices.input_choices(),
        "validTypes": devices.valid_types(),
        "hasValidVJoyDevices": devices.has_valid(),
        "currentUnclaimed": devices.current_unclaimed(),
        "currentReason": devices.current_reason(),
    })
}

#[test]
fn every_step_sends_and_answers_as_python_does() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let osc = golden["osc_uids"].as_object().unwrap().clone();
    let mut steps_run = 0;
    for world in golden["worlds"].as_array().unwrap() {
        let name = world["name"].as_str().unwrap();
        let port = Arc::new(World {
            modules: Mutex::new(world["modules"].as_array().unwrap().clone()),
            osc: osc.clone(),
        });
        let mut devices = OutputDevices::new(port.clone());
        for (n, step) in world["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}, step {n} ({})", step["call"]);
            let args = step["args"].as_array().cloned().unwrap_or_default();
            let result: Result<Vec<Event>, String> = match step["call"].as_str().unwrap() {
                "validTypes" => {
                    let names: Vec<String> = args[0]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect();
                    devices.set_valid_types(&names)
                }
                "setInitialState" => devices.set_initial_state(
                    args[0].as_i64().unwrap(),
                    args[1].as_str().unwrap(),
                    args[2].as_i64().unwrap(),
                ),
                "setState" => {
                    Ok(devices.set_state(args[0].as_str().unwrap(), args[1].as_str().unwrap()))
                }
                "world" => {
                    *port.modules.lock().unwrap() = step["modules"].as_array().unwrap().clone();
                    Ok(devices.update_choices())
                }
                other => panic!("{at}: unknown call {other}"),
            };
            let (events, error) = match result {
                Ok(events) => (events, String::new()),
                Err(error) => (Vec::new(), error),
            };
            assert_eq!(events_json(&events), step["signals"], "{at}: signals");
            // `str(GremlinError)` is the text in quotes (a `KeyError` subclass).
            let wanted = step["error"].as_str().unwrap().trim_matches('\'');
            assert_eq!(error, wanted, "{at}: error");
            assert_eq!(props_json(&devices), step["props"], "{at}: properties");
            steps_run += 1;
        }
    }
    assert!(steps_run >= 44, "the golden has its steps");
}

/// CHECK-BC finding B (J3-SMOKE2): a pane opened on a Map to vJoy inside Axis Delta starts
/// the picker with the action's behaviour (button) and the saved output (vJoy 1, id 3); the
/// picker answers with that output as a button, so the pane's QML writes the type "button"
/// into its copy. The old program's run (the real `VJoySelector.qml` over `OutputModuleDevices`,
/// `initialize(1, behaviour, 3)`) answered `selectionChanged(1, "button", 3)` for a button
/// behaviour and `(1, "axis", 3)` for an axis one, with vJoy 1 claiming axes 1-4 and buttons
/// 1-32. This is the recorded answer.
#[test]
fn the_picker_answers_the_saved_output_in_the_panes_behaviour_as_python_does() {
    let module = json!({
        "vjoy_id": 1, "name": "vJoy 1",
        "claim": {"axes": [1, 2, 3, 4], "buttons": (1..=32).collect::<Vec<_>>(), "hats": [1]},
        "driver": {"axes": [1, 2, 3, 4], "buttons": (1..=32).collect::<Vec<_>>(), "hats": [1]},
    });
    for (behaviour, kind) in [("button", "button"), ("axis", "axis")] {
        let port = Arc::new(World {
            modules: Mutex::new(vec![module.clone()]),
            osc: Map::new(),
        });
        let mut devices = OutputDevices::new(port);
        devices.set_valid_types(&[behaviour.to_owned()]).unwrap();
        let events = devices.set_initial_state(1, behaviour, 3).unwrap();
        let answered: Vec<&Event> = events
            .iter()
            .filter(|e| matches!(e, Event::CurrentSelectionChanged(..)))
            .collect();
        assert_eq!(answered.len(), 1, "{behaviour}: {events:?}");
        match answered[0] {
            Event::CurrentSelectionChanged(vjoy, type_name, id) => {
                assert_eq!((*vjoy, type_name.as_str(), *id), (1, kind, 3));
            }
            other => panic!("{other:?}"),
        }
    }
}

/// Gripe 7 (05 S107): a vJoy condition with no output opens with empty boxes and nothing is
/// picked for the user; picking a vJoy or a control then answers with it.
#[test]
fn no_output_chosen_stays_empty_until_the_user_picks() {
    let module = json!({
        "vjoy_id": 1, "name": "vJoy 1",
        "claim": {"axes": [1], "buttons": [1, 2], "hats": []},
        "driver": {"axes": [1], "buttons": [1, 2], "hats": []},
    });
    let port = Arc::new(World {
        modules: Mutex::new(vec![module]),
        osc: Map::new(),
    });
    let mut devices = OutputDevices::new(port);
    devices
        .set_valid_types(&["axis".to_owned(), "button".to_owned()])
        .unwrap();
    let events = devices.set_initial_state(-1, "button", 0).unwrap();
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::CurrentSelectionChanged(..))),
        "{events:?}"
    );
    assert!(events.contains(&Event::CurrentValuesChanged(String::new(), String::new())));
    assert!(devices.input_choices().is_empty());
    let events = devices.set_state("vJoy 1", "");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CurrentSelectionChanged(1, ..))),
        "{events:?}"
    );
    assert_eq!(devices.input_choices().len(), 3);
}

/// A port that counts what a picker build asks (the driver's list and layout are the slow
/// part: 3 reads per module before, one snapshot call now).
struct Counting {
    /// The vJoy output modules' numbers; changed between builds by a test (a module file
    /// saved or deleted).
    modules: Mutex<Vec<u32>>,
    modules_calls: std::sync::atomic::AtomicUsize,
    snapshot_calls: std::sync::atomic::AtomicUsize,
    /// vJoy ids the driver lists; changed between builds by a test.
    listed: Mutex<Vec<u32>>,
}

impl Counting {
    fn new(modules: &[u32]) -> Self {
        Self {
            modules: Mutex::new(modules.to_vec()),
            modules_calls: Default::default(),
            snapshot_calls: Default::default(),
            listed: Mutex::new(modules.to_vec()),
        }
    }
}

impl OutputDevicesPort for Counting {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        self.modules_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.modules
            .lock()
            .unwrap()
            .iter()
            .map(|&id| OutputModuleInfo {
                vjoy_id: id,
                name: format!("vJoy {id}"),
                claim: Claim {
                    buttons: (1..=4).collect(),
                    ..Claim::default()
                },
            })
            .collect()
    }

    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        self.snapshot_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let listed = self.listed.lock().unwrap();
        vjoy_ids
            .iter()
            .filter(|id| listed.contains(id))
            .map(|&id| {
                (
                    id,
                    DriverIds {
                        axes: (1..=8).collect(),
                        buttons: (1..=2).collect(),
                        hats: (1..=2).collect(),
                    },
                )
            })
            .collect()
    }

    fn osc_uid(&self, _: Kind, _: u32) -> Option<String> {
        None
    }

    fn osc_uids(&self) -> crate::output_devices::OscUids {
        Arc::new(|_, _| None)
    }
}

/// One build with M modules asks the driver once for all of them (the old code asked three
/// times per module through `vjoy_driver_ids`: 3M driver-list reads). Fails on the old code:
/// that port had no snapshot call, so it does not compile there; its per-module asks
/// scaled with M.
#[test]
fn one_picker_build_asks_the_driver_once_for_all_modules() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(Counting::new(&[1, 2, 3, 4]));
    let mut devices = OutputDevices::new(port.clone());
    assert_eq!(port.snapshot_calls.load(SeqCst), 1, "built once, 4 modules");
    assert_eq!(port.modules_calls.load(SeqCst), 1);
    devices.update_choices();
    assert_eq!(port.snapshot_calls.load(SeqCst), 2, "one more per rebuild");
}

/// Pickers made to rebuild for one notice share one snapshot (one driver ask in all), and the
/// next notice reads again and sees a vJoy that went away.
#[test]
fn pickers_share_a_snapshot_and_the_next_one_sees_a_change() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(Counting::new(&[1, 2]));
    let mut a = OutputDevices::new(port.clone());
    let mut b = OutputDevices::new(port.clone());
    a.set_valid_types(&["button".to_owned()]).unwrap();
    b.set_valid_types(&["button".to_owned()]).unwrap();
    let before = port.snapshot_calls.load(SeqCst);
    let shared = OutputDevices::snapshot(port.as_ref());
    a.update_choices_from(&shared);
    b.update_choices_from(&shared);
    assert_eq!(
        port.snapshot_calls.load(SeqCst),
        before + 1,
        "two pickers, one read"
    );
    assert_eq!(a.vjoy_devices(), ["vJoy 1", "vJoy 2"]);
    port.listed.lock().unwrap().retain(|&id| id != 2);
    let next = OutputDevices::snapshot(port.as_ref());
    a.update_choices_from(&next);
    // vJoy 2 left the driver: it keeps its own claim but is flagged not available.
    assert!(!a
        .reason(&InputOption::new(2, InputType::JoystickButton, 1))
        .is_empty());
}

/// To-do 229: a picker's build at editor open (`VJoySelector.qml` makes the object, then passes
/// its types) reads the output modules once, not twice; a later types change, a rebuild and a
/// notice each read again. Fails on the old code: the first types pass read the modules and the
/// driver a second time (2 and 2 here).
#[test]
fn a_picker_made_and_given_its_types_reads_the_modules_once() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(Counting::new(&[1, 2]));
    let mut devices = OutputDevices::new(port.clone());
    let events = devices.set_valid_types(&["button".to_owned()]).unwrap();
    assert_eq!(events, [Event::ValidTypesChanged, Event::ChoicesChanged]);
    assert_eq!(
        port.modules_calls.load(SeqCst),
        1,
        "one module read per build"
    );
    assert_eq!(
        port.snapshot_calls.load(SeqCst),
        1,
        "one driver read per build"
    );
    assert_eq!(devices.vjoy_devices(), ["vJoy 1", "vJoy 2"]);
    // vJoy 1's claimed buttons 1-4 cut to the driver's 1-2 (picking reads nothing).
    devices.set_initial_state(1, "button", 1).unwrap();
    assert_eq!(devices.input_choices(), ["Button 1", "Button 2"]);
    assert_eq!(port.modules_calls.load(SeqCst), 1);
    // A later types change is a build of its own: it reads again and sees a new module.
    port.modules.lock().unwrap().push(3);
    port.listed.lock().unwrap().push(3);
    devices
        .set_valid_types(&["button".to_owned(), "axis".to_owned()])
        .unwrap();
    assert_eq!(port.modules_calls.load(SeqCst), 2);
    assert_eq!(devices.vjoy_devices(), ["vJoy 1", "vJoy 2", "vJoy 3"]);
}

/// The made list serves only the first types pass: a picker first given the types it was made
/// with (none, so nothing to sort) reads fresh when its types change later. Guards against the
/// made list being kept past its build (a stale list after a module file change).
#[test]
fn the_made_list_is_not_kept_past_its_build() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(Counting::new(&[1]));
    let mut devices = OutputDevices::new(port.clone());
    // Same types as made (none): nothing to sort, and the made list is done with.
    assert!(devices.set_valid_types(&[]).unwrap().is_empty());
    port.modules.lock().unwrap().push(2);
    port.listed.lock().unwrap().push(2);
    devices.set_valid_types(&["button".to_owned()]).unwrap();
    assert_eq!(
        port.modules_calls.load(SeqCst),
        2,
        "read again for the change"
    );
    assert_eq!(devices.vjoy_devices(), ["vJoy 1", "vJoy 2"]);
}

/// To-do 229: one notice with P live pickers reads the modules once (the notice's snapshot,
/// as `output_devices_model::cant_send_changed` shares it), and a module file change before
/// the next notice is seen by every picker.
#[test]
fn one_notice_reads_the_modules_once_for_every_picker_and_the_next_sees_a_change() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(Counting::new(&[1]));
    let mut pickers: Vec<OutputDevices> = (0..4)
        .map(|_| {
            let mut picker = OutputDevices::new(port.clone());
            picker.set_valid_types(&["button".to_owned()]).unwrap();
            picker
        })
        .collect();
    assert_eq!(
        port.modules_calls.load(SeqCst),
        4,
        "one read per picker build"
    );
    let notice = OutputDevices::snapshot(port.as_ref());
    for picker in &mut pickers {
        picker.update_choices_from(&notice);
    }
    assert_eq!(port.modules_calls.load(SeqCst), 5, "four pickers, one read");
    port.modules.lock().unwrap().push(2);
    port.listed.lock().unwrap().push(2);
    let next = OutputDevices::snapshot(port.as_ref());
    for picker in &mut pickers {
        picker.update_choices_from(&next);
        assert_eq!(picker.vjoy_devices(), ["vJoy 1", "vJoy 2"]);
    }
    assert_eq!(port.modules_calls.load(SeqCst), 6);
}

/// An OSC output module (friendly names "osc:<uid>"); `file_reads` counts how often OSC's file
/// is read, `lookups` how often the one-label port call is used.
struct OscCounting {
    file_reads: Arc<std::sync::atomic::AtomicUsize>,
    lookups: std::sync::atomic::AtomicUsize,
}

impl OutputDevicesPort for OscCounting {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        let mut claim = Claim {
            buttons: (1..=6).collect(),
            ..Claim::default()
        };
        for n in 1..=6 {
            claim
                .friendly
                .insert(format!("osc:row{n}"), Value::from(format!("Pad {n}")));
        }
        vec![OutputModuleInfo {
            vjoy_id: 1,
            name: "OSC".to_owned(),
            claim,
        }]
    }

    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        vjoy_ids
            .iter()
            .map(|&id| {
                (
                    id,
                    DriverIds {
                        buttons: (1..=6).collect(),
                        ..DriverIds::default()
                    },
                )
            })
            .collect()
    }

    fn osc_uid(&self, _: Kind, _: u32) -> Option<String> {
        self.lookups
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.file_reads
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        None
    }

    fn osc_uids(&self) -> crate::output_devices::OscUids {
        let reads = Arc::clone(&self.file_reads);
        let once = std::sync::OnceLock::new();
        Arc::new(move |_, number| {
            once.get_or_init(|| reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
            Some(format!("row{number}"))
        })
    }
}

/// To-do 231: a picker build over an OSC module of 6 labels reads OSC's file once (not once per
/// label); the next build reads it again (fresh). Fails on the old code: every label called
/// `osc_uid`, which read the file each time (6 reads), and the port had no `osc_uids`.
#[test]
fn a_picker_build_reads_the_osc_file_once_for_all_its_labels() {
    use std::sync::atomic::Ordering::SeqCst;
    let port = Arc::new(OscCounting {
        file_reads: Arc::default(),
        lookups: Default::default(),
    });
    let mut devices = OutputDevices::new(port.clone());
    devices.set_valid_types(&["button".to_owned()]).unwrap();
    // New (made, unused) + the types pass share one build: one read.
    assert_eq!(port.file_reads.load(SeqCst), 1, "6 labels, one read");
    devices.update_choices();
    assert_eq!(
        port.file_reads.load(SeqCst),
        2,
        "the next build reads again"
    );
}

// ---- the one claim cut, for the Binding Flow Editor's vJoy list (edit-on-chart contract 3.6) ----

/// The ids of each kind the card offers for vJoy `vjoy_id` after a build, as the picker holds
/// them.
fn offered(devices: &OutputDevices, vjoy_id: i64, input_type: InputType) -> BTreeSet<u32> {
    devices.choices[&vjoy_id]
        .iter()
        .filter(|o| o.input_type == input_type)
        .map(|o| u32::try_from(o.input_id).unwrap())
        .collect()
}

fn picker_over(module: Value) -> OutputDevices {
    let port = Arc::new(World {
        modules: Mutex::new(vec![module]),
        osc: Map::new(),
    });
    let mut devices = OutputDevices::new(port);
    devices
        .set_valid_types(&["axis".to_owned(), "button".to_owned(), "hat".to_owned()])
        .unwrap();
    devices
}

const KINDS: [(Kind, InputType); 3] = [
    (Kind::Axis, InputType::JoystickAxis),
    (Kind::Button, InputType::JoystickButton),
    (Kind::Hat, InputType::JoystickHat),
];

/// 05 S118, 16 S328: a claim wider than the driver is cut to the driver's ids, and `claimed_ids`
/// gives exactly the ids the card offers. Fails on the old code: no `claimed_ids`.
#[test]
fn claimed_ids_is_the_cut_the_card_uses() {
    let claim = json!({"axes": [1, 2, 3], "buttons": [1, 2, 3, 4, 5, 6, 7, 8], "hats": [1]});
    let devices = picker_over(json!({
        "vjoy_id": 1, "name": "vJoy 1", "claim": claim,
        "driver": {"axes": [1, 2], "buttons": [2, 3, 4, 9], "hats": []},
    }));
    let mut doc = Map::new();
    doc.insert("claim".into(), claim);
    let claim = Claim::read(&doc);
    let driver = DriverIds {
        axes: BTreeSet::from([1, 2]),
        buttons: BTreeSet::from([2, 3, 4, 9]),
        hats: BTreeSet::new(),
    };
    for (kind, input_type) in KINDS {
        assert_eq!(
            claimed_ids(&claim, Some(&driver), kind),
            offered(&devices, 1, input_type),
            "{kind:?}"
        );
    }
    assert_eq!(
        claimed_ids(&claim, Some(&driver), Kind::Button),
        BTreeSet::from([2, 3, 4])
    );
}

/// A vJoy the driver doesn't list ("available: False"): the module's own claim stands uncut,
/// as the card keeps it, whether the driver's answer is missing or lists no ids. Fails on the
/// old code: no `claimed_ids`.
#[test]
fn claimed_ids_keeps_the_claim_when_the_driver_lacks_the_device() {
    let claim = json!({"axes": [1], "buttons": [1, 2, 9], "hats": [1]});
    let devices = picker_over(json!({"vjoy_id": 2, "name": "vJoy 2", "claim": claim}));
    let mut doc = Map::new();
    doc.insert("claim".into(), claim);
    let claim = Claim::read(&doc);
    for (kind, input_type) in KINDS {
        assert_eq!(claimed_ids(&claim, None, kind), claim.ids(kind), "{kind:?}");
        assert_eq!(
            claimed_ids(&claim, Some(&DriverIds::default()), kind),
            claim.ids(kind),
            "{kind:?}"
        );
        assert_eq!(
            claimed_ids(&claim, None, kind),
            offered(&devices, 2, input_type),
            "{kind:?}"
        );
    }
}
