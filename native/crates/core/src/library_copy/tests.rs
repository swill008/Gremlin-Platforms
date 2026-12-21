use super::support::*;
use super::*;
use crate::sync::lock;

const CO1_JSON: &str = include_str!("testdata/co1.json");
const CO1_IN: &[u8] = include_bytes!("testdata/co1_in.xml");
const CO1_PROFILE: &[u8] = include_bytes!("testdata/co1_profile.xml");
const CO2_JSON: &str = include_str!("testdata/co2.json");
const CO2_IN: &[u8] = include_bytes!("testdata/co2_in.xml");
const CO2_PROFILE: &[u8] = include_bytes!("testdata/co2_profile.xml");

const A: &str = "{AAAAAAAA-1111-2222-3333-444455556666}";
const B: &str = "{BBBBBBBB-1111-2222-3333-444455556666}";

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn write(dir: &Dir, name: &str, bytes: &[u8]) -> String {
    let p = dir.path(name);
    fs::write(&p, bytes).unwrap();
    p
}

struct Rig<'a> {
    lib: &'a Library,
    profiles: DiskProfiles,
    packs: FakePacks,
    build: FakeBuild<'a>,
    sticks: FakeSticks,
}

impl<'a> Rig<'a> {
    fn new(lib: &'a Library) -> Rig<'a> {
        Rig {
            lib,
            profiles: DiskProfiles::default(),
            packs: FakePacks::new(),
            build: FakeBuild::new(lib),
            sticks: FakeSticks::new(),
        }
    }
    /// A Copier over other profiles than the files (a port that records its batches).
    fn copier_over<'b>(&'b self, profiles: &'b dyn ProfilePort) -> Copier<'b> {
        Copier {
            lib: self.lib,
            profiles,
            packs: &self.packs,
            build: &self.build,
            sticks: &self.sticks,
        }
    }
    fn copier(&self) -> Copier<'_> {
        Copier {
            lib: self.lib,
            profiles: &self.profiles,
            packs: &self.packs,
            build: &self.build,
            sticks: &self.sticks,
        }
    }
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

fn moves(pairs: &[(i64, i64)]) -> BTreeMap<i64, i64> {
    pairs.iter().copied().collect()
}

fn parts(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn setup_of(lib: &Library, key: &str) -> SetupRow {
    lib.devices()
        .into_iter()
        .flat_map(|d| d.setups)
        .find(|s| s.key == key)
        .unwrap()
}

// ---- Change vJoy Output: the profile bytes are Python's ----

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
    assert_eq!(r.error, "Tick at least one profile.");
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

// ---- Copy and Restore ----

fn copy_rig(lib: &Library) -> (Rig<'_>, String) {
    let mut rig = Rig::new(lib);
    rig.sticks.plugged.push(B.to_owned());
    rig.sticks.known.push(("Stick B".to_owned(), B.to_owned()));
    let key = keep(
        lib,
        "Stick A",
        A,
        "DCS F-16",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[],
    );
    (rig, key)
}

#[test]
fn copy_puts_the_setup_on_the_stick_and_records_it() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, key) = copy_rig(&lib);
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    let calls = rig.build.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (
            calls[0].name.as_str(),
            calls[0].trigger.as_str(),
            calls[0].reason.as_str()
        ),
        ("Stick B", "copy", "Autosave: before Copy from Stick A")
    );
    assert_eq!(calls[0].profiles, vec![profile.clone()]);
    // The module file once (no profile), then the wires into the profile.
    let applied = rig.packs.applied();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[0].items, vec!["in.checks", "in.names", "in.groups"]);
    assert!(!applied[0].profile);
    assert_eq!(applied[1].items, vec!["wire:Default"]);
    assert!(applied[1].profile);
    assert_eq!(applied[1].target_guid, B);
    assert_eq!(
        r.notes,
        vec!["Imported.", "Two lines.", "Bindings copied into 1 profile."]
    );
    assert_eq!(r.changed, vec![profile]);
    let setup = setup_of(&lib, &key);
    assert_eq!(setup.history.last().unwrap()["text"], "Copied to Stick B");
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "copy");
    assert_eq!(last["label"], "Copy DCS F-16 to Stick B");
}

#[test]
fn copy_refusals() {
    let dir = Dir::new();
    let lib = library(&dir, &["{BUILT-IN}"]);
    let (mut rig, key) = copy_rig(&lib);
    let p = parts(&["setup"]);
    let r = rig
        .copier()
        .copy("nope", "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(r.error, "This configuration isn't in the Device Library.");
    let r = rig
        .copier()
        .copy(&key, "  ", B, &p, &[], &[], &Choices::default());
    assert_eq!(r.error, "Choose the stick to copy to.");
    let r = rig.copier().copy(
        &key,
        "Stick B",
        "{BUILT-IN}",
        &p,
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "Stick B is an internal input, so Copy isn't available for it."
    );
    let r = rig.copier().copy(
        &key,
        "Stick C",
        "{CCCCCCCC-1111-2222-3333-444455556666}",
        &p,
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "Stick C isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
    );
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["nonsense"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(r.error, "Tick at least one part to copy.");
    // Only bindings and no profile: nothing of what was ticked.
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &[],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "The configuration has none of the parts you ticked."
    );
    // The autosave fails: nothing is changed.
    lock(&rig.build.fail).push("Stick B".to_owned());
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(
        r.error,
        "The autosave of Stick B couldn't be kept (disk full), so nothing was changed."
    );
    assert!(rig.packs.applied().is_empty());
    assert!(lib.last_change().is_none());
    // The pack breaks: its error comes back with the autosave kept.
    lock(&rig.build.fail).clear();
    *lock(&rig.packs.fail_apply) = true;
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert!(!r.ok);
    assert_eq!((r.error.as_str(), r.autosaves.len()), ("the pack broke", 1));
    rig.sticks.plugged.clear();
    let r = rig
        .copier()
        .copy(&key, "Stick B", B, &p, &[], &[], &Choices::default());
    assert_eq!(
        r.error,
        "Stick B isn't set up on this PC. Plug it in once, and you can copy a configuration to it."
    );
}

#[test]
fn a_damaged_module_file_is_never_copied_to_another_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, _) = copy_rig(&lib);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Broken",
        false,
        &["setup_damaged", "bindings"],
        None,
        "",
        &[],
    );
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "device_map"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        r.error,
        "This configuration's module file is damaged, so only its bindings can be copied."
    );
    let all = parts(&PARTS);
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &all,
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok);
    assert!(plan.warnings.contains(
        &"This configuration's module file is damaged, so only its bindings will copy.".to_owned()
    ));
    assert_eq!(plan.items, vec!["wire:Default"]);
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &all,
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    assert!(rig
        .packs
        .applied()
        .iter()
        .all(|a| a.items.iter().all(|i| i.starts_with("wire:"))));
}

#[test]
fn the_autosave_before_a_make_active_quotes_an_autosave_once() {
    assert_eq!(
        active_reason("Evening"),
        "Autosave: before making \u{201c}Evening\u{201d} active"
    );
    assert_eq!(
        active_reason("Autosave: before Import pack"),
        "Autosave: before making \u{201c}before Import pack\u{201d} active"
    );
}

