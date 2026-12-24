// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): how the converted file is written (the lead's box job 55 decisions): a
//! connection's, a copy's and a start's id made from the link itself (D-1 b), the boxes in the
//! old library's order (D-B2) and a Chain's steps where the Chain's writer puts them (D-B3). The
//! inputs and starts the version 17 writer keeps (the ops_filter rule) are tested with E-5 in
//! `safety.rs`.

use serde_json::{json, Value};

use super::*;
use crate::converter::{convert_profile_text, convert_wires, ids_from, same_meaning};
use crate::flow::OUT;
use crate::profile_xml::parse_element;

/// The start's (or a box's point's) connections as (id, box reached).
fn links(profile: &Profile, from: &str, point: &str) -> Vec<(String, String)> {
    outs(profile, from, point)
        .into_iter()
        .map(|c| (c.id, c.to))
        .collect()
}

/// The ids of a pack's converted action blocks, in their order.
fn block_ids(wires: &Value) -> Vec<String> {
    wires["actions"]
        .as_array()
        .expect("the actions")
        .iter()
        .map(|b| {
            let block = parse_element(b.as_str().expect("a block")).expect("XML");
            block.attribute("id").expect("an id").to_owned()
        })
        .collect()
}

/// D-1 b: an input fixture and Python's answer for it are converted apart. The same link gets the
/// same id in both, and so does a copy and what leaves it, whatever else either file holds first.
/// Old code: one counter over the whole file, so the extra binding of the second file moved every
/// id after it.
#[test]
fn the_same_link_gets_the_same_id_in_files_converted_apart() {
    let shared = [
        root("r1", "", &["t1", "v2"]),
        root("r2", "", &["t1"]),
        tempo("t1", &["v1"], &[]),
        vjoy("v1", 1),
        vjoy("v2", 2),
    ];
    let pair = [
        input("button", "1", "Default", &["r1"]),
        input("button", "2", "Default", &["r2"]),
    ];
    let alone = profile(16, &pair, &shared);
    let mut more_inputs = vec![input("button", "3", "Default", &["r0"])];
    more_inputs.extend(pair.iter().cloned());
    let mut more_actions = vec![root("r0", "", &["v3"]), vjoy("v3", 3)];
    more_actions.extend(shared.iter().cloned());
    let with_more = profile(16, &more_inputs, &more_actions);
    let (first, a) = converted(&alone);
    let (second, b) = converted(&with_more);
    for start in ["r1", "r2"] {
        assert_eq!(links(&a, start, OUT), links(&b, start, OUT), "{start}");
    }
    let copies = &first.copies["t1"];
    assert_eq!(copies, &second.copies["t1"], "the Tempo's copy");
    assert_eq!(
        links(&a, &copies[1], "short"),
        links(&b, &copies[1], "short"),
        "the copy's own connection"
    );
    same_meaning(&alone, &first.text).expect("same meaning");
    same_meaning(&with_more, &second.text).expect("same meaning");
}

/// D-B2: the boxes are written in the old library's order, each copy right after the box it was
/// copied from, in a profile and in a pack's blocks alike (stable diffs). Old code: the order the
/// bindings reached them (the Tempo, its outputs, then the copy).
#[test]
fn the_boxes_keep_the_old_library_order_with_each_copy_after_its_box() {
    let inputs = [
        input("button", "1", "Default", &["r1"]),
        input("button", "2", "Default", &["r2"]),
    ];
    let actions = [
        vjoy("v1", 1),
        vjoy("v2", 2),
        tempo("t1", &["v1"], &["v2"]),
        root("r1", "", &["t1"]),
        root("r2", "", &["t1"]),
    ];
    let old = profile(16, &inputs, &actions);
    let (done, new) = converted(&old);
    let copy = done.copies["t1"][1].clone();
    let order: Vec<&str> = new
        .library
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect();
    assert_eq!(order, ["v1", "v2", "t1", copy.as_str()]);
    let wires = json!({"modes": [{"name": "Default", "inputs": inputs}], "actions": actions});
    let (new_wires, _) = convert_wires(&wires, &mut counter()).expect("converts");
    assert_eq!(block_ids(&new_wires), ["v1", "v2", "t1", copy.as_str()]);
}

