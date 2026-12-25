// SPDX-License-Identifier: GPL-3.0-only

//! Places are not part of what is compared (16 S97, S98; 08 S141, S146, S147): History's
//! compare, `profile.diff`, the Device Library's same-configuration text and the fingerprint of
//! an open settings editor all strip them first, so a box that only moved never differs. The
//! profile's labelled frames are layout too (16 S343, D-16-FRAMES): its `<frames>` section goes
//! with the places. So are leaders (to-do 272, 16 S97): a connection's `<look>` and the profile's
//! `<leaders>` section of loose leaders go too, so a look, a spine or a loose leader that changed
//! never differs. A size goes with its `<place>` (gates pass 31 a). Of a start's `<gate-leader>`
//! only its `cut` is compared (gates pass 35 a): its free ends and `<look>` go, and a leader left
//! with no `cut` goes, so a cut or a rejoin differs and a look, a spine or a moved free end
//! doesn't. The editor's views are no part of the profile's content either (16 S55, D-16-VIEWS):
//! its `<views>` section goes, so a saved file, which holds them, and the model's text or a
//! recovery copy, which never do, compare equal.

use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{parse_element, Element, Node};

const PLACE: &str = "place";

/// A deep copy of `element` with every `<place>` and every `<connect>`'s `<look>` removed, at
/// any depth, and a profile's `<frames>`, `<leaders>` and `<views>` sections (FRAMES,
/// pf9/frames; leaders, to-do 272; views, D-16-VIEWS); a `<gate-leader>` keeps only its gate and
/// its `cut`, and goes when whole.
pub fn strip_places(element: &Element) -> Element {
    let profile = element.tag == "profile";
    let connect = element.tag == "connect";
    Element {
        tag: element.tag.clone(),
        attributes: element.attributes.clone(),
        children: element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Element(child) if child.tag == PLACE => None,
                Node::Element(child) if profile && child.tag == super::frames::SECTION => None,
                Node::Element(child) if profile && child.tag == super::leader::SECTION => None,
                Node::Element(child) if profile && child.tag == super::views::SECTION => None,
                Node::Element(child) if connect && child.tag == super::leader::LOOK => None,
                Node::Element(child) if child.tag == super::gate_leader::GATE_LEADER => {
                    strip_gate_leader(child).map(Node::Element)
                }
                Node::Element(child) => Some(Node::Element(strip_places(child))),
                Node::Text(text) => Some(Node::Text(text.clone())),
            })
            .collect(),
    }
}

/// A `<gate-leader>` as it is compared: its gate and its cut; None when it is whole.
fn strip_gate_leader(element: &Element) -> Option<Element> {
    use super::gate_leader::{CUT, FREE_ENDS};
    element.attribute(CUT)?;
    Some(Element {
        tag: element.tag.clone(),
        attributes: element
            .attributes
            .iter()
            .filter(|(name, _)| !FREE_ENDS.contains(&name.as_str()))
            .cloned()
            .collect(),
        children: Vec::new(),
    })
}

/// The XML text `xml` with every `<place>` removed, rewritten in a normalized form: compact,
/// ElementTree style, without the XML declaration, comments, processing instructions or layout
/// white space. So it is for comparing two texts that both went through this function, never one
/// of them with a raw text, and never to be shown. Text that isn't XML comes back unchanged
/// (places included).
pub fn strip_places_text(xml: &str) -> String {
    match parse_element(xml) {
        Ok(root) => et_tostring(&strip_places(&root)),
        Err(_) => xml.to_owned(),
    }
}

#[cfg(test)]
mod tests;