#[test]
fn plan_copy_lists_what_the_target_lacks() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.limits = Some(Controls::from([
        ("button".to_owned(), [1, 2].into()),
        ("axis".to_owned(), [1].into()),
        ("hat".to_owned(), [].into()),
    ]));
    rig.packs.checked = Controls::from([
        ("button".to_owned(), [1, 2, 3].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    rig.packs.plan = WirePlan {
        left_out: vec!["Button 9".into()],
        modes: vec!["Default".into()],
        counts: HashMap::from([("Default".to_owned(), 4)]),
        missing_logical: vec![("button".into(), 3, "u".into())],
        ..WirePlan::default()
    };
    let profile = write(&dir, "pp.xml", XML.as_bytes());
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok);
    assert_eq!(
        plan.warnings,
        vec![
            "Stick B doesn't have these controls, so they won't copy: Button 3, Y Axis, Hat 1.",
            "Bindings for controls that Stick B doesn't have won't be copied: Button 9.",
        ]
    );
    assert_eq!(plan.before.missing_logical, vec!["Button 3"]);
    assert_eq!(
        plan.modes,
        vec![ModeCount {
            name: "Default".into(),
            count: 4
        }]
    );
    assert_eq!(
        (plan.target.as_str(), plan.source.as_str()),
        ("Stick B", "Stick A")
    );
    assert_eq!(
        plan.items,
        vec!["in.checks", "in.names", "in.groups", "wire:Default"]
    );
    // Limits not known: said.
    rig.packs.limits = None;
    rig.packs.plan = WirePlan::default();
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert_eq!(
        plan.warnings,
        vec![
            "The program can't tell which controls Stick B has, so it couldn't check the bindings."
        ]
    );
}

#[test]
fn copying_a_devices_current_settings_builds_a_pack_per_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (rig, _) = copy_rig(&lib);
    let dev_key = lib
        .devices()
        .into_iter()
        .find(|d| d.name == "Stick A")
        .unwrap()
        .key;
    *lock(&rig.build.current) = Some(CurrentPack {
        data: GMAP.to_vec(),
        holds: parts(&["setup", "bindings"]),
        modes: parts(&["Default"]),
    });
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let both = parts(&["setup", "bindings"]);
    let plan = rig.copier().plan_copy(
        &dev_key,
        "Stick B",
        B,
        &both,
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(plan.holds, Some(both.clone()));
    assert_eq!(plan.source_modes, Some(parts(&["Default"])));
    let r = rig.copier().copy(
        &dev_key,
        "Stick B",
        B,
        &both,
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    let applied = rig.packs.applied();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[1].items, vec!["wire:Default"]);
    // No line in a saved setup's log for current settings; the label names the device.
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Copy Stick A to Stick B"
    );
    // The stick can't be copied onto itself.
    let r = rig.copier().copy(
        &dev_key,
        "Stick A",
        A,
        &parts(&["setup"]),
        &[],
        &[],
        &Choices::default(),
    );
    assert!(!r.ok);
}

// ---- Make Active (10 S81, S82) ----

/// Two configurations of Stick A, the first one active and its bindings in the open
/// profile `path`.
fn two_kept(rig: &Rig<'_>, profiles: &Opened) -> (String, String) {
    let path = profiles.open.clone().unwrap();
    let both = ["setup", "bindings"];
    let held = std::slice::from_ref(&path);
    let hat = keep(
        rig.lib,
        "Stick A",
        A,
        "Hat layer",
        false,
        &both,
        None,
        "",
        held,
    );
    let two = keep(
        rig.lib,
        "Stick A",
        A,
        "Two-stage trigger",
        false,
        &both,
        None,
        "",
        held,
    );
    rig.build.stick_is("m1", "b1");
    let dev = stick_a(rig.lib);
    let marked = rig.copier_over(profiles).mark_active(&dev.key, &hat, &path);
    assert!(marked.ok, "{}", marked.error);
    (hat, two)
}

fn stick_a(lib: &Library) -> DeviceRow {
    lib.devices()
        .into_iter()
        .find(|d| same_stick(&d.guid, A))
        .unwrap()
}

fn keys_of(lib: &Library) -> Vec<String> {
    stick_a(lib).setups.into_iter().map(|s| s.key).collect()
}

fn opened(dir: &Dir) -> Opened {
    Opened {
        open: Some(write(dir, "open.xml", XML.as_bytes())),
        ..Opened::default()
    }
}

/// Old code: the bindings went into the profiles the setup came from, and nothing said
/// which modes they replaced or which setup the stick has.
#[test]
fn make_active_puts_the_bindings_into_the_open_profile_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default", "Landing"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "calibration", "bindings"],
        None,
        "",
        std::slice::from_ref(&there),
    );
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    let plan = copier.plan_active(&key, &none);
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, open, and replace this stick's bindings in 2 modes: Default, Landing."]
    );
    assert_eq!(plan.replaced_modes, parts(&["Default", "Landing"]));
    assert_eq!(plan.edited, None);
    let r = copier.make_active(&key, &none, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![open.clone()]);
    assert_eq!(fs::read(&there).unwrap(), XML.as_bytes());
    assert_eq!(r.replaced_modes, parts(&["Default", "Landing"]));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(
        r.notes.last().unwrap(),
        "Its bindings are in the open profile, open."
    );
    let call = rig.build.calls().remove(0);
    assert_eq!(
        call.reason,
        "Autosave: before making \u{201c}Evening\u{201d} active"
    );
    assert_eq!(call.profiles, vec![open.clone()]);
    // The image comes back with it (10 S62), calibration too.
    let applied = rig.packs.applied();
    assert_eq!(
        applied[0].items,
        vec![
            "in.checks",
            "in.names",
            "in.groups",
            "in.image",
            "in.calibration"
        ]
    );
    assert_eq!(applied[1].items, vec!["wire:Default", "wire:Landing"]);
    assert_eq!(
        setup_of(&lib, &key).history.last().unwrap()["text"],
        "Made active"
    );
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Make \u{201c}Evening\u{201d} active"
    );
    let dev = stick_a(&lib);
    assert_eq!(
        dev.active,
        Some(Active {
            setup: key,
            profile: open,
            module: "m1".to_owned(),
            bindings: "b1".to_owned(),
            model: String::new(),
        })
    );
    // Not edited right after; then each part by itself.
    assert!(!copier.edited(&dev).unwrap().any());
    rig.build.stick_is("m1", "b2");
    let edited = copier.edited(&dev).unwrap();
    assert_eq!((edited.module, edited.bindings), (false, true));
    rig.build.stick_is("m2", "b1");
    let edited = copier.edited(&dev).unwrap();
    assert_eq!((edited.module, edited.bindings), (true, false));
}

#[test]
fn make_active_refusals() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    let none = Choices::default();
    let bad = keep(
        &lib,
        "Stick A",
        A,
        "Bad",
        false,
        &["setup_damaged"],
        None,
        "",
        &[],
    );
    let error = |rig: &Rig<'_>, key: &str| rig.copier().make_active(key, &none, "").error;
    assert_eq!(
        error(&rig, &bad),
        "This configuration's module file is damaged and it has no bindings, so it can't be made active."
    );
    assert_eq!(
        error(&rig, "nope"),
        "This configuration isn't in the Device Library."
    );
    rig.sticks.plugged.clear();
    assert_eq!(
        error(&rig, &bad),
        "Stick A isn't set up on this PC. Plug it in once, and you can make this configuration active."
    );
    assert_eq!(stick_a(&lib).active, None);
    assert!(rig.build.calls().is_empty());
}

