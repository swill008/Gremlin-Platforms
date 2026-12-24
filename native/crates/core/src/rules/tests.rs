// SPDX-License-Identifier: GPL-3.0-only

//! The rule checks themselves: each rule fires on a hand-damaged profile, module folder or
//! stopped Run, and the good ones stay quiet. The codes and texts are the old program's
//! the old validate module ones; no golden file is replayed, since the old program's checks run over
//! its object graph and these over the plain profile data.

use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::modules::{DeviceContext, UUID_OSC};
use crate::profile_xml::{self, Mode};
use crate::run_scope::{AtStop, HostTimer, TimerHost};

const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

/// A box with `extra` settings and a connection from its one point to each of `to`.
fn action(id: &str, kind: &str, to: &[&str], extra: &str) -> String {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(n, t)| format!("<connect id=\"{id}-{n}\" point=\"out\" to=\"{t}\"/>"))
        .collect();
    format!("<action id=\"{id}\" type=\"{kind}\">{extra}{connects}</action>")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// One input with one binding start connected to each box of `to`, in order.
fn input(mode: &str, number: u32, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(n, t)| format!("<connect id=\"s{number}-{n}\" to=\"{t}\"/>"))
        .collect();
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
         <mode>{mode}</mode><input-id>{number}</input-id><binding id=\"s{number}\">\
         <behavior>button</behavior>{connects}</binding></input>"
    )
}

fn doc(inputs: &[String], library: &[String]) -> Profile {
    let text = format!(
        "<profile version=\"17\"><inputs>{}</inputs><settings><startup-mode>Default\
         </startup-mode></settings><library>{}</library><modes><mode>Default</mode></modes>\
         </profile>",
        inputs.concat(),
        library.concat()
    );
    profile_xml::read(&text).unwrap()
}

/// A good profile: one input whose start connects to one Map to Keyboard.
fn good() -> Profile {
    doc(
        &[input("Default", 1, &["k1"])],
        &[action("k1", "map-to-keyboard", &[], "")],
    )
}

fn problems(doc: &Profile) -> Vec<String> {
    profile(doc, &HashSet::new(), &ProfileEnv::default())
}

fn codes(found: &[String]) -> Vec<&str> {
    found.iter().map(|p| code_of(p)).collect()
}

fn mode(name: &str, parent: Option<&str>) -> Mode {
    Mode {
        name: name.to_owned(),
        parent: parent.map(str::to_owned),
    }
}

#[test]
fn a_good_profile_is_quiet() {
    assert_eq!(problems(&good()), Vec::<String>::new());
}

#[test]
fn dangling_and_empty_child_slots() {
    // A start connected to a box that isn't in the library.
    let dangling = doc(&[input("Default", 1, &["gone"])], &[]);
    let found = problems(&dangling);
    assert_eq!(
        found,
        [
            "PROFILE-DANGLING: input 7e570001-0001-7e57-7e57-000000000001 button 1 in mode \
          'Default' uses action gone, which isn't in the library"
        ]
    );
    // A reached box connected to a missing one: named once for the input, and from the box.
    let deeper = doc(
        &[input("Default", 1, &["a"])],
        &[action("a", "condition", &["gone"], "")],
    );
    let found = problems(&deeper);
    assert!(codes(&found).contains(&"PROFILE-DANGLING"));
    assert!(codes(&found).contains(&"PROFILE-CHILD-MISSING"));
    // A connection to no id.
    let empty_slot = doc(
        &[input("Default", 1, &["a"])],
        &[action("a", "condition", &[""], "")],
    );
    let found = problems(&empty_slot);
    assert!(codes(&found).contains(&"PROFILE-DANGLING"));
    assert!(found
        .iter()
        .any(|p| p.ends_with("holds an empty child slot")));
}

/// A start with no connection is a binding with nothing after it: legal, no problem (04 S68 only
/// leaves it out of the file). Fails on the old code: PROFILE-BINDING-EMPTY.
#[test]
fn a_start_with_no_connection_is_no_problem() {
    let p = doc(&[input("Default", 1, &[])], &[]);
    assert!(problems(&p).is_empty());
}

