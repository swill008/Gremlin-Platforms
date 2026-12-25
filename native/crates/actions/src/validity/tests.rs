//! The tests of the action rules (`validity.rs`).

use super::test_common as common;
use super::*;
use gremlin_core::profile_xml::parse_element;
use std::collections::BTreeMap;

fn action(tag: &str, body: &str) -> Element {
    parse_element(&format!(
        "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"{tag}\">{body}</action>"
    ))
    .unwrap()
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn errors(tag: &str, body: &str) -> Vec<String> {
    rules().errors(&action(tag, body))
}

/// Every built-in action type has a rule with the name it shows (the frozen list in `tests/common/mod.rs`: the 27
/// kinds, Reference and Root out and Wait in, 16 S47), and nothing else is registered.
#[test]
fn every_python_action_type_has_its_name() {
    let python: BTreeMap<String, String> = common::ACTION_TAGS
        .iter()
        .map(|(t, n)| ((*t).to_owned(), (*n).to_owned()))
        .collect();
    let rules = rules();
    let ours: BTreeMap<String, String> = rules
        .tags()
        .into_iter()
        .map(|t| (t.to_owned(), rules.name_of(t).unwrap().to_owned()))
        .collect();
    assert_eq!(ours, python);
}

/// 16 S47-S50: the rules and the templates come from the registry's declarations: a declared kind has its name
/// from its declaration, a rule, and a template for every input it accepts (Wait included). Fails on today's code:
/// Wait has no rule or template, Reference and Root are registered though they are no kinds.
#[test]
fn every_declared_kind_has_its_name_a_rule_and_a_template() {
    use gremlin_core::profile_model::CreateEnv;
    let rules = rules();
    let env = CreateEnv {
        vjoy_first: Some((1, Some(1))),
        osc_target: Some(("296f02b125fa584ea2f77f94cd8de38d".into(), "Default".into())),
        ..CreateEnv::default()
    };
    let mut n = 0u64;
    let mut ids = move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    };
    let declared = crate::registry::declarations();
    assert_eq!(rules.tags().len(), declared.len());
    for d in &declared {
        assert_eq!(rules.name_of(d.tag), Some(d.name), "{}: name", d.tag);
        for input in d.inputs {
            let made = rules.create(d.tag, *input, "Default", &env, &mut ids);
            assert!(made.is_some(), "{} has no template for {:?}", d.tag, input);
            assert_eq!(made.unwrap().attribute("type"), Some(d.tag));
        }
    }
    assert!(rules.name_of("reference").is_none() && rules.name_of("root").is_none());
}

/// 16 S23, S16: a new box holds only its own settings (no list of children), a new Chain has one step.
#[test]
fn a_new_box_holds_no_list_and_a_chain_has_one_step() {
    use gremlin_core::event::InputType;
    use gremlin_core::profile_model::CreateEnv;
    let rules = rules();
    let env = CreateEnv::default();
    let mut n = 0u64;
    let mut ids = move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    };
    for (tag, input) in [
        ("axis-delta", InputType::JoystickAxis),
        ("chain", InputType::JoystickButton),
        ("condition", InputType::JoystickButton),
        ("double-tap", InputType::JoystickButton),
        ("hat-buttons", InputType::JoystickHat),
        ("smart-toggle", InputType::JoystickButton),
        ("split-axis", InputType::JoystickAxis),
        ("tempo", InputType::JoystickButton),
    ] {
        let made = rules.create(tag, input, "Default", &env, &mut ids).unwrap();
        let text = gremlin_core::profile_model::actions::et_tostring(&made);
        assert!(
            !text.contains("-actions") && !text.contains("chain-0"),
            "{tag}: {text}"
        );
        assert!(!text.contains("<North"), "{tag}: {text}");
    }
    let chain = rules
        .create(
            "chain",
            InputType::JoystickButton,
            "Default",
            &env,
            &mut ids,
        )
        .unwrap();
    assert_eq!(value(&chain, "steps").as_deref(), Some("1"));
}