#[test]
fn the_edits_are_asked_about_before_anything_changes() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    assert_eq!(copier.plan_active(&two, &none).edited, None);
    rig.build.stick_is("m2", "b1");
    assert_eq!(
        copier.plan_active(&two, &none).edited,
        Some(Edited {
            setup: hat.clone(),
            module: true,
            bindings: false,
        })
    );
    let r = copier.make_active(&two, &none, "");
    assert_eq!(
        (r.ok, r.error.as_str()),
        (false, "Choose what to do with your edits.")
    );
    assert!(rig.build.calls().is_empty() && rig.packs.applied().is_empty());
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
}

/// Undo puts everything back: the active mark (edited, as it was) and the list. Redo, the
/// window's way (the same call again), saves the edits once more, never twice.
#[test]
fn edits_saved_as_a_new_configuration_go_again_with_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    rig.build.stick_is("m2", "b1");
    let own = || -> Vec<String> {
        stick_a(&lib)
            .setups
            .into_iter()
            .filter(|s| s.own)
            .map(|s| s.name)
            .collect()
    };
    let mut choices = Choices::default();
    for _ in 0..2 {
        let r = copier.make_active(&two, &choices, "new");
        assert!(r.ok, "{}", r.error);
        assert_eq!(own().len(), 3);
        assert!(own().contains(&"Hat layer (edited)".to_owned()));
        let dev = stick_a(&lib);
        assert_eq!(dev.active.as_ref().unwrap().setup, two);
        assert!(!copier.edited(&dev).unwrap().any());
        let r = copier.undo_last();
        assert!(r.ok, "{}", r.error);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(own().len(), 2);
        let dev = stick_a(&lib);
        let mark = dev.active.clone().unwrap();
        assert_eq!((mark.setup.as_str(), mark.module.as_str()), (&*hat, "m1"));
        assert!(copier.edited(&dev).unwrap().module, "edited, as it was");
        choices.profiles = Some(vec![open.clone()]);
    }
    assert_eq!(
        rig.build.saved(),
        vec![(Some(open), "Hat layer (edited)".to_owned(), String::new()); 2]
    );
    // Redo from the record: the other one is active again, and the edits are kept once.
    let r = copier.undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(stick_a(&lib).active.unwrap().setup, two);
    let edited = |name: &String| name == "Hat layer (edited)";
    assert_eq!(own().iter().filter(|n| edited(n)).count(), 1);
    assert!(copier.undo_last().ok);
    assert!(!own().iter().any(edited));
}

/// Undo puts back what the configuration held, and Redo (both ways) replaces it again.
#[test]
fn edits_that_replaced_the_active_one_are_taken_out_again_by_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    rig.build.stick_is("m2", "b2");
    let held = |lib: &Library| {
        let row = setup_of(lib, &hat);
        let bytes = fs::read(&row.pack).unwrap();
        (bytes, row.pack, row.holds, row.profiles, row.made)
    };
    let files = |lib: &Library| {
        let rows = stick_a(lib).setups;
        assert!(rows.iter().all(|s| fs::metadata(&s.pack).is_ok()));
        rows.iter()
            .filter(|s| s.name.starts_with("Autosave: before replacing"))
            .count()
    };
    let replaced = |lib: &Library| {
        // It keeps its key and name; what it holds is the fake draft's.
        let row = setup_of(lib, &hat);
        assert_eq!(row.name, "Hat layer");
        assert_eq!(row.holds, parts(&["setup"]));
        assert!(row.profiles.is_empty());
        assert_eq!(stick_a(lib).active.unwrap().setup, two);
        assert_eq!(files(lib), 1, "its earlier contents, once");
    };
    let before = held(&lib);
    let again = Choices {
        profiles: profiles.open.clone().map(|p| vec![p]),
        ..Choices::default()
    };
    for choices in [Choices::default(), again] {
        let r = copier.make_active(&two, &choices, "replace");
        assert!(r.ok, "{}", r.error);
        replaced(&lib);
        let r = copier.undo_last();
        assert!(r.ok, "{}", r.error);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(held(&lib), before);
        assert_eq!(files(&lib), 0);
        let dev = stick_a(&lib);
        assert_eq!(dev.active.as_ref().unwrap().setup, hat);
        let edited = copier.edited(&dev).unwrap();
        assert_eq!((edited.module, edited.bindings), (true, true));
    }
    // Redo and Undo from the record.
    assert!(copier.undo_last().ok);
    replaced(&lib);
    assert!(copier.undo_last().ok);
    assert_eq!(held(&lib), before);
    assert!(rig.build.saved().is_empty());
}

#[test]
fn edits_dropped_stay_in_the_autosave_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    rig.build.stick_is("m2", "b1");
    let copier = rig.copier_over(&profiles);
    let r = copier.make_active(&two, &Choices::default(), "drop");
    assert!(r.ok, "{}", r.error);
    assert_eq!(setup_of(&lib, &hat).holds, parts(&["setup", "bindings"]));
    assert!(rig.build.saved().is_empty());
    assert_eq!(keys_of(&lib).len(), 3, "the two and the autosave");
    assert_eq!(r.autosaves.len(), 1);
}

#[test]
fn the_name_of_the_edits_is_never_longer_than_a_name() {
    assert_eq!(edited_name("Hat layer"), "Hat layer (edited)");
    assert_eq!(edited_name(""), "");
    let long = edited_name(&"x".repeat(NAME_LIMIT));
    assert_eq!(long.chars().count(), NAME_LIMIT);
    assert!(long.ends_with(" (edited)"));
}

/// Old code: a saved setup's "." was read as a file name, so after the first save its Undo
/// changed no profile.
#[test]
fn make_active_in_a_never_saved_profile_and_its_undo_after_the_first_save() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    rig.build.stick_is("m1", "b1");
    let path = write(&dir, "blank.xml", XML.as_bytes());
    let blank = Opened {
        open: Some(String::new()),
        blank: Some(path.clone()),
        ..Opened::default()
    };
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[".".to_owned()],
    );
    let r = rig
        .copier_over(&blank)
        .make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![String::new()]);
    let dev = stick_a(&lib);
    let mark = dev.active.clone().unwrap();
    assert_eq!((mark.profile.as_str(), mark.bindings.as_str()), (".", "b1"));
    assert!(!rig.copier_over(&blank).edited(&dev).unwrap().any());
    // Saved for the first time: Undo goes to the file.
    let saved = write(&dir, "first.xml", XML.as_bytes());
    assert!(lib.note_profile_renamed("", &saved, "").ok);
    let spy = Spy::new(false);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![saved]]);
    assert_eq!(stick_a(&lib).active, None, "none was active before");
}

/// Old code: Undo followed the first save of any never-saved profile, so the configuration
/// active before came back with another profile's file as its own.
#[test]
fn undo_puts_the_earlier_mark_back_on_its_own_never_saved_profile_only() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    rig.build.stick_is("m1", "b1");
    let path = write(&dir, "blank.xml", XML.as_bytes());
    let blank = Opened {
        open: Some(String::new()),
        blank: Some(path),
        ..Opened::default()
    };
    let setup = |name: &str| {
        keep(
            &lib,
            "Stick A",
            A,
            name,
            false,
            &["setup", "bindings"],
            None,
            "",
            &[".".to_owned()],
        )
    };
    let (morning, evening) = (setup("Morning"), setup("Evening"));
    let device = stick_a(&lib).key;
    let earlier = Active {
        setup: morning,
        profile: ".".to_owned(),
        module: "m1".to_owned(),
        bindings: "b0".to_owned(),
        model: "run-1".to_owned(),
    };
    assert!(lib.set_active(&device, Some(&earlier)).ok);
    let r = rig
        .copier_over(&blank)
        .make_active(&evening, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    // Another never-saved profile is saved for the first time.
    let other = write(&dir, "other.xml", XML.as_bytes());
    assert!(lib.note_profile_renamed("", &other, "run-2").ok);
    let r = rig.copier_over(&Spy::new(false)).undo_last();
    assert!(r.ok, "{}", r.error);
    let back = stick_a(&lib).active.unwrap();
    assert_eq!(
        (
            back.setup.as_str(),
            back.profile.as_str(),
            back.model.as_str()
        ),
        (earlier.setup.as_str(), ".", "run-1")
    );
}

