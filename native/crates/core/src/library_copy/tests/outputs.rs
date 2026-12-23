// SPDX-License-Identifier: GPL-3.0-only

//! Change vJoy Output, and what it moves in the profiles (10 S30-S33).

use super::*;

const CO1_JSON: &str = include_str!("../testdata/co1.json");
const CO1_PROFILE: &[u8] = include_bytes!("../testdata/co1_profile.xml");
const CO2_JSON: &str = include_str!("../testdata/co2.json");
const CO2_IN: &[u8] = include_bytes!("../testdata/co2_in.xml");
const CO2_PROFILE: &[u8] = include_bytes!("../testdata/co2_profile.xml");

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// First differing line, for a readable failure.
fn same_text(name: &str, got: &[u8], want: &[u8]) {
    if got == want {
        return;
    }
    let (got, want) = (String::from_utf8_lossy(got), String::from_utf8_lossy(want));
    let at = got
        .lines()
        .zip(want.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
    panic!(
        "{name}: line {} differs\n got: {:?}\nwant: {:?}",
        at + 1,
        got.lines().nth(at),
        want.lines().nth(at)
    );
}

#[test]
fn change_output_writes_the_same_profile_as_python() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib);
    rig.sticks.unclaimed = Some((2, 4));
    let path = write(&dir, "co1.xml", CO1_IN);
    let want: Value = serde_json::from_str(CO1_JSON).unwrap();
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(plan.ok);
    assert_eq!(plan.warnings, strings(&want["plan"]["warnings"]));
    let rows: Vec<(i64, usize, i64, bool, String)> = plan
        .rows
        .iter()
        .map(|r| (r.vjoy, r.inputs, r.to, r.changes, r.text.clone()))
        .collect();
    let want_rows: Vec<(i64, usize, i64, bool, String)> = want["plan"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["vjoy"].as_i64().unwrap(),
                r["inputs"].as_u64().unwrap() as usize,
                r["to"].as_i64().unwrap(),
                r["changes"].as_bool().unwrap(),
                r["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(rows, want_rows);
    assert!(plan.others.is_empty());
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(result.ok, "{}", result.error);
    same_text("co1", &fs::read(&path).unwrap(), CO1_PROFILE);
    assert_eq!(result.notes, strings(&want["result"]["notes"]));
    assert_eq!(result.warnings, strings(&want["result"]["warnings"]));
    assert_eq!(result.changed, vec![path.clone()]);
    let calls = rig.build.calls();
    assert_eq!(calls.len(), 1);
    let want_call = want["calls"][0].as_array().unwrap();
    assert_eq!(calls[0].name, want_call[0].as_str().unwrap());
    assert_eq!(calls[0].guid, want_call[1].as_str().unwrap());
    assert_eq!(calls[0].trigger, want_call[2].as_str().unwrap());
    assert_eq!(calls[0].reason, want_call[3].as_str().unwrap());
    assert_eq!(calls[0].profiles, vec![path]);
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "output");
    assert_eq!(last["label"], want["last"][0][2]);
    assert_eq!(last["autosaves"].as_array().unwrap().len(), 1);
}

/// 02 S151: the other stick on the target vJoy is named by the one rule (the program's
/// name for it before the name the profile stored), not by the profile's text alone.
#[test]
fn change_output_names_the_other_stick_by_the_one_rule() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib);
    rig.sticks
        .names
        .push((OTHER_ID.to_owned(), "My Other".to_owned()));
    let path = write(&dir, "co2.xml", CO2_IN);
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        true,
        std::slice::from_ref(&path),
    );
    assert_eq!(plan.others.len(), 1);
    assert_eq!(plan.others[0].name, "My Other");
}

#[test]
fn change_output_with_the_swap_moves_the_other_stick_back() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let path = write(&dir, "co2.xml", CO2_IN);
    let want: Value = serde_json::from_str(CO2_JSON).unwrap();
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        true,
        std::slice::from_ref(&path),
    );
    assert_eq!(plan.others.len(), 1);
    let other = &plan.others[0];
    assert_eq!(
        (
            other.guid.as_str(),
            other.name.as_str(),
            other.vjoy,
            other.to,
            other.inputs
        ),
        (OTHER_ID, "Other Stick", 2, 1, 3)
    );
    assert_eq!(plan.rows[0].inputs, 6);
    assert_eq!(plan.warnings, strings(&want["plan"]["warnings"]));
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        true,
        std::slice::from_ref(&path),
    );
    assert!(result.ok, "{}", result.error);
    same_text("co2", &fs::read(&path).unwrap(), CO2_PROFILE);
    assert_eq!(result.notes, strings(&want["result"]["notes"]));
    let calls = rig.build.calls();
    assert_eq!(
        calls
            .iter()
            .map(|c| (c.name.as_str(), c.guid.as_str(), c.trigger.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("Left stick", LEFT_ID, "output"),
            ("Other Stick", OTHER_ID, "output")
        ]
    );
    assert_eq!(calls[1].reason, want["calls"][1][3].as_str().unwrap());
    assert_eq!(result.autosaves.len(), 2);
}

