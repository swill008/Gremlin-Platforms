// SPDX-License-Identifier: GPL-3.0-only

//! Building the wiring from a profile: unknown and unfinished boxes, missing ones, the input
//! type each box works as, and the properties that travel with an emit.

use std::cell::RefCell;

use super::{
    action, button, connects, factory, linked, profile, recorder, root, seen, wiring, In, MODES,
    SEEN,
};
use crate::error::Result;
use crate::event::{Event, Value};
use crate::profile_xml::{read, Element};
use crate::wiring::{
    Action, ActionContext, ActionFactory, ActionProperty, BuildContext, LeftOut, LeftOutWhy, Wiring,
};

/// 16 S5, 05 S99: a box of a kind this program doesn't know runs nothing and nothing leaves
/// it; an unfinished box is left out (and listed); the box beside them runs.
#[test]
fn unknown_and_unfinished_actions_are_skipped() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["u", "n", "a1"]),
            linked(
                action("u", "from-the-future", &[]),
                &connects("u", "out", &["a2"]),
            ),
            action("n", "unfinished", &[]),
            recorder("a1", "known", "both"),
            recorder("a2", "after-unknown", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["known true Native"]);
    assert_eq!(
        w.left_out(),
        [LeftOut {
            boxes: vec!["n".to_owned()],
            why: LeftOutWhy::Unfinished
        }]
    );
}

#[test]
fn a_missing_child_action_is_left_out_of_the_build() {
    // 05 S67 (list 25): the link to the missing action is left out; the one beside it runs.
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["gone", "known"]),
            recorder("known", "known", "both"),
        ],
        MODES,
    );
    assert!(
        Wiring::build(&p, &factory()).is_ok(),
        "a missing child doesn't fail the build"
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["known true Native"]);
}

#[test]
fn golden_profiles_build_with_every_action_unknown() {
    for text in [
        include_str!("../../../../../../test/golden_files/profile/actions_all.xml"),
        include_str!("../../../../../../test/golden_files/profile/devices_mixed.xml"),
        include_str!("../../../../../../test/golden_files/profile/v17_sample.xml"),
    ] {
        let p = read(text).unwrap();
        let mut w = Wiring::build(&p, &ActionFactory::new()).unwrap();
        w.start("Default");
        w.process_event(button(1, true));
    }
}

/// Records whether DisableAutoRelease reached it, and how many properties.
pub(super) struct PropertyProbe;

impl Action for PropertyProbe {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let line = format!(
            "{} {}",
            ctx.has_property(ActionProperty::DisableAutoRelease),
            ctx.properties().len()
        );
        SEEN.with(|s| s.borrow_mut().push(line));
        true
    }
}

/// Emits along `out` with DisableAutoRelease added (as Smart Toggle does).
pub(super) struct Holder;

impl Action for Holder {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
            ctx.emit("out", event, value)
        })
    }
}

pub(super) fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(PropertyProbe)))
}

pub(super) fn build_holder(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Holder)))
}

/// 16 S10 (properties travel with the emit, contract 3.6): what a box sets around its emit
/// reaches every box that emit reaches, further emits add up, and the boxes beside it see none
/// of it. Fails on the old code: no emit, the properties lived inside one list.
#[test]
fn properties_travel_with_the_emit_only() {
    let holder = |id: &str, to: &[&str]| {
        linked(
            action(id, "holder", &[("activation-mode", "disallowed")]),
            &connects(id, "out", to),
        )
    };
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["h", "p3"]),
            holder("h", &["p1", "h2"]),
            holder("h2", &["p2"]),
            action("p1", "probe", &[]),
            action("p2", "probe", &[]),
            action("p3", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("probe", build_probe);
    f.register("holder", build_holder);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["true 1", "true 2", "false 0"]);
}

thread_local! {
    static BUILT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Records "<id>:<behaviour>" as it is built, then passes what reaches it on along its
/// point `point` ("out" unless set).
pub(super) fn build_typed(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or("?");
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("{id}:{}", ctx.behavior().name()))
    });
    super::build_echo(e, ctx)
}

pub(super) fn typed_wiring(inputs: &[In<'_>], library: &[String]) -> Vec<String> {
    BUILT.with(|b| b.borrow_mut().clear());
    let p = profile(inputs, library, MODES);
    let mut f = factory();
    f.register("typed", build_typed);
    // Axis Delta's points pass buttons (its declared point type, 16 S18).
    f.register("axis-delta", build_typed);
    Wiring::build(&p, &f).unwrap();
    BUILT.with(|b| b.borrow().clone())
}

pub(super) fn typed(id: &str, to: &[&str]) -> String {
    linked(action(id, "typed", &[]), &connects(id, "out", to))
}

/// 05 S164, 16 S6: a box works as the input type its connections bring: the binding's own,
/// or what the point it hangs from declares (Axis Delta's points pass buttons). Fails on the old
/// code: no connections.
#[test]
fn actions_are_built_as_their_bindings_behavior() {
    let built = typed_wiring(
        &[("axis", "Default", "1", "r", "")],
        &[
            root("r", &["h", "t"]),
            linked(
                action("h", "axis-delta", &[("point", "positive")]),
                &connects("h", "positive", &["k"]),
            ),
            typed("k", &[]),
            typed("t", &[]),
        ],
    );
    assert_eq!(built, ["h:axis", "k:button", "t:axis"]);
}

/// 16 S10, 06 S198: a box two bindings reach is built once; one reached as two input types (a
/// file the editor would refuse, 16 S6) keeps the first, and so does what it leads to. Fails on
/// the old code: a run object for every place it is used.
#[test]
fn a_shared_action_keeps_the_first_bindings_type() {
    let built = typed_wiring(
        &[
            ("axis", "Default", "1", "r1", ""),
            ("hat", "Default", "1", "r2", ""),
        ],
        &[
            root("r1", &["t"]),
            root("r2", &["t"]),
            typed("t", &["k"]),
            typed("k", &[]),
        ],
    );
    assert_eq!(built, ["t:axis", "k:axis"]);
}

/// A virtual-button binding on an axis works as a button.
#[test]
fn a_virtual_button_binding_builds_its_actions_as_buttons() {
    let vb = "<virtual-button><lower-limit>0.2</lower-limit><upper-limit>1.0</upper-limit>                  <axis-button-direction>anywhere</axis-button-direction></virtual-button>";
    let built = typed_wiring(
        &[("axis", "Default", "1", "r", vb)],
        &[root("r", &["t"]), typed("t", &[])],
    );
    assert_eq!(built, ["t:button"]);
}
