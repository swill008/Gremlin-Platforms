// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): a value changer inside a Condition, with actions after the Condition (16
//! S314). The old Condition handed the value it was given to the list it ran, so a Response
//! Curve, an Axis Sensitivity or a Merge Axis there changed what the actions after the Condition
//! got. A connection gives each box its own copy (16 S17), so those actions are connected from
//! the end of each branch instead: from the out point of the branch's last value changer, or
//! from the Condition's own point where the branch changes nothing (an empty branch too), each
//! after the branch's own actions. One branch ran per value, so each of them still runs once,
//! with the value it got before. The converter and the check read a Condition the same way here;
//! a case that can't be shown the same is refused with the reason (16 S296).

use super::memory_split::{leaks_out_of_condition, MemoryRule};
use super::old_reader::{self, OldLibrary, OldList, OLD_LISTS, REFERENCE};
use crate::profile_xml::Element;

const CONDITION: &str = "condition";

/// ONE-TIME (OT-8): why a value changer inside a Condition, with actions after it, can't be
/// converted; one of the reasons below follows.
const LEAK: &str = "A Response Curve, Axis Sensitivity or Merge Axis inside a Condition changes \
    the value the actions after the Condition get, and connections can't keep that here: ";
const NOT_BOTH: &str =
    "the Condition doesn't act on both press and release, and the actions after it got every value.";
const IN_MERGE: &str = "the Condition is inside a Merge Axis that has actions after it.";
const HAT: &str = "the input is treated as a hat, and a push that changes the branch centres \
    the old branch first, which would reach the actions after the Condition too.";
const MEMORY: &str = "an action after the Condition keeps a memory (a Tempo, a Chain or a \
    Condition, for example), and each branch would get its own.";

/// True when the old action is a Condition whose lists change the value it was given, so the
/// actions after it follow the end of each branch.
pub(super) fn carries(library: &OldLibrary<'_>, action: &Element) -> bool {
    old_reader::kind_of(action) == CONDITION
        && leaks_out_of_condition(library, action.attribute("id").unwrap_or_default(), 0)
}

/// The Condition's lists, one per point in its old order (true, then false), each with the ids
/// `after` it added at its end; a branch it held no list for is those ids alone.
pub(super) fn branches(condition: &Element, after: &[String]) -> Vec<OldList> {
    let held = old_reader::lists_of(condition);
    let points = OLD_LISTS
        .iter()
        .find(|(kind, _)| *kind == CONDITION)
        .map_or(&[][..], |(_, lists)| *lists);
    points
        .iter()
        .map(|(_, point)| {
            let mut ids = held
                .iter()
                .find(|l| l.point == *point)
                .map(|l| l.ids.clone())
                .unwrap_or_default();
            ids.extend_from_slice(after);
            OldList {
                point: (*point).to_owned(),
                ids,
            }
        })
        .collect()
}

/// Why the Condition `condition`, with the ids `after` it in its list, can't be converted by the
/// rule above, in plain words; None when it can. `continues`: its list is a Merge Axis's, with
/// actions after the Merge Axis (they would follow from more than one end). `behavior`: how the
/// binding treats its input ("button", "axis", "hat"; empty for a box no binding reaches).
pub(super) fn refused(
    library: &OldLibrary<'_>,
    condition: &Element,
    after: &[String],
    continues: bool,
    behavior: &str,
    memory: &mut MemoryRule,
) -> Option<String> {
    let both = old_reader::property_value(condition, "activation-mode")
        .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("both"));
    let why = if !both {
        NOT_BOTH
    } else if continues {
        IN_MERGE
    } else if behavior == "hat" {
        HAT
    } else if after
        .iter()
        .filter(|id| {
            library
                .get(id)
                .is_some_and(|a| old_reader::kind_of(a) != REFERENCE)
        })
        .any(|id| memory.copied(library, id))
    {
        MEMORY
    } else {
        return None;
    };
    Some(format!("{LEAK}{why}"))
}
