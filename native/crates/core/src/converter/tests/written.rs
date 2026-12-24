// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): how the converted file is written (the lead's box job 55 decisions): a
//! connection's and a copy's id made from the link itself (D-1 b), the boxes in the old library's
//! order (D-B2), a Chain's steps where the Chain's writer puts them (D-B3), and the inputs and
//! starts kept exactly as the version 17 writer keeps them (the ops_filter rule).

use serde_json::{json, Value};

use super::*;
use crate::converter::{convert_wires, same_meaning};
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

/// The ops_filter rule: the version 17 writer alone keeps an input or a start. A start whose old
/// list named only an action the old save left out (an unfinished one) is kept with no
/// connection, exactly what the program's save writes for a start whose unfinished box it leaves
/// out; a start whose list was empty goes, and its input with it; a pack's blocks follow the same
/// rule. Old code: its own rule dropped every input with no connection.
#[test]
fn the_writer_keeps_a_start_whose_actions_the_old_save_left_out() {
    let inputs = [
        input("button", "1", "Default", &["r1"]),
        input("button", "2", "Default", &["r2"]),
        input("button", "3", "Default", &["r3"]),
    ];
    let actions = [
        root("r1", "", &["gone"]),
        root("r2", "", &[]),
        root("r3", "", &["v1"]),
        vjoy("v1", 1),
    ];
    let old = profile(16, &inputs, &actions);
    let (done, new) = converted(&old);
    let kept: Vec<(&str, Vec<&str>)> = new
        .inputs
        .iter()
        .map(|i| {
            let ids: Vec<&str> = i.bindings.iter().map(|b| b.id.as_str()).collect();
            (i.input_id.as_str(), ids)
        })
        .collect();
    assert_eq!(kept, [("1", vec!["r1"]), ("3", vec!["r3"])]);
    assert!(new.inputs[0].bindings[0].connections.is_empty());
    assert!(!done.text.contains("gone"), "no connection to it, no box");
    same_meaning(&old, &done.text).expect("same meaning");
    // The program's own save of that binding with an unfinished box writes the same file.
    let mut model = new.clone();
    model.library.push(
        parse_element(&action("u1", "play-sound", &prop("string", "filename", ""))).expect("XML"),
    );
    model.inputs[0].bindings[0].connections.push(BoxConnection {
        id: "c-u1".to_owned(),
        from: "r1".to_owned(),
        point: OUT.to_owned(),
        to: "u1".to_owned(),
        order: 1,
    });
    let saved = profile_xml::write_filtered(&model, &|a| a.attribute("id") != Some("u1"));
    assert_eq!(saved, done.text, "the program's save of an unfinished box");
    let wires = json!({"modes": [{"name": "Default", "inputs": inputs}], "actions": actions});
    let (new_wires, _) = convert_wires(&wires, &mut counter()).expect("converts");
    let blocks = new_wires["modes"][0]["inputs"]
        .as_array()
        .expect("the blocks");
    assert_eq!(blocks.len(), 2, "the same inputs in a pack");
    assert!(blocks[0]
        .as_str()
        .is_some_and(|b| b.contains("<binding id=\"r1\"") && !b.contains("gone")));
}
