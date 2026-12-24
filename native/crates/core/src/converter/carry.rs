// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): a value changer inside a Condition or a Chain, with actions after it (16
//! S314). The old Condition handed the value it was given to the branch it ran, and the old Chain
//! to the step it ran (`functor(event, value, properties)`), so a Response Curve, an Axis
//! Sensitivity or a Merge Axis there changed what the actions after them got. A connection gives
//! each box its own copy (16 S17), so those actions are connected from the end of each branch or
//! step instead: from the out point of its last value changer, or from the Condition's or Chain's
//! own point where it changes nothing (an empty one too), each after its own actions. One branch
//! or step ran per value (a press and its release the same step), so each of them still runs
//! once, with the value it got before.
//!
//! Three containers handed the value they were given on only now and then, and a copy otherwise:
//! a Smart Toggle on the press that starts it; a Tempo, and a Double Tap acting on both taps
//! (`combined`), when an event out of order resets them, to both lists one after the other. A
//! Hat Buttons never did (each direction gets a button value of its own), nor a Double Tap acting
//! on one or the other. Connections can't keep "now and then", so one of the three holding a
//! changer that could change its value, with something after it, is refused. The converter and
//! the check read every container the same way here; a case that can't be shown the same is
//! refused with the reason (16 S296).

use super::memory_split::MemoryRule;
use super::old_reader::{self, OldLibrary, OldList, CHANGED_THE_VALUE, OLD_LISTS, REFERENCE};
use crate::profile_xml::Element;

const CONDITION: &str = "condition";
const CHAIN: &str = "chain";
const SMART_TOGGLE: &str = "smart-toggle";
const TEMPO: &str = "tempo";
const DOUBLE_TAP: &str = "double-tap";
const AXIS_SENSITIVITY: &str = "axis-sensitivity";

/// ONE-TIME (OT-8): why a value changer inside a Condition or a Chain, with actions after it,
/// can't be converted; one of the reasons below follows.
fn leak(name: &str) -> String {
    format!(
        "A Response Curve, Axis Sensitivity or Merge Axis inside a {name} changes the value the \
         actions after the {name} get, and connections can't keep that here: "
    )
}
const NOT_BOTH: &str =
    "the Condition doesn't act on both press and release, and the actions after it got every value.";
const IN_MERGE: &str = "it is inside a Merge Axis that has actions after it.";
const HAT: &str = "the input is treated as a hat, and a push that changes the branch centres \
    the old branch first, which would reach the actions after the Condition too.";
const MEMORY: &str = "an action after it keeps a memory (a Tempo, a Chain or a Condition, for \
    example), and each of its lists would get its own.";

/// ONE-TIME (OT-8): why a value changer inside a container that handed its value on now and then
/// can't be converted (16 S296).
const NOW_AND_THEN: &str = "connections can't keep a change that reached them only then.";
const SMART_TOGGLE_WHEN: &str = "A Response Curve, Axis Sensitivity or Merge Axis inside a Smart \
    Toggle changed the value the actions after the Smart Toggle got on the press that started it, \
    and only then: ";
const TEMPO_WHEN: &str = "A Response Curve or Merge Axis inside a Tempo changed the value the \
    actions after the Tempo, or its long list, got when a second press came before the release \
    (it reset the Tempo), and only then: ";
const DOUBLE_TAP_WHEN: &str = "A Response Curve or Merge Axis inside a Double Tap acting on both \
    taps changed the value the actions after the Double Tap, or its double-tap list, got when a \
    release came with no press before it (it reset the Double Tap), and only then: ";

/// True for a Condition and a Chain: they handed the value they were given to the one list they
/// ran (a branch, a step), so the actions after them follow the end of each ([`branches`]).
pub(super) fn branched(kind: &str) -> bool {
    kind == CONDITION || kind == CHAIN
}

/// True for a Double Tap acting on both taps (`activate-on` "combined").
fn combined(action: &Element) -> bool {
    old_reader::property_value(action, "activate-on")
        .is_some_and(|on| on.trim().eq_ignore_ascii_case("combined"))
}

/// True when the old action handed the value it was given to its lists, always or now and then.
fn hands_on(action: &Element) -> bool {
    match old_reader::kind_of(action) {
        CONDITION | CHAIN | SMART_TOGGLE | TEMPO => true,
        DOUBLE_TAP => combined(action),
        _ => false,
    }
}

