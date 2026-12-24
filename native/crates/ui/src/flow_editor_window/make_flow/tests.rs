// SPDX-License-Identifier: GPL-3.0-only

//! Save as Flow over a fake program side with an Action Library store in a temporary folder
//! (16 S177-S183, S205; contract C 5.2). The profile is the editor's test profile (Button 1
//! start `s1` -> Tempo `t1`, short -> `k1`, long -> `k2`) with a Button 2 that ends in Map to
//! Xbox, a Button 3 into a Run Command and a Button 4 into a Send OSC. Before `make_flow`
//! existed every test here failed to build: there was no `save_flow_reason`, `save_flow_form`
//! or `save_flow`, and no `FlowEditorEnv::action_library`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{
    ActionLibrary, FlowOscTarget, ItemKey, ItemOrigin, LibraryItem,
};
use gremlin_core::clock::VirtualClock;
use gremlin_core::file_refs::Places;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::{ObserverId, Observers, RunObserver};
use serde_json::{Map, Value};

use super::super::tests::parsed;
use super::*;
use crate::backends::flow_editor::{FlowEditorEnv, FlowRunState, LiveSink, SetupSource};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

const PROFILE: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s1"><behavior>button</behavior><connect id="c1" to="t1"/></binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>2</input-id>
            <binding id="s2"><behavior>button</behavior><connect id="c6" to="xb1"/></binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>3</input-id>
            <binding id="s3"><behavior>button</behavior><connect id="c7" to="run1"/></binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>4</input-id>
            <binding id="s4"><behavior>button</behavior><connect id="c8" to="osc1"/></binding>
        </input>
    </inputs>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library>
        <action id="t1" type="tempo">
            <property type="float"><name>threshold</name><value>0.75</value></property>
            <property type="string"><name>activate-on</name><value>press</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c3" point="short" to="k1"/>
            <connect id="c4" point="long" to="k2"/>
        </action>
        <action id="k1" type="map-to-keyboard">
            <input>
                <property type="int"><name>scan-code</name><value>30</value></property>
                <property type="bool"><name>is-extended</name><value>False</value></property>
            </input>
            <property type="string"><name>action-label</name><value>Key A</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
        </action>
        <action id="k2" type="map-to-keyboard">
            <input>
                <property type="int"><name>scan-code</name><value>30</value></property>
                <property type="bool"><name>is-extended</name><value>False</value></property>
            </input>
            <property type="string"><name>action-label</name><value>Key A</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
        </action>
        <action id="xb1" type="map-to-xbox">
            <property type="int"><name>xbox-pad</name><value>1</value></property>
        </action>
        <action id="run1" type="run-command">
            <property type="string"><name>executable</name><value>C:\Users\Zed\tools\x.exe</value></property>
        </action>
        <action id="osc1" type="send-osc">
            <property type="string"><name>target</name><value>o1</value></property>
            <property type="string"><name>address</name><value>/gear</value></property>
        </action>
    </library>
    <modes>
        <mode>Default</mode>
    </modes>
    <scripts/>
    <devices>
        <device>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <device-name>Stick</device-name>
        </device>
    </devices>
</profile>
"#;

struct QuietHub;

impl NoticeHub for QuietHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

struct Quiet;

impl RunObserver for Quiet {}

/// A temporary folder, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("gremlin-make-flow-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program side: the test profile, a store over a temporary folder, one OSC target.
struct World {
    model: Mutex<ProfileModel>,
    library: Arc<ActionLibrary>,
    running: AtomicBool,
    announced: AtomicU32,
    observers: Observers,
    /// OSC's file can't be read.
    osc_unreadable: AtomicBool,
    _folder: Folder,
}

