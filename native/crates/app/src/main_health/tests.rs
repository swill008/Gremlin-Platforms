// SPDX-License-Identifier: GPL-3.0-only

//! The main window's Health count and the can't-send list, over a real search index and the
//! real rules, with fake program facts (vJoy turned off or on) and a main thread the test
//! drains itself.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use gremlin_core::event::InputType;
use gremlin_core::health::{broken_count, Facts};
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::search_index::{profile_rows, IndexConfig, IndexFacts};
use gremlin_core::threads::Registry;
use gremlin_core::wiring::LogicalDevice;
use gremlin_ui::backends::health::HealthFacts;

use super::*;

const REALISTIC: &str = include_str!("../../../../../test/unit/xml/profile_realistic.xml");

/// The program's facts: every vJoy is turned off (or none is).
pub(crate) struct FakeFacts {
    vjoy_off: AtomicBool,
    /// The snapshots a build took (`snapshot_for_build`), as the program's facts hand out.
    snapshots: AtomicUsize,
}

impl FakeFacts {
    pub(crate) fn new(vjoy_off: bool) -> Arc<Self> {
        Arc::new(Self {
            vjoy_off: AtomicBool::new(vjoy_off),
            snapshots: AtomicUsize::new(0),
        })
    }
}

impl Facts for FakeFacts {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        true
    }
    fn device_name(&self, _guid: &str, _held: &str) -> String {
        "Test Stick".to_owned()
    }
    fn vjoy_off(&self, _vjoy_id: u32) -> bool {
        self.vjoy_off.load(Ordering::SeqCst)
    }
    fn vjoy_claim(&self, _vjoy_id: u32) -> Claim {
        // The output module passes on the controls the driver has.
        Claim {
            buttons: (1..=8).collect(),
            axes: (1..=8).collect(),
            hats: (1..=8).collect(),
            ..Claim::default()
        }
    }
    fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: Kind) -> BTreeSet<u32> {
        (1..=8).collect()
    }
    fn xbox_pad_count(&self) -> u32 {
        1
    }
    fn xbox_pad_label(&self, _pad: u32) -> String {
        "Xbox 360 Controller".to_owned()
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _path: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::default()
    }
    fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
        String::new()
    }
}

impl UsageFacts for FakeFacts {
    /// Counts each snapshot a build takes and answers as the facts are now.
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        self.snapshots.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(Self {
            vjoy_off: AtomicBool::new(self.vjoy_off.load(Ordering::SeqCst)),
            snapshots: AtomicUsize::new(0),
        }))
    }
}

/// A main thread that runs what was posted when the test says so.
#[derive(Default)]
pub(crate) struct Queue {
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl Queue {
    pub(crate) fn drain(&self) {
        let jobs: Vec<_> = lock(&self.jobs).drain(..).collect();
        for job in jobs {
            job();
        }
    }
}

impl MainThread for Queue {
    fn is_main(&self) -> bool {
        false
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.jobs).push(job);
    }
}

fn profile() -> Profile {
    gremlin_core::profile_xml::read(REALISTIC).expect("the realistic profile")
}

/// The open profile's rows and a library copy of them (never counted).
pub(crate) fn rows(facts: &dyn UsageFacts, source: &str) -> Vec<SearchRow> {
    profile_rows(&profile(), facts, source, "Realistic", "realistic.xml", "")
}

pub(crate) struct Made {
    pub(crate) index: Arc<SearchIndex>,
    pub(crate) results: Arc<HealthResults>,
    pub(crate) facts: Arc<FakeFacts>,
    pub(crate) count: Arc<HealthCount>,
}

pub(crate) fn index_over(
    facts: &Arc<FakeFacts>,
    open: Vec<SearchRow>,
    library: Vec<SearchRow>,
) -> Made {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "gp-main-health-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).expect("a temporary profiles folder");
    let mut config = IndexConfig::new(
        move || folder.clone(),
        Arc::clone(facts) as Arc<dyn IndexFacts>,
    );
    config.registry = Box::leak(Box::new(Registry::new()));
    let index = SearchIndex::new(config);
    let open = Arc::new(Mutex::new(open));
    let library = Arc::new(Mutex::new(library));
    index.register_source("Open", Arc::new(move || Ok(lock(&open).clone())));
    index.register_source("Library", Arc::new(move || Ok(lock(&library).clone())));
    index.build_with(None);
    assert!(index.wait(Duration::from_secs(30)), "the index built");
    let results = HealthResults::new(
        Arc::clone(&index),
        Arc::clone(facts) as Arc<dyn HealthFacts>,
    );
    let count = HealthCount::new(Arc::clone(&index), Arc::clone(&results));
    Made {
        index,
        results,
        facts: Arc::clone(facts),
        count,
    }
}