/// Old code: the settings stayed changed and the answer said it went well.
#[test]
fn when_the_bindings_cant_go_in_nothing_is_changed() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    rig.build.stick_is("m2", "b1");
    let before = keys_of(&lib);
    *lock(&rig.packs.fail_wires) = true;
    let copier = rig.copier_over(&profiles);
    let r = copier.make_active(&two, &Choices::default(), "new");
    assert!(!r.ok);
    assert!(!r.error.contains("Undo"), "{}", r.error);
    // The module file as the autosave had it; the Library as it was.
    assert_eq!(
        lock(&rig.sticks.modules).get("Stick A").cloned().unwrap(),
        exact_module_bytes(GMAP, "module.json").unwrap()
    );
    assert_eq!(keys_of(&lib), before);
    assert!(r.autosaves.is_empty() && lib.last_change().is_none());
    let mark = stick_a(&lib).active.unwrap();
    assert_eq!((mark.setup.as_str(), mark.module.as_str()), (&*hat, "m1"));
}

/// Old code: the answer was the error alone, with the module file changed and no Undo.
#[test]
fn a_module_write_that_fails_half_way_leaves_a_working_undo() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    let (hat, two) = two_kept(&rig, &profiles);
    let copier = rig.copier_over(&profiles);
    *lock(&rig.packs.fail_apply) = true;
    // Nothing was written: nothing is kept either.
    let r = copier.make_active(&two, &Choices::default(), "");
    assert_eq!((r.ok, r.error.as_str()), (false, "the pack broke"));
    assert!(r.autosaves.is_empty() && lib.last_change().is_none());
    assert_eq!(keys_of(&lib).len(), 2);
    // Changed, and it can't be put back now: the stick's digest differs after the write.
    *lock(&rig.build.modules) = parts(&["m1", "m1", "half"]);
    let r = copier.make_active(&two, &Choices::default(), "");
    assert!(!r.ok);
    assert_eq!(
        r.error,
        "the pack broke Some of the stick's settings were changed. Undo puts them back."
    );
    assert_eq!(
        lib.last_change().unwrap()["autosaves"],
        json!(r.autosaves.clone())
    );
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
    *lock(&rig.packs.fail_apply) = false;
    let r = copier.undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(lock(&rig.sticks.modules).contains_key("Stick A"));
    assert_eq!(stick_a(&lib).active.unwrap().setup, hat);
}

/// Old code: the autosave before it pushed the oldest autosave over the limit, the one that
/// was being put back.
#[test]
fn an_autosaved_configuration_made_active_survives_the_limit() {
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = own_stick(&lib);
    let profiles = opened(&dir);
    assert!(lib.set_settings(Some(1), None).ok);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before Copy from Stick B",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        &[],
    );
    clock.step(std::time::Duration::from_secs(60));
    let r = rig
        .copier_over(&profiles)
        .make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(stick_a(&lib).active.unwrap().setup, key);
    assert_eq!(
        rig.build.calls()[0].reason,
        "Autosave: before making \u{201c}before Copy from Stick B\u{201d} active"
    );
}

#[test]
fn make_active_of_a_built_in_input_needs_no_plugged_in_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &["{BUILT-IN}"]);
    let mut rig = Rig::new(&lib);
    rig.packs.plan.modes = parts(&["Default"]);
    rig.build.stick_is("m1", "b1");
    let there = write(&dir, "there.xml", XML.as_bytes());
    let profiles = opened(&dir);
    let open = profiles.open.clone().unwrap();
    let key = keep(
        &lib,
        "Logical Device",
        "{BUILT-IN}",
        "Kept",
        false,
        &["setup", "bindings"],
        None,
        "",
        std::slice::from_ref(&there),
    );
    let copier = rig.copier_over(&profiles);
    let plan = copier.plan_active(&key, &Choices::default());
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, open, and replace this input's bindings in 1 mode: Default."]
    );
    let r = copier.make_active(&key, &Choices::default(), "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.autosaves.len(), 1);
    assert_eq!(fs::read(&there).unwrap(), XML.as_bytes());
    let calls = rig.build.calls();
    assert_eq!(
        calls[0].reason,
        "Autosave: before making \u{201c}Kept\u{201d} active"
    );
    assert_eq!(calls[0].trigger, "copy");
    assert_eq!(calls[0].profiles, vec![open.clone()]);
    assert_eq!(
        lib.last_change().unwrap()["label"],
        "Make \u{201c}Kept\u{201d} active"
    );
    let (dev, _) = copier.find_setup(&key).unwrap();
    let mark = dev.active.unwrap();
    assert_eq!((mark.setup, mark.profile), (key, open));
}

// ---- Undo ----

#[test]
fn undo_with_nothing_to_undo_and_with_a_gone_autosave() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    assert_eq!(rig.copier().undo_last().error, "There's nothing to undo.");
    lib.set_last_change("copy", &["set-nope".to_owned()], "x", None, false);
    assert_eq!(
        rig.copier().undo_last().error,
        "An autosave this needs is no longer in the Device Library, so nothing was put back."
    );
}

#[test]
fn undo_puts_the_module_file_back_exactly_and_flips_the_redo_flag() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let there = write(&dir, "there.xml", XML.as_bytes());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before Copy from X",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        &[there],
    );
    lib.set_last_change(
        "copy",
        std::slice::from_ref(&key),
        "Copy X to Stick A",
        None,
        false,
    );
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    // Its own autosave first.
    assert_eq!(rig.build.calls()[0].reason, "Autosave: before Undo");
    assert_eq!(rig.build.calls()[0].trigger, "copy");
    // The module file exactly as the pack kept it, and the picture beside it.
    let module = lock(&rig.sticks.modules).get("Stick A").cloned().unwrap();
    assert_eq!(module, exact_module_bytes(GMAP, "module.json").unwrap());
    assert_eq!(
        lock(&rig.sticks.pictures)
            .get("Stick A/pictures/photo.png")
            .cloned()
            .unwrap(),
        exact_folder_files(GMAP)["pictures/photo.png"]
    );
    assert!(r
        .notes
        .contains(&"Restored Stick A's module file.".to_owned()));
    // The bindings: every pack mode into the profile it came from.
    assert!(rig
        .packs
        .applied()
        .iter()
        .any(|a| a.items == vec!["wire:Default", "wire:Landing"] && a.profile));
    // Undo is a change too: the Edit item reads Redo.
    let last = lib.last_change().unwrap();
    assert_eq!(last["label"], "Copy X to Stick A");
    assert_eq!(last["undone"], true);
    assert_ne!(last["autosaves"], serde_json::json!([key]));
}

#[test]
fn undo_removes_a_module_file_the_stick_did_not_have() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    lock(&rig.sticks.modules).insert("Stick A".to_owned(), b"{}".to_vec());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before X",
        true,
        &["bindings"],
        Some(&["setup"]),
        "",
        &[],
    );
    lib.set_last_change("copy", &[key], "X", None, false);
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(!lock(&rig.sticks.modules).contains_key("Stick A"));
    assert!(r
        .notes
        .contains(&"Removed Stick A's module file, because it had none before.".to_owned()));
}