#[test]
fn change_output_without_the_swap_leaves_the_other_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let path = write(&dir, "co2.xml", CO2_IN);
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(result.ok);
    assert_eq!(rig.build.calls().len(), 1);
    let sends = |bytes: &[u8]| -> Vec<i64> {
        let text = String::from_utf8_lossy(bytes);
        let model = ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap();
        vjoy_actions(&model, OTHER_ID)
            .iter()
            .map(|u| u.vjoy)
            .collect()
    };
    // The other stick's actions send where they did.
    assert_eq!(sends(&fs::read(&path).unwrap()), sends(CO2_IN));
}

#[test]
fn change_output_refusals() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib);
    let path = write(&dir, "co1.xml", XML.as_bytes());
    let c = rig.copier();
    let r = c.change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[]),
        false,
        std::slice::from_ref(&path),
    );
    assert_eq!(
        (r.ok, r.error.as_str()),
        (false, "Choose a vJoy to change to.")
    );
    let r = c.change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 1), (0, 2), (3, -1)]),
        false,
        std::slice::from_ref(&path),
    );
    assert_eq!(r.error, "Choose a vJoy to change to.");
    let r = c.change_output("Left stick", LEFT_ID, &moves(&[(1, 2)]), false, &[]);
    assert_eq!(r.error, "Select at least one profile.");
    let r = c.change_output(
        "Left stick",
        "not an id",
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert_eq!(r.error, "Left stick has no device id.");
    let before = fs::read(&path).unwrap();
    // An autosave that fails refuses; the profile is as it was.
    lock(&rig.build.fail).push("Left stick".to_owned());
    let r = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "The autosave of Left stick couldn't be kept (disk full), so nothing was changed."
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(lib.last_change().is_none());
    // A device that isn't a stick.
    rig.sticks.copyable_no.push(LEFT_ID.to_owned());
    let r = rig
        .copier()
        .change_output("Keyboard", LEFT_ID, &moves(&[(1, 2)]), false, &[path]);
    assert_eq!(
        r.error,
        "Keyboard is an internal input, so Change vJoy Output isn't available for it."
    );
}

#[test]
fn plan_output_names_a_profile_it_cant_read_and_a_user_script() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let script = dir.path("mine.py");
    lock(&rig.sticks.scripts).insert(script.clone(), "x = VJoy [ 1 ].button(2)\n".to_owned());
    let scripts = format!(
        "<scripts><script><property type=\"path\"><name>path</name><value>{script}</value></property><property type=\"string\"><name>name</name><value>Instance 1</value></property></script></scripts>"
    );
    assert!(XML.contains("<scripts/>"));
    let text = XML.replace("<scripts/>", &scripts);
    let path = write(&dir, "s.xml", text.as_bytes());
    let missing = dir.path("missing.xml");
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        &[path, missing],
    );
    assert!(plan.ok);
    assert!(
        plan.warnings
            .iter()
            .any(|w| *w == "missing.xml: the file isn't there. It will be left as it is."),
        "{:?}",
        plan.warnings
    );
    assert!(
        plan.warnings.iter().any(|w| w
            == "The user script mine.py (Instance 1) names vJoy 1, and the program doesn't change scripts. Check it yourself."),
        "{:?}",
        plan.warnings
    );
}

#[test]
fn script_vjoy_numbers_match_the_python_pattern() {
    assert_eq!(
        script_vjoy_numbers("a = vjoy[1]; b = VJoy [ 12 ] . x; c = vjoy[x]"),
        vec![1, 12]
    );
    assert!(script_vjoy_numbers("vjoy[").is_empty());
}

/// The macro action of Button 4 in the test profiles, as text.
fn macro_block(text: &str) -> (usize, usize) {
    let start = text
        .find("<action id=\"461a20a6-dcbb-4edd-aeb5-928c308e525f\" type=\"macro\">")
        .unwrap();
    let end = start + text[start..].find("</action>").unwrap() + "</action>".len();
    (start, end)
}

/// CO1_IN where Button 4's only use of vJoy 1 is a vJoy Condition (button 3).
fn condition_only_profile() -> String {
    let text = String::from_utf8(CO1_IN.to_vec()).unwrap();
    let (start, end) = macro_block(&text);
    let condition = concat!(
        "<action id=\"461a20a6-dcbb-4edd-aeb5-928c308e525f\" type=\"condition\">",
        "<property type=\"string\"><name>logical-operator</name><value>all</value></property>",
        "<condition>",
        "<property type=\"string\"><name>condition-type</name><value>vjoy</value></property>",
        "<comparator>",
        "<property type=\"string\"><name>comparator-type</name><value>pressed</value></property>",
        "<property type=\"bool\"><name>is-pressed</name><value>True</value></property>",
        "<property type=\"string\"><name>test</name><value>pressed</value></property>",
        "</comparator>",
        "<property type=\"int\"><name>vjoy-id</name><value>1</value></property>",
        "<property type=\"input_type\"><name>input-type</name><value>button</value></property>",
        "<property type=\"int\"><name>input-id</name><value>3</value></property>",
        "</condition>",
        "<property type=\"string\"><name>action-label</name><value>Condition</value></property>",
        "<property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>",
        "</action>"
    );
    format!("{}{condition}{}", &text[..start], &text[end..])
}