#[test]
fn a_finished_action_has_no_errors_and_an_unknown_one_neither() {
    assert!(errors("tempo", "").is_empty());
    assert!(errors("something-new", "").is_empty());
}

/// An unfinished condition (no key, no input, no comparator) makes the Condition
/// unfinished (05 S45, decision 2a); a complete one does not. Fails on the old code:
/// "condition" was registered with the rule that never finds an error.
#[test]
fn a_condition_with_an_unfinished_condition_is_unfinished() {
    let empty_keyboard = format!(
        "<condition>{}</condition>",
        prop("string", "condition-type", "keyboard")
    );
    assert_eq!(
        errors("condition", &empty_keyboard),
        ["Keyboard condition has no key chosen."]
    );
    let key = format!(
        "<input>{}{}</input>",
        prop("int", "scan-code", "30"),
        prop("bool", "is-extended", "False")
    );
    let comparator = format!(
        "<comparator>{}{}</comparator>",
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True")
    );
    let keyboard_no_test = format!(
        "<condition>{}{key}</condition>",
        prop("string", "condition-type", "keyboard")
    );
    assert_eq!(
        errors("condition", &keyboard_no_test),
        ["Keyboard condition has no test set."]
    );
    let complete = format!(
        "<condition>{}{comparator}{key}</condition>",
        prop("string", "condition-type", "keyboard")
    );
    assert!(errors("condition", &complete).is_empty());
    assert!(errors("condition", "").is_empty());
    // 29: a Current Input condition with no test is unfinished too (fails on the old
    // rule, which skipped Current Input).
    let current_no_test = format!(
        "<condition>{}</condition>",
        prop("string", "condition-type", "current_input")
    );
    assert_eq!(
        errors("condition", &current_no_test),
        ["Current Input condition has no test set."]
    );
    let current = format!(
        "<condition>{}{comparator}</condition>",
        prop("string", "condition-type", "current_input")
    );
    assert!(errors("condition", &current).is_empty());
    assert_eq!(
        errors("condition", &format!("{complete}{empty_keyboard}")).len(),
        1
    );
}

/// 16 S44: the mode test is one more condition; an empty mode list is unfinished, one with a mode is not, and the
/// test needs no comparator. Fails on today's code (no mode test: it would be "has no test set").
#[test]
fn a_mode_test_is_unfinished_when_its_list_is_empty() {
    let test = |modes: &str| {
        format!(
            "<condition>{}<modes>{modes}</modes></condition>",
            prop("string", "condition-type", "current_mode")
        )
    };
    assert_eq!(errors("condition", &test("")).len(), 1);
    assert!(errors("condition", &test("<mode>Default</mode>")).is_empty());
    assert!(errors(
        "condition",
        &test("<mode>Default</mode><mode>Combat</mode>")
    )
    .is_empty());
}

/// Play Sound: "Choose a sound file." for a blank file name; a file
/// that doesn't exist is only a warning.
#[test]
fn play_sound_needs_a_file() {
    assert_eq!(
        errors("play-sound", &prop("string", "filename", "  ")),
        ["Choose a sound file."]
    );
    assert!(errors("play-sound", &prop("string", "filename", "C:\\gone.wav")).is_empty());
}

#[test]
fn run_command_load_profile_and_speech_need_their_text() {
    assert_eq!(
        errors("run-command", &prop("string", "executable", " ")),
        ["Choose the program to run."]
    );
    assert_eq!(
        errors("load-profile", &prop("string", "load-profile", "")),
        ["Choose a profile file."]
    );
    // The file name isn't trimmed (only an empty name is blank).
    assert!(errors("load-profile", &prop("string", "load-profile", " ")).is_empty());
    assert_eq!(
        errors("text-to-speech", &prop("string", "text", "\t")),
        ["The text field is empty. Type some text."]
    );
    assert!(errors("text-to-speech", &prop("string", "text", "hello")).is_empty());
}

#[test]
fn map_to_keyboard_needs_a_key() {
    assert_eq!(
        errors("map-to-keyboard", ""),
        ["You haven't chosen any keys yet, so this action does nothing."]
    );
    assert!(errors("map-to-keyboard", "<input></input>").is_empty());
}

