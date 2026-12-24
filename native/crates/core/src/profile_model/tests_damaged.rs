// SPDX-License-Identifier: GPL-3.0-only

//! Damaged files (the damaged-file study, findings/q3-damaged-files.md; post-C batch 1): each
//! test opens the study's smallest file for its fault. The lead's rule: "nothing is lost or
//! changed silently".

use super::*;
use crate::device_pack::xml_error::{plain_read_reason, FileKind};
use crate::error::NESTED_TOO_DEEPLY_SENTENCE;
use crate::flow::xml::{connections_of, lane_of};
use crate::profile_xml::{Binding, MAX_DEPTH};

/// What a file that didn't open says: the load's own text and the window's sentence.
fn refusal(text: &str) -> (String, String) {
    let error = ProfileModel::load_python(text, None, &LoadContext::default())
        .expect_err("the file is refused");
    let window = plain_read_reason(FileKind::Profile, &error.to_string());
    (error.detail().to_owned(), window)
}

/// A version 17 profile whose one box holds `levels` nested `<n>` elements (the root is level
/// 1, `<library>` 2, the box 3).
fn nested(levels: usize) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs/><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         </settings><library><action id=\"33333333-3333-4333-8333-333333333333\" \
         type=\"description\"><lane mode=\"Default\"/>{}{}</action></library><modes>\
         <mode>Default</mode></modes><scripts/><devices/></profile>",
        "<n>".repeat(levels),
        "</n>".repeat(levels)
    )
}

/// Runs `f` on a thread with Windows' main-thread stack (1 MB, the program sets no other size).
/// The wait is a hang backstop only: a stack overflow under Wine never returns.
fn on_a_1_mb_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    crate::threads::on_stack_of(1 << 20, std::time::Duration::from_secs(120), f)
        .expect("the read did not finish on a 1 MB stack (a stack overflow)")
}

/// F7 (H12, 3,000 levels in one box): the reader refuses the file with "This file is nested
/// too deeply to read." on Windows' 1 MB main-thread stack, and the window says that sentence;
/// it never overflows the stack. Old code: the thread overflowed at about 2,500 levels.
#[test]
fn a_file_nested_too_deeply_is_refused_on_a_1_mb_stack() {
    let (detail, window, read) = on_a_1_mb_stack(|| {
        let text = include_str!("testdata/q3_h12_deep_nesting_3000.xml");
        let (detail, window) = refusal(text);
        (
            detail,
            window,
            profile_xml::read(text).unwrap_err().to_string(),
        )
    });
    assert_eq!(detail, "This file is nested too deeply to read.");
    assert_eq!(window, "This file is nested too deeply to read.");
    assert_eq!(read, NESTED_TOO_DEEPLY_SENTENCE);
}

/// F7: the limit is [`MAX_DEPTH`] levels: a file that deep opens, is saved and opens again on a
/// 1 MB stack; one level more is refused.
#[test]
fn a_file_at_the_depth_limit_opens_and_one_level_more_is_refused() {
    let (saved, refused) = on_a_1_mb_stack(|| {
        let deepest = nested(MAX_DEPTH - 3);
        let model = ProfileModel::load(&deepest, None, &LoadContext::default()).unwrap();
        let saved = model.xml_text();
        let again = ProfileModel::load(&saved, None, &LoadContext::default()).unwrap();
        assert_eq!(again.xml_text(), saved);
        (saved, refusal(&nested(MAX_DEPTH - 2)).0)
    });
    // The innermost is written empty, `<n/>`.
    assert_eq!(
        saved.matches("<n>").count() + saved.matches("<n/>").count(),
        MAX_DEPTH - 3
    );
    assert_eq!(refused, NESTED_TOO_DEEPLY_SENTENCE);
}