pub(crate) fn replace_open(made: &Made, open: Vec<SearchRow>) {
    let open = Arc::new(Mutex::new(open));
    made.index
        .register_source("Open", Arc::new(move || Ok(lock(&open).clone())));
    made.index.build_with(None);
    assert!(made.index.wait(Duration::from_secs(30)), "built again");
}

/// The old program's count over the same rows: the open rows with a reference missing.
fn expected_not_found(rows: &[SearchRow]) -> usize {
    rows.iter()
        .filter(|r| r.source == "open" && r.references.iter().any(|x| x.missing()))
        .count()
}

#[test]
fn the_count_is_the_open_rows_not_found_as_python_counted() {
    let facts = FakeFacts::new(true);
    let open = rows(facts.as_ref(), "open");
    let library = rows(facts.as_ref(), "library");
    let want = expected_not_found(&open);
    assert!(want > 0, "the fixture has bindings to a vJoy that is off");
    let made = index_over(&facts, open.clone(), library);
    assert_eq!(made.count.count(), i32::try_from(want).unwrap());
    // The same number the control API's `state.health` reads (core's broken_count).
    let core_rows: Vec<gremlin_core::health::Row> = open
        .iter()
        .map(gremlin_ui::backends::health::health_row)
        .collect();
    assert_eq!(made.count.count() as usize, broken_count(&core_rows));
}

#[test]
fn bindings_that_are_fine_count_nothing_and_the_library_never_counts() {
    let facts = FakeFacts::new(false);
    let open = rows(facts.as_ref(), "open");
    assert_eq!(expected_not_found(&open), 0);
    // Library rows that are broken (the facts said so while the rows were made) don't count.
    let broken = FakeFacts::new(true);
    let library = rows(broken.as_ref(), "library");
    assert!(library
        .iter()
        .any(|r| r.references.iter().any(|x| x.missing())));
    let made = index_over(&facts, open, library);
    assert_eq!(made.count.count(), 0);
}

#[test]
fn the_count_follows_the_rows_and_the_facts() {
    let facts = FakeFacts::new(false);
    let made = index_over(&facts, rows(facts.as_ref(), "open"), Vec::new());
    assert_eq!(made.count.count(), 0);
    let broken = FakeFacts::new(true);
    let open = rows(broken.as_ref(), "open");
    let want = i32::try_from(expected_not_found(&open)).unwrap();
    replace_open(&made, open);
    assert_eq!(made.count.count(), want);
    replace_open(&made, Vec::new());
    assert_eq!(made.count.count(), 0);
    assert!(!made.facts.vjoy_off.load(Ordering::SeqCst));
}

#[test]
fn a_change_is_told_once_on_the_main_thread_and_following_again_replaces() {
    let facts = FakeFacts::new(true);
    let made = index_over(&facts, rows(facts.as_ref(), "open"), Vec::new());
    let main = Arc::new(Queue::default());
    let told = Arc::new(AtomicUsize::new(0));
    let emit = |told: &Arc<AtomicUsize>| -> Callback {
        let told = Arc::clone(told);
        Arc::new(move || {
            told.fetch_add(1, Ordering::SeqCst);
        })
    };
    // The results' own change notices, counted on the changing thread: one rebuild of the
    // index is two of them (it starts, then it is ready), as the old program's `health.on_changed`.
    let direct = Arc::new(AtomicUsize::new(0));
    made.results.on_changed(&emit(&direct));
    made.count
        .follow(Arc::clone(&main) as Arc<dyn MainThread>, emit(&told));
    assert_eq!(told.load(Ordering::SeqCst), 0, "nothing before a change");
    replace_open(&made, Vec::new());
    let changes = direct.load(Ordering::SeqCst);
    assert!(changes >= 1);
    assert_eq!(
        told.load(Ordering::SeqCst),
        0,
        "queued, not run on the changing thread"
    );
    main.drain();
    assert_eq!(
        told.load(Ordering::SeqCst),
        changes,
        "one notice per change"
    );
    // Following again (a second install) does not double the notices.
    made.count
        .follow(Arc::clone(&main) as Arc<dyn MainThread>, emit(&told));
    replace_open(&made, rows(facts.as_ref(), "open"));
    main.drain();
    assert_eq!(
        told.load(Ordering::SeqCst) - changes,
        direct.load(Ordering::SeqCst) - changes
    );
    // No change, no notice.
    let after = told.load(Ordering::SeqCst);
    main.drain();
    assert_eq!(told.load(Ordering::SeqCst), after);
}

