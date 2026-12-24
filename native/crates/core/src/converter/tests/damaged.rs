// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): damaged old files, from the damaged-file study's smallest cases (Q3 F5, F6;
//! `converter/testdata/q3-*.xml`). Nothing is lost or changed silently: an old action with no id,
//! or an id another action already has, gets a fresh id and is converted (16 S296, the user's
//! "list every dropped input"); a file in the new layout that says version 14, 15 or 16 is not
//! converted, and the report says why (16 S279).

use super::*;
use crate::converter::{
    convert_profile_text, ids_from, is_old_layout_profile, run, same_meaning, scan,
};
use crate::data_folder::DataFolders;

fn q3(name: &str) -> String {
    String::from_utf8(fixture(name)).expect("UTF-8")
}

/// The ids and `description` values of the converted file's Description boxes, in file order.
fn descriptions(profile: &Profile) -> Vec<(String, String)> {
    profile
        .library
        .iter()
        .filter(|a| a.attribute("type") == Some("description"))
        .map(|a| {
            let id = a.attribute("id").unwrap_or_default().to_owned();
            let value = super::super::old_reader::property_value(a, "description");
            (id, value.unwrap_or_default())
        })
        .collect()
}

const SHARED: &str = "bbbbbbbb-0000-4000-8000-00000000000a";
const ROOT_ID: &str = "eeeeeeee-0000-4000-8000-000000000001";

/// Q3 F5 (H7): two old actions with one id. The binding reaches the first, which keeps the id;
/// the second gets a fresh id and is kept as a box nothing reaches (box review E-4), and the
/// check compares it.
#[test]
fn an_old_action_sharing_an_id_gets_a_fresh_id_and_is_converted() {
    let old = q3("q3-H7-old-two-actions-one-id.xml");
    let (done, profile) = converted(&old);
    let boxes = descriptions(&profile);
    assert_eq!(boxes.len(), 2, "both actions are boxes: {boxes:?}");
    assert_eq!(boxes[0], (SHARED.to_owned(), "first".to_owned()));
    assert_eq!(boxes[1].1, "second");
    assert_ne!(normalize(&boxes[1].0), normalize(SHARED), "a fresh id");
    assert!(!boxes[1].0.is_empty());
    assert_eq!(kinds_after(&profile, ROOT_ID, "out"), ["description"]);
    assert!(done.unused.left_out.is_empty(), "{:?}", done.unused);
    assert_eq!(done.unused.kept, ["description"]);
    same_meaning(&old, &done.text).expect("same meaning");
    // The same old text gives the same ids each time (box review E-16).
    let again = |text: &str| convert_profile_text(text, &mut ids_from(text)).expect("converts");
    assert_eq!(again(&old).text, again(&old).text);
}

/// Q3 F5 (H8): an old action with no id gets a fresh id and is kept as a box nothing reaches.
#[test]
fn an_old_action_with_no_id_gets_a_fresh_id_and_is_converted() {
    let old = q3("q3-H8-old-action-with-no-id.xml");
    let (done, profile) = converted(&old);
    let boxes = descriptions(&profile);
    assert_eq!(boxes.len(), 2, "both actions are boxes: {boxes:?}");
    assert_eq!(boxes[0].1, "x");
    assert!(!boxes[0].0.trim().is_empty(), "a fresh id");
    assert_eq!(boxes[1], (SHARED.to_owned(), "a".to_owned()));
    assert!(done.unused.left_out.is_empty(), "{:?}", done.unused);
    assert_eq!(done.unused.kept, ["description"]);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// Q3 F5: the check (16 S292) sees a repaired action that a conversion lost.
#[test]
fn the_check_sees_an_action_sharing_an_id_lost() {
    for name in [
        "q3-H7-old-two-actions-one-id.xml",
        "q3-H8-old-action-with-no-id.xml",
    ] {
        let old = q3(name);
        let (_, mut profile) = converted(&old);
        let lost = descriptions(&profile)
            .into_iter()
            .find(|(id, _)| id != SHARED)
            .expect("the repaired box")
            .0;
        profile
            .library
            .retain(|a| a.attribute("id") != Some(lost.as_str()));
        let text = profile_xml::write(&profile);
        assert!(
            same_meaning(&old, &text).is_err(),
            "{name}: the loss is seen"
        );
    }
}

/// Q3 F5, 16 S296: a repaired action that can't be converted (a second Root with a shared id,
/// which no input uses) is listed in the report, with the reason.
#[test]
fn a_repaired_action_that_cant_be_converted_is_listed() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["v1"]),
            vjoy("v1", 1),
            root("r1", "", &["v2"]),
            vjoy("v2", 2),
        ],
    );
    let (done, _) = converted(&old);
    assert_eq!(
        done.unused.left_out,
        [(
            "root".to_owned(),
            super::super::old_reader::UNUSED_ROOT.to_owned()
        )]
    );
    assert_eq!(done.unused.kept, ["map-to-vjoy"], "its list is kept");
    same_meaning(&old, &done.text).expect("same meaning");
}