/// F6, the reader's side (H6: a version 17 body that says version 16): opening it says "This
/// file says version 16 but is already in the new layout." (the one sentence the converter
/// says too), not the old-layout sentence, and the window shows it; the file is byte-identical
/// afterwards. Old code: "This file uses the old layout. Update it to open it.".
#[test]
fn a_new_layout_file_that_says_version_16_is_named_so_and_left_as_it_is() {
    let bytes = include_bytes!("testdata/q3_h6_v17_marked_16.xml");
    let dir = std::env::temp_dir().join(format!("gremlin-q3-h6-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("h6.xml");
    std::fs::write(&path, bytes).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let (detail, window) = refusal(&text);
    let sentence = crate::error::already_new_layout_sentence(16);
    assert_eq!(
        sentence,
        "This file says version 16 but is already in the new layout."
    );
    assert_eq!(detail, sentence);
    assert_eq!(window, sentence);
    let read = profile_xml::read(&text).unwrap_err();
    assert!(!read.is_old_layout(), "{read}");
    assert_eq!(read.to_string(), sentence);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// F6: a file that says 14, 15 or 16 with the old shape, or with neither shape, is still the
/// old layout; a box's `<connect>` or `<lane>` is the new shape as much as a `<binding>` is.
#[test]
fn only_the_new_shape_without_the_old_one_gets_the_new_layout_sentence() {
    let old_list = "<inputs><input><device-id>d</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><action-configuration>\
        <root-action>r</root-action><behavior>button</behavior></action-configuration>\
        <binding id=\"s\"><behavior>button</behavior></binding></input></inputs>";
    for text in [
        "<profile version=\"16\"><inputs/><library/></profile>".to_owned(),
        format!("<profile version=\"15\">{old_list}</profile>"),
    ] {
        let error = profile_xml::read(&text).unwrap_err();
        assert!(error.is_old_layout(), "{text}: {error}");
    }
    for (version, library) in [
        (
            14,
            "<action id=\"a\" type=\"x\"><lane mode=\"Default\"/></action>",
        ),
        (
            15,
            "<action id=\"a\" type=\"x\"><connect id=\"c\" to=\"a\"/></action>",
        ),
    ] {
        let text = format!("<profile version=\"{version}\"><library>{library}</library></profile>");
        let error = profile_xml::read(&text).unwrap_err();
        assert_eq!(
            error.to_string(),
            crate::error::already_new_layout_sentence(version),
            "{text}"
        );
    }
}

fn load(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
}

/// The saved text opens with no load warning and saves the same again (the mend is in the
/// file now; the study's `save:unstable` is gone).
fn assert_stable(saved: &str) {
    let again = load(saved);
    assert!(
        again.load_warnings().is_empty(),
        "{:?}",
        again.load_warnings()
    );
    assert_eq!(again.xml_text(), saved);
}

const BOX_A: &str = "bbbbbbbb-0000-4000-8000-00000000000a";
const BOX_B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const START: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// F1 (H1: two starts with one id, start 1 to box A, start 2 to box B): both are kept, the
/// second start gets a fresh id, and the load says so in one line. Old code: no warning, and
/// the save left box A out with start 1's connection.
#[test]
fn two_starts_with_one_id_are_both_kept_and_said_once() {
    let model = load(include_str!("testdata/q3_h1_two_starts_one_id.xml"));
    assert_eq!(
        model.load_warnings(),
        [
            "1 box or connection had the same id as another; it was given a new id and kept: \
          Button 2 (Default)."
        ]
    );
    let starts: Vec<&Binding> = model
        .document()
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .collect();
    assert_eq!(starts[0].id, START);
    assert_ne!(starts[1].id, START);
    assert_eq!(starts[1].connections[0].from, starts[1].id);
    let saved = model.xml_text();
    for id in [BOX_A, BOX_B] {
        assert!(saved.contains(&format!("<action id=\"{id}\"")), "{saved}");
        assert!(saved.contains(&format!("to=\"{id}\"")), "{saved}");
    }
    assert_stable(&saved);
}

/// F2 (H2: start S to box A, and a box whose id is also S, with a connection to box B and a
/// lane): the box gets a fresh id and everything is kept. Old code: box A was left out at save.
#[test]
fn a_box_with_a_starts_id_gets_a_fresh_id_and_the_starts_boxes_stay() {
    let model = load(include_str!("testdata/q3_h2_box_with_a_starts_id.xml"));
    assert_eq!(
        model.load_warnings(),
        [
            "1 box or connection had the same id as another; it was given a new id and kept: \
          Description."
        ]
    );
    let doc = model.document();
    assert_eq!(doc.inputs[0].bindings[0].id, START);
    assert_eq!(doc.library.len(), 3);
    let moved = &doc.library[1];
    assert_ne!(moved.attribute("id"), Some(START));
    assert!(lane_of(moved).is_some());
    let saved = model.xml_text();
    assert!(
        saved.contains(&format!("<action id=\"{BOX_A}\"")),
        "{saved}"
    );
    assert!(
        saved.contains(&format!("<action id=\"{BOX_B}\"")),
        "{saved}"
    );
    assert!(saved.contains(&format!("to=\"{BOX_B}\"")), "{saved}");
    assert_eq!(saved.matches(START).count(), 1, "{saved}");
    assert_stable(&saved);
}

/// F3 (H3: box A holds a connection to box B and, with the same id, one to a missing box):
/// the second gets a fresh id, and only the dangling one is left out. Old code: the connection
/// to B was removed, B was left out at save and the dangling one was written.
#[test]
fn only_the_dangling_one_of_two_connections_with_one_id_is_left_out() {
    let model = load(include_str!(
        "testdata/q3_h3_same_connect_id_one_dangling.xml"
    ));
    assert_eq!(
        model.load_warnings(),
        [
            "1 box or connection had the same id as another; it was given a new id and kept: \
             Button 1 (Default).",
            "1 connection to a box this profile doesn't have was left out: Button 1 (Default)."
        ]
    );
    let a = model.document().action(BOX_A).unwrap();
    let to: Vec<String> = connections_of(a).into_iter().map(|c| c.to).collect();
    assert_eq!(to, [BOX_B]);
    let saved = model.xml_text();
    assert!(
        saved.contains(&format!("<action id=\"{BOX_B}\"")),
        "{saved}"
    );
    assert!(!saved.contains("dddddddd"), "{saved}");
    assert_stable(&saved);
}

/// F1-F3: the connections that name a box given a fresh id follow it (a `to` names only a box);
/// a start's repeated connection id gets a fresh one too; the plural line names each control
/// once. A `<lane binding>` names the start and stays with it.
#[test]
fn connections_follow_a_box_given_a_fresh_id_and_a_starts_repeated_connection_id_moves() {
    let stick = "11111111-1111-4111-8111-111111111111";
    let text = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{stick}\
         </device-id><input-type>button</input-type><mode>Default</mode><input-id>4</input-id>\
         <binding id=\"s\"><behavior>button</behavior><connect id=\"c1\" to=\"x\"/>\
         <connect id=\"c1\" to=\"y\"/></binding></input></inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05\
         </macro-default-delay></settings><library>\
         <action id=\"x\" type=\"zz\"><connect id=\"c2\" point=\"out\" to=\"s\"/></action>\
         <action id=\"s\" type=\"zz\"/><action id=\"y\" type=\"zz\"/>\
         <action id=\"w\" type=\"zz\"><lane mode=\"Default\" binding=\"s\"/></action>\
         </library><modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    );
    let model = load(&text);
    assert_eq!(
        model.load_warnings(),
        [
            "2 boxes or connections had the same id as others; they were given new ids and kept: \
          Button 4 (Default)."
        ]
    );
    let doc = model.document();
    let start = &doc.inputs[0].bindings[0];
    assert_eq!(start.id, "s");
    assert_eq!(start.connections[0].id, "c1");
    assert_ne!(start.connections[1].id, "c1");
    let moved = doc.library[1].attribute("id").unwrap().to_owned();
    assert_ne!(moved, "s");
    let x = connections_of(doc.action("x").unwrap());
    assert_eq!(x[0].to, moved);
    assert_eq!(
        lane_of(doc.action("w").unwrap())
            .unwrap()
            .binding
            .as_deref(),
        Some("s")
    );
    let saved = model.xml_text();
    assert!(
        saved.contains(&format!("<action id=\"{moved}\"")),
        "{saved}"
    );
    assert_stable(&saved);
}

/// F4 (H4: a start's only connection names a missing box, and the boxes A -> B have no lane):
/// A and B are kept, A in the first mode's lane with no binding (16 S316's form) and B after
/// it, and the missing-connection line says the boxes were kept. Old code: the line named only
/// the connection, and the save left A and B out.
#[test]
fn boxes_a_broken_connection_cut_off_are_kept_and_named() {
    let mut model = load(include_str!(
        "testdata/q3_h4_broken_connection_cuts_off_boxes.xml"
    ));
    assert_eq!(
        model.load_warnings(),
        [
            "1 connection to a box this profile doesn't have was left out: Button 1 (Default). \
          The boxes it cut off were kept: Description, Description."
        ]
    );
    let doc = model.document();
    let lane = lane_of(doc.action(BOX_A).unwrap()).unwrap();
    assert_eq!((lane.mode.as_str(), lane.binding), ("Default", None));
    assert!(lane_of(doc.action(BOX_B).unwrap()).is_none());
    let saved = model.xml_text();
    for id in [BOX_A, BOX_B] {
        assert!(saved.contains(&format!("<action id=\"{id}\"")), "{saved}");
    }
    assert!(!saved.contains("dddddddd"), "{saved}");
    assert!(!model.has_unsaved_changes());
    assert_stable(&saved);
}

/// F4 (H5: one box, no lane, nothing reaches it, no broken connection): it is kept in the first
/// mode's lane and named in a line of its own. Old code: no word, and the save left it out.
#[test]
fn a_box_nothing_reaches_without_a_lane_is_kept_and_named() {
    let model = load(include_str!(
        "testdata/q3_h5_box_with_no_lane_nothing_reaches.xml"
    ));
    assert_eq!(
        model.load_warnings(),
        ["1 box that nothing reaches was kept: Description."]
    );
    let saved = model.xml_text();
    assert!(
        saved.contains(&format!("<action id=\"{BOX_A}\"")),
        "{saved}"
    );
    assert!(saved.contains("<lane mode=\"Default\"/>"), "{saved}");
    assert_stable(&saved);
}

/// F4: the plural forms; a loop of boxes nothing reaches gets one lane (its first box, in
/// library order); the lane is the profile's FIRST mode.
#[test]
fn several_cut_off_boxes_and_a_loop_of_them_are_kept_with_one_lane_each_part() {
    let stick = "11111111-1111-4111-8111-111111111111";
    let library = "<action id=\"p\" type=\"zz\"><connect id=\"c1\" point=\"out\" to=\"q\"/>\
                   </action><action id=\"q\" type=\"zz\"><connect id=\"c2\" point=\"out\" \
                   to=\"p\"/></action><action id=\"r\" type=\"zz\"/>";
    let text = |inputs: &str| {
        format!(
            "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs><settings>\
             <startup-mode>Last Active</startup-mode><macro-default-delay>0.05\
             </macro-default-delay></settings><library>{library}</library><modes>\
             <mode>Combat</mode><mode>Default</mode></modes><scripts/><devices/></profile>"
        )
    };
    let model = load(&text(""));
    assert_eq!(
        model.load_warnings(),
        ["3 boxes that nothing reaches were kept: zz, zz, zz."]
    );
    let doc = model.document();
    let laned: Vec<&str> = ["p", "q", "r"]
        .into_iter()
        .filter(|id| lane_of(doc.action(id).unwrap()).is_some())
        .collect();
    assert_eq!(laned, ["p", "r"]);
    assert_eq!(lane_of(doc.action("p").unwrap()).unwrap().mode, "Combat");
    assert_stable(&model.xml_text());
    let broken = format!(
        "<input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default\
         </mode><input-id>5</input-id><binding id=\"s\"><behavior>button</behavior>\
         <connect id=\"c3\" to=\"gone\"/><connect id=\"c4\" to=\"gone2\"/></binding></input>"
    );
    let model = load(&text(&broken));
    assert_eq!(
        model.load_warnings(),
        [
            "2 connections to boxes this profile doesn't have were left out: Button 5 (Default). \
          The boxes they cut off were kept: zz, zz, zz."
        ]
    );
    assert_stable(&model.xml_text());
}

/// F1-F3, the lead's call: two boxes with one id stay refused, even when a start has that id
/// too (the repair leaves such an id alone, so the load still refuses it).
#[test]
fn two_boxes_with_one_id_are_still_refused_even_when_a_start_has_it() {
    let stick = "11111111-1111-4111-8111-111111111111";
    let text = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{stick}\
         </device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s\"><behavior>button</behavior><connect id=\"c\" to=\"s\"/></binding>\
         </input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><library>\
         <action id=\"s\" type=\"zz\"/><action id=\"s\" type=\"zz\"/></library><modes>\
         <mode>Default</mode></modes><scripts/><devices/></profile>"
    );
    let error = ProfileModel::load(&text, None, &LoadContext::default())
        .err()
        .map(|e| e.to_string());
    assert_eq!(
        error.as_deref(),
        Some("Duplicate library action entry with id 's'")
    );
}

/// The process log's lines that hold `text` (lines from every test: only distinctive text).
fn logged(text: &str) -> bool {
    crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains(text))
}

/// F1-F3 on a kept copy (Restore, Undo of a removal: `put_input`): two starts with one id in the
/// copy (H1's damage, in one input) are both put back, the second with a fresh id, and the
/// lead's line goes to the log (a kept copy has no notice of its own). Old code: both starts
/// kept one id, so the save left the first start's box out.
#[test]
fn a_kept_copy_with_two_starts_of_one_id_puts_both_back() {
    // The test log records from its first use: before the code under test logs (alone too).
    crate::log::tests::test_log();
    let stick = "11111111-1111-4111-8111-111111111111";
    let mut model = load(include_str!(
        "testdata/q3_h5_box_with_no_lane_nothing_reaches.xml"
    ));
    let key = InputKey::new(stick, InputType::JoystickButton, 17, "Default");
    let start = |n: u32| {
        format!(
            "<binding id=\"{START}\"><behavior>button</behavior><connect id=\"c{n}\" \
             to=\"kept-{n}\"/></binding>"
        )
    };
    let snapshot = InputSnapshot {
        input: format!(
            "<input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default\
             </mode><input-id>17</input-id>{}{}</input>",
            start(1),
            start(2)
        ),
        actions: (1..=2)
            .map(|n| format!("<action id=\"kept-{n}\" type=\"zz\"/>"))
            .collect(),
    };
    model.put_input(&key, Some(&snapshot), false).unwrap();
    let ids: Vec<String> = model
        .input(&key)
        .unwrap()
        .bindings
        .iter()
        .map(|b| b.id.clone())
        .collect();
    assert_eq!(ids[0], START);
    assert_ne!(ids[1], START);
    let saved = model.xml_text();
    for n in 1..=2 {
        assert!(
            saved.contains(&format!("<action id=\"kept-{n}\"")),
            "{saved}"
        );
    }
    assert!(logged(
        "1 box or connection had the same id as another; it was given a new id and kept: \
         Button 17 (Default)."
    ));
}

/// F1-F3 on the blocks a Device Pack, a Library copy or a control API import adds
/// (`add_inputs`): two starts with one id and a box with that id too (H1's and H2's damage)
/// are all added, the later ones with fresh ids, and the lead's line comes back for the
/// import's notice and is logged once. Old code: the two starts kept one id (both got the same new one), so the
/// save left the first start's box out.
#[test]
fn added_blocks_with_two_starts_of_one_id_and_a_box_of_that_id_keep_them_all() {
    // The test log records from its first use: before the code under test logs (alone too).
    crate::log::tests::test_log();
    let stick = "11111111-1111-4111-8111-111111111111";
    let mut model = load(include_str!(
        "testdata/q3_h5_box_with_no_lane_nothing_reaches.xml"
    ));
    let input = |n: u32| {
        format!(
            "<input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default\
             </mode><input-id>{n}</input-id><binding id=\"{START}\"><behavior>button</behavior>\
             <connect id=\"c{n}\" to=\"added-{n}\"/></binding></input>"
        )
    };
    let actions: Vec<String> = (21..=22)
        .map(|n| format!("<action id=\"added-{n}\" type=\"zz\"/>"))
        .chain([format!(
            "<action id=\"{START}\" type=\"zz\"><lane mode=\"Default\"/></action>"
        )])
        .collect();
    let added = model
        .add_inputs(stick, &[input(21), input(22)], &actions, &HashSet::new())
        .unwrap();
    let starts: Vec<String> = added
        .keys
        .iter()
        .map(|key| model.input(key).unwrap().bindings[0].id.clone())
        .collect();
    assert_ne!(starts[0], starts[1]);
    let saved = model.xml_text();
    for n in 21..=22 {
        assert!(
            saved.contains(&format!("<action id=\"added-{n}\"")),
            "{saved}"
        );
    }
    assert_eq!(saved.matches("type=\"zz\"").count(), 3, "{saved}");
    assert_eq!(
        added.fresh_line.as_deref(),
        Some(
            "2 boxes or connections had the same id as others; they were given new ids and \
             kept: Button 22 (Default), zz."
        )
    );
    assert!(logged(added.fresh_line.as_deref().unwrap()));
}

/// N3 (ids are canonical on every way in): the duplicate-id repair's fresh ids come from the
/// file, so two opens of one damaged file give the same ids, and so do two reads of one kept
/// copy or one set of added blocks. Before (random fresh ids) each open gave others.
#[test]
fn two_opens_of_a_damaged_file_give_the_same_ids() {
    for text in [
        include_str!("testdata/q3_h1_two_starts_one_id.xml"),
        include_str!("testdata/q3_h2_box_with_a_starts_id.xml"),
        include_str!("testdata/q3_h3_same_connect_id_one_dangling.xml"),
    ] {
        let (first, second) = (load(text), load(text));
        assert!(!first.load_warnings().is_empty());
        assert_eq!(first.xml_text(), second.xml_text());
    }
    let stick = "11111111-1111-4111-8111-111111111111";
    let copy = InputSnapshot {
        input: format!(
            "<input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default\
             </mode><input-id>18</input-id><binding id=\"{START}\"><behavior>button</behavior>\
             </binding><binding id=\"{START}\"><behavior>button</behavior></binding></input>"
        ),
        actions: Vec::new(),
    };
    let ids = || {
        check_snapshot(&copy)
            .unwrap()
            .1
            .bindings
            .iter()
            .map(|b| b.id.clone())
            .collect::<Vec<_>>()
    };
    assert_ne!(ids()[0], ids()[1]);
    assert_eq!(ids(), ids());
}

/// H9 (the lead, 2026-12-24): W1's load warnings declare their kind where they are made, so the
/// converter's read-back blocks on each of them: the fresh ids (H1) and boxes kept with a lane
/// (H5) are repairs, a connection left out (H3, and H4 with the boxes it cut off) is a drop.
#[test]
fn the_damaged_file_warnings_declare_their_kind() {
    let kinds = |text: &str| -> Vec<WarningKind> {
        load(text)
            .load_warnings_with_kinds()
            .iter()
            .map(LoadWarning::kind)
            .collect()
    };
    assert_eq!(
        kinds(include_str!("testdata/q3_h1_two_starts_one_id.xml")),
        [WarningKind::Repaired]
    );
    let h3 = kinds(include_str!(
        "testdata/q3_h3_same_connect_id_one_dangling.xml"
    ));
    assert!(h3.contains(&WarningKind::Dropped), "{h3:?}");
    assert_eq!(
        kinds(include_str!(
            "testdata/q3_h4_broken_connection_cuts_off_boxes.xml"
        )),
        [WarningKind::Dropped]
    );
    assert_eq!(
        kinds(include_str!(
            "testdata/q3_h5_box_with_no_lane_nothing_reaches.xml"
        )),
        [WarningKind::Repaired]
    );
}

/// The kept-box line's names (the lead, W3d): a box is named by its own label, else its kind's
/// shown name ("Map to vJoy"), never the type tag. Old code: "1 box that nothing reaches was
/// kept: map-to-vjoy."
#[test]
fn a_kept_box_with_no_label_is_named_by_its_kinds_shown_name() {
    let model = load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library><action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>2</value></property></action></library><inputs/></profile>",
    );
    assert_eq!(
        model.load_warnings(),
        ["1 box that nothing reaches was kept: Map to vJoy."]
    );
}