#[test]
fn cant_send_lists_the_outputs_with_a_reason_and_none_when_they_can_be_sent() {
    let off = FakeFacts::new(true);
    let found = cant_send_bindings(&profile(), off.as_ref());
    assert!(
        !found.is_empty(),
        "vJoy is off: the Map to vJoy bindings can't send"
    );
    for item in &found {
        assert!(!item.text.is_empty());
        assert_eq!(item.device_name, "Test Stick");
        assert!(["axis", "button", "hat", "key", "mouse"].contains(&item.input_type.as_str()));
        let value = item.to_value();
        for key in [
            "device_guid",
            "device_name",
            "input_type",
            "input_id",
            "input_label",
            "mode",
            "text",
        ] {
            assert!(value.get(key).is_some(), "{key}");
        }
        let card = item.to_card();
        assert_eq!(
            (card.device_guid, card.input_label, card.mode, card.text),
            (
                item.device_guid.clone(),
                item.input_label.clone(),
                item.mode.clone(),
                item.text.clone()
            )
        );
    }
    let on = FakeFacts::new(false);
    assert!(cant_send_bindings(&profile(), on.as_ref()).is_empty());
}

#[test]
fn cant_send_is_the_uses_with_a_reason_a_subset_of_what_health_counts() {
    // Not one rule: Health counts rows with any missing reference (flagged or with a reason);
    // the list is the uses that send an output and say why not.
    let off = FakeFacts::new(true);
    let open = rows(off.as_ref(), "open");
    let listed = cant_send_bindings(&profile(), off.as_ref()).len();
    assert!(listed > 0);
    assert!(listed <= open.iter().map(|r| r.references.len()).sum::<usize>());
    let with_reason = open
        .iter()
        .flat_map(|r| r.references.iter())
        .filter(|x| x.role == "sends-output" && !x.why.is_empty())
        .count();
    assert_eq!(listed, with_reason);
}

#[test]
fn the_program_keeps_none_until_installed() {
    assert!(program_health().is_none());
}

/// WINDOW-SPEED (to-do 230): the program's Health count (what `state` reports) works out the
/// rules over one `AskOnce` snapshot of the facts, a call that reads the kept results takes
/// none, and the next work-out after a change takes a fresh one and sees the change. The
/// toolbar's number is the same `count()` over the kept results, so it asks nothing itself.
/// Fails on the old code: the rules asked `facts` directly (each question listed the joysticks
/// afresh in the program), so `snapshot_for_build` was never called and `snapshots` stayed 0.
#[test]
fn one_count_takes_one_snapshot_and_the_next_change_takes_a_fresh_one() {
    let facts = FakeFacts::new(false);
    let made = index_over(&facts, rows(facts.as_ref(), "open"), Vec::new());
    let taken = || facts.snapshots.load(Ordering::SeqCst);
    let before = taken();
    assert_eq!(made.count.count(), 0);
    assert_eq!(taken() - before, 1, "one count, one snapshot");
    assert_eq!(made.count.count(), 0);
    assert_eq!(taken() - before, 1, "the kept results ask nothing");
    let broken = FakeFacts::new(true);
    let open = rows(broken.as_ref(), "open");
    let want = i32::try_from(expected_not_found(&open)).unwrap();
    assert!(want > 0);
    replace_open(&made, open);
    let rebuilt = taken();
    assert_eq!(made.count.count(), want, "the next count sees the change");
    assert_eq!(taken() - rebuilt, 1, "a fresh snapshot after the change");
}

// ---- the loop check in the toolbar's number (01 S269, S270) ----------------------------------