#[test]
fn a_library_box_whose_connection_leads_nowhere() {
    let lib = doc(
        &[input("Default", 1, &["a"])],
        &[
            action("a", "condition", &[], ""),
            action("b", "condition", &["x"], ""),
        ],
    );
    let found = problems(&lib);
    assert!(found
        .iter()
        .any(|p| p.starts_with("PROFILE-CHILD-MISSING: condition b holds action x")));
    // Nothing leads to b: a warning too.
    assert!(codes(&found).contains(&"PROFILE-UNUSED-ACTION"));
}

#[test]
fn library_ids_are_one_each() {
    let twice = doc(
        &[input("Default", 1, &["r1"])],
        &[
            action("r1", "description", &[], ""),
            action("r1", "description", &[], ""),
        ],
    );
    assert_eq!(codes(&problems(&twice)), ["PROFILE-LIBRARY-ID"]);
    let mut blank = good();
    blank.library[0].set_attribute("id", " ");
    assert!(codes(&problems(&blank)).contains(&"PROFILE-LIBRARY-ID"));
}

#[test]
fn unused_boxes_are_a_warning_a_lane_or_an_open_dialog_keeps_them() {
    let loose = doc(
        &[input("Default", 1, &["r1"])],
        &[
            action("r1", "description", &[], ""),
            action("spare", "description", &[], ""),
        ],
    );
    let found = problems(&loose);
    assert_eq!(codes(&found), ["PROFILE-UNUSED-ACTION"]);
    assert!(is_warning(&found[0]));
    assert!(damage(&found).is_empty());
    let held: HashSet<String> = ["spare".to_owned()].into();
    assert!(profile(&loose, &held, &ProfileEnv::default()).is_empty());
    // A box no connection reaches keeps its lane (04 S14): not a problem.
    let lane = doc(
        &[input("Default", 1, &["r1"])],
        &[
            action("r1", "description", &[], ""),
            action(
                "spare",
                "description",
                &[],
                "<lane mode=\"Default\" binding=\"s1\"/>",
            ),
        ],
    );
    assert!(problems(&lane).is_empty());
}

/// 04 S14 (N5): the one "still covered" rule (`FlowGraph::held`): a box only an unheld box leads
/// to is lost at the next save too, so it is named as well; behind a lane box or an open dialog's
/// box it is kept. Fails on the old code: any box a connection led to counted as used, so only
/// the first box of the chain was named.
#[test]
fn a_chain_behind_an_unheld_box_is_unused_too() {
    let chain = |extra: &str| {
        doc(
            &[input("Default", 1, &["r1"])],
            &[
                action("r1", "description", &[], ""),
                action("spare", "description", &["after"], extra),
                action("after", "description", &[], ""),
            ],
        )
    };
    let loose = chain("");
    let found = problems(&loose);
    assert_eq!(
        codes(&found),
        ["PROFILE-UNUSED-ACTION", "PROFILE-UNUSED-ACTION"],
        "{found:?}"
    );
    assert!(found[1].contains("description after"), "{found:?}");
    let held: HashSet<String> = ["spare".to_owned()].into();
    assert!(profile(&loose, &held, &ProfileEnv::default()).is_empty());
    assert!(problems(&chain("<lane mode=\"Default\" binding=\"s1\"/>")).is_empty());
}

#[test]
fn an_input_in_a_mode_the_profile_lacks() {
    let lost = doc(
        &[input("Nowhere", 1, &["r1"])],
        &[action("r1", "description", &[], "")],
    );
    let found = problems(&lost);
    assert_eq!(codes(&found), ["PROFILE-MODE-MISSING"]);
    assert!(found[0].ends_with("the mode doesn't exist"));
}

