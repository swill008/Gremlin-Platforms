// SPDX-License-Identifier: GPL-3.0-only

//! 03 S158 (D-03-OUTPUT-NOT-CLAIMED): the outputs a binding sends to on one vJoy that its
//! output module does not claim, so they are not sent. The Output View lists them (greyed,
//! with a Claim button) and the Home vJoy card counts them. Every binding of every mode is
//! read, with the boxes each one's connections reach.
//!
//! Layer note: this reads the profile document only; nothing here touches vJoy.

use std::collections::BTreeMap;

use crate::flow::FlowGraph;
use crate::modules::{Claim, Kind};
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Profile};

/// One output a binding sends to that the output module does not claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unclaimed {
    pub kind: Kind,
    /// The vJoy's own number of the control (axis number, button number, hat number).
    pub index: u32,
    /// The sending bindings, for the tooltip: "Stick A button 3 (Default)".
    pub sent_by: Vec<String>,
}

fn property_text(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

/// Where a Map to vJoy action sends to: (vJoy, kind, number). A key is a button, as Map to
/// vJoy treats it; an action whose properties can't be read sends nowhere.
fn target_of(action: &Element) -> Option<(i64, Kind, u32)> {
    if action.attribute("type") != Some("map-to-vjoy") {
        return None;
    }
    let id: i64 = property_text(action, "vjoy-device-id")?
        .trim()
        .parse()
        .ok()?;
    let number: u32 = property_text(action, "vjoy-input-id")?
        .trim()
        .parse()
        .ok()?;
    let kind = match property_text(action, "vjoy-input-type")?
        .trim()
        .to_lowercase()
        .as_str()
    {
        "axis" => Kind::Axis,
        "hat" => Kind::Hat,
        "button" | "key" => Kind::Button,
        _ => return None,
    };
    Some((id, kind, number))
}

fn sender_name(profile: &Profile, input: &crate::profile_xml::Input) -> String {
    let device = profile
        .devices
        .iter()
        .find(|d| normalize_uuid(&d.device_id) == normalize_uuid(&input.device_id))
        .map_or_else(|| input.device_id.clone(), |d| d.device_name.clone());
    format!(
        "{device} {} {} ({})",
        input.input_type, input.input_id, input.mode
    )
}

/// Every output the profile's bindings (any mode) send to on `vjoy_id` that `claim` does not
/// allow, in kind order (axes, buttons, hats) then number. `claim` is `None` for a vJoy with
/// no output module: then every bound output is listed.
///
/// Contract note: the contract named the vJoy by its guid; a profile's Map to vJoy actions
/// name it by number, so the number is the key here (the Home card and the Output View both
/// know it).
pub fn bound_unclaimed(profile: &Profile, vjoy_id: i64, claim: Option<&Claim>) -> Vec<Unclaimed> {
    let graph = FlowGraph::of(profile);
    let mut found: BTreeMap<(u8, u32), (Kind, Vec<String>)> = BTreeMap::new();
    for input in &profile.inputs {
        // Each box once per input, whichever of its starts reaches it (06 S200).
        let starts: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
        let reached: Vec<&Element> = graph
            .reach(&starts)
            .iter()
            .filter_map(|id| profile.action(id))
            .collect();
        for action in reached {
            let Some((id, kind, number)) = target_of(action) else {
                continue;
            };
            if id != vjoy_id || claim.is_some_and(|c| c.allows(kind, number)) {
                continue;
            }
            let order = match kind {
                Kind::Axis => 0,
                Kind::Button => 1,
                _ => 2,
            };
            let entry = found.entry((order, number)).or_insert((kind, Vec::new()));
            let who = sender_name(profile, input);
            if !entry.1.contains(&who) {
                entry.1.push(who);
            }
        }
    }
    found
        .into_iter()
        .map(|((_, index), (kind, sent_by))| Unclaimed {
            kind,
            index,
            sent_by,
        })
        .collect()
}

/// The claim after **Claim**: what it claims now plus every unclaimed output, so the caller
/// writes it through the existing claim merge (03 S120: the file read fresh, a damaged file
/// refused) as one History entry. With no module, `current` is empty.
pub fn claim_with(current: &Claim, unclaimed: &[Unclaimed]) -> Claim {
    let mut out = current.clone();
    for u in unclaimed {
        match u.kind {
            Kind::Axis => out.axes.insert(u.index),
            Kind::Button => out.buttons.insert(u.index),
            _ => out.hats.insert(u.index),
        };
    }
    out
}

/// **Claim**, the one step the Output View's button and the Home vJoy card's link share
/// (03 S158, S159): the vJoy's output module claims every unclaimed output, written through
/// the existing claim merge (`MapperWorld::write_claim`: the file read fresh, a damaged file
/// refused). A vJoy with no output module gets its module first (03 S119). False when
/// nothing was written. The caller wraps it in one History entry.
pub fn claim_unclaimed(
    world: &dyn crate::auto_mapping::MapperWorld,
    vjoy_id: u32,
    unclaimed: &[Unclaimed],
) -> bool {
    if unclaimed.is_empty() {
        return false;
    }
    let Some(mut dest) = world
        .output_modules()
        .into_iter()
        .find(|d| d.vjoy_id == vjoy_id)
    else {
        return false;
    };
    if !dest.has_module() {
        match world.make_output_module(&dest) {
            Some(made) => dest = made,
            None => return false,
        }
    }
    let mut merged = claim_with(&dest.claim, unclaimed);
    merged.keys_chosen = false;
    world.write_claim(&dest, &merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::BoxConnection;
    use crate::profile_model::actions::property;
    use crate::profile_xml::{Binding, Device, Input, Node};

    fn vjoy_action(id: &str, vjoy: i64, kind: &str, number: u32) -> Element {
        let mut a = Element::new("action");
        a.set_attribute("id", id);
        a.set_attribute("type", "map-to-vjoy");
        for (k, n, v) in [
            ("int", "vjoy-device-id", vjoy.to_string()),
            ("int", "vjoy-input-id", number.to_string()),
            ("input_type", "vjoy-input-type", kind.to_owned()),
        ] {
            a.children.push(Node::Element(property(k, n, &v)));
        }
        a
    }

    const A1: &str = "11111111-1111-1111-1111-111111111111";
    const A2: &str = "22222222-2222-2222-2222-222222222222";
    const A3: &str = "33333333-3333-3333-3333-333333333333";

    fn input(mode: &str, id: &str, root: &str) -> Input {
        Input {
            device_id: "AAAAAAAA-0000-4000-8000-000000000001".into(),
            input_type: "button".into(),
            mode: mode.into(),
            input_id: id.into(),
            osc_uid: None,
            bindings: vec![Binding {
                id: format!("start-{mode}-{id}"),
                behavior: "button".into(),
                virtual_button: None,
                note: String::new(),
                place: None,
                gate_places: crate::flow::GatePlaces::default(),
                size: crate::flow::SavedSize::default(),
                gate_sizes: crate::flow::GateSizes::default(),
                gate_leaders: crate::flow::GateLeaders::default(),
                plugin_command: None,
                connections: vec![BoxConnection {
                    id: format!("connect-{mode}-{id}"),
                    from: format!("start-{mode}-{id}"),
                    point: "out".into(),
                    to: root.into(),
                    order: 1,
                    look: crate::flow::LeaderLook::default(),
                }],
            }],
            action_name: String::new(),
        }
    }

    fn profile() -> Profile {
        let mut p = Profile::default();
        p.devices.push(Device {
            device_id: "AAAAAAAA-0000-4000-8000-000000000001".into(),
            device_name: "Stick A".into(),
        });
        p.library = vec![
            vjoy_action(A1, 1, "button", 5),
            vjoy_action(A2, 1, "axis", 2),
            vjoy_action(A3, 2, "button", 9),
        ];
        // Button 5 in Default, the same output again in Extra, an axis, and a vJoy 2 send.
        p.inputs = vec![
            input("Default", "1", A1),
            input("Extra", "2", A1),
            input("Default", "3", A2),
            input("Default", "4", A3),
        ];
        p
    }

    fn claim(buttons: &[u32], axes: &[u32]) -> Claim {
        Claim {
            buttons: buttons.iter().copied().collect(),
            axes: axes.iter().copied().collect(),
            ..Claim::default()
        }
    }

    #[test]
    fn a_claimed_output_is_not_listed() {
        let got = bound_unclaimed(&profile(), 1, Some(&claim(&[5], &[2])));
        assert!(got.is_empty());
    }

    #[test]
    fn an_unclaimed_output_is_listed_with_who_sends_it_from_any_mode() {
        let got = bound_unclaimed(&profile(), 1, Some(&claim(&[], &[2])));
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].kind, got[0].index), (Kind::Button, 5));
        assert_eq!(
            got[0].sent_by,
            vec![
                "Stick A button 1 (Default)".to_owned(),
                "Stick A button 2 (Extra)".to_owned()
            ]
        );
    }

    #[test]
    fn no_output_module_lists_every_bound_output_of_that_vjoy_only() {
        let got = bound_unclaimed(&profile(), 1, None);
        let list: Vec<(Kind, u32)> = got.iter().map(|u| (u.kind, u.index)).collect();
        assert_eq!(list, vec![(Kind::Axis, 2), (Kind::Button, 5)]);
        let other = bound_unclaimed(&profile(), 2, None);
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].index, 9);
    }

    #[test]
    fn an_output_reached_through_a_connected_box_counts() {
        let mut p = profile();
        let mut parent = Element::new("action");
        parent.set_attribute("id", "44444444-4444-4444-4444-444444444444");
        parent.set_attribute("type", "condition");
        crate::flow::add_connection(&mut parent, "link-1", "true", A3, None);
        p.library.push(parent);
        p.inputs = vec![input(
            "Default",
            "7",
            "44444444-4444-4444-4444-444444444444",
        )];
        let got = bound_unclaimed(&p, 2, Some(&Claim::default()));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].index, 9);
    }

    #[test]
    fn claim_adds_the_unclaimed_to_what_is_claimed() {
        let now = claim(&[1], &[]);
        let list = bound_unclaimed(&profile(), 1, Some(&now));
        let after = claim_with(&now, &list);
        assert_eq!(
            after.buttons.iter().copied().collect::<Vec<_>>(),
            vec![1, 5]
        );
        assert_eq!(after.axes.iter().copied().collect::<Vec<_>>(), vec![2]);
        assert!(bound_unclaimed(&profile(), 1, Some(&after)).is_empty());
    }

    #[test]
    fn claim_with_no_module_makes_the_claims_from_empty() {
        let list = bound_unclaimed(&profile(), 1, None);
        let after = claim_with(&Claim::default(), &list);
        assert!(after.buttons.contains(&5) && after.axes.contains(&2));
    }

    /// A world with one vJoy (1) and the files it writes, as the mapper's own fake does.
    struct FakeWorld {
        has_module: bool,
        claim: Claim,
        written: std::cell::RefCell<Vec<Claim>>,
        made: std::cell::Cell<u32>,
    }

    impl crate::auto_mapping::MapperWorld for FakeWorld {
        fn input_modules(&self) -> Vec<crate::auto_mapping::SourceRow> {
            Vec::new()
        }
        fn output_modules(&self) -> Vec<crate::auto_mapping::DestRow> {
            vec![crate::auto_mapping::DestRow {
                slug: "vjoy-1".into(),
                name: String::new(),
                path: if self.has_module {
                    "M/vjoy-1/module.json".into()
                } else {
                    std::path::PathBuf::new()
                },
                vjoy_id: 1,
                claim: self.claim.clone(),
            }]
        }
        fn devices_in_folder(&self, _: &std::path::Path) -> Vec<String> {
            Vec::new()
        }
        fn vjoy_limits(&self, _: u32) -> Option<crate::auto_mapping::Limits> {
            None
        }
        fn write_claim(&self, dest: &crate::auto_mapping::DestRow, merged: &Claim) -> bool {
            assert!(dest.has_module(), "a claim goes only into a made module");
            self.written.borrow_mut().push(merged.clone());
            true
        }
        fn make_output_module(
            &self,
            dest: &crate::auto_mapping::DestRow,
        ) -> Option<crate::auto_mapping::DestRow> {
            self.made.set(self.made.get() + 1);
            Some(crate::auto_mapping::DestRow {
                path: "M/vjoy-1/module.json".into(),
                claim: Claim::default(),
                ..dest.clone()
            })
        }
        fn create_env(&self, _: crate::event::InputType) -> crate::profile_model::CreateEnv {
            crate::profile_model::CreateEnv::default()
        }
    }

    fn world(has_module: bool, claim: Claim) -> FakeWorld {
        FakeWorld {
            has_module,
            claim,
            written: Default::default(),
            made: Default::default(),
        }
    }

    /// Fails on the old code: no `claim_unclaimed` (nothing connected Claim to the claim merge).
    #[test]
    fn claim_unclaimed_writes_what_is_claimed_plus_the_unclaimed_once() {
        let now = claim(&[1], &[]);
        let w = world(true, now.clone());
        let list = bound_unclaimed(&profile(), 1, Some(&now));
        assert!(claim_unclaimed(&w, 1, &list));
        let written = w.written.borrow();
        assert_eq!(written.len(), 1, "one write");
        assert_eq!(
            written[0].buttons.iter().copied().collect::<Vec<_>>(),
            vec![1, 5]
        );
        assert!(written[0].axes.contains(&2));
        assert_eq!(w.made.get(), 0);
    }

    /// Fails on the old code: no `claim_unclaimed`; a vJoy with no module needs its module made
    /// first with these claims (03 S159).
    #[test]
    fn claim_unclaimed_with_no_module_makes_the_module_first() {
        let w = world(false, Claim::default());
        let list = bound_unclaimed(&profile(), 1, None);
        assert!(claim_unclaimed(&w, 1, &list));
        assert_eq!(w.made.get(), 1);
        let written = w.written.borrow();
        assert_eq!(written.len(), 1);
        assert!(written[0].buttons.contains(&5) && written[0].axes.contains(&2));
    }

    #[test]
    fn claim_unclaimed_with_nothing_unclaimed_writes_nothing() {
        let w = world(true, Claim::default());
        assert!(!claim_unclaimed(&w, 1, &[]));
        assert!(w.written.borrow().is_empty());
    }
}