/// rv4-N1 (the lead: one box-naming rule): a box nothing reaches, with no label and a
/// connection to a box the file lacks, is named the same way in both halves of the one load
/// line, by its kind's shown name. Old code (17dbaf1f3): "...left out: map-to-vjoy. The box it
/// cut off was kept: Map to vJoy."
#[test]
fn one_load_line_names_a_box_one_way() {
    let model = load(
        "<profile version=\"17\"><inputs/><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id=\"cccccccc-0000-4000-8000-00000000000c\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>1</value></property><connect id=\"dddddddd-0000-4000-8000-00000000000d\" to=\"eeeeeeee-0000-4000-8000-00000000000e\"/></action></library><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
    );
    let all = model.load_warnings().join(" | ");
    assert!(!all.contains("map-to-vjoy"), "{all}");
    assert!(all.contains("left out: Map to vJoy."), "{all}");
    assert!(all.contains("was kept: Map to vJoy."), "{all}");
}

const LOGICAL_UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// A profile whose Condition (on Button 1) and Macro step (on Button 2) name Logical Device
/// Button 7 by the uid `uid`, written as given.
fn logical_uid_profile(uid: &str) -> String {
    let on_button_7 = "<property type=\"input_type\"><name>input-type</name><value>button\
                       </value></property><property type=\"int\"><name>input-id</name><value>7\
                       </value></property>";
    let condition = format!(
        "<action id=\"33333333-3333-4333-8333-000000000000\" type=\"condition\"><condition>\
         <property type=\"string\"><name>condition-type</name><value>logical_device</value>\
         </property>{on_button_7}<property type=\"string\"><name>uid</name><value>{uid}\
         </value></property></condition></action>"
    );
    let step = format!(
        "<action id=\"33333333-3333-4333-8333-000000000001\" type=\"macro\"><macro-action \
         type=\"logical-device\" uid=\"{uid}\">{on_button_7}</macro-action></action>"
    );
    let input = |number: u32, to: &str| {
        format!(
            "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button\
             </input-type><mode>Default</mode><input-id>{number}</input-id><binding \
             id=\"44444444-4444-4444-8444-00000000000{number}\"><behavior>button</behavior>\
             <connect id=\"55555555-5555-4555-8555-00000000000{number}\" to=\"{to}\"/></binding>\
             </input>"
        )
    };
    format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default\
         </mode></modes><library>{condition}{step}</library><inputs>{}{}</inputs></profile>",
        input(1, "33333333-3333-4333-8333-000000000000"),
        input(2, "33333333-3333-4333-8333-000000000001"),
    )
}