#[test]
fn the_mode_tree_rules() {
    let mut p = good();
    p.modes = vec![mode("Default", None), mode("Default", None)];
    assert_eq!(codes(&problems(&p)), ["PROFILE-MODE-DUPLICATE"]);
    p.modes = vec![mode("Default", None), mode("  ", None)];
    assert_eq!(codes(&problems(&p)), ["PROFILE-MODE-BLANK"]);
    p.modes = vec![mode("Default", None), mode("Own", Some("Own"))];
    // A mode that is its own parent never reaches the top either.
    assert_eq!(
        codes(&problems(&p)),
        ["PROFILE-MODE-SELF-PARENT", "PROFILE-MODE-LOOP"]
    );
    p.modes = vec![mode("Default", None), mode("Lost", Some("Nobody"))];
    assert_eq!(codes(&problems(&p)), ["PROFILE-MODE-PARENT"]);
    p.modes = vec![
        mode("Default", None),
        mode("A", Some("B")),
        mode("B", Some("A")),
    ];
    assert_eq!(
        codes(&problems(&p)),
        ["PROFILE-MODE-LOOP", "PROFILE-MODE-LOOP"]
    );
    // A good tree is quiet.
    p.modes = vec![
        mode("Default", None),
        mode("A", Some("Default")),
        mode("B", Some("A")),
    ];
    assert!(problems(&p).is_empty());
}

fn logical_action(uid: &str) -> String {
    let uid = if uid.is_empty() {
        String::new()
    } else {
        prop("string", "logical-input-uid", uid)
    };
    action(
        "ld",
        "map-to-logical-device",
        &[],
        &format!(
            "{}{}{uid}",
            prop("int", "logical-input-id", "7"),
            prop("input_type", "logical-input-type", "button")
        ),
    )
}

#[test]
fn logical_device_references() {
    let none = |_: Option<&str>, _: Option<InputType>, _: Option<i64>| false;
    let all = |_: Option<&str>, _: Option<InputType>, _: Option<i64>| true;
    let env = |has: LogicalHas<'static>| ProfileEnv {
        logical_has: Some(has),
        macro_problems: None,
    };
    let none: &'static _ = Box::leak(Box::new(none));
    let all: &'static _ = Box::leak(Box::new(all));
    let p = doc(&[input("Default", 1, &["ld"])], &[logical_action("")]);
    let found = profile(&p, &HashSet::new(), &env(none));
    assert_eq!(
        found,
        [
            "PROFILE-LOGICAL-MISSING: map-to-logical-device ld names Logical Device input \
          button 7, which the Logical Device doesn't have"
        ]
    );
    assert!(profile(&p, &HashSet::new(), &env(all)).is_empty());
    // A Logical Device condition, with and without a saved id.
    let condition = |uid: &str| {
        let uid = if uid.is_empty() {
            String::new()
        } else {
            prop("string", "uid", uid)
        };
        format!(
            "<conditions><condition>{}{}{}{uid}</condition></conditions>",
            prop("condition-type", "condition-type", "logical_device"),
            prop("input_type", "input-type", "axis"),
            prop("int", "input-id", "2")
        )
    };
    for (uid, tail) in [
        ("", ", which doesn't exist"),
        ("abc", " (id abc), which the Logical Device doesn't have"),
    ] {
        let p = doc(
            &[input("Default", 1, &["c1"])],
            &[action("c1", "map-to-keyboard", &[], &condition(uid))],
        );
        let found = profile(&p, &HashSet::new(), &env(none));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with(
            "PROFILE-LOGICAL-MISSING: map-to-keyboard c1 names Logical Device input axis 2"
        ));
        assert!(found[0].ends_with(tail), "{found:?}");
    }
    // Not asked for: nothing is checked.
    assert!(problems(&p).is_empty());
}