/// The (type, id) of each of a device's inputs in a saved profile.
fn where_of(bytes: &[u8], device: &str) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(bytes);
    let model = ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let mut v: Vec<(String, String)> = model
        .inputs()
        .filter(|i| i.device_id == device)
        .map(|i| (i.input_type.clone(), i.input_id.clone()))
        .collect();
    v.sort();
    v
}

#[test]
fn undo_of_a_swap_swaps_the_bindings_back_with_the_recorded_controls() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let has_a: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5].into()),
        ("axis".to_owned(), [1, 2, 3].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let has_b: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    // The profile as the swap left it: swapped here the way the Swap code does.
    let path = write(&dir, "sw.xml", XML.as_bytes());
    let swapped = rig
        .profiles
        .batch(std::slice::from_ref(&path), "swap", &mut |p, _| {
            p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
                .unwrap();
            BatchAnswer::done()
        });
    assert_eq!(swapped.changed.len(), 1);
    let before = where_of(XML.as_bytes(), LEFT_ID);
    assert_ne!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
    let k1 = keep(
        &lib,
        "Left stick",
        LEFT_ID,
        "Autosave: before Swap with Right stick",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    let k2 = keep(
        &lib,
        "Right stick",
        RIGHT_ID,
        "Autosave: before Swap with Left stick",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    let detail = serde_json::json!({
        "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
        "parts": ["bindings"], "profiles": [path],
        "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
    });
    lib.set_last_change(
        "swap",
        &[k1, k2],
        "Swap Left stick with Right stick",
        Some(detail),
        false,
    );
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    // As Python: the batch's notes aren't part of the answer, the changed profile is.
    assert_eq!(r.changed, vec![path.clone()]);
    assert_eq!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
    // Both sticks autosaved first, and the redo detail names only the profile put back.
    let calls = rig.build.calls();
    assert_eq!(
        calls.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>(),
        vec!["Autosave: before Undo"; 2]
    );
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "swap");
    assert_eq!(last["undone"], true);
    assert_eq!(last["detail"]["profiles"], serde_json::json!([path]));
}

// ---- Undo and Redo after Save Profile As (10 S41, LIB-UNDO-SAVE-AS) ----

/// Files as `DiskProfiles` has them, with the batches asked of it written down; "" is the
/// open, never-saved profile only when `blank_is_open` (it was saved since when not).
struct Spy {
    inner: DiskProfiles,
    batches: std::sync::Mutex<Vec<Vec<String>>>,
    blank_is_open: bool,
}

impl Spy {
    fn new(blank_is_open: bool) -> Spy {
        Spy {
            inner: DiskProfiles::default(),
            batches: std::sync::Mutex::new(Vec::new()),
            blank_is_open,
        }
    }
    fn batches(&self) -> Vec<Vec<String>> {
        lock(&self.batches).clone()
    }
}

impl ProfilePort for Spy {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        self.inner.read(path, f)
    }
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        lock(&self.batches).push(paths.to_vec());
        self.inner.batch(paths, label, change)
    }
    fn exists(&self, stored: &str) -> bool {
        self.inner.exists(stored)
    }
    fn is_the_open_profile(&self, path: &str) -> bool {
        !path.is_empty() || self.blank_is_open
    }
}

/// A Copy or Change vJoy Output (`op`) of Stick A over `profiles`, as the last change.
fn kept_change(lib: &Library, op: &str, profiles: &[String]) -> String {
    let key = keep(
        lib,
        "Stick A",
        A,
        "Autosave: before X",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        profiles,
    );
    lib.set_last_change(op, std::slice::from_ref(&key), "X to Stick A", None, false);
    key
}

/// A Swap of Left and Right as it stands after it ran over `files` (swapped here the
/// way the Swap code does); the change records only the first file, as the profile that
/// was open. Returns the bindings before the swap.
fn swapped_change(lib: &Library, rig: &Rig, files: &[String]) -> Vec<(String, String)> {
    let has_a: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5].into()),
        ("axis".to_owned(), [1, 2, 3].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let has_b: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let swapped = rig.profiles.batch(files, "swap", &mut |p, _| {
        p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
            .unwrap();
        BatchAnswer::done()
    });
    assert_eq!(swapped.changed.len(), files.len());
    let mut keys = Vec::new();
    for (name, guid, other) in [
        ("Left stick", LEFT_ID, "Right stick"),
        ("Right stick", RIGHT_ID, "Left stick"),
    ] {
        keys.push(keep(
            lib,
            name,
            guid,
            &format!("Autosave: before Swap with {other}"),
            true,
            &["setup"],
            Some(&["setup"]),
            "",
            &[],
        ));
    }
    let detail = serde_json::json!({
        "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
        "parts": ["bindings"], "profiles": [files[0]],
        "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
    });
    lib.set_last_change(
        "swap",
        &keys,
        "Swap Left stick with Right stick",
        Some(detail),
        false,
    );
    where_of(XML.as_bytes(), LEFT_ID)
}

fn left_of(path: &str) -> Vec<(String, String)> {
    where_of(&fs::read(path).unwrap(), LEFT_ID)
}

#[test]
fn undo_of_a_swap_follows_the_profile_saved_under_another_name() {
    // Old code: Undo changed only the file the swap recorded; the open profile (saved
    // as another file since) kept the swap while the window said it was undone.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb) = (
        write(&dir, "sw.xml", XML.as_bytes()),
        write(&dir, "sw-after.xml", XML.as_bytes()),
    );
    let before = swapped_change(&lib, &rig, &[pa.clone(), pb.clone()]);
    let swapped = left_of(&pb);
    assert_ne!(swapped, before);
    // Save Profile As: the open profile is sw-after.xml now.
    assert!(lib.note_profile_renamed(&pa, &pb, "").ok);
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(left_of(&pa), before);
    assert_eq!(left_of(&pb), before, "the renamed profile is put back too");
    assert_eq!(r.changed, vec![pa.clone(), pb.clone()]);
    assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
    // The message names the profiles, as one builder says it.
    assert!(
        r.notes
            .contains(&"Bindings put back in sw and sw-after.".to_owned()),
        "{:?}",
        r.notes
    );
    // Undo's own autosave covers both, so Redo reaches both.
    for call in rig.build.calls() {
        assert_eq!(call.profiles, vec![pa.clone(), pb.clone()]);
    }
    // Redo (Undo of the Undo) swaps both again, each once.
    let again = rig.copier().undo_last();
    assert!(again.ok, "{}", again.error);
    assert_eq!(left_of(&pa), swapped);
    assert_eq!(left_of(&pb), swapped);
}

#[test]
fn undo_follows_a_chain_of_renames_and_skips_a_file_that_is_gone() {
    // Old code: only the first name was put back. b was never kept as a file.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb, pc) = (
        dir.path("sw.xml"),
        dir.path("sw-b.xml"),
        write(&dir, "sw-c.xml", XML.as_bytes()),
    );
    write(&dir, "sw.xml", XML.as_bytes());
    let before = swapped_change(&lib, &rig, &[pa.clone(), pc.clone()]);
    lib.note_profile_renamed(&pa, &pb, "");
    lib.note_profile_renamed(&pb, &pc, "");
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(left_of(&pa), before);
    assert_eq!(left_of(&pc), before);
    assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
    assert_eq!(r.changed, vec![pa, pc]);
    assert!(r
        .notes
        .contains(&"Bindings put back in sw and sw-c.".to_owned()));
}