/// `send_osc.address_error`: an address sent out is exact, never a pattern.
#[test]
fn send_osc_needs_an_exact_address() {
    assert_eq!(errors("send-osc", ""), ["Enter an address."]);
    assert_eq!(
        errors("send-osc", &prop("string", "address", "fire")),
        ["An OSC address must start with /."]
    );
    assert_eq!(
        errors("send-osc", &prop("string", "address", "/a/*")),
        ["An OSC address you send to can't contain pattern characters (* ? [ ] { })."]
    );
    assert!(errors("send-osc", &prop("string", "address", " /fire ")).is_empty());
}

fn axes(first: bool, second: bool) -> String {
    let mut body = String::new();
    for (prefix, set) in [("axis1", first), ("axis2", second)] {
        if set {
            body += &prop(
                "uuid",
                &format!("{prefix}-guid"),
                "7e570001-0001-7e57-7e57-000000000001",
            );
            body += &prop("int", &format!("{prefix}-axis"), "1");
        } else {
            body += &prop("uuid", &format!("{prefix}-guid"), "");
        }
    }
    body
}

#[test]
fn merge_axis_needs_both_axes() {
    assert_eq!(
        errors("merge-axis", &axes(true, false)),
        ["Choose both axes."]
    );
    assert!(errors("merge-axis", &axes(true, true)).is_empty());
}

#[test]
fn dual_axis_deadzone_needs_both_axes_and_apart_limits() {
    let limits = |inner: &str, outer: &str| {
        prop("float", "inner-deadzone", inner) + &prop("float", "outer-deadzone", outer)
    };
    assert!(errors(
        "dual-axis-deadzone",
        &(axes(true, true) + &limits("0.1", "0.9"))
    )
    .is_empty());
    assert_eq!(
        errors(
            "dual-axis-deadzone",
            &(axes(false, true) + &limits("0.5", "0.505"))
        ),
        [
            "Choose both axes.",
            "The outer and inner deadzones are too close together. Move them further apart."
        ]
    );
    // Limits left out are the defaults, 0.0 and 1.0.
    assert!(errors("dual-axis-deadzone", &axes(true, true)).is_empty());
}

/// The unfinished text: "<name>: <first error>".
#[test]
fn the_unfinished_text_names_the_action_type() {
    let rules = rules();
    let play = action("play-sound", "");
    assert_eq!(
        rules.unfinished_text(&play).as_deref(),
        Some("Play Sound: Choose a sound file.")
    );
    assert_eq!(rules.unfinished_text(&action("chain", "")), None);
}

/// The real rules on the shared scenario (04 S11, to-do 271): every box the file holds is
/// written, the unfinished ones as they are, and the text reads back the same. Fails on the old
/// code: the text left the unfinished boxes out.
#[test]
fn the_real_rules_keep_every_unfinished_box_in_the_text() {
    use gremlin_core::profile_model::{LoadContext, ProfileModel};
    use std::sync::Arc;
    let input = include_str!("../../../core/src/profile_model/testdata/ops_in.xml");
    let ctx = LoadContext {
        rules: Some(Arc::new(rules())),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(input, None, &ctx).unwrap();
    let rules = rules();
    let text = model.xml_text();
    let unfinished: Vec<&str> = model
        .library()
        .iter()
        .filter(|a| !rules.is_valid(a))
        .filter_map(|a| a.attribute("id"))
        .collect();
    assert!(unfinished.len() >= 3, "{unfinished:?}");
    for id in model.library().iter().filter_map(|a| a.attribute("id")) {
        assert!(text.contains(id), "box {id} is written: {text}");
    }
    assert_eq!(model.unfinished_boxes().len(), unfinished.len());
    let again = ProfileModel::load(&text, None, &ctx).unwrap();
    assert_eq!(again.xml_text(), text);
}

// ---- the builders leave unfinished actions out (05 Q3) ----

/// Whether the builder made a run object for each box (`(id, tag, body)`), each reached by its own control: a box
/// the builder leaves out is in the wiring's left-out list as unfinished.
fn built(actions: &[(&str, &str, String)]) -> Vec<(String, bool)> {
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::{ActionFactory, LeftOutWhy, Wiring};
    let mut inputs = String::new();
    let mut library = String::new();
    for (n, (id, tag, body)) in actions.iter().enumerate() {
        let kind = if *tag == "merge-axis" {
            "axis"
        } else {
            "button"
        };
        inputs += &format!(
            "<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>{kind}</input-type><mode>Default</mode><input-id>{}</input-id><binding id=\"s{n}\"><behavior>{kind}</behavior><connect id=\"c{n}\" to=\"{id}\"/></binding></input>",
            n + 1
        );
        library += &format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>");
    }
    let xml = format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><library>{library}</library><modes><mode>Default</mode></modes></profile>"
    );
    let mut factory = ActionFactory::new();
    crate::register_all(&mut factory);
    let wiring = Wiring::build(&read(&xml).unwrap(), &factory).unwrap();
    actions
        .iter()
        .map(|(id, _, _)| {
            let left_out = wiring.left_out().iter().any(|l| {
                matches!(l.why, LeftOutWhy::Unfinished) && l.boxes.iter().any(|b| b == id)
            });
            ((*id).to_owned(), !left_out)
        })
        .collect()
}