/// The Logical uids the profile's Condition and Macro step hold, as the Run reads them.
fn logical_uids_held(model: &ProfileModel) -> [String; 2] {
    let condition = model
        .library()
        .iter()
        .find(|a| a.attribute("type") == Some("condition"))
        .and_then(|a| a.child("condition"))
        .and_then(|c| crate::action_write::first_property(c, "uid"))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap();
    let step = model
        .library()
        .iter()
        .find(|a| a.attribute("type") == Some("macro"))
        .and_then(|a| a.child("macro-action"))
        .and_then(|s| s.attribute("uid"))
        .unwrap()
        .to_owned();
    [condition, step]
}

/// Whether the editor's lookup (`LogicalRows::resolve_reference`) and the Run's
/// (`wiring::LogicalDevice::resolve`) both find Button 7 by `uid`, over rows loaded from a
/// Logical Device file whose Button 7 has the uid `row_uid`, as written.
#[track_caller]
fn assert_both_find(uid: &str, row_uid: &str) {
    let button = InputType::JoystickButton;
    let row = serde_json::json!({"type": "button", "id": 7, "label": "", "uid": row_uid});
    let mut rows = crate::logical_rows::LogicalRows::new(
        std::sync::Arc::new(|| "fresh".to_owned()),
        Default::default(),
    );
    rows.load_dict(
        &serde_json::json!({"controls": [row.clone()], "groups": []}),
        true,
    );
    let (run, _) = crate::wiring::LogicalDevice::from_rows(&[row]);
    assert_eq!(
        rows.resolve_reference(Some(uid), Some(button), Some(7)).0,
        Some(crate::logical_rows::Ident::new(button, 7)),
        "the editor, {uid} against {row_uid}"
    );
    assert_eq!(
        run.resolve(uid, button, 7),
        Some((button, 7)),
        "the Run, {uid} against {row_uid}"
    );
}

