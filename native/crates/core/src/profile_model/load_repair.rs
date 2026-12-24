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