struct FixedLoops(Vec<gremlin_core::health::loops::LoopLine>);

impl gremlin_ui::backends::health::LoopSource for FixedLoops {
    fn lines(&self) -> Vec<gremlin_core::health::loops::LoopLine> {
        self.0.clone()
    }
}

/// A profile with one control whose start fans out to the boxes `a` and `b` (the same kind, so
/// the same shown name) that loop back to each other with no Wait box.
fn looped_xml(input_type: &str, input_id: &str) -> String {
    format!(
        r#"<profile version="17"><inputs><input><device-id>11111111-1111-4111-8111-111111111111</device-id>
<input-type>{input_type}</input-type><mode>Default</mode><input-id>{input_id}</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="a"/><connect id="c2" to="b"/></binding></input></inputs>
<library>
<action id="a" type="map-to-keyboard"><connect id="c3" point="out" to="b"/></action>
<action id="b" type="map-to-keyboard"><connect id="c4" point="out" to="a"/></action>
</library><modes><mode>Default</mode></modes></profile>"#
    )
}

/// The toolbar's count and the control API's (`broken_count_of`) over one looped profile.
fn loop_numbers(xml: &str) -> (i32, usize) {
    let profile = gremlin_core::profile_xml::read(xml).expect("a looped profile");
    let facts = FakeFacts::new(false);
    let open = profile_rows(&profile, facts.as_ref(), "open", "Loops", "loops.xml", "");
    let made = index_over(&facts, open, Vec::new());
    made.results.set_loops(Arc::new(FixedLoops(
        gremlin_core::health::loops::loop_lines_of(&profile),
    )));
    let api = gremlin_core::health::broken_count_of(&profile, facts.as_ref(), &[]);
    (made.count.count(), api)
}

/// H-3: two boxes of one name in one loop give one line, so the toolbar adds 1, as the API does.
/// Fails on the first version: the finding was kept by row key, so both boxes carried it.
#[test]
fn a_loop_of_two_same_named_boxes_counts_once() {
    assert_eq!(loop_numbers(&looped_xml("button", "5")), (1, 1));
}

/// H-1: a keyboard control's loop gets its row (the ids are compared by their stable keys, not
/// by text), so the toolbar counts it as the API does. Fails on the first version: the key's id
/// text "(46, True)" never equalled the file's "302".
#[test]
fn a_loop_on_a_keyboard_key_counts_in_the_toolbar_number() {
    // 302 = scan code 46 with the extended bit (256).
    assert_eq!(loop_numbers(&looped_xml("key", "302")), (1, 1));
}

/// The box lines of a profile read with the program's rules, handed to Health as the program's
/// loop source hands them (16 S5, 04 S46).
pub(crate) struct FixedBoxes(pub(crate) Vec<gremlin_core::health::boxes::BoxLine>);

impl gremlin_ui::backends::health::LoopSource for FixedBoxes {
    fn lines(&self) -> Vec<gremlin_core::health::loops::LoopLine> {
        Vec::new()
    }
    fn box_lines(&self) -> Vec<gremlin_core::health::boxes::BoxLine> {
        self.0.clone()
    }
}

/// One button whose start reaches the box `body` (the box's settings, label and mode).
fn one_box_xml(kind: &str, body: &str) -> String {
    format!(
        r#"<profile version="17"><inputs><input><device-id>11111111-1111-4111-8111-111111111111</device-id>
<input-type>button</input-type><mode>Default</mode><input-id>4</input-id>
<binding id="11111111-0000-4000-8000-000000000001"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000001" to="aaaaaaaa-0000-4000-8000-000000000001"/></binding></input></inputs>
<library>
<action id="aaaaaaaa-0000-4000-8000-000000000001" type="{kind}">{body}<property type="string"><name>action-label</name><value>Box</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
</library><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><modes><mode>Default</mode></modes></profile>"#
    )
}

