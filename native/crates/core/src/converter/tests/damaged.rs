// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): damaged old files, from the damaged-file study's smallest cases (Q3 F5;
//! `converter/testdata/q3-*.xml`). Nothing is lost or changed silently: an old action with no id,
//! or an id another action already has, gets a fresh id and is converted (16 S296, the user's
//! "list every dropped input").

use super::*;
use crate::converter::{convert_profile_text, ids_from, same_meaning};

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