/// C3 (Q3c, the lead: the one id owner of every way in): a profile whose Condition and Macro
/// step name a Logical Device uid in capitals opens with the uid in the one canonical (lower)
/// case, so the editor's lookup and the Run's find the input the Logical Device file has. Old
/// code: the boxes kept the capitals, and both exact lookups found nothing. A uid's text changes
/// only when its case differs; that is not a fresh id, so nothing is said.
#[test]
fn a_logical_uid_in_capitals_opens_in_the_canonical_case_and_finds_its_input() {
    let capitals = LOGICAL_UID.to_uppercase();
    let model = load(&logical_uid_profile(&capitals));
    assert!(
        model
            .load_warnings()
            .iter()
            .all(|w| !w.contains("given a new id")),
        "{:?}",
        model.load_warnings()
    );
    for written in logical_uids_held(&model) {
        assert_both_find(&written, LOGICAL_UID);
        assert_eq!(written, LOGICAL_UID);
    }
    let saved = model.xml_text();
    assert!(!saved.contains(&capitals), "{saved}");
}

/// C3 follow-up (the lead: "the Logical Device file's two loads lower their row uids too,
/// through the same one owner"): an action and its row match whatever case the Logical Device
/// file and the profile used. Fails on 2ed10b224: a row written in capitals (a hand edit) no
/// longer matched the action the load had lowered, nor a lower-case one.
#[test]
fn an_action_and_its_logical_row_match_whatever_case_either_file_used() {
    let mixed = "AaAaAaAa-0000-4000-8000-000000000001";
    for profile_uid in [LOGICAL_UID.to_uppercase(), LOGICAL_UID.to_owned()] {
        let model = load(&logical_uid_profile(&profile_uid));
        for written in logical_uids_held(&model) {
            for row_uid in [LOGICAL_UID.to_uppercase().as_str(), LOGICAL_UID, mixed] {
                assert_both_find(&written, row_uid);
            }
        }
    }
}