#[test]
fn unreadable_macro_steps_are_a_warning() {
    let p = doc(
        &[input("Default", 1, &["m1"])],
        &[action("m1", "macro", &[], "")],
    );
    let say = |_: &Element| {
        vec![
            "Unknown step type 'teleport'. The program kept it as it was, and it does nothing."
                .to_owned(),
        ]
    };
    let say: &'static _ = Box::leak(Box::new(say));
    let env = ProfileEnv {
        logical_has: None,
        macro_problems: Some(say),
    };
    let found = profile(&p, &HashSet::new(), &env);
    assert_eq!(
        found,
        ["PROFILE-MACRO-STEP-UNREADABLE: macro m1: Unknown step type 'teleport'. The program kept it as it was, and it does nothing."]
    );
    assert!(damage(&found).is_empty());
}

#[test]
fn the_failure_names_the_damage_and_skips_warnings() {
    let found = vec![
        "PROFILE-UNUSED-ACTION: x".to_owned(),
        "PROFILE-DANGLING: y".to_owned(),
    ];
    assert_eq!(damage(&found), ["PROFILE-DANGLING: y"]);
    let caught = std::panic::catch_unwind(|| fail_on_damage(&found, "after the test"));
    let text = *caught.unwrap_err().downcast::<String>().unwrap();
    assert!(text.contains("PROFILE-DANGLING: y"), "{text}");
    assert!(text.contains("after the test"));
    fail_on_damage(&found[..1], "warnings only");
}

// --- module files -------------------------------------------------------------

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-core-rules-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn folder(base: &Path, name: &str, module: Option<&str>, id: Option<&str>) {
    let dir = base.join(name);
    fs::create_dir_all(&dir).unwrap();
    if let Some(text) = module {
        fs::write(dir.join(MODULE_FILE), text).unwrap();
    }
    if let Some(id) = id {
        fs::write(
            dir.join(ID_FILE),
            format!("{{\"id\": \"{id}\", \"name\": \"{name}\"}}"),
        )
        .unwrap();
    }
}

fn module_problems(base: &Path, devices: &[(&str, &str)]) -> Vec<String> {
    let devices: Vec<(String, String)> = devices
        .iter()
        .map(|(n, g)| ((*n).to_owned(), (*g).to_owned()))
        .collect();
    modules(base, &devices, &DeviceContext::default())
}