#[test]
fn undo_follows_three_names_in_words_and_never_lists_a_name_twice() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let files: Vec<String> = ["sw.xml", "sw-b.xml", "sw-c.xml"]
        .iter()
        .map(|n| write(&dir, n, XML.as_bytes()))
        .collect();
    let before = swapped_change(&lib, &rig, &files);
    lib.note_profile_renamed(&files[0], &files[1], "");
    lib.note_profile_renamed(&files[1], &files[2], "");
    // A second record of the same rename adds nothing.
    lib.note_profile_renamed(&files[0], &files[1], "");
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    for f in &files {
        assert_eq!(left_of(f), before);
    }
    assert_eq!(r.changed, files);
    assert!(r
        .notes
        .contains(&"Bindings put back in sw, sw-b and sw-c.".to_owned()));
}

#[test]
fn undo_of_a_copy_and_of_change_output_follows_a_save_as() {
    // Old code: the batch and Undo's autosave listed only the path the autosave kept.
    for op in ["copy", "output"] {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb) = (
            write(&dir, "a.xml", XML.as_bytes()),
            write(&dir, "b.xml", XML.as_bytes()),
        );
        kept_change(&lib, op, std::slice::from_ref(&pa));
        lib.note_profile_renamed(&pa, &pb, "");
        let spy = Spy::new(true);
        let r = rig.copier_over(&spy).undo_last();
        assert!(r.ok, "{op}: {}", r.error);
        assert_eq!(spy.batches(), vec![vec![pa.clone(), pb.clone()]], "{op}");
        assert_eq!(rig.build.calls()[0].profiles, vec![pa, pb], "{op}");
    }
}

#[test]
fn undo_after_a_first_save_goes_to_the_new_file_and_leaves_the_blank_name() {
    // Old code: "" was asked for, a file that never existed: a failure, the profile unchanged.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let pb = write(&dir, "first.xml", XML.as_bytes());
    kept_change(&lib, "copy", &[String::new()]);
    lib.note_profile_renamed("", &pb, "");
    let spy = Spy::new(false);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pb.clone()]]);
    assert_eq!(rig.build.calls()[0].profiles, vec![pb]);
    // While "" is still the open, never-saved profile, it stays.
    let dir2 = Dir::new();
    let lib2 = library(&dir2, &[]);
    let rig2 = Rig::new(&lib2);
    let pb2 = write(&dir2, "first.xml", XML.as_bytes());
    kept_change(&lib2, "copy", &[String::new()]);
    lib2.note_profile_renamed("", &pb2, "");
    let spy2 = Spy::new(true);
    rig2.copier_over(&spy2).undo_last();
    assert_eq!(spy2.batches(), vec![vec![String::new(), pb2]]);
}

#[test]
fn only_renames_made_after_the_change_are_followed() {
    // Old code: none were. A rename before the change is another profile's history.
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, py, pz) = (
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "y.xml", XML.as_bytes()),
        write(&dir, "z.xml", XML.as_bytes()),
    );
    lib.note_profile_renamed(&pa, &py, "");
    clock.step(std::time::Duration::from_secs(10));
    kept_change(&lib, "copy", std::slice::from_ref(&pa));
    clock.step(std::time::Duration::from_secs(10));
    lib.note_profile_renamed(&pa, &pz, "");
    let spy = Spy::new(true);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pa, pz]]);
}

#[test]
fn the_history_windows_copy_of_a_change_follows_the_records_too() {
    // The History window hands undo_change the change it kept; its "at" decides.
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb) = (
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "b.xml", XML.as_bytes()),
    );
    kept_change(&lib, "copy", std::slice::from_ref(&pa));
    let kept = lib.last_change().unwrap();
    clock.step(std::time::Duration::from_secs(5));
    lib.note_profile_renamed(&pa, &pb, "");
    lib.set_last_change("copy", &["set-other".to_owned()], "newer", None, false);
    let spy = Spy::new(true);
    let r = rig.copier_over(&spy).undo_change(Some(&kept));
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pa, pb]]);
}

#[test]
fn the_words_after_an_undo_name_the_profiles_or_say_none_could_be_changed() {
    let mut out = OpResult::good();
    out.changed = vec![
        String::new(),
        "C:\\p\\v2.xml".to_owned(),
        "C:\\q\\v2-after.xml".to_owned(),
    ];
    Copier::say_bindings(&mut out);
    assert_eq!(
        out.notes,
        vec!["Bindings put back in Untitled, v2 and v2-after."]
    );
    let mut one = OpResult::good();
    one.changed = vec!["C:\\p\\v2.xml".to_owned()];
    Copier::say_bindings(&mut one);
    assert_eq!(one.notes, vec!["Bindings put back in v2."]);
    let mut none = OpResult::good();
    none.failed = vec!["C:\\p\\v2.xml".to_owned()];
    Copier::say_bindings(&mut none);
    assert!(none.notes.is_empty());
    assert_eq!(
        none.warnings,
        vec!["No profile's bindings could be put back."]
    );
}

#[test]
fn a_rename_survives_a_restart_and_the_same_path_leaves_no_record() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    assert!(
        lib.note_profile_renamed("C:\\p\\a.xml", "C:\\p\\a.xml", "")
            .ok
    );
    assert!(lib.profile_renames_since("").is_empty());
    assert!(lib.note_profile_renamed("", "C:\\p\\a.xml", "").ok);
    let again = library(&dir, &[]);
    assert_eq!(
        again.profile_renames_since(""),
        vec![crate::library::ProfileRename {
            from: String::new(),
            to: "C:\\p\\a.xml".to_owned(),
            model: String::new(),
        }]
    );
}

#[test]
fn undo_of_a_swap_that_isnt_recorded_fully_is_refused() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let k1 = keep(
        &lib,
        "Left stick",
        LEFT_ID,
        "Autosave: x",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    lib.set_last_change(
        "swap",
        &[k1],
        "Swap",
        Some(serde_json::json!({"first": ["a"]})),
        false,
    );
    assert_eq!(
        rig.copier().undo_last().error,
        "The swap wasn't recorded completely, so it can't be undone and nothing was put back."
    );
}

#[test]
fn with_folder_adds_the_folder_exactly_and_names_the_module_file() {
    let head = PackMembers {
        members: vec![("gmap.json".to_owned(), b"{}".to_vec())],
    }
    .write()
    .unwrap();
    let files = vec![
        ("device.json".to_owned(), b"id".to_vec()),
        ("module.json".to_owned(), b"mod".to_vec()),
        ("pictures/a.png".to_owned(), b"png".to_vec()),
    ];
    let (bytes, exact) = with_folder(&head, &files).unwrap();
    assert_eq!(
        exact,
        Some(("exact/module.json".to_owned(), b"mod".to_vec()))
    );
    assert_eq!(exact_module_bytes(&bytes, "module.json").unwrap(), b"mod");
    let kept = exact_folder_files(&bytes);
    assert_eq!(
        kept.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["device.json", "module.json", "pictures/a.png"]
    );
    // A folder with no module file gives none.
    assert_eq!(with_folder(&head, &files[..1]).unwrap().1, None);
    // The golden pack's own folder reads back the same way.
    assert_eq!(exact_folder_files(GMAP).len(), 3);
    assert!(with_folder(b"not a zip", &files).is_err());
}