fn normalize(id: &str) -> String {
    crate::profile_model::normalize_uuid(id)
}

// Written out, so the test also pins the words the lead chose.
const ALREADY_NEW_16: &str = "This file says version 16 but is already in the new layout.";

/// Q3 F6 (H6), 16 S279: a file in the new layout that says version 14, 15 or 16 is not
/// converted; the reason says so. An empty one (no shape either way) still converts.
#[test]
fn a_new_layout_file_that_says_an_old_version_is_not_converted() {
    let h6 = q3("q3-H6-v17-marked-16.xml");
    for version in [14, 15, 16] {
        let text = h6.replace("version=\"16\"", &format!("version=\"{version}\""));
        let why = convert_profile_text(&text, &mut counter()).expect_err("not converted");
        assert_eq!(
            why.to_string(),
            format!("This file says version {version} but is already in the new layout.")
        );
        let empty = profile(version, &[], &[]);
        converted(&empty);
    }
    let v17 = h6.replace("version=\"16\"", "version=\"17\"");
    assert!(
        !is_old_layout_profile(&v17),
        "a version 17 file is never listed"
    );
}

/// Q3 F6 (H6), the lead's S1 (a): Update Files does not list a file in the new layout that only
/// SAYS version 14, 15 or 16 (the reader names it at Open), and leaves it as it was.
#[test]
fn update_files_does_not_list_a_new_layout_file_that_says_an_old_version() {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let place = data.profiles_dir().join("marked.xml");
    let h6 = q3("q3-H6-v17-marked-16.xml");
    std::fs::create_dir_all(data.profiles_dir()).expect("folder");
    std::fs::write(&place, &h6).expect("written");
    for version in [14, 15, 16] {
        let text = h6.replace("version=\"16\"", &format!("version=\"{version}\""));
        assert!(!is_old_layout_profile(&text), "version {version}");
    }
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert!(plan.profiles.is_empty(), "not listed");
    let report = run(&plan, &dir.0.join("old.zip"), &ports, &|_| {});
    assert!(report.converted.is_empty() && report.failed.is_empty());
    assert_eq!(std::fs::read_to_string(&place).expect("kept"), h6);
}

/// The lead's S1 (a), 16 S280: a file in the OLD shape that the converter refuses for another
/// reason stays listed, and the report gives its reason; the file stays in its place.
#[test]
fn an_old_shape_file_the_converter_refuses_stays_listed_with_its_reason() {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let place = data.profiles_dir().join("bad.xml");
    let bad = super::files::failing_profile();
    std::fs::create_dir_all(data.profiles_dir()).expect("folder");
    std::fs::write(&place, &bad).expect("written");
    assert!(is_old_layout_profile(&bad));
    let ports = TestPorts::default();
    let plan = scan(&data, &ports);
    assert_eq!(plan.profiles.len(), 1, "listed");
    let report = run(&plan, &dir.0.join("old.zip"), &ports, &|_| {});
    assert_eq!(report.failed.len(), 1);
    assert!(
        report.failed[0].1.contains("Condition"),
        "{}",
        report.failed[0].1
    );
    assert_eq!(std::fs::read_to_string(&place).expect("kept"), bad);
}

/// Q3 F6 (H6): opening such a file (the program's profile reader) and converting it say the same
/// words, from one sentence (`crate::error::already_new_layout_sentence`), and the file is the
/// same, byte for byte, afterwards (it is not listed, so Update Files leaves it alone).
#[test]
fn opening_and_converting_a_new_layout_file_that_says_an_old_version_say_the_same() {
    let dir = Dir::new();
    let data = DataFolders::new(dir.0.join("home"), None);
    let place = data.profiles_dir().join("marked.xml");
    let h6 = q3("q3-H6-v17-marked-16.xml");
    std::fs::create_dir_all(data.profiles_dir()).expect("folder");
    std::fs::write(&place, &h6).expect("written");
    let bytes = std::fs::read(&place).expect("read");
    let opened = profile_xml::read(&h6).expect_err("not opened").to_string();
    let converting = convert_profile_text(&h6, &mut counter())
        .expect_err("not converted")
        .to_string();
    let ports = TestPorts::default();
    let report = run(
        &scan(&data, &ports),
        &dir.0.join("old.zip"),
        &ports,
        &|_| {},
    );
    assert_eq!(opened, crate::error::already_new_layout_sentence(16));
    assert_eq!(opened, ALREADY_NEW_16);
    assert_eq!(converting, opened, "the same words");
    assert!(report.failed.is_empty() && report.converted.is_empty());
    assert_eq!(std::fs::read(&place).expect("kept"), bytes, "byte for byte");
}