impl FlowEditorEnv for World {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        f(&mut self.model.lock().unwrap());
        true
    }
    fn profile_file(&self) -> String {
        "Flight.xml".to_owned()
    }
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    fn run_state(&self) -> FlowRunState {
        FlowRunState {
            running: self.running.load(Ordering::SeqCst),
            paused: false,
            mode: String::new(),
        }
    }
    fn setup_source(&self) -> SetupSource {
        SetupSource::default()
    }
    fn panel_state(&self, _: &str) -> Map<String, Value> {
        Map::new()
    }
    fn set_panel_state(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn reset_panels(&self, _: &[&str]) {}
    fn announce(&self) {
        self.announced.fetch_add(1, Ordering::SeqCst);
    }
    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::new(QuietHub)
    }
    fn watch(&self, _: LiveSink) -> ObserverId {
        self.observers.add(Arc::new(Quiet))
    }
    fn unwatch(&self, id: ObserverId) {
        self.observers.remove(id);
    }
    fn action_library(&self) -> Option<Arc<ActionLibrary>> {
        Some(Arc::clone(&self.library))
    }
    fn osc_targets(&self) -> Option<Vec<FlowOscTarget>> {
        if self.osc_unreadable.load(Ordering::SeqCst) {
            return None;
        }
        Some(vec![FlowOscTarget {
            id: "o1".to_owned(),
            name: "Companion".to_owned(),
            host: "192.168.0.5".to_owned(),
            port: 9000,
        }])
    }
}

fn world_of(text: &str) -> Arc<World> {
    crate::binding_pages::testkit::ensure_registry();
    let folder = Folder::new();
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
        Duration::from_secs(100),
    );
    let library = ActionLibrary::new(
        folder.0.join("action library"),
        "2.0.7".to_owned(),
        Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
        Vec::new(),
        Arc::new(|_: &str| {}),
        Arc::new(|| {}),
        Arc::new(clock),
    );
    let mut model = ProfileModel::load(text, None, &LoadContext::default()).expect("loads");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    Arc::new(World {
        model: Mutex::new(model),
        library: Arc::new(library),
        running: AtomicBool::new(false),
        announced: AtomicU32::new(0),
        observers: Observers::new(),
        osc_unreadable: AtomicBool::new(false),
        _folder: folder,
    })
}

fn world() -> Arc<World> {
    world_of(PROFILE)
}

fn editor(env: &Arc<World>) -> FlowEditor {
    FlowEditor::new(Arc::clone(env) as Arc<dyn FlowEditorEnv>)
}

/// Selects these boxes (the first alone, the rest added).
fn select(ed: &mut FlowEditor, ids: &[&str]) {
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(ed.select_box(id, i > 0), "");
    }
}

fn mine(env: &World) -> Vec<LibraryItem> {
    env.library
        .items()
        .into_iter()
        .filter(|i| i.origin == ItemOrigin::Mine)
        .collect()
}

fn value_of(b: &Element, name: &str) -> String {
    b.elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
        .unwrap_or_default()
}

fn count_boxes(item: &LibraryItem) -> usize {
    item.flow.boxes.len()
}

/// S58, S177, 01 S66: nothing selected, and a control box alone, give the reason; a box gives "".
/// Fails on the old code: no `save_flow_reason`.
#[test]
fn save_as_flow_is_greyed_until_boxes_are_selected() {
    let env = world();
    let mut ed = editor(&env);
    assert_eq!(ed.save_flow_reason(), "Select boxes first.");
    select(&mut ed, &["s1"]);
    assert_eq!(ed.save_flow_reason(), "Select boxes first.");
    let form = parsed(&ed.save_flow_form());
    assert_eq!(form["reason"], "Select boxes first.");
    select(&mut ed, &["s1", "t1"]);
    assert_eq!(
        ed.save_flow_reason(),
        "",
        "a control selected with a box is fine"
    );
    select(&mut ed, &["t1"]);
    assert_eq!(ed.save_flow_reason(), "");
}