#[test]
fn module_items_and_wire_items_follow_the_parts() {
    let ids: Vec<String> = parts(&[
        "in.checks",
        "in.layout",
        "pic:a.png",
        "in.logical",
        "in.mapview",
        "in.image",
    ]);
    assert_eq!(
        module_items(&ids, &parts(&["setup"]), false, false),
        vec!["in.checks"]
    );
    assert_eq!(
        module_items(&ids, &parts(&["device_map"]), false, false),
        vec!["in.layout", "pic:a.png"]
    );
    assert_eq!(
        module_items(&ids, &parts(&["device_map"]), true, false),
        vec![
            "in.layout",
            "pic:a.png",
            "in.logical",
            "in.mapview",
            "in.image"
        ]
    );
    assert_eq!(
        wire_items(&parts(&["A", "B"]), &parts(&["setup"]), None),
        Vec::<String>::new()
    );
    assert_eq!(
        wire_items(
            &parts(&["A", "B"]),
            &parts(&["bindings"]),
            Some(&parts(&["B"]))
        ),
        vec!["wire:B"]
    );
    assert_eq!(profile_name("C:\\x\\My profile.xml"), "My profile");
    assert_eq!(profile_name(""), "Untitled");
    assert!(uid("{97B77B40-07D8-11F0-8028-444553540000}").is_some());
    assert!(uid("nope").is_none());
}

// ---- What somebody else's setup does, and a Run that is going (10 S41, S48, S69, S71) ----

/// Files as `DiskProfiles` has them, one of them open (None: no profile is).
#[derive(Default)]
struct Opened {
    inner: DiskProfiles,
    open: Option<String>,
    /// The file that stands for the open, never-saved profile (`open` is "").
    blank: Option<String>,
    running: bool,
}

impl Opened {
    fn file(&self, path: &str) -> String {
        match &self.blank {
            Some(file) if never_saved(path) => file.clone(),
            _ => path.to_owned(),
        }
    }
}

impl ProfilePort for Opened {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        self.inner.read(&self.file(path), f)
    }
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        let files: Vec<String> = paths.iter().map(|p| self.file(p)).collect();
        let mut done = self.inner.batch(&files, label, change);
        for path in &mut done.changed {
            if self.blank.as_ref() == Some(path) {
                path.clear();
            }
        }
        done
    }
    fn exists(&self, stored: &str) -> bool {
        self.inner.exists(stored)
    }
    fn open_path(&self) -> Option<String> {
        self.open.clone()
    }
    fn running(&self) -> bool {
        self.running
    }
}

/// A saved setup of Stick A that came as a device file (its profile row has no path).
fn from_file(lib: &Library, holds: &[&str]) -> String {
    let draft = crate::library::SetupDraft {
        name: "friend1".to_owned(),
        description: String::new(),
        made_by: "Sam".to_owned(),
        made: String::new(),
        origin: "pack".to_owned(),
        own: false,
        reason: "From Sam's device file".to_owned(),
        holds: parts(holds),
        profiles: vec![json!({"name": "", "path": "", "modes": ["Default", "Landing"]})],
        vjoys: Map::new(),
        covers: None,
        module_file: String::new(),
        pack: GMAP.to_vec(),
        entry: None,
    };
    let answer = lib.keep_setups("Stick A", A, &[draft], false, "kept");
    assert!(answer.ok, "{}", answer.error);
    answer.setups[0].key.clone()
}

fn own_stick(lib: &Library) -> Rig<'_> {
    let mut rig = Rig::new(lib);
    rig.sticks.plugged.push(A.to_owned());
    rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
    rig
}

/// Old code: the stick's module changed, the open profile refused, and it said "Copied.".
#[test]
fn nothing_is_written_or_kept_while_the_profile_runs() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.sticks.plugged.push(A.to_owned());
    rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
    let path = write(&dir, "p.xml", CO1_IN);
    let profiles = Opened {
        open: Some(path.clone()),
        running: true,
        ..Opened::default()
    };
    let copier = rig.copier_over(&profiles);
    let none = Choices::default();
    let both = parts(&["setup", "bindings"]);
    let files = std::slice::from_ref(&path);
    let answers = [
        copier.copy(
            &key,
            "Stick B",
            B,
            &both,
            files,
            &parts(&["Default"]),
            &none,
        ),
        copier.make_active(&key, &none, ""),
        copier.change_output("Left stick", LEFT_ID, &moves(&[(1, 2)]), false, files),
        copier.undo_last(),
    ];
    for r in answers {
        assert_eq!((r.ok, r.error.as_str()), (false, "The profile is running."));
    }
    assert!(rig.build.calls().is_empty(), "no autosave was kept");
    assert!(rig.packs.applied().is_empty());
    assert!(lib.last_change().is_none());
    assert_eq!(fs::read(&path).unwrap(), CO1_IN);
    // The window can say it before.
    let plan = copier.plan_copy(&key, "Stick B", B, &both, files, &[], &none);
    assert_eq!(plan.before.refused, "The profile is running.");
    assert_eq!(
        copier.plan_active(&key, &none).before.refused,
        "The profile is running."
    );
}

/// Old code: its empty profile path was skipped, so only the module came back and the
/// answer was "Restored." with no word about the bindings.
#[test]
fn a_device_files_configuration_is_made_active_in_the_open_profile() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let mut rig = own_stick(&lib);
    rig.packs.plan.modes = parts(&["Default", "Landing"]);
    let key = from_file(&lib, &["setup", "bindings"]);
    let open = write(&dir, "b profile.xml", XML.as_bytes());
    let profiles = Opened {
        open: Some(open.clone()),
        ..Opened::default()
    };
    let choices = Choices::of(Some(&json!({
        "links": {"<user>\\a.exe": "D:\\a.exe"},
        "createLogical": true,
    })));
    let plan = rig
        .copier_over(&profiles)
        .plan_active(&key, &Choices::default());
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        plan.notes,
        vec!["Its bindings go into the open profile, b profile, and replace this stick's bindings in 2 modes: Default, Landing."]
    );
    let r = rig.copier_over(&profiles).make_active(&key, &choices, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.changed, vec![open.clone()]);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(
        r.notes.last().unwrap(),
        "Its bindings are in the open profile, b profile."
    );
    assert_eq!(rig.build.calls()[0].profiles, vec![open]);
    let applied = rig.packs.applied();
    assert!(applied[1].profile);
    for call in applied {
        assert!(!call.keep_links, "somebody else's programs wait for a link");
        assert_eq!(call.choices, choices);
    }
}

/// Old code: "Restored.", and the bindings were nowhere.
#[test]
fn with_no_profile_open_the_bindings_left_behind_are_said() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let key = from_file(&lib, &["setup", "bindings"]);
    let profiles = Opened::default();
    let none = Choices::default();
    let copier = rig.copier_over(&profiles);
    let plan = copier.plan_active(&key, &none);
    assert_eq!(
        plan.notes,
        vec![
            "Its settings replace the ones of this stick.",
            "No profile is open, so its bindings won't be restored.",
        ]
    );
    let r = copier.make_active(&key, &none, "");
    assert!(r.ok, "{}", r.error);
    assert_eq!(
        r.warnings,
        vec!["No profile is open, so its bindings weren't restored."]
    );
    // Active with no bindings to compare.
    let mark = stick_a(&lib).active.unwrap();
    assert_eq!((mark.setup, mark.bindings), (key, String::new()));
    // Nothing but bindings: it can't be.
    let only = from_file(&lib, &["bindings"]);
    let calls = rig.build.calls().len();
    let r = copier.make_active(&only, &none, "");
    assert_eq!(
        (r.ok, r.error.as_str()),
        (
            false,
            "No profile is open, so its bindings can't be restored."
        )
    );
    assert_eq!(rig.build.calls().len(), calls, "no autosave for nothing");
}