/// True when the old action `id`, given a value handed on, changed it: a value changer, or a
/// container that handed it on to a list that changed it. `buttons`: the value is a button's (a
/// Tempo and a Double Tap ran on those alone), which an Axis Sensitivity left as it was.
fn changes(library: &OldLibrary<'_>, id: &str, buttons: bool, depth: usize) -> bool {
    let Some(action) = library.get(id) else {
        return false;
    };
    let kind = old_reader::kind_of(action);
    if CHANGED_THE_VALUE.contains(&kind) {
        return !(buttons && kind == AXIS_SENSITIVITY);
    }
    if depth > 32 || !hands_on(action) {
        return false;
    }
    let buttons = buttons || kind == TEMPO || kind == DOUBLE_TAP;
    list_changes(library, &old_reader::lists_of(action), buttons, depth)
}

fn list_changes(library: &OldLibrary<'_>, lists: &[OldList], buttons: bool, depth: usize) -> bool {
    lists
        .iter()
        .flat_map(|list| list.ids.iter())
        .any(|child| changes(library, child, buttons, depth + 1))
}

/// True when the old action is a Condition or a Chain whose lists change the value it was given,
/// so the actions after it follow the end of each of its lists.
pub(super) fn carries(library: &OldLibrary<'_>, action: &Element) -> bool {
    branched(old_reader::kind_of(action))
        && list_changes(library, &old_reader::lists_of(action), false, 0)
}

/// The Condition's or Chain's lists, one per point in its old order (true, then false; step 1 to
/// its last, empty steps too), each with the ids `after` it added at its end; a point it held no
/// list for is those ids alone.
pub(super) fn branches(action: &Element, after: &[String]) -> Vec<OldList> {
    let held = old_reader::lists_of(action);
    let points: Vec<String> = if old_reader::kind_of(action) == CHAIN {
        (1..=old_reader::chain_steps(action))
            .map(|k| k.to_string())
            .collect()
    } else {
        OLD_LISTS
            .iter()
            .find(|(kind, _)| *kind == CONDITION)
            .map_or(&[][..], |(_, lists)| *lists)
            .iter()
            .map(|(_, point)| (*point).to_owned())
            .collect()
    };
    points
        .into_iter()
        .map(|point| {
            let mut ids = held
                .iter()
                .find(|l| l.point == point)
                .map(|l| l.ids.clone())
                .unwrap_or_default();
            ids.extend_from_slice(after);
            OldList { point, ids }
        })
        .collect()
}

/// Why the Condition or Chain `action`, with the ids `after` it in its list, can't be converted
/// by the rule above, in plain words; None when it can. `continues`: its list is a Merge Axis's,
/// with actions after the Merge Axis (they would follow from more than one end). `behavior`: how
/// the binding treats its input ("button", "axis", "hat"; empty for a box no binding reaches).
pub(super) fn refused(
    library: &OldLibrary<'_>,
    action: &Element,
    after: &[String],
    continues: bool,
    behavior: &str,
    memory: &mut MemoryRule,
) -> Option<String> {
    let condition = old_reader::kind_of(action) == CONDITION;
    // A Chain ran its step on every value, whatever its activation mode (it never asked it).
    let both = !condition
        || old_reader::property_value(action, "activation-mode")
            .is_some_and(|mode| mode.trim().eq_ignore_ascii_case("both"));
    let why = if !both {
        NOT_BOTH
    } else if continues {
        IN_MERGE
    } else if condition && behavior == "hat" {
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
    let name = if condition { "Condition" } else { "Chain" };
    Some(format!("{}{why}", leak(name)))
}

/// True when the list holds an action that runs (not only placeholders or missing ids).
fn runs_something(library: &OldLibrary<'_>, list: &OldList) -> bool {
    list.ids.iter().any(|id| {
        library
            .get(id)
            .is_some_and(|a| old_reader::kind_of(a) != REFERENCE)
    })
}

/// Why the Smart Toggle, Tempo or Double Tap `action` can't be converted, in plain words; None
/// when it can (or it is another kind). `later`: actions run after it in its list. A change in
/// its first list also reached its second when a reset ran both (a Tempo, a Double Tap).
pub(super) fn now_and_then(
    library: &OldLibrary<'_>,
    action: &Element,
    later: bool,
) -> Option<String> {
    let (buttons, when) = match old_reader::kind_of(action) {
        SMART_TOGGLE => (false, SMART_TOGGLE_WHEN),
        TEMPO => (true, TEMPO_WHEN),
        DOUBLE_TAP if combined(action) => (true, DOUBLE_TAP_WHEN),
        _ => return None,
    };
    let lists = old_reader::lists_of(action);
    let changed: Vec<bool> = lists
        .iter()
        .map(|list| list_changes(library, std::slice::from_ref(list), buttons, 0))
        .collect();
    // Both lists held something: the first is the short or single one (their old order).
    let into_second = lists.len() == 2 && changed[0] && runs_something(library, &lists[1]);
    let into_after = later && changed.iter().any(|c| *c);
    (into_second || into_after).then(|| format!("{when}{NOW_AND_THEN}"))
}