/// S178, S205, C-Q3 a: Name starts as the leftmost box's name, Level is Advanced, and the Saved
/// to line is the one the picture draws. Fails on the old code: no `save_flow_form`.
#[test]
fn the_box_starts_with_the_first_box_name_and_advanced() {
    let env = world();
    let mut ed = editor(&env);
    // Selected in an order that isn't the chart's: the leftmost box still names the flow.
    select(&mut ed, &["k2", "k1", "t1"]);
    let form = parsed(&ed.save_flow_form());
    assert_eq!(form["name"], "Tempo");
    assert_eq!(form["level"], "advanced");
    assert_eq!(
        form["saved_to"],
        "Action Library › Mine (export it from there to share it)"
    );
    assert_eq!(form["reason"], "");
}

/// S181, C-Q4 a, C-Q5 a, picture 10: the first sentence names each open end by its source (a
/// control's Claim gate, a box and its point), the "Whoever inserts" line comes only with an
/// open end, and the "n connection(s)" line only with a dropped connection. Fails on the old
/// code: no `save_flow_form`.
#[test]
fn the_note_names_the_open_ends_and_the_connections_not_kept() {
    let env = world();
    let mut ed = editor(&env);
    let note = |ed: &FlowEditor| -> Vec<String> {
        parsed(&ed.save_flow_form())["note"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l.as_str().unwrap().to_owned())
            .collect()
    };
    let whoever =
        "Whoever inserts the flow connects their own control there. Nothing in the profile changes.";

    select(&mut ed, &["t1", "k1"]);
    assert_eq!(
        note(&ed),
        [
            "1 open end: where the connection into Tempo came from (Button 1's Claim).",
            whoever,
            "1 connection to boxes you didn't select isn't kept.",
        ]
    );

    select(&mut ed, &["t1", "k1", "k2"]);
    assert_eq!(
        note(&ed),
        [
            "1 open end: where the connection into Tempo came from (Button 1's Claim).",
            whoever,
        ],
        "nothing dropped: no count line"
    );

    // Two open ends: from Tempo's short and its long point, into two boxes, and one box's
    // name with its point ("Tempo (long)").
    select(&mut ed, &["k1", "k2"]);
    assert_eq!(
        note(&ed),
        [
            "2 open ends: where the connections into Key A (Tempo (short)) and into Key A (Tempo (long)) came from.",
            whoever,
        ]
    );
}

/// S181, C-Q4 a: with no open end the note says so and leaves out the "Whoever inserts" line.
/// Fails on the old code: no `save_flow_form`.
#[test]
fn a_flow_with_no_open_end_says_so() {
    let env = world();
    let mut ed = editor(&env);
    let added = parsed(&ed.add_box("tempo", 40, 40, ""));
    let id = added["box"].as_str().expect("the box").to_owned();
    select(&mut ed, &[&id]);
    let note = parsed(&ed.save_flow_form())["note"].clone();
    assert_eq!(
        note,
        serde_json::json!(["No open ends: nothing comes into these boxes from outside."])
    );
}

/// S181, S71: a control whose path has no Claim gate (every output is an Xbox output) is named
/// by its Mode gate. Fails on the old code: no `save_flow_form`.
#[test]
fn a_control_with_no_claim_gate_is_named_by_its_mode_gate() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["xb1"]);
    let note = parsed(&ed.save_flow_form())["note"][0].clone();
    assert_eq!(
        note,
        "1 open end: where the connection into Map to Xbox came from (Button 2's Mode gate)."
    );
}

