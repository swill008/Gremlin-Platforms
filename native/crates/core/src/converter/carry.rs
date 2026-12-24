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
//! changer that could change its value, with something after it, is refused.
//!
//! A Tempo and every Double Tap also handed one value to both their lists at times, so a changer
//! in one list changed what the other got: on a reset (the first list, then the second, with one
//! value), and every time in three cases: a Tempo acting on press (the short list's press value
//! is the long list's; the release after a long press runs the long list, then the short one,
//! with one value) and a Double Tap acting on both taps (single, then double, with one value on
//! the second tap and its release). Connections give each list its own copy, so those are refused
//! too. The converter and the check read every container the same way here; a case that can't
//! be shown the same is refused with the reason (16 S296).
//!
//! The check reads the old side through these same functions, so it can't catch a case this
//! file misreads: only tests built from the old Python code can.

use std::collections::HashMap;

use super::memory_split::MemoryRule;
use super::old_reader::{self, OldLibrary, OldList, CHANGED_THE_VALUE, OLD_LISTS, REFERENCE};
use crate::flow::OUT;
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

/// ONE-TIME (OT-8): why a value changer inside a container that handed its value on now and then,
/// or to its other list, can't be converted (16 S296). Each sentence says when the old one did it.
const NOW_AND_THEN: &str = "connections can't keep a change that reached them only then.";
const OWN_COPY: &str = "connections give each list its own copy of the value.";
const SMART_TOGGLE_WHEN: &str = "A Response Curve, Axis Sensitivity or Merge Axis inside a Smart \
    Toggle changed the value the actions after the Smart Toggle got on the press that started it, \
    and only then: ";
const TEMPO_WHEN: &str = "A Response Curve or Merge Axis inside a Tempo changed the value the \
    actions after the Tempo got when a second press came before the release (it reset the Tempo, \
    running both its lists with that press's value), and only then: ";
const TEMPO_RESET: &str = "A Response Curve or Merge Axis in a Tempo's short list changed the \
    value its long list got when a second press came before the release (it reset the Tempo, \
    running both lists with one value, the short list first), and only then: ";
const TEMPO_PRESS_LONG: &str = "A Response Curve or Merge Axis in a Tempo's short list changed \
    the value its long list got: the Tempo acts on press, so on every long press both lists got \
    the one press value, the short list first; ";
const TEMPO_PRESS_SHORT: &str = "A Response Curve or Merge Axis in a Tempo's long list changed \
    the value its short list got: the Tempo acts on press, so on the release after every long \
    press both lists got the one release value, the long list first; ";
const DOUBLE_TAP_WHEN: &str = "A Response Curve or Merge Axis inside a Double Tap acting on both \
    taps changed the value the actions after the Double Tap got when a release came with no \
    press before it (it reset the Double Tap, running both its lists with that release), and \
    only then: ";
const DOUBLE_TAP_RESET: &str = "A Response Curve or Merge Axis in a Double Tap's single-tap list \
    changed the value its double-tap list got when an event out of order (a press while a tap \
    was still held, for example) reset the Double Tap, running both lists with one value, the \
    single-tap list first, and only then: ";
const DOUBLE_TAP_BOTH: &str = "A Response Curve or Merge Axis in a Double Tap's single-tap list \
    changed the value its double-tap list got: the Double Tap acts on both taps, so on every \
    second tap and its release both lists got the one value, the single-tap list first; ";

/// ONE-TIME (OT-8): why a Chain with a value changer in a step can't be converted (16 S314). The
/// old Chain decided whether to move on from the value its step left; the new one decides from
/// the value before the step.
const CHAIN_DECIDES: &str = "A Chain step changes the value the Chain uses to decide when to move \
    on (a Response Curve, Axis Sensitivity or Merge Axis can turn a value from zero to non-zero \
    or back); the old Chain decided after its step, the new Chain decides before it, so it would \
    move on at other times.";

/// Why the Chain `action` can't be converted because a step changes the value it moves on by, in
/// plain words; None when it can (or it is another kind). `behavior`: how the binding treats its
/// input; a button's values were not changed by an Axis Sensitivity.
pub(super) fn chain_decides(
    library: &OldLibrary<'_>,
    action: &Element,
    behavior: &str,
) -> Option<String> {
    (old_reader::kind_of(action) == CHAIN
        && list_changes(
            library,
            &old_reader::lists_of(action),
            behavior == "button",
            &mut Known::new(),
        ))
    .then(|| CHAIN_DECIDES.to_owned())
}

/// True for a Condition and a Chain: they handed the value they were given to the one list they
/// ran (a branch, a step), so the actions after them follow the end of each ([`branches`]).
pub(super) fn branched(kind: &str) -> bool {
    kind == CONDITION || kind == CHAIN
}