#[test]
fn the_builders_leave_unfinished_actions_out() {
    let guid = "33333333-3333-4333-8333-333333333333";
    let merge = |first: &str| {
        prop("string", "label", "m")
            + &prop("uuid", "axis1-guid", first)
            + &prop("int", "axis1-axis", "1")
            + &prop("uuid", "axis2-guid", guid)
            + &prop("int", "axis2-axis", "2")
            + &prop("string", "operation", "bidirectional")
            + &prop("activation-mode", "activation-mode", "both")
    };
    let tts = |text: &str| {
        prop("string", "text", text)
            + &prop("string", "queue-mode", "queue-front")
            + &prop("float", "playback-rate", "0.0")
            + &prop("float", "playback-volume", "1.0")
            + &prop("float", "playback-pitch", "0.0")
            + &prop("activation-mode", "activation-mode", "both")
    };
    let act = prop("activation-mode", "activation-mode", "both");
    let got = built(&[
        ("kb0", "map-to-keyboard", act.clone()),
        ("ma0", "merge-axis", merge("")),
        ("ma1", "merge-axis", merge(guid)),
        (
            "ps0",
            "play-sound",
            prop("string", "filename", " ") + &prop("int", "volume", "50") + &act,
        ),
        (
            "ps1",
            "play-sound",
            prop("string", "filename", "a.wav") + &prop("int", "volume", "50") + &act,
        ),
        (
            "rc0",
            "run-command",
            prop("string", "executable", "") + &prop("string", "arguments", "") + &act,
        ),
        (
            "rc1",
            "run-command",
            prop("string", "executable", "x.exe") + &prop("string", "arguments", "") + &act,
        ),
        ("so0", "send-osc", prop("string", "address", "nope") + &act),
        ("so1", "send-osc", prop("string", "address", "/fire") + &act),
        ("tt0", "text-to-speech", tts(" ")),
        ("tt1", "text-to-speech", tts("hi")),
    ]);
    let want: Vec<(String, bool)> = [
        ("kb0", false),
        ("ma0", false),
        ("ma1", true),
        ("ps0", false),
        ("ps1", true),
        ("rc0", false),
        ("rc1", true),
        ("so0", false),
        ("so1", true),
        ("tt0", false),
        ("tt1", true),
    ]
    .iter()
    .map(|(id, ok)| ((*id).to_owned(), *ok))
    .collect();
    assert_eq!(got, want);
}