/// S178, S179, S180: Save adds one Mine item with its boxes, connection and open end, and the
/// profile has no new Undo step, no changed mark and no `announce`. Fails on the old code: no
/// `save_flow`.
#[test]
fn saving_adds_one_flow_to_mine_and_changes_nothing_in_the_profile() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["t1", "k1"]);
    let (edits, label) = {
        let m = env.model.lock().unwrap();
        (m.edit_count(), m.binding_undo_label())
    };
    let undo = ed.can_undo();
    let answer = parsed(&ed.save_flow("Tempo flow", "A short press.", "simple", "ask"));
    assert_eq!(answer["name"], "Tempo flow");
    let key = ItemKey::parse(answer["saved"].as_str().expect("saved")).expect("a key");
    let items = mine(&env);
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.key, key);
    assert_eq!(item.flow.description, "A short press.");
    assert_eq!(item.flow.level, FlowLevel::Simple);
    assert_eq!(count_boxes(item), 2);
    assert_eq!(item.flow.open_ends.len(), 1);
    let (edits_after, label_after) = {
        let m = env.model.lock().unwrap();
        (m.edit_count(), m.binding_undo_label())
    };
    assert_eq!(edits_after, edits, "no changed mark");
    assert_eq!(label_after, label, "no new Undo step");
    assert_eq!(ed.can_undo(), undo);
    assert_eq!(env.announced.load(Ordering::SeqCst), 0, "nothing announced");
}

/// S177, S175: Save as Flow works while the profile runs. Fails on the old code: no `save_flow`.
#[test]
fn saving_works_while_the_profile_is_running() {
    let env = world();
    env.running.store(true, Ordering::SeqCst);
    let mut ed = editor(&env);
    select(&mut ed, &["t1"]);
    assert_eq!(ed.save_flow_reason(), "");
    let answer = parsed(&ed.save_flow("Tempo", "", "", ""));
    assert!(answer["saved"].is_string(), "{answer}");
    assert_eq!(mine(&env).len(), 1);
}

/// S183: a name Mine holds asks; Keep Both saves "<name> (2)"; Replace keeps one item with the
/// new boxes. Fails on the old code: no `save_flow`.
#[test]
fn a_name_mine_holds_asks_then_keep_both_saves_name_2() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["t1", "k1"]);
    assert!(parsed(&ed.save_flow("Tempo", "", "", "ask"))["saved"].is_string());
    let asked = parsed(&ed.save_flow("Tempo", "", "", "ask"));
    assert_eq!(asked["asked"], "A flow called Tempo is already in Mine.");
    assert_eq!(mine(&env).len(), 1, "asking saves nothing");
    let both = parsed(&ed.save_flow("Tempo", "", "", "keepBoth"));
    assert_eq!(both["name"], "Tempo (2)");
    assert_eq!(mine(&env).len(), 2);
    select(&mut ed, &["t1", "k1", "k2"]);
    let replaced = parsed(&ed.save_flow("Tempo", "", "", "replace"));
    assert!(replaced["saved"].is_string());
    let items = mine(&env);
    assert_eq!(items.len(), 2, "replace adds no file");
    let tempo = items.iter().find(|i| i.flow.name == "Tempo").unwrap();
    assert_eq!(
        count_boxes(tempo),
        3,
        "the new boxes took the old item's place"
    );
}

/// S178, S183: a blank name is refused with the store's sentence. Fails on the old code: no
/// `save_flow`.
#[test]
fn a_blank_name_and_no_boxes_are_refused() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["t1"]);
    assert_eq!(
        parsed(&ed.save_flow("   ", "", "", ""))["refused"],
        "A flow needs a name."
    );
    select(&mut ed, &["s1"]);
    assert_eq!(
        parsed(&ed.save_flow("X", "", "", ""))["refused"],
        "Select boxes first."
    );
    assert!(mine(&env).is_empty());
}

/// S182 on the editor path: a Run Command box is saved with its path unlinked. Fails on the old
/// code: no `save_flow`.
#[test]
fn a_run_command_path_is_kept_unlinked() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["run1"]);
    assert!(parsed(&ed.save_flow("Run it", "", "", ""))["saved"].is_string());
    let item = &mine(&env)[0];
    let path = value_of(&item.flow.boxes[0], "executable");
    assert_eq!(path, r"<unlinked><user>\tools\x.exe");
}

