// SPDX-License-Identifier: GPL-3.0-only

//! What a load mends in a damaged file, so that nothing is lost or changed silently (the lead,
//! post-C batch 1; the damaged-file study, findings/q3-damaged-files.md). Each mend is in memory
//! only: the file itself changes at Save (04 S26), and the load report says what was mended.

use super::*;

/// F1, F2, F3 (the lead: "keep both"): an id that two holders have gets a fresh one for the
/// later holder, in file order, through the one list of ids ([`crate::flow::xml`]). A second
/// start with a start's id; a box with a start's id (the connections that name the box follow
/// it, as a `to` names only a box; a `<lane binding>` names a start and stays); a second
/// connection with the same id inside one box or one start. Two boxes with one id stay
/// refused by the load ("Duplicate library action entry"). The one line of the load report,
/// naming the controls whose bindings hold them (a box no input reaches by its label); None
/// when no id was given twice.
pub(super) fn fresh_duplicate_ids(
    doc: &mut Profile,
    new_id: &mut dyn FnMut() -> String,
) -> Option<String> {
    let mut total = 0;
    let mut names: Vec<String> = Vec::new();
    let mut starts: HashSet<String> = HashSet::new();
    for input in &mut doc.inputs {
        let mut moved = 0;
        for binding in &mut input.bindings {
            if !starts.insert(binding.id.clone()) {
                let fresh = new_id();
                binding.id.clone_from(&fresh);
                for connection in &mut binding.connections {
                    connection.from.clone_from(&fresh);
                }
                starts.insert(fresh);
                moved += 1;
            }
            let mut seen: HashSet<String> = HashSet::new();
            for connection in &mut binding.connections {
                if !seen.insert(connection.id.clone()) {
                    connection.id = new_id();
                    seen.insert(connection.id.clone());
                    moved += 1;
                }
            }
        }
        if moved > 0 {
            total += moved;
            push_once(&mut names, missing_input_name(input));
        }
    }
    let mut renamed: HashMap<String, String> = HashMap::new();
    let mut holders: Vec<String> = Vec::new();
    for action in &mut doc.library {
        let Some(id) = action.attribute("id").map(str::to_owned) else {
            continue;
        };
        let mut moved = crate::flow::fresh_repeated_connection_ids(action, new_id);
        let mut own = id.clone();
        if starts.contains(&id) {
            own = new_id();
            action.set_attribute("id", &own);
            renamed.insert(id, own.clone());
            moved += 1;
        }
        if moved > 0 {
            total += moved;
            holders.push(own);
        }
    }
    if !renamed.is_empty() {
        for action in &mut doc.library {
            crate::flow::remap_box_names(action, &renamed);
        }
        for binding in doc.inputs.iter_mut().flat_map(|i| &mut i.bindings) {
            for connection in &mut binding.connections {
                if let Some(new) = renamed.get(&connection.to) {
                    connection.to.clone_from(new);
                }
            }
        }
    }
    if total == 0 {
        return None;
    }
    name_boxes(doc, &holders, &mut names);
    Some(if total == 1 {
        format!(
            "1 box or connection had the same id as another; it was given a new id and kept: {}.",
            names.join(", ")
        )
    } else {
        format!(
            "{total} boxes or connections had the same id as others; they were given new ids \
             and kept: {}.",
            names.join(", ")
        )
    })
}

/// F4 (the lead: "follow 04 S14 ('written too')"): every box the file holds that nothing reaches
/// and no lane holds (a damaged file: a broken connection, a garbled id, a renamed element cut
/// it off) is kept as a box nothing reaches, like the converter's (16 S316): in the lane of the
/// profile's first mode, with no binding. Only the first box of each cut-off part gets the
/// lane (in library order); the boxes after it are reached from it. Returns the labels of all
/// the boxes kept so, in library order (each box once, so the count and the names agree).
pub(super) fn keep_unreached_boxes(doc: &mut Profile) -> Vec<String> {
    let graph = crate::flow::FlowGraph::of(doc);
    let held: HashSet<String> = graph.held().into_iter().collect();
    let loose: Vec<usize> = (0..doc.library.len())
        .filter(|&i| {
            doc.library[i]
                .attribute("id")
                .is_some_and(|id| !held.contains(id))
        })
        .collect();
    if loose.is_empty() {
        return Vec::new();
    }
    let mode = doc
        .modes
        .first()
        .map_or_else(|| "Default".to_owned(), |m| m.name.clone());
    let mut covered: HashSet<String> = HashSet::new();
    let mut labels = Vec::new();
    for at in loose {
        let action = &mut doc.library[at];
        labels.push(action_label(action));
        let id = action.attribute("id").unwrap_or_default().to_owned();
        if covered.contains(&id) {
            continue;
        }
        crate::flow::set_lane(
            action,
            Some(crate::flow::Lane {
                mode: mode.clone(),
                binding: None,
            }),
        );
        // The load's graph has no box that passes nothing on, so what a press reaches from the
        // box is what its lane holds.
        covered.extend(graph.reach(&[id.as_str()]));
    }
    labels
}

/// The load report's line for the boxes [`keep_unreached_boxes`] kept (the lead's words):
/// added to the missing-connection line when the load left a connection out (`left_out`, with
/// how many), "... The boxes it cut off were kept: Description, Description."; else a line of
/// its own, "1 box that nothing reaches was kept: Description.". None when there is neither.
pub(super) fn kept_boxes_report(
    left_out: Option<(usize, String)>,
    kept: &[String],
) -> Option<String> {
    let names = kept.join(", ");
    match left_out {
        Some((_, text)) if kept.is_empty() => Some(text),
        Some((connections, text)) => {
            let cut = if connections == 1 { "it" } else { "they" };
            let boxes = if kept.len() == 1 {
                format!("The box {cut} cut off was kept")
            } else {
                format!("The boxes {cut} cut off were kept")
            };
            Some(format!("{text} {boxes}: {names}."))
        }
        None if kept.is_empty() => None,
        None if kept.len() == 1 => Some(format!("1 box that nothing reaches was kept: {names}.")),
        None => Some(format!(
            "{} boxes that nothing reaches were kept: {names}.",
            kept.len()
        )),
    }
}

/// Adds the names of the boxes `ids` as the load report gives them: the controls whose bindings
/// reach a box ("Button 3 (Default)"), the box's own label when none does; each name once.
pub(super) fn name_boxes(doc: &Profile, ids: &[String], names: &mut Vec<String>) {
    if ids.is_empty() {
        return;
    }
    let graph = crate::flow::FlowGraph::of(doc);
    for id in ids {
        let reaching = graph.starts_reaching(id);
        if reaching.is_empty() {
            let label = doc
                .library
                .iter()
                .find(|a| a.attribute("id") == Some(id.as_str()))
                .map(action_label)
                .unwrap_or_default();
            push_once(names, label);
        }
        for start in reaching {
            push_once(
                names,
                missing_control_name(
                    &start.device,
                    &start.input_type,
                    &start.input_id,
                    &start.mode,
                ),
            );
        }
    }
}

fn push_once(names: &mut Vec<String>, name: String) {
    if !names.contains(&name) {
        names.push(name);
    }
}