/// The toolbar's count and the checks on the open rows, for a profile read with the program's
/// rules.
fn box_numbers(xml: &str) -> (i32, Vec<String>) {
    let ctx = gremlin_core::profile_model::LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..gremlin_core::profile_model::LoadContext::default()
    };
    let model = gremlin_core::profile_model::ProfileModel::load(xml, None, &ctx).expect("loads");
    let facts = FakeFacts::new(false);
    let open = profile_rows(
        model.document(),
        facts.as_ref(),
        "open",
        "Boxes",
        "boxes.xml",
        "",
    );
    let made = index_over(&facts, open, Vec::new());
    made.results.set_loops(Arc::new(FixedBoxes(box_lines(
        model.document(),
        model.rules(),
    ))));
    let checks = made
        .index
        .rows()
        .iter()
        .filter(|r| r.source == "open")
        .flat_map(|r| made.results.findings(r))
        .map(|f| f.check.to_owned())
        .collect();
    (made.count.count(), checks)
}

/// 16 S5: a Map to vJoy whose settings can't be read (no button-inverted) is listed in Health on
/// its binding's row and counts in the toolbar's number. Fails on the old code: no such check.
#[test]
fn a_box_whose_settings_cant_be_read_is_listed_and_counts() {
    let vjoy = |extra: &str| {
        one_box_xml(
            "map-to-vjoy",
            &format!(
                "<property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
                 <property type=\"int\"><name>vjoy-input-id</name><value>1</value></property>\
                 <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>{extra}"
            ),
        )
    };
    let (count, checks) = box_numbers(&vjoy(""));
    assert!(checks.iter().any(|c| c == "unreadableBox"), "{checks:?}");
    assert_eq!(
        checks.iter().filter(|c| *c == "unreadableBox").count(),
        1,
        "one line"
    );
    let (whole, whole_checks) = box_numbers(&vjoy(
        "<property type=\"bool\"><name>button-inverted</name><value>False</value></property>",
    ));
    assert!(!whole_checks.iter().any(|c| c == "unreadableBox"));
    assert_eq!(count, whole + 1, "the line counts in the toolbar's number");
}

/// 04 S46: a Change Mode Switch with no mode is kept (not unfinished), listed in Health on its
/// binding's row and counted in the toolbar's number; a Previous needs no mode and is not.
/// Fails on the old code: no such check.
#[test]
fn a_change_mode_switch_with_no_mode_is_listed_and_counts() {
    let change = |kind: &str| {
        one_box_xml(
            "change-mode",
            &format!(
                "<property type=\"string\"><name>change-type</name><value>{kind}</value></property>"
            ),
        )
    };
    let (count, checks) = box_numbers(&change("Switch"));
    assert_eq!(
        checks.iter().filter(|c| *c == "noModeChosen").count(),
        1,
        "{checks:?}"
    );
    let (none, back) = box_numbers(&change("Previous"));
    assert!(!back.iter().any(|c| c == "noModeChosen"), "{back:?}");
    assert_eq!(count, none + 1, "the line counts in the toolbar's number");
}

/// An open-profile holder the test fills after the index was built.
#[derive(Default)]
pub(crate) struct Holder {
    profile: Mutex<Option<gremlin_core::profile_model::ProfileModel>>,
}

impl gremlin_core::library_profiles::OpenProfile for Holder {
    fn with(&self, f: &mut dyn FnMut(Option<&mut gremlin_core::profile_model::ProfileModel>)) {
        f(lock(&self.profile).as_mut());
    }
}