/// S180, question 4 a: a Send OSC box brings its target's network address and port into the
/// flow. Fails on the old code: no `save_flow`, and the env has no `osc_targets`.
#[test]
fn a_send_osc_box_keeps_its_targets_address_and_port() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["osc1"]);
    assert!(parsed(&ed.save_flow("Gear", "", "", ""))["saved"].is_string());
    let item = &mine(&env)[0];
    assert_eq!(
        item.flow.osc_targets,
        vec![FlowOscTarget {
            id: "o1".to_owned(),
            name: "Companion".to_owned(),
            host: "192.168.0.5".to_owned(),
            port: 9000,
        }]
    );
}

/// Question 3 a: the flow keeps open end 1's control's stick (its device id); a flow with no
/// open end from a control keeps none. Fails on the old code: no `save_flow`.
#[test]
fn the_flow_keeps_open_end_ones_stick() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["t1", "k1"]);
    assert!(parsed(&ed.save_flow("From a control", "", "", ""))["saved"].is_string());
    select(&mut ed, &["k1"]);
    assert!(parsed(&ed.save_flow("From a box", "", "", ""))["saved"].is_string());
    let items = mine(&env);
    let by = |name: &str| {
        items
            .iter()
            .find(|i| i.flow.name == name)
            .unwrap()
            .flow
            .clone()
    };
    assert_eq!(by("From a control").stick.as_deref(), Some(STICK));
    assert_eq!(by("From a box").stick, None);
}

/// S184, S185 through the editor: an item exported to a path and imported back is one Imported
/// item whose name is taken by Mine's, so it gets "(2)". Fails on the old code: no
/// `export_flow` or `import_flows`.
#[test]
fn export_then_import_goes_through_the_editor() {
    let env = world();
    let mut ed = editor(&env);
    select(&mut ed, &["t1", "k1"]);
    let saved = parsed(&ed.save_flow("Short press", "", "", ""));
    let key = saved["saved"].as_str().unwrap().to_owned();
    assert_eq!(ed.export_name(&key), "Short press.gflow");
    let path = env._folder.0.join("Short press.gflow");
    let out = parsed(&ed.export_flow(&key, &path.display().to_string()));
    assert_eq!(out["path"], path.display().to_string());
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("<origin"), "an export has no origin");
    let paths = serde_json::to_string(&[path.display().to_string()]).unwrap();
    let got = parsed(&ed.import_flows(&paths));
    assert_eq!(got["added"][0]["name"], "Short press (2)");
    assert_eq!(got["message"], "");
}

/// Nit (C-UI-2): OSC's file unreadable and a Send OSC box in the flow: the box's note and the
/// save's answer say the flow has no addresses; a flow with no Send OSC box says nothing. Fails
/// on the old code: no warning, no note line.
#[test]
fn an_unreadable_osc_file_is_named_when_a_send_osc_box_is_saved() {
    let env = world();
    env.osc_unreadable.store(true, Ordering::SeqCst);
    let mut ed = editor(&env);
    select(&mut ed, &["osc1"]);
    let form = parsed(&ed.save_flow_form());
    assert!(form["note"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l == OSC_UNREAD));
    let saved = parsed(&ed.save_flow("Gear", "", "", ""));
    assert!(saved["saved"].is_string());
    assert_eq!(saved["warning"], OSC_UNREAD);
    select(&mut ed, &["t1", "k1"]);
    let plain = parsed(&ed.save_flow("Plain", "", "", ""));
    assert!(plain["saved"].is_string());
    assert!(plain.get("warning").is_none());
}

/// Nit (C-UI-2): paths that are not a JSON list of texts are refused as bad_args, not read as
/// an empty list. Fails on the old code: the answer is an empty import.
#[test]
fn import_with_malformed_paths_is_bad_args() {
    let env = world();
    let ed = editor(&env);
    assert_eq!(
        parsed(&ed.import_flows("{not a list")),
        json!({"error": "The files to import must be a list of paths.", "code": "bad_args"})
    );
}
