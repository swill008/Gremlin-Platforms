// SPDX-License-Identifier: GPL-3.0-only

//! The model's gate leader edits (16 S68, S77, S92, S93; gates pass 35 a, 41 a). Every test
//! fails on a9e14cddf: a binding had no gate leaders and none of these calls existed, so a gate
//! was always passed.

use super::gate_leader_edit::{HAS_LEADER, NOT_DETACHED};
use super::leader_edit::no_leader;
use super::refusal::Refusal;
use super::*;
use crate::flow::{End, Gate, GateCut, GateLeaders, LeaderLook, Place};
use crate::profile_xml::{Binding, Input};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const P: Place = Place { x: 610, y: 350 };
const Q: Place = Place { x: 40, y: -8 };

/// One button binding `s1`, whole, connected to a keyboard box (a binding with no connection
/// is not saved, 04 S68).
fn model() -> ProfileModel {
    let mut m = ProfileModel::new();
    m.group_mut(STICK).push(Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: "Default".to_owned(),
        input_id: "1".to_owned(),
        osc_uid: None,
        bindings: vec![Binding {
            id: "s1".to_owned(),
            behavior: "button".to_owned(),
            virtual_button: None,
            note: String::new(),
            plugin_command: None,
            place: None,
            gate_places: crate::flow::GatePlaces::default(),
            size: crate::flow::SavedSize::default(),
            gate_sizes: crate::flow::GateSizes::default(),
            gate_leaders: GateLeaders::default(),
            connections: vec![crate::flow::BoxConnection {
                id: "c1".to_owned(),
                from: "s1".to_owned(),
                point: crate::flow::OUT.to_owned(),
                to: "key".to_owned(),
                order: 1,
                look: LeaderLook::default(),
            }],
        }],
        action_name: String::new(),
    });
    let mut key = crate::profile_xml::Element::new("action");
    key.set_attribute("id", "key");
    key.set_attribute("type", "map-to-keyboard");
    m.doc.library = vec![key];
    m.sync();
    assert!(m.xml_text().contains(r#"<binding id="s1""#));
    m
}

fn cut(m: &ProfileModel, gate: Gate) -> Option<GateCut> {
    m.gate_leaders("s1").unwrap().get(gate).cut
}

fn saved(m: &ProfileModel) -> &crate::flow::GateLeaders {
    &m.document().inputs[0].bindings[0].gate_leaders
}

/// Detaching an end cuts the binding there; the other end too cuts both; putting each back
/// leaves the other free, then the leader is whole again. The document follows every step.
#[test]
fn detaching_and_rejoining_the_ends_cuts_and_mends_the_binding() {
    let mut m = model();
    assert_eq!(m.gate_leaders("s1"), Some(&GateLeaders::default()));
    let edits = m.own_edit_count();
    m.detach_gate_end("s1", Gate::Claim, End::Output, Q)
        .unwrap();
    assert_eq!(cut(&m, Gate::Claim), Some(GateCut::Output(Q)));
    assert_eq!(
        cut(&m, Gate::Mode),
        None,
        "the other gate's leader stays whole"
    );
    assert!(m.own_edit_count() > edits);
    m.detach_gate_end("s1", Gate::Claim, End::Input, P).unwrap();
    assert_eq!(
        cut(&m, Gate::Claim),
        Some(GateCut::Both { out: Q, into: P })
    );
    assert_eq!(
        saved(&m),
        m.gate_leaders("s1").unwrap(),
        "the document follows"
    );
    m.rejoin_gate_end("s1", Gate::Claim, End::Output).unwrap();
    assert_eq!(cut(&m, Gate::Claim), Some(GateCut::Input(P)));
    m.move_gate_end("s1", Gate::Claim, End::Input, Q).unwrap();
    assert_eq!(cut(&m, Gate::Claim), Some(GateCut::Input(Q)));
    m.rejoin_gate_end("s1", Gate::Claim, End::Input).unwrap();
    assert_eq!(m.gate_leaders("s1"), Some(&GateLeaders::default()));
    assert!(
        !m.xml_text().contains("gate-leader"),
        "whole again, nothing saved"
    );
}

/// Moving or putting back an end that is on its point is refused; so is any call on a start
/// that isn't there, naming the leader's id.
#[test]
fn an_end_on_its_point_cant_be_moved_or_put_back() {
    let mut m = model();
    let refused = Err(Refusal(NOT_DETACHED.to_owned()));
    assert_eq!(m.move_gate_end("s1", Gate::Mode, End::Output, P), refused);
    assert_eq!(m.rejoin_gate_end("s1", Gate::Mode, End::Input), refused);
    m.detach_gate_end("s1", Gate::Mode, End::Output, P).unwrap();
    assert_eq!(m.rejoin_gate_end("s1", Gate::Mode, End::Input), refused);
    assert_eq!(
        m.detach_gate_end("nobody", Gate::Mode, End::Output, P),
        Err(no_leader("nobody/into-mode"))
    );
}

/// A deleted leader keeps the binding cut until it is drawn again, whole with the default look;
/// a leader that isn't deleted can't be drawn, and a deleted one has no ends or look to change.
#[test]
fn a_deleted_gate_leader_stays_cut_until_drawn_again() {
    let mut m = model();
    let look = LeaderLook {
        weight: 30,
        ..LeaderLook::default()
    };
    m.set_gate_look("s1", Gate::Mode, look.clone()).unwrap();
    assert_eq!(m.gate_leaders("s1").unwrap().mode.look, look);
    assert_eq!(
        m.draw_gate_leader("s1", Gate::Mode),
        Err(Refusal(HAS_LEADER.to_owned()))
    );
    m.delete_gate_leader("s1", Gate::Mode).unwrap();
    assert_eq!(cut(&m, Gate::Mode), Some(GateCut::Gone));
    assert!(m
        .xml_text()
        .contains(r#"<gate-leader into="mode" cut="gone"/>"#));
    let gone = Err(no_leader("s1/into-mode"));
    assert_eq!(m.delete_gate_leader("s1", Gate::Mode), gone);
    assert_eq!(m.detach_gate_end("s1", Gate::Mode, End::Input, P), gone);
    assert_eq!(m.set_gate_look("s1", Gate::Mode, look), gone);
    m.draw_gate_leader("s1", Gate::Mode).unwrap();
    assert_eq!(m.gate_leaders("s1"), Some(&GateLeaders::default()));
}

/// While running (04 S49, 16 S92): what cuts or mends the binding is refused; a free end's
/// move and a look are layout and work (16 S93).
#[test]
fn cutting_and_mending_refuse_while_running_and_layout_does_not() {
    let mut m = model();
    m.detach_gate_end("s1", Gate::Claim, End::Input, P).unwrap();
    m.set_edit_lock(Some(Box::new(|| true)));
    let running = Err(Refusal::running());
    assert_eq!(m.detach_gate_end("s1", Gate::Mode, End::Output, P), running);
    assert_eq!(
        m.detach_gate_end("s1", Gate::Claim, End::Output, P),
        running
    );
    assert_eq!(m.rejoin_gate_end("s1", Gate::Claim, End::Input), running);
    assert_eq!(m.delete_gate_leader("s1", Gate::Mode), running);
    m.move_gate_end("s1", Gate::Claim, End::Input, Q).unwrap();
    m.detach_gate_end("s1", Gate::Claim, End::Input, P).unwrap();
    m.set_gate_look("s1", Gate::Claim, LeaderLook::default())
        .unwrap();
    let look = LeaderLook {
        color: "#ff0000".to_owned(),
        ..LeaderLook::default()
    };
    m.set_gate_look("s1", Gate::Claim, look).unwrap();
    assert_eq!(cut(&m, Gate::Claim), Some(GateCut::Input(P)));
    assert_eq!(cut(&m, Gate::Mode), None);
    m.set_edit_lock(None);
    m.delete_gate_leader("s1", Gate::Claim).unwrap();
    m.set_edit_lock(Some(Box::new(|| true)));
    assert_eq!(m.draw_gate_leader("s1", Gate::Claim), running);
}