/// D-B3: a Chain's `steps` is written where the Chain's writer puts it, after its timeout and
/// before the label and activation mode every box ends with. Old code: after them.
#[test]
fn a_chains_steps_come_before_its_label_and_activation_mode() {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}{}{}",
            list("chain-0", &["v1"]),
            prop("float", "timeout", "2.0"),
            prop("string", "action-label", ""),
            prop("activation-mode", "activation-mode", "both")
        ),
    );
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["c1"]), chain, vjoy("v1", 1)],
    );
    let (_, new) = converted(&old);
    let names: Vec<String> = new
        .action("c1")
        .expect("the Chain")
        .elements()
        .filter(|e| e.tag == "property")
        .filter_map(|p| p.child("name").and_then(Element::text))
        .collect();
    assert_eq!(
        names,
        ["timeout", "steps", "action-label", "activation-mode"]
    );
}

/// D-1 b: a start that can't keep its root's id (a second binding naming the same root) takes an
/// id made from its own link (its input, its place and the root), so it and what leaves it get
/// the same ids in two files converted apart with the ids History, Convert and the fixture tool
/// use (`ids_from` of each file's text). Old code: its id came from the file's text, so any other
/// difference between the files changed it and every connection id after it.
#[test]
fn a_start_that_cant_keep_its_roots_id_gets_the_same_id_in_files_converted_apart() {
    let shared = [root("r1", "", &["v1"]), vjoy("v1", 1)];
    let twice = input("button", "1", "Default", &["r1", "r1"]);
    let alone = profile(16, std::slice::from_ref(&twice), &shared);
    let mut more_actions = shared.to_vec();
    more_actions.extend([root("r2", "", &["v2"]), vjoy("v2", 2)]);
    let more_inputs = [twice, input("button", "2", "Default", &["r2"])];
    let with_more = profile(16, &more_inputs, &more_actions);
    let read = |old: &str| {
        let done = convert_profile_text(old, &mut ids_from(old)).expect("converts");
        same_meaning(old, &done.text).expect("same meaning");
        profile_xml::read(&done.text).expect("the version 17 reader reads it")
    };
    let (a, b) = (read(alone.as_str()), read(with_more.as_str()));
    let (in_a, in_b) = (starts(&a), starts(&b));
    assert_eq!(in_a[0], "r1", "the first start keeps the root's id");
    assert_ne!(in_a[1], "r1", "the second can't");
    assert_eq!(in_a, in_b, "the second start");
    assert_eq!(
        links(&a, &in_a[1], OUT),
        links(&b, &in_b[1], OUT),
        "what leaves it"
    );
}

/// D-1 b: an action the file doesn't hold (the old save left an unfinished one out) makes no box
/// and no connection, but keeps its place in the list, so the connection after it gets the id it
/// has in a file that holds the action (an expected file and its input fixture, as
/// `ops_filter.xml` and `ops_in.xml`). Old code: one counter, so the other file's connection to
/// that action moved the id.
#[test]
fn an_action_the_file_lacks_keeps_its_place_for_the_ids_after_it() {
    let inputs = [input("button", "1", "Default", &["r1"])];
    let lacking = profile(16, &inputs, &[root("r1", "", &["u1", "v1"]), vjoy("v1", 1)]);
    let holding = profile(
        16,
        &inputs,
        &[root("r1", "", &["u1", "v1"]), vjoy("u1", 2), vjoy("v1", 1)],
    );
    let (_, a) = converted(&lacking);
    let (_, b) = converted(&holding);
    let to_v1 = |p: &Profile| {
        links(p, "r1", OUT)
            .into_iter()
            .filter(|(_, to)| to == "v1")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        links(&a, "r1", OUT).len(),
        1,
        "no connection to the missing action"
    );
    assert_eq!(to_v1(&a).len(), 1);
    assert_eq!(to_v1(&a), to_v1(&b));
}
