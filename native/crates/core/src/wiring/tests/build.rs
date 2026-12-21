// SPDX-License-Identifier: GPL-3.0-only

//! Building the wiring from a profile: unknown actions, children, loops and properties.

use std::cell::RefCell;

use super::{
    action, button, factory, profile, prop, recorder, root, seen, wiring, In, MODES, SEEN,
};
use crate::error::Result;
use crate::event::{Event, InputType, Value};
use crate::profile_xml::{read, Element};
use crate::wiring::{
    action_ids, Action, ActionContext, ActionFactory, ActionProperty, ActionSequence, BuildContext,
    Wiring,
};

#[test]
fn unknown_and_unfinished_actions_are_skipped() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["u", "n", "a1"]),
            "<action id=\"u\" type=\"from-the-future\"><actions>\
             <action-id>a2</action-id></actions></action>"
                .to_owned(),
            action("n", "unfinished", &[]),
            recorder("a1", "known", "both"),
            recorder("a2", "inside-unknown", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["known true Native"]);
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
fn a_library_loop_fails_the_build() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["r1"])],
        MODES,
    );
    assert!(Wiring::build(&p, &factory()).is_err());
}

#[test]
fn golden_profiles_build_with_every_action_unknown() {
    for text in [
        include_str!("../../../../../../test/golden_files/profile/actions_all.xml"),
        include_str!("../../../../../../test/golden_files/profile/devices_mixed.xml"),
    ] {
        let p = read(text).unwrap();
        let mut w = Wiring::build(&p, &ActionFactory::new()).unwrap();
        w.start("Default");
        w.process_event(button(1, true));
    }
}

/// Records whether DisableAutoRelease reached it.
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

/// Runs its children with DisableAutoRelease added (as Smart Toggle does).
pub(super) struct Holder(ActionSequence);

impl Action for Holder {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
            self.0.process(event, value, ctx)
        })
    }
}

pub(super) fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(PropertyProbe)))
}

pub(super) fn build_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(Holder(ActionSequence::new(
        ctx.build_ids(&ids)?,
    )))))
}

/// The old program's `properties` argument: what a parent adds reaches every action below it,
/// nested parents add up, and the actions after the parent see none of it.
#[test]
fn properties_pass_down_to_the_children_only() {
    let holder = |id: &str, children: &str| {
        format!(
            "<action id=\"{id}\" type=\"holder\"><actions>{children}</actions>{}</action>",
            prop("activation-mode", "disallowed")
        )
    };
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["h", "p3"]),
            holder("h", "<action-id>p1</action-id><action-id>h2</action-id>"),
            holder("h2", "<action-id>p2</action-id>"),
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

/// Records "<id>:<behaviour>" as it is built, then builds its own `<actions>`.
pub(super) fn build_typed(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or("?");
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("{id}:{}", ctx.behavior().name()))
    });
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    Ok(Some(Box::new(ActionSequence::new(ctx.build_ids(&ids)?))))
}

/// Like `build_typed`, but its children are buttons (`child_behavior`).
pub(super) fn build_button_holder(
    e: &Element,
    ctx: &BuildContext<'_>,
) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or("?");
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("{id}:{}", ctx.behavior().name()))
    });
    let ids = e.child("actions").map(action_ids).unwrap_or_default();
    let kids = ctx.build_ids_as(&ids, InputType::JoystickButton)?;
    BUILT.with(|b| {
        b.borrow_mut()
            .push(format!("after {id}:{}", ctx.behavior().name()))
    });
    Ok(Some(Box::new(ActionSequence::new(kids))))
}

pub(super) fn typed_wiring(inputs: &[In<'_>], library: &[String]) -> Vec<String> {
    BUILT.with(|b| b.borrow_mut().clear());
    let p = profile(inputs, library, MODES);
    let mut f = factory();
    f.register("typed", build_typed);
    f.register("holder", build_button_holder);
    Wiring::build(&p, &f).unwrap();
    BUILT.with(|b| b.borrow().clone())
}

pub(super) fn typed(id: &str, children: &[&str]) -> String {
    let ids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    format!("<action id=\"{id}\" type=\"typed\"><actions>{ids}</actions></action>")
}

pub(super) fn holder(id: &str, children: &[&str]) -> String {
    typed(id, children).replace("type=\"typed\"", "type=\"holder\"")
}

/// 05 S164: the binding's behaviour reaches the root's children, and a container's
/// `build_ids_as` gives its children another type and restores this one.
#[test]
fn actions_are_built_as_their_bindings_behavior() {
    let built = typed_wiring(
        &[("axis", "Default", "1", "r", "")],
        &[
            root("r", &["h", "t"]),
            holder("h", &["k"]),
            typed("k", &[]),
            typed("t", &[]),
        ],
    );
    assert_eq!(built, ["h:axis", "k:button", "after h:axis", "t:axis"]);
}

/// An action two bindings of different types share keeps the first type
/// (`Library.bind_behavior`), also for what it holds.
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
    assert_eq!(built, ["t:axis", "k:axis", "t:axis", "k:axis"]);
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
