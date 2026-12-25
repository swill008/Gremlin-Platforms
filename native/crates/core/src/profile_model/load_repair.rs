// SPDX-License-Identifier: GPL-3.0-only

//! What a load mends in a damaged file, so that nothing is lost or changed silently (the lead,
//! post-C batch 1; the damaged-file study, findings/q3-damaged-files.md). Each mend is in memory
//! only: the file itself changes at Save (04 S26), and the load report says what was mended.

use super::*;

/// F1, F2, F3: the load report's line for what the reader's duplicate-id repair did
/// ([`crate::flow::fresh_duplicate_ids`], the one owner on every way in): the lead's words
/// ([`crate::flow::fresh_ids_line`]), naming the controls whose bindings hold the starts and
/// boxes it touched (a box no input reaches by its label), as the missing-connection line
/// names them. None when no id was given anew. A repair (H9): the ids were given anew.
pub(crate) fn fresh_ids_report(
    doc: &Profile,
    fresh: &crate::flow::FreshIds,
) -> Option<LoadWarning> {
    if fresh.count == 0 {
        return None;
    }
    let mut names: Vec<String> = Vec::new();
    for input in &doc.inputs {
        if input.bindings.iter().any(|b| fresh.starts.contains(&b.id)) {
            push_once(&mut names, missing_input_name(input));
        }
    }
    name_boxes(doc, &fresh.boxes, &mut names);
    crate::flow::fresh_ids_line(fresh.count, &names)
        .map(|line| LoadWarning::new(WarningKind::Repaired, line))
}

/// F4 (the lead: "follow 04 S14 ('written too')"): every box the file holds that nothing reaches
/// and no lane holds (a damaged file: a broken connection, a garbled id, a renamed element cut
/// it off) is kept as a box nothing reaches, like the converter's (16 S316): in the lane of the
/// profile's first mode, with no binding. Only the first box of each cut-off part gets the
/// lane (in library order); the boxes after it are reached from it. Returns the labels of all
/// the boxes kept so, in library order (each box once, so the count and the names agree).
pub(super) fn keep_unreached_boxes(doc: &mut Profile) -> Vec<String> {
    keep_unreached_boxes_among(doc, None)
}

/// [`keep_unreached_boxes`] for the boxes `only` names (by id as held), or all with None: the
/// one rule for every way in (the Device Pack import's P1 boxes too, the lead's W3c), so a box
/// the profile already holds some other way is never touched.
pub(super) fn keep_unreached_boxes_among(
    doc: &mut Profile,
    only: Option<&HashSet<String>>,
) -> Vec<String> {
    let graph = crate::flow::FlowGraph::of(doc);
    let held: HashSet<String> = graph.held().into_iter().collect();
    let loose: Vec<usize> = (0..doc.library.len())
        .filter(|&i| {
            doc.library[i]
                .attribute("id")
                .is_some_and(|id| !held.contains(id) && only.is_none_or(|ids| ids.contains(id)))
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
        // Its own label, else its kind's shown name, never the type tag (the lead, W3d): the
        // one box-naming function.
        labels.push(box_name(action));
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
/// H9: a line that names a connection left out is Dropped; one that only names boxes kept, given
/// the first mode's lane, is Repaired.
pub(super) fn kept_boxes_report(
    left_out: Option<(usize, String)>,
    kept: &[String],
) -> Option<LoadWarning> {
    let names = kept.join(", ");
    let dropped = |text: String| Some(LoadWarning::new(WarningKind::Dropped, text));
    let repaired = |text: String| Some(LoadWarning::new(WarningKind::Repaired, text));
    match left_out {
        Some((_, text)) if kept.is_empty() => dropped(text),
        Some((connections, text)) => {
            let cut = if connections == 1 { "it" } else { "they" };
            let boxes = if kept.len() == 1 {
                format!("The box {cut} cut off was kept")
            } else {
                format!("The boxes {cut} cut off were kept")
            };
            dropped(format!("{text} {boxes}: {names}."))
        }
        None if kept.is_empty() => None,
        None if kept.len() == 1 => {
            repaired(format!("1 box that nothing reaches was kept: {names}."))
        }
        None => repaired(format!(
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
                // The one box-naming rule (rv4-N1): its label, else its kind's shown name.
                .map(box_name)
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

impl ProfileModel {
    /// F4's rule for boxes a way in added that nothing reaches and no lane holds (`ids`, as the
    /// profile holds them): each is kept in the first mode's lane, as the load keeps such a box
    /// ([`keep_unreached_boxes_among`]); a box with a lane of its own keeps it, unless that lane's
    /// mode isn't in the profile (it counts as no lane then, rv4-S2); no other box is touched.
    /// Returns the kept-box line in the load's words ([`kept_boxes_report`]: "1 box that nothing
    /// reaches was kept: ..."), None when no box needed it. The Device Pack import
    /// (P1, the lead's W3c) calls it for the boxes it gave new ids.
    pub fn keep_unreached_added_boxes(&mut self, ids: &HashSet<String>) -> Option<LoadWarning> {
        // A lane whose mode isn't in the profile counts as no lane (rv4-S2, the lead): the box is
        // kept by the first-mode rule and named, never left in a mode nobody sees.
        let modes: HashSet<String> = self.doc.modes.iter().map(|m| m.name.clone()).collect();
        for action in self.doc.library.iter_mut() {
            let ours = action.attribute("id").is_some_and(|id| ids.contains(id));
            if ours && crate::flow::lane_of(action).is_some_and(|lane| !modes.contains(&lane.mode))
            {
                crate::flow::set_lane(action, None);
            }
        }
        let kept = keep_unreached_boxes_among(&mut self.doc, Some(ids));
        if kept.is_empty() {
            return None;
        }
        self.sync();
        kept_boxes_report(None, &kept)
    }
}