// ---- History input restores (the damaged-file study Q3c, findings/q3c-damaged-files.md) ------

const Q3C_OPEN: &str = include_str!("testdata/q3c_h_open_profile.xml");
const Q3C_STICK: &str = "a0a0a0a0-0000-4000-8000-0000000000a1";
const Q3C_OTHER_STICK: &str = "b1b1b1b1-0000-4000-8000-0000000000b2";

/// The "before" copy of a History input entry (one JSON line), as the Restore reads it.
fn kept_before(line: &str) -> InputSnapshot {
    let entry: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    let side = &entry["before"];
    InputSnapshot {
        input: side["input"].as_str().unwrap().to_owned(),
        actions: side["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_owned())
            .collect(),
    }
}

/// The row the study's entries are for: the stick's Button 9 in Default.
fn button_9() -> InputKey {
    InputKey::new(Q3C_STICK, InputType::JoystickButton, 9, "Default")
}

/// The description text of the box `id` in the profile.
fn description_of(model: &ProfileModel, id: &str) -> (String, String) {
    let action = model.document().action(id).unwrap();
    let text = action
        .elements()
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("description"))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default();
    (
        action.attribute("type").unwrap_or_default().to_owned(),
        text,
    )
}

/// The control (H0): a kept copy of Button 9 goes back on Button 9, and no other input is named.
#[test]
fn a_kept_copy_of_its_own_control_goes_back_on_its_row() {
    let mut model = load(Q3C_OPEN);
    let kept = kept_before(include_str!("testdata/q3c_h0_input_entry_control.jsonl"));
    let others = model.restore_input(&button_9(), Some(&kept)).unwrap();
    assert!(others.is_empty(), "{others:?}");
    assert_eq!(model.input(&button_9()).unwrap().bindings.len(), 1);
    assert_eq!(
        description_of(&model, "5a5a0003-0000-4000-8000-000000000009"),
        ("description".into(), "button 9 kept".into())
    );
}