/// Every type's defaults, per input type, with the ids drawn in the same order (`create_all.txt`: the old program's
/// defaults, the lists of children out and the Chain's `steps` in, 16 S23; Wait's template is WAIT's and is checked by
/// `every_declared_kind_has_its_name_a_rule_and_a_template`). Merge Axis and Dual Axis Deadzone are not writable
/// before they are set up (`NONE unwritable`); theirs are checked for what their constructor sets.
#[test]
fn new_actions_follow_python() {
    use gremlin_core::event::InputType;
    use gremlin_core::profile_model::CreateEnv;
    let env = CreateEnv {
        osc_target: Some(("296f02b125fa584ea2f77f94cd8de38d".into(), "Default".into())),
        ..CreateEnv::default()
    };
    let rules = rules();
    let mut n = 0u64;
    let mut ids = move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    };
    let text = include_str!("../../../core/src/profile_model/testdata/create_all.txt");
    let mut checked = 0;
    for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
        let (head, body) = block.split_once('\n').unwrap();
        let mut words = head.split(' ');
        let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
        let behavior = InputType::from_name(kind).unwrap();
        let made = rules.create(tag, behavior, "Default", &env, &mut ids);
        if body.starts_with("NONE can't create") {
            assert!(made.is_none(), "{tag}");
            continue;
        }
        let made = made.unwrap_or_else(|| panic!("{tag} {kind} can be created"));
        assert_eq!(
            made.attribute("id"),
            words.next(),
            "{tag} {kind}: the ids drawn"
        );
        if body.starts_with("NONE unwritable") {
            assert_eq!(made.attribute("type"), Some(tag));
            // Not set up yet: unfinished.
            assert!(!rules.is_valid(&made), "{tag}");
            continue;
        }
        assert_eq!(
            gremlin_core::profile_model::actions::et_tostring(&made),
            body,
            "{tag} {kind}"
        );
        checked += 1;
    }
    assert!(checked >= 30, "{checked}");
    // Map to vJoy starts on the first output device (a fake one in the old run).
    let env = CreateEnv {
        vjoy_first: Some((2, Some(3))),
        ..env
    };
    let text = include_str!("../../../core/src/profile_model/testdata/create_vjoy.txt");
    for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
        let (head, body) = block.split_once('\n').unwrap();
        let mut words = head.split(' ');
        let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
        let made = rules
            .create(
                tag,
                InputType::from_name(kind).unwrap(),
                "Default",
                &env,
                &mut ids,
            )
            .unwrap();
        assert_eq!(made.attribute("id"), words.next());
        assert_eq!(
            gremlin_core::profile_model::actions::et_tostring(&made),
            body,
            "{kind}"
        );
    }
}

/// Checks every block of a create file against what the rules make.
fn compare_created(text: &str, env_for: impl Fn(&str) -> gremlin_core::profile_model::CreateEnv) {
    use gremlin_core::event::InputType;
    let rules = rules();
    let mut n = 0u64;
    let mut ids = move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    };
    for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
        let (head, body) = block.split_once('\n').unwrap();
        let mut words = head.split(' ');
        let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
        let made = rules
            .create(
                tag,
                InputType::from_name(kind).unwrap(),
                "Default",
                &env_for(kind),
                &mut ids,
            )
            .unwrap();
        assert_eq!(made.attribute("id"), words.next(), "{tag} {kind}: ids");
        assert_eq!(
            gremlin_core::profile_model::actions::et_tostring(&made),
            body,
            "{tag} {kind}"
        );
    }
}

/// Map to Logical Device when the Logical Device already has its first control: the
/// action takes it and draws only its own id (the old run after the controls exist).
#[test]
fn new_logical_device_action_takes_the_existing_control() {
    use gremlin_core::profile_model::CreateEnv;
    // The first control of each type is number 1; its uid is the one the first
    // `create_all.txt` run made (drawn 17, 19 and 21).
    let text = include_str!("../../../core/src/profile_model/testdata/create_logical_existing.txt");
    compare_created(text, |kind| CreateEnv {
        logical_first: Some((
            1,
            match kind {
                "axis" => "00000000000040008000000000000017",
                "button" => "00000000000040008000000000000019",
                _ => "00000000000040008000000000000021",
            }
            .to_owned(),
        )),
        ..CreateEnv::default()
    });
}

