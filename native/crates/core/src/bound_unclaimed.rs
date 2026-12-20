// SPDX-License-Identifier: GPL-3.0-only

//! 03 S158 (D-03-OUTPUT-NOT-CLAIMED): the outputs a binding sends to on one vJoy that its
//! output module does not claim, so they are not sent. The Output View lists them (greyed,
//! with a Claim button) and the Home vJoy card counts them. Every binding of every mode is
//! read, with the actions each one reaches (a macro's or a container's children too).
//!
//! Layer note: this reads the profile document only; nothing here touches vJoy.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::modules::{Claim, Kind};
use crate::profile_model::actions::child_ids;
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
    let id: i64 = property_text(action, "vjoy-device-id")?.trim().parse().ok()?;
    let number: u32 = property_text(action, "vjoy-input-id")?.trim().parse().ok()?;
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

fn walk<'a>(
    library: &'a HashMap<String, &'a Element>,
    root: &'a Element,
    seen: &mut HashSet<String>,
    out: &mut Vec<&'a Element>,
) {
    if !seen.insert(normalize_uuid(root.attribute("id").unwrap_or(""))) {
        return;
    }
    out.push(root);
    for child in child_ids(root) {
        if let Some(found) = library.get(&normalize_uuid(&child)) {
            walk(library, found, seen, out);
        }
    }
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
    let library: HashMap<String, &Element> = profile
        .library
        .iter()
        .map(|a| (normalize_uuid(a.attribute("id").unwrap_or("")), a))
        .collect();
    let mut found: BTreeMap<(u8, u32), (Kind, Vec<String>)> = BTreeMap::new();
    for input in &profile.inputs {
        let mut seen: HashSet<String> = HashSet::new();
        let mut reached: Vec<&Element> = Vec::new();
        for binding in &input.bindings {
            if let Some(root) = library.get(&normalize_uuid(&binding.root_action)) {
                walk(&library, root, &mut seen, &mut reached);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;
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
                root_action: root.into(),
                behavior: "button".into(),
                virtual_button: None,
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
    fn an_output_reached_through_a_child_action_counts() {
        let mut p = profile();
        let mut parent = Element::new("action");
        parent.set_attribute("id", "44444444-4444-4444-4444-444444444444");
        parent.set_attribute("type", "condition");
        let mut list = Element::new("true-actions");
        list.children
            .push(Node::Element(Element::with_text("action-id", A3)));
        parent.children.push(Node::Element(list));
        p.library.push(parent);
        p.inputs = vec![input("Default", "7", "44444444-4444-4444-4444-444444444444")];
        let got = bound_unclaimed(&p, 2, Some(&Claim::default()));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].index, 9);
    }

    #[test]
    fn claim_adds_the_unclaimed_to_what_is_claimed() {
        let now = claim(&[1], &[]);
        let list = bound_unclaimed(&profile(), 1, Some(&now));
        let after = claim_with(&now, &list);
        assert_eq!(after.buttons.iter().copied().collect::<Vec<_>>(), vec![1, 5]);
        assert_eq!(after.axes.iter().copied().collect::<Vec<_>>(), vec![2]);
        assert!(bound_unclaimed(&profile(), 1, Some(&after)).is_empty());
    }

    #[test]
    fn claim_with_no_module_makes_the_claims_from_empty() {
        let list = bound_unclaimed(&profile(), 1, None);
        let after = claim_with(&Claim::default(), &list);
        assert!(after.buttons.contains(&5) && after.axes.contains(&2));
    }
}