#[test]
fn the_users_own_configuration_keeps_its_links_and_a_redo_its_profiles() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = own_stick(&lib);
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Evening",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[String::new()],
    );
    let open = write(&dir, "open.xml", XML.as_bytes());
    let profiles = Opened {
        open: Some(open.clone()),
        ..Opened::default()
    };
    let r = rig
        .copier_over(&profiles)
        .make_active(&key, &Choices::default(), "");
    assert_eq!(r.changed, vec![open]);
    assert!(rig.packs.applied().iter().all(|a| a.keep_links));
    // Redo goes where its Undo went, not into whatever is open.
    let other = write(&dir, "other.xml", XML.as_bytes());
    let choices = Choices::of(Some(&json!({"profiles": [other]})));
    let r = rig.copier_over(&profiles).make_active(&key, &choices, "");
    assert_eq!(r.changed, choices.profiles.unwrap());
}

/// Old code: a Copy passed no choices on. A missing vJoy's actions may go to a vJoy the
/// setup uses already: on a PC with one vJoy there is no other way.
#[test]
fn the_choice_of_an_output_reaches_the_import() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    let output = |name: &str| OutputUse {
        name: name.to_owned(),
        to: name.to_owned(),
        actions: 2,
        ..OutputUse::default()
    };
    rig.packs.plan.outputs = vec![output("vJoy 1"), output("vJoy 2")];
    let profile = write(&dir, "p.xml", XML.as_bytes());
    for to in ["vJoy 1", "vJoy 3"] {
        let r = rig.copier().copy(
            &key,
            "Stick B",
            B,
            &parts(&["setup", "bindings"]),
            std::slice::from_ref(&profile),
            &parts(&["Default"]),
            &Choices::of(Some(&json!({"outputs": {"vJoy 2": to}}))),
        );
        assert!(r.ok, "{}", r.error);
        let applied = rig.packs.applied();
        assert_eq!(applied.last().unwrap().choices.outputs["vJoy 2"], to);
    }
}

/// The plan counts what isn't per profile once, and names the modes of each profile.
#[test]
fn a_plan_over_two_profiles_says_each_thing_once() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    let link = crate::device_pack::LinkFact {
        kind: "program".to_owned(),
        path: "<user>\\a.exe".to_owned(),
        arguments: "--quiet".to_owned(),
        inputs: parts(&["Button 20 in Keys"]),
    };
    rig.packs.plan = WirePlan {
        modes: parts(&["Landing"]),
        missing_logical: vec![("button".into(), 3, "u".into())],
        facts: Facts {
            links: vec![link],
            does: parts(&["Types keys: Button 1 in Keys"]),
        },
        outputs: vec![OutputUse {
            name: "vJoy 2".to_owned(),
            actions: 36,
            to: "vJoy 1".to_owned(),
            choices: parts(&["vJoy 1"]),
            ..OutputUse::default()
        }],
        makes_modes: parts(&["Landing"]),
        osc_inputs: parts(&["Fader"]),
        osc_targets: parts(&["Desk"]),
        other_devices: parts(&["Throttle"]),
        ..WirePlan::default()
    };
    let files = [
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "b.xml", XML.as_bytes()),
    ];
    let plan = rig.copier().plan_copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &files,
        &parts(&["Landing"]),
        &Choices::default(),
    );
    assert!(plan.ok, "{}", plan.error);
    assert_eq!(
        Value::Object(plan.before.json()),
        json!({
            "facts": {
                "links": [{"kind": "program", "path": "<user>\\a.exe",
                           "arguments": "--quiet", "inputs": ["Button 20 in Keys"]}],
                "does": ["Types keys: Button 1 in Keys"],
            },
            "outputs": [{"name": "vJoy 2", "actions": 36, "here": false, "to": "vJoy 1",
                         "choices": ["vJoy 1"], "shared": 0}],
            "missingLogical": ["Button 3"],
            "makesModes": [{"profile": "a", "modes": ["Landing"]},
                           {"profile": "b", "modes": ["Landing"]}],
            "addsOsc": {"inputs": ["Fader"], "targets": ["Desk"]},
            "otherDevices": ["Throttle"],
            "refused": "",
        })
    );
}

/// Old code: Undo put the stick back and left the new modes and Logical Device inputs. The
/// record is read from `library.json`, as after a restart.
#[test]
fn undo_takes_back_what_the_copy_made_outside_the_stick() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.makes = Made {
        logical: parts(&["uid-7"]),
        modes: vec![(String::new(), parts(&["Flight", "Landing"]))],
        ..Made::default()
    };
    rig.packs.used = parts(&["in-use"]);
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let modes_of = |path: &str| model_of(path).mode_names();
    let before = modes_of(&profile);
    let r = rig.copier().copy(
        &key,
        "Stick B",
        B,
        &parts(&["setup", "bindings"]),
        std::slice::from_ref(&profile),
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(r.ok, "{}", r.error);
    assert!(r.logical_changed);
    assert!(modes_of(&profile).contains(&"Flight".to_owned()));
    // Saved under another name since: its modes are taken back there too.
    let renamed = write(&dir, "renamed.xml", &fs::read(&profile).unwrap());
    assert!(lib.note_profile_renamed(&profile, &renamed, "").ok);

    rig.packs.makes = Made::default();
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(r.logical_changed);
    assert_eq!(modes_of(&profile), before);
    assert_eq!(modes_of(&renamed), before);
    let taken = lock(&rig.packs.taken).clone();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].0.logical, parts(&["uid-7"]));
    assert!(taken[0].1.contains("in-use"), "what is used is told");
    // Undo doesn't make Logical Device inputs; Redo from the autosaves does.
    assert!(rig
        .packs
        .applied()
        .iter()
        .all(|a| !a.choices.create_logical));
    let done = rig.packs.applied().len();
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(rig.packs.applied()[done..]
        .iter()
        .all(|a| a.choices.create_logical && a.keep_links));
}

/// No Undo is kept for a Copy that changed nothing, so what it made goes at once.
#[test]
fn a_copy_that_fails_leaves_nothing_behind() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let (mut rig, key) = copy_rig(&lib);
    rig.packs.makes = Made {
        logical: parts(&["uid-7"]),
        ..Made::default()
    };
    // The change itself goes through and the file can't be saved.
    struct Unsaved(DiskProfiles);
    impl ProfilePort for Unsaved {
        fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
            self.0.read(path, f)
        }
        fn batch(&self, paths: &[String], _: &str, change: &mut ChangeFn<'_>) -> BatchResult {
            let mut profile = self.0.load(&paths[0]).unwrap();
            assert!(!change(&mut profile, false).failed);
            BatchResult {
                failed: paths.to_vec(),
                error: "no profile could be changed.".to_owned(),
                ..BatchResult::default()
            }
        }
        fn exists(&self, stored: &str) -> bool {
            self.0.exists(stored)
        }
    }
    let profile = write(&dir, "p.xml", XML.as_bytes());
    let r = rig.copier_over(&Unsaved(DiskProfiles::default())).copy(
        &key,
        "Stick B",
        B,
        &parts(&["bindings"]),
        &[profile],
        &parts(&["Default"]),
        &Choices::default(),
    );
    assert!(!r.ok);
    assert_eq!(lock(&rig.packs.taken)[0].0.logical, parts(&["uid-7"]));
    assert!(lib.last_change().is_none());
}

// ---- Change vJoy Output moves every action that names the vJoy (10 S30, decision 18) ----

fn model_of(path: &str) -> ProfileModel {
    let bytes = fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap()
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
