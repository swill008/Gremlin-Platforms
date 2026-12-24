// SPDX-License-Identifier: GPL-3.0-only

//! The copy of a saved flow's boxes for one insert (16 S191, S195; contract D 3.3), pure: new ids
//! from the model's id source, the vJoy choice of the Before box made in the boxes, and each box
//! rebuilt from its settings, its saved place and its connections only. Where the boxes land
//! (lane, places, the connection from the control) is the model's part
//! (`ProfileModel::insert_flow`).

use std::collections::{BTreeMap, HashMap, HashSet};

use super::{CopiedFlow, InsertChoices};
use crate::action_library::flow::{rewrite_element, stick_id};
use crate::action_library::{OpenEnd, SavedFlow};
use crate::flow::{place_of, remap_ids, set_place, settings_of};
use crate::library_copy::output_number;
use crate::pack_refs::RefMoves;
use crate::profile_xml::{Element, Node};

/// The flow's boxes made ready for this profile, in these steps (contract D 3.3):
/// 1. a new id from `new_id` for every box, then for every connection in file order (3.2: A's
///    local ids `b1`/`c1` never reach a profile);
/// 2. in every box, through `pack_refs::rewrite` (A's `rewrite_element`), the same rewrite Copy,
///    Restore and the Device Pack use, so the step's Undo of the boxes takes each back (S198):
///    - the outputs `choices.outputs` moves ("vJoy 4" -> "vJoy 1", "Xbox 2" -> "Xbox 1"; one sent
///      to itself stays, S195);
///    - each OSC target the boxes name that this profile holds under another id by its name
///      (`osc_target_moves`: the boxes' id -> the id here, D-PLAN's `FlowPlan::osc_target_moves`,
///      09 S200; empty when none);
///    - open end 1's stick (`SavedFlow::stick`) -> `drop_stick`, the stick of the control the
///      flow is dropped on (the user's Q3 a, 08 S120's rule): a box that tests open end 1's stick
///      tests the drop's stick; any other stick keeps its id. No change when the flow names no
///      stick or the drop is on no control (`drop_stick` None);
/// 3. each box rebuilt from `flow::settings_of`, then its saved place (if any) and its
///    `<connect>`s to boxes of the flow, in their order (so each keeps its number on its point,
///    S191), and no `<lane>`: nothing else of the saved box comes along;
/// 4. the ids remapped (`flow::remap_ids`, the one id walker), then the open ends' `to`.
///
/// `flow` is left as it is, and the copy holds no key back to it (S188).
pub fn copy_flow(
    flow: &SavedFlow,
    new_id: &mut dyn FnMut() -> String,
    choices: &InsertChoices,
    osc_target_moves: &BTreeMap<String, String>,
    drop_stick: Option<&str>,
) -> CopiedFlow {
    // 1. The id map: boxes first, then connections in file order.
    let mut map: HashMap<String, String> = HashMap::new();
    for id in flow.boxes.iter().filter_map(|b| b.attribute("id")) {
        if !map.contains_key(id) {
            map.insert(id.to_owned(), new_id());
        }
    }
    let inside: HashSet<&str> = flow
        .boxes
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect();
    for b in &flow.boxes {
        for connect in connects(b) {
            if let Some(id) = connect.attribute("id") {
                if !map.contains_key(id) {
                    map.insert(id.to_owned(), new_id());
                }
            }
        }
    }
    // 2. The outputs the Before box moved, the same-name OSC targets, open end 1's stick.
    let sticks = match (&flow.stick, drop_stick) {
        (Some(from), Some(to)) if stick_id(from) != stick_id(to) => {
            BTreeMap::from([(stick_id(from), stick_id(to))])
        }
        _ => BTreeMap::new(),
    };
    let moves = RefMoves {
        sticks,
        osc_targets: osc_target_moves
            .iter()
            .filter(|(from, to)| from != to)
            .map(|(from, to)| (from.clone(), to.clone()))
            .collect(),
        ..output_moves(&choices.outputs)
    };
    let boxes = flow
        .boxes
        .iter()
        .map(|b| {
            let moved = if moves == RefMoves::default() {
                b.clone()
            } else {
                rewrite_element(b.clone(), &moves)
            };
            // 3. Rebuilt: settings, saved place, connections inside the flow.
            let mut rebuilt = settings_of(&moved);
            set_place(&mut rebuilt, place_of(&moved));
            for connect in connects(&moved) {
                let to = connect.attribute("to").unwrap_or_default();
                if inside.contains(to) {
                    rebuilt.children.push(Node::Element(connect.clone()));
                }
            }
            // 4. New ids.
            remap_ids(&mut rebuilt, &map);
            rebuilt
        })
        .collect();
    let open_ends = flow
        .open_ends
        .iter()
        .map(|end| OpenEnd {
            n: end.n,
            to: map.get(&end.to).cloned().unwrap_or_else(|| end.to.clone()),
        })
        .collect();
    CopiedFlow {
        name: flow.name.clone(),
        boxes,
        open_ends,
    }
}

/// The `<connect>` children of a box, in file order.
fn connects(b: &Element) -> impl Iterator<Item = &Element> {
    b.elements().filter(|e| e.tag == "connect")
}

/// The vJoy and Xbox moves of the Before box's **Send them to** choices, as Copy and Restore make
/// them (`library_copy::Choices::on_outputs`): "vJoy 4" -> "vJoy 1" moves vJoy 4's outputs; an
/// output sent to itself is left as it is (S195: shown red).
fn output_moves(outputs: &BTreeMap<String, String>) -> RefMoves {
    let numbers = |word: &str| -> BTreeMap<i64, i64> {
        outputs
            .iter()
            .filter_map(|(from, to)| Some((output_number(from, word)?, output_number(to, word)?)))
            .filter(|(from, to)| from != to)
            .collect()
    };
    RefMoves {
        vjoys: numbers("vJoy "),
        xboxes: numbers("Xbox "),
        ..RefMoves::default()
    }
}