/// C5 (H4; the lead: "Restore puts the copy back on ITS row. If the kept copy names another
/// control, Restore refuses, saying which control. It never empties a row."): Button 9's kept
/// copy says `<input-id>10</input-id>`. The Restore refuses, naming Button 10, and the profile
/// is as it was: Button 9 keeps its input and nothing is put on Button 10. Old code: Button 9
/// was emptied and the copy went on Button 10.
#[test]
fn a_kept_copy_that_names_another_control_is_refused_and_the_row_stays() {
    let mut model = load(Q3C_OPEN);
    let before = model.xml_text();
    let kept = kept_before(include_str!(
        "testdata/q3c_h4_kept_copy_names_button_10.jsonl"
    ));
    for check_only in [true, false] {
        let error = model
            .put_input(&button_9(), Some(&kept), check_only)
            .expect_err("a copy of another control is refused");
        assert_eq!(
            error.to_string(),
            "The kept copy is of Button 10, not Button 9."
        );
    }
    assert!(model.input(&button_9()).is_some(), "the row is not emptied");
    let ten = InputKey::new(Q3C_STICK, InputType::JoystickButton, 10, "Default");
    assert!(model.input(&ten).is_none());
    assert_eq!(model.xml_text(), before);
    // Text where the number goes, and another input type, are refused the same way.
    for (from, to) in [
        ("<input-id>10</input-id>", "<input-id>-1</input-id>"),
        ("<input-id>10</input-id>", "<input-id>1.5</input-id>"),
        (
            "<input-type>button</input-type><mode>Default</mode><input-id>10</input-id>",
            "<input-type>key</input-type><mode>Default</mode><input-id>9</input-id>",
        ),
    ] {
        let mut odd = kept.clone();
        odd.input = odd.input.replace(from, to);
        assert_ne!(odd.input, kept.input);
        let error = model
            .put_input(&button_9(), Some(&odd), false)
            .expect_err(to);
        assert!(
            error.to_string().starts_with("The kept copy is of ")
                && error.to_string().ends_with(", not Button 9."),
            "{error}"
        );
        assert_eq!(model.xml_text(), before, "{to}");
    }
}