/// True when the old action's `activate-on` is `on`: a Double Tap acting on both taps
/// ("combined"), a Tempo acting on press ("press").
fn activates_on(action: &Element, on: &str) -> bool {
    old_reader::property_value(action, "activate-on")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case(on))
}

fn combined(action: &Element) -> bool {
    activates_on(action, "combined")
}

/// True when the old action handed the value it was given to its lists, always or now and then.
fn hands_on(action: &Element) -> bool {
    match old_reader::kind_of(action) {
        CONDITION | CHAIN | SMART_TOGGLE | TEMPO => true,
        DOUBLE_TAP => combined(action),
        _ => false,
    }
}

/// The answers of [`changes`] for one question, per old action and `buttons`.
type Known = HashMap<(String, bool), bool>;

/// True when the old action `id`, given a value handed on, changed it: a value changer, or a
/// container that handed it on to a list that changed it. `buttons`: the value is a button's (a
/// Tempo and a Double Tap ran on those alone), which an Axis Sensitivity left as it was. Each
/// answer is worked out once; an id met again while it is being worked out (an old loop, which
/// the walks refuse after this) adds nothing, as in [`MemoryRule::copied`].
fn changes(library: &OldLibrary<'_>, id: &str, buttons: bool, known: &mut Known) -> bool {
    let Some(action) = library.get(id) else {
        return false;
    };
    let kind = old_reader::kind_of(action);
    if CHANGED_THE_VALUE.contains(&kind) {
        return !(buttons && kind == AXIS_SENSITIVITY);
    }
    if !hands_on(action) {
        return false;
    }
    let key = (old_reader::key(id), buttons);
    if let Some(answer) = known.get(&key) {
        return *answer;
    }
    known.insert(key.clone(), false);
    let inner = buttons || kind == TEMPO || kind == DOUBLE_TAP;
    let answer = list_changes(library, &old_reader::lists_of(action), inner, known);
    known.insert(key, answer);
    answer
}

fn list_changes(
    library: &OldLibrary<'_>,
    lists: &[OldList],
    buttons: bool,
    known: &mut Known,
) -> bool {
    lists
        .iter()
        .flat_map(|list| list.ids.iter())
        .any(|child| changes(library, child, buttons, known))
}

/// True when the old action is a Condition or a Chain whose lists change the value it was given,
/// so the actions after it follow the end of each of its lists.
pub(super) fn carries(library: &OldLibrary<'_>, action: &Element) -> bool {
    branched(old_reader::kind_of(action))
        && list_changes(
            library,
            &old_reader::lists_of(action),
            false,
            &mut Known::new(),
        )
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
/// when it can (or it is another kind). `later`: actions run after it in its list. Also refused:
/// a change in a Tempo's or a Double Tap's first list (short, single) that reached its second,
/// and in a Tempo acting on press, a change in its long list that reached its short one.
pub(super) fn now_and_then(
    library: &OldLibrary<'_>,
    action: &Element,
    later: bool,
) -> Option<String> {
    let kind = old_reader::kind_of(action);
    let ((first, second), buttons) = match kind {
        SMART_TOGGLE => ((OUT, ""), false),
        TEMPO => (("short", "long"), true),
        DOUBLE_TAP => (("single", "double"), true),
        _ => return None,
    };
    let lists = old_reader::lists_of(action);
    let list = |point: &str| lists.iter().find(|l| l.point == point);
    let changed = |point: &str| {
        list(point).is_some_and(|l| {
            list_changes(library, std::slice::from_ref(l), buttons, &mut Known::new())
        })
    };
    let runs = |point: &str| list(point).is_some_and(|l| runs_something(library, l));
    let on_press = kind == TEMPO && activates_on(action, "press");
    let every_time = on_press || (kind == DOUBLE_TAP && combined(action));
    let why = if later && hands_on(action) && (changed(first) || changed(second)) {
        match kind {
            SMART_TOGGLE => format!("{SMART_TOGGLE_WHEN}{NOW_AND_THEN}"),
            TEMPO => format!("{TEMPO_WHEN}{NOW_AND_THEN}"),
            _ => format!("{DOUBLE_TAP_WHEN}{NOW_AND_THEN}"),
        }
    } else if kind != SMART_TOGGLE && changed(first) && runs(second) {
        match (kind, every_time) {
            (TEMPO, true) => format!("{TEMPO_PRESS_LONG}{OWN_COPY}"),
            (TEMPO, false) => format!("{TEMPO_RESET}{NOW_AND_THEN}"),
            (_, true) => format!("{DOUBLE_TAP_BOTH}{OWN_COPY}"),
            (_, false) => format!("{DOUBLE_TAP_RESET}{NOW_AND_THEN}"),
        }
    } else if on_press && changed(second) && runs(first) {
        format!("{TEMPO_PRESS_SHORT}{OWN_COPY}")
    } else {
        return None;
    };
    Some(why)
}