/// Send OSC with no OSC target: the reply target with an empty name.
#[test]
fn new_send_osc_without_a_target_uses_reply() {
    let text = include_str!("../../../core/src/profile_model/testdata/create_osc_no_target.txt");
    compare_created(text, |_| gremlin_core::profile_model::CreateEnv::default());
}

/// `add_box` through the model: the new box is in the library with its lane and no connection; a kind that can't be
/// made here is refused with a sentence; Merge Axis is its own box every time (16 S16: no reuse). Fails on today's
/// code (`create_action` reuses a Merge Axis an input uses).
#[test]
fn the_model_adds_boxes_and_never_reuses() {
    use gremlin_core::event::InputType;
    use gremlin_core::flow::Lane;
    use gremlin_core::profile_model::{CreateEnv, LoadContext, ProfileModel};
    use std::sync::Arc;
    let ctx = LoadContext {
        rules: Some(Arc::new(rules())),
        ..LoadContext::default()
    };
    let mut model = ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings>\
         <modes><mode>Default</mode></modes></profile>",
        None,
        &ctx,
    )
    .unwrap();
    let env = CreateEnv::default();
    let lane = || Lane {
        mode: "Default".to_owned(),
        binding: None,
    };
    let play = model
        .add_box("play-sound", InputType::JoystickButton, lane(), None, &env)
        .unwrap();
    assert_eq!(
        model.action(&play).unwrap().attribute("type"),
        Some("play-sound")
    );
    // No vJoy output: refused with today's sentence; an unknown kind is refused too.
    let refused = model
        .add_box("map-to-vjoy", InputType::JoystickButton, lane(), None, &env)
        .unwrap_err();
    assert_eq!(refused.0, "No vJoy device is set up as an output.");
    assert!(model
        .add_box("gizmo", InputType::JoystickButton, lane(), None, &env)
        .is_err());
    // Merge Axis: every one is a new box, also while another is in the library.
    let merge = model
        .add_box("merge-axis", InputType::JoystickAxis, lane(), None, &env)
        .unwrap();
    let again = model
        .add_box("merge-axis", InputType::JoystickAxis, lane(), None, &env)
        .unwrap();
    assert_ne!(again, merge);
    // A new Change Mode starts on the profile's first mode.
    let change = model
        .add_box("change-mode", InputType::JoystickButton, lane(), None, &env)
        .unwrap();
    assert!(
        gremlin_core::profile_model::actions::et_tostring(model.action(&change).unwrap())
            .contains("<value>Default</value>")
    );
}

/// 05 (Options > Action defaults): a new Axis Delta, Double Tap, Tempo and Smart Toggle start
/// from the saved defaults ("action", <tag>), not from
/// fixed numbers. The old templates ignored them.
#[test]
fn new_timed_actions_start_from_the_options_defaults() {
    use gremlin_core::event::InputType;
    use gremlin_core::profile_model::{ActionDefaults, CreateEnv};
    let env = CreateEnv {
        defaults: ActionDefaults {
            axis_delta_threshold: Some(0.25),
            double_tap_duration: Some(0.75),
            tempo_duration: Some(1.5),
            smart_toggle_duration: Some(2.0),
        },
        ..CreateEnv::default()
    };
    let rules = rules();
    let mut n = 0u64;
    let mut ids = move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    };
    let mut shown = |tag: &str, kind: InputType, name: &str| {
        let made = rules
            .create(tag, kind, "Default", &env, &mut ids)
            .unwrap_or_else(|| panic!("{tag} can be created"));
        value(&made, name).unwrap_or_default()
    };
    assert_eq!(
        shown("axis-delta", InputType::JoystickAxis, "threshold"),
        "0.25"
    );
    assert_eq!(
        shown("double-tap", InputType::JoystickButton, "threshold"),
        "0.75"
    );
    assert_eq!(
        shown("tempo", InputType::JoystickButton, "threshold"),
        "1.5"
    );
    assert_eq!(
        shown("smart-toggle", InputType::JoystickButton, "delay"),
        "2.0"
    );
}