#[test]
fn module_folder_rules() {
    let base = temp("modules");
    folder(
        &base,
        "Good",
        Some("{\"device\": \"Good\"}"),
        Some("11111111-1111-1111-1111-111111111111"),
    );
    assert!(module_problems(&base, &[]).is_empty());
    folder(
        &base,
        "Bad",
        Some("{not json"),
        Some("22222222-2222-2222-2222-222222222222"),
    );
    folder(
        &base,
        "Array",
        Some("[1]"),
        Some("33333333-3333-3333-3333-333333333333"),
    );
    folder(&base, "Nameless", Some("{}"), None);
    folder(
        &base,
        "Copy",
        Some("{}"),
        Some("{11111111-1111-1111-1111-111111111111}"),
    );
    // A folder with no module file is not a module.
    folder(&base, "Empty", None, None);
    let found = module_problems(&base, &[]);
    assert_eq!(
        found,
        [
            "MODULES-DAMAGED: Array/module.json can't be read",
            "MODULES-DAMAGED: Bad/module.json can't be read",
            "MODULES-NO-ID: Nameless has no device.json id",
            "MODULES-DUPLICATE-ID: Copy, Good hold one id (11111111111111111111111111111111)",
        ]
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn two_connected_devices_may_not_share_a_folder() {
    let base = temp("shared");
    folder(
        &base,
        "Stick",
        Some("{}"),
        Some("11111111-1111-1111-1111-111111111111"),
    );
    // Two sticks with the one id: both find the one folder.
    let found = module_problems(
        &base,
        &[
            ("Stick", "{11111111-1111-1111-1111-111111111111}"),
            ("Stick", "{11111111-1111-1111-1111-111111111111}"),
        ],
    );
    assert_eq!(
        found,
        ["MODULES-SHARED-FILE: Stick is used by Stick ({11111111-1111-1111-1111-111111111111}), Stick ({11111111-1111-1111-1111-111111111111})"]
    );
    assert!(module_problems(
        &base,
        &[("Stick", "{11111111-1111-1111-1111-111111111111}")]
    )
    .is_empty());
    let _ = fs::remove_dir_all(&base);
}

// --- after Stop ---------------------------------------------------------------

struct Host;

struct NoTimer;

impl HostTimer for NoTimer {
    fn cancel(&self) {}
}

impl TimerHost for Host {
    fn schedule(&self, _: &str, _: Duration, _: Box<dyn FnOnce() + Send>) -> Box<dyn HostTimer> {
        Box::new(NoTimer)
    }
}

#[test]
fn a_stopped_run_is_quiet() {
    let scope = RunScope::new();
    scope.begin();
    scope.stop();
    let state = Stopped {
        scope: Some(&scope),
        ..Stopped::default()
    };
    assert!(after_stop(&state).is_empty());
    assert!(after_stop(&Stopped::default()).is_empty());
}

#[test]
fn what_a_run_left_behind() {
    let scope = RunScope::new();
    scope.set_host(Arc::new(Host));
    scope.begin();
    let _tempo = scope.timer("tempo", Duration::from_secs(60), AtStop::Cancel, |_| {});
    let _pulse = scope.timer("pulse", Duration::from_secs(60), AtStop::Fire, |_| {});
    let state = Stopped {
        scope: Some(&scope),
        held_keys: vec!["k".to_owned()],
        held_buttons: vec!["Left".to_owned()],
        temporary_modes: vec!["Hold".to_owned()],
        active: true,
        macro_running: true,
        threads: vec![
            format!("{}tempo", threads::PREFIX),
            format!("{}Qt log", threads::PREFIX),
            "tempo".to_owned(),
        ],
        ..Stopped::default()
    };
    let found = after_stop(&state);
    assert_eq!(
        found,
        [
            "RUN-OPEN: a Run is still on or its Stop is not done",
            "RUN-TIMERS-LEFT: can still fire: tempo",
            "RUN-MACRO-RUNNING: the macro manager still runs",
            "RUN-HELD-KEYS: 1 key(s) still held: [\"k\"]",
            "RUN-HELD-BUTTONS: mouse button(s) still held: [\"Left\"]",
            "RUN-PENDING-PULSES: 1 pulse release(s) still waiting",
            "RUN-MODE-TEMPORARY: temporary mode(s) still on: [\"Hold\"]",
            "RUN-ACTIVE: the runtime still counts as running",
            "RUN-THREADS-LEFT: still running: Gremlin-Platforms: tempo",
        ]
    );
    assert!(damage(&found).len() == found.len());
}

// --- the open model: OSC inputs and drafts -------------------------------------

fn osc_text(uid: &str) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>3</input-id>\
         <osc-uid>{uid}</osc-uid><binding id=\"s1\"><behavior>button</behavior>\
         <connect id=\"c1\" to=\"k1\"/></binding></input></inputs>\
         <settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>\
         <action id=\"k1\" type=\"map-to-keyboard\"/></library>\
         <modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        UUID_OSC
    )
}

#[test]
fn a_binding_on_an_osc_input_osc_lacks_is_named_once() {
    use crate::profile_model::{LoadContext, OscLookup};
    let has = |have: bool| LoadContext {
        osc: Some(OscLookup::new(move |uid, _, _| {
            if have {
                (Some((InputType::JoystickButton, 3)), uid.map(str::to_owned))
            } else {
                (None, uid.map(str::to_owned))
            }
        })),
        ..LoadContext::default()
    };
    let env = ProfileEnv::default();
    let model = ProfileModel::load(&osc_text("abc"), None, &has(false)).unwrap();
    assert_eq!(
        profile_model(&model, &env),
        [
            "PROFILE-OSC-MISSING: a binding in mode 'Default' is on OSC input button 3 (id abc), \
          which OSC's file doesn't have"
        ]
    );
    let model = ProfileModel::load(&osc_text("abc"), None, &has(true)).unwrap();
    assert!(profile_model(&model, &env).is_empty());
}