/// What the stick's inputs use of each vJoy: (vjoy, sends).
fn vjoy_uses(model: &ProfileModel, uid: &str) -> Vec<(i64, bool)> {
    let mut uses: Vec<(i64, bool)> = vjoy_actions(model, uid)
        .iter()
        .map(|u| (u.vjoy, u.sends))
        .collect();
    uses.sort_unstable();
    uses.dedup();
    uses
}

/// Old code: Button 4's macro stayed on vJoy 1, was not counted ("8 inputs") and was only
/// warned about. Now its steps move and it is counted.
#[test]
fn change_output_moves_the_macro_steps_and_counts_the_input() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let path = write(&dir, "m1.xml", CO1_IN);
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert_eq!(plan.rows[0].inputs, 9);
    assert!(
        !plan.warnings.iter().any(|w| w.starts_with("The macro on")),
        "{:?}",
        plan.warnings
    );
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(result.ok, "{}", result.error);
    assert_eq!(result.notes, vec!["m1: 9 inputs of Left stick changed."]);
    let after = vjoy_uses(&model_of(&path), LEFT_ID);
    assert!(after.iter().all(|(v, _)| *v == 2), "{after:?}");
}

/// Old code: an input whose only use of the vJoy was a Condition was never found.
#[test]
fn change_output_moves_a_vjoy_condition_and_counts_its_input() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib);
    // A Condition reads the control, so it needs no claim.
    rig.sticks.unclaimed = Some((2, 3));
    let path = write(&dir, "c1.xml", condition_only_profile().as_bytes());
    assert!(vjoy_uses(&model_of(&path), LEFT_ID).contains(&(1, false)));
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert_eq!(plan.rows[0].inputs, 9);
    assert!(
        !plan.warnings.iter().any(|w| w.contains("Button 3")),
        "{:?}",
        plan.warnings
    );
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    assert!(result.ok, "{}", result.error);
    assert_eq!(result.notes, vec!["c1: 9 inputs of Left stick changed."]);
    let after = vjoy_uses(&model_of(&path), LEFT_ID);
    assert!(after.contains(&(2, false)), "{after:?}");
    assert!(after.iter().all(|(v, _)| *v == 2), "{after:?}");
}

/// Old code: what a Macro step sends was never checked against the output module's claim.
#[test]
fn plan_output_warns_when_a_macro_step_sends_to_an_unclaimed_control() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = Rig::new(&lib);
    rig.sticks.unclaimed = Some((2, 16));
    let path = write(&dir, "m2.xml", CO1_IN);
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        false,
        std::slice::from_ref(&path),
    );
    let want = "Button 4 (Default) would send to vJoy 2 Button 16, which vJoy 2's output module doesn't claim, so it would send nothing.";
    assert!(
        plan.warnings.iter().any(|w| w == want),
        "{:?}",
        plan.warnings
    );
}

/// Old code: with the swap, the other stick's macro was only warned about and not counted
/// ("3 inputs"); now it is counted and moved back.
#[test]
fn change_output_swap_moves_the_other_sticks_macro_back() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let text = String::from_utf8(CO2_IN.to_vec()).unwrap();
    let (start, end) = macro_block(&text);
    let to_two = replace_after(
        &text[start..end],
        "<name>vjoy-id</name>",
        "<value>1</value>",
        "<value>2</value>",
    );
    // Button 4 of the left stick becomes a macro-only input of the other stick on vJoy 2.
    let text = format!("{}{to_two}{}", &text[..start], &text[end..]);
    let at = text.find("<input-id>4</input-id>").unwrap();
    let from = text[..at].rfind(LEFT_ID).unwrap();
    let text = format!(
        "{}{OTHER_ID}{}",
        &text[..from],
        &text[from + LEFT_ID.len()..]
    );
    let path = write(&dir, "m3.xml", text.as_bytes());
    let plan = rig.copier().plan_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        true,
        std::slice::from_ref(&path),
    );
    assert_eq!(plan.others.len(), 1);
    assert_eq!(plan.others[0].inputs, 4);
    assert!(
        !plan.warnings.iter().any(|w| w.starts_with("The macro on")),
        "{:?}",
        plan.warnings
    );
    let result = rig.copier().change_output(
        "Left stick",
        LEFT_ID,
        &moves(&[(1, 2)]),
        true,
        std::slice::from_ref(&path),
    );
    assert!(result.ok, "{}", result.error);
    let other = vjoy_uses(&model_of(&path), OTHER_ID);
    assert!(other.iter().all(|(v, _)| *v == 1), "{other:?}");
}

/// In every `<name>{name}</name>` property of the block, `from` becomes `to`.
fn replace_after(block: &str, name: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = block;
    while let Some(at) = rest.find(name) {
        let after = at + name.len();
        let Some(v) = rest[after..].find(from) else {
            break;
        };
        out.push_str(&rest[..after + v]);
        out.push_str(to);
        rest = &rest[after + v + from.len()..];
    }
    out.push_str(rest);
    out
}