/// C6 (H5; the lead: "a shared box may be restored (04 S74), and the notice names every other
/// input it changed"): Button 9's kept copy holds a Smart Toggle with the id of the other
/// stick's Description box. It is restored, one box for both, and the Restore names the other
/// stick's Button 1, the input it changed. Old code: it was restored and nothing named it.
#[test]
fn a_kept_box_that_another_input_holds_is_restored_and_that_input_is_named() {
    let mut model = load(Q3C_OPEN);
    let kept = kept_before(include_str!(
        "testdata/q3c_h5_box_takes_other_inputs_box_id.jsonl"
    ));
    let others = model.restore_input(&button_9(), Some(&kept)).unwrap();
    let other_button_1 = InputKey::new(Q3C_OTHER_STICK, InputType::JoystickButton, 1, "Default");
    assert_eq!(others, vec![other_button_1.clone()]);
    assert_eq!(
        description_of(&model, "5a5a0003-0000-4000-8000-000000000001"),
        ("smart-toggle".into(), "button 9 kept".into()),
        "the shared box is restored (04 S74)"
    );
    let binding = &model.input(&other_button_1).unwrap().bindings[0];
    assert_eq!(
        binding.connections[0].to,
        "5a5a0003-0000-4000-8000-000000000001"
    );
    // The same copy again changes nothing more, so nothing is named.
    let again = model.restore_input(&button_9(), Some(&kept)).unwrap();
    assert!(again.is_empty(), "{again:?}");
}

/// V3b (rv4-S3, F1 through History; the lead: "The restored copy's ids go through W1's ONE id
/// owner against the whole profile, so another input's id is never reused silently, and C6 then
/// names what changed"): Button 9's kept start has the other stick's start id, or its
/// connection has the other stick's connection id. The copy's id is given a fresh one, the other
/// stick changes in nothing (so no one is named), and after a Save and an open the other stick's
/// Button 1 still runs its own Description. Old code: Restore said Ok, and the Save dropped the
/// other stick's box ("1 connection to a box this profile doesn't have was left out").
#[test]
fn a_kept_copy_with_another_inputs_start_or_connection_id_gets_a_fresh_one_and_nothing_is_lost() {
    let other_button_1 = InputKey::new(Q3C_OTHER_STICK, InputType::JoystickButton, 1, "Default");
    for (mine, theirs) in [
        (
            "5a5a0001-0000-4000-8000-000000000009",
            "5a5a0001-0000-4000-8000-000000000001",
        ),
        (
            "5a5a0002-0000-4000-8000-000000000009",
            "5a5a0002-0000-4000-8000-000000000001",
        ),
    ] {
        let mut model = load(Q3C_OPEN);
        let mut kept = kept_before(include_str!("testdata/q3c_h0_input_entry_control.jsonl"));
        kept.input = kept.input.replace(mine, theirs);
        let others = model.restore_input(&button_9(), Some(&kept)).unwrap();
        assert!(others.is_empty(), "{theirs}: {others:?}");
        let nine = &model.input(&button_9()).unwrap().bindings[0];
        assert_ne!(nine.id, "5a5a0001-0000-4000-8000-000000000001", "{theirs}");
        assert_ne!(
            nine.connections[0].id, "5a5a0002-0000-4000-8000-000000000001",
            "{theirs}"
        );
        assert_eq!(
            nine.connections[0].to,
            "5a5a0003-0000-4000-8000-000000000009"
        );
        let again = load(&model.xml_text());
        assert!(
            again.load_warnings().is_empty(),
            "{:?}",
            again.load_warnings()
        );
        let theirs_now = &again.input(&other_button_1).unwrap().bindings[0];
        assert_eq!(theirs_now.id, "5a5a0001-0000-4000-8000-000000000001");
        assert_eq!(
            theirs_now.connections[0].to,
            "5a5a0003-0000-4000-8000-000000000001"
        );
        assert_eq!(
            description_of(&again, "5a5a0003-0000-4000-8000-000000000001"),
            ("description".into(), "other stick".into()),
            "{theirs}"
        );
        assert_eq!(
            description_of(&again, "5a5a0003-0000-4000-8000-000000000009"),
            ("description".into(), "button 9 kept".into()),
            "{theirs}"
        );
    }
}