/// A ready index with no open profile, a holder, and a fake clock that never fires the follow
/// timer: `open_new_profile` then puts the realistic profile in the holder and sends the
/// notice, so the new rows are waiting out the 300 ms.
pub(crate) fn pending_notice_over(facts: &Arc<FakeFacts>) -> (Made, impl Fn()) {
    let holder = Arc::new(Holder::default());
    let folder =
        std::env::temp_dir().join(format!("gp-main-health-pending-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary profiles folder");
    let mut config = IndexConfig::new(
        move || folder.clone(),
        Arc::clone(facts) as Arc<dyn IndexFacts>,
    );
    config.registry = Box::leak(Box::new(Registry::new()));
    config.clock = Arc::new(gremlin_core::clock::VirtualClock::starting_now());
    config.open = Some(Arc::clone(&holder) as Arc<dyn gremlin_core::library_profiles::OpenProfile>);
    let index = SearchIndex::new(config);
    index.build_with(None);
    assert!(index.wait(Duration::from_secs(30)), "the index built");
    let results = HealthResults::new(
        Arc::clone(&index),
        Arc::clone(facts) as Arc<dyn HealthFacts>,
    );
    let count = HealthCount::new(Arc::clone(&index), Arc::clone(&results));
    let notice_index = Arc::clone(&index);
    let open_new_profile = move || {
        let model = gremlin_core::profile_model::ProfileModel::load(
            REALISTIC,
            None,
            &gremlin_core::profile_model::LoadContext::default(),
        )
        .expect("the realistic profile");
        *lock(&holder.profile) = Some(model);
        notice_index.profile_notice();
    };
    (
        Made {
            index,
            results,
            facts: Arc::clone(facts),
            count,
        },
        open_new_profile,
    )
}

/// Right after a profile notice (`profile.load`), the toolbar number is the new profile's, not
/// the one before's: `count` settles the waiting rebuild. Fails on the old code: `count` read
/// the open rows as they were before the 300 ms, so it was 0 for the profile just opened.
#[test]
fn the_count_settles_a_waiting_notice_first() {
    let facts = FakeFacts::new(true);
    let (made, open_new_profile) = pending_notice_over(&facts);
    assert_eq!(made.count.count(), 0, "no profile is open yet");
    open_new_profile();
    assert!(
        made.count.count() > 0,
        "the new profile's finding, not the old 0"
    );
}

/// `health.list` right after a notice lists the new profile's rows, as `count` does.
#[test]
fn open_findings_settles_a_waiting_notice_first() {
    let facts = FakeFacts::new(true);
    let (made, open_new_profile) = pending_notice_over(&facts);
    assert!(made.count.open_findings().unwrap().is_empty());
    open_new_profile();
    assert!(!made.count.open_findings().unwrap().is_empty());
}

/// 04 S46: a Change Mode (version 17 file, read by the program's rules) that names modes the
/// profile doesn't have is listed in Health on its binding's row with the sentence of the box's
/// own warning, and counts in the toolbar's number; one that names only a mode the profile has
/// is not. Fails on the old code: no such check, `health.list` answered 0.
#[test]
fn a_change_mode_naming_missing_modes_is_listed_and_counts() {
    let change = |names: &[&str]| {
        let targets: String = names
            .iter()
            .map(|n| {
                format!(
                    "<target-mode><property type=\"string\"><name>name</name><value>{n}</value></property></target-mode>"
                )
            })
            .collect();
        one_box_xml(
            "change-mode",
            &format!(
                "<property type=\"string\"><name>change-type</name><value>Cycle</value></property>{targets}"
            ),
        )
    };
    let (none, back) = box_numbers(&change(&["Default"]));
    assert!(!back.iter().any(|c| c == "modeNotInProfile"), "{back:?}");
    let (count, checks) = box_numbers(&change(&["Default", "Gone A", "Gone B"]));
    assert_eq!(
        checks.iter().filter(|c| *c == "modeNotInProfile").count(),
        1,
        "{checks:?}"
    );
    assert_eq!(count, none + 1, "the line counts in the toolbar's number");
    // The words: the box warning's own sentence, from the one owner.
    let xml = change(&["Gone A", "Gone B"]);
    let profile = gremlin_core::profile_xml::read(&xml).unwrap();
    let lines = box_lines(&profile, None);
    let found = gremlin_core::health::box_findings(&lines);
    assert_eq!(
        found[0].why,
        "Modes 'Gone A' and 'Gone B' aren't in this profile. Make them in Manage Modes or pick another mode."
    );
}

/// 04 S111 (to-do 272 L25 a, the user: "approved"): a leader with both ends free, which no
/// binding reaches, is a line on the open profile's "in Default" row: it adds one to the toolbar's
/// number, while the binding's own row is as it was. Fails on the old code: such a part had no
/// row, so the number stayed the same (gap G-04-UNFINISHED-NO-ROW).
#[test]
fn a_part_no_binding_reaches_is_on_its_modes_row_and_counts() {
    let xml = one_box_xml("description", "").replace(
        "</profile>",
        r#"<leaders><leader id="c8" out-x="10" out-y="20" in-x="200" in-y="20"/></leaders></profile>"#,
    );
    let (without, before) = box_numbers(&one_box_xml("description", ""));
    let (count, checks) = box_numbers(&xml);
    assert_eq!(count, without + 1, "{checks:?}");
    assert_eq!(checks, before, "the binding's row is as it was");
}
