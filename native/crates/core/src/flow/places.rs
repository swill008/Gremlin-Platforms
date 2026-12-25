// SPDX-License-Identifier: GPL-3.0-only

//! Places are not part of what is compared (16 S97, S98; 08 S141, S146, S147): History's
//! compare, `profile.diff`, the Device Library's same-configuration text and the fingerprint of
//! an open settings editor all strip them first, so a box that only moved never differs. The
//! profile's labelled frames are layout too (16 S343, D-16-FRAMES): its `<frames>` section goes
//! with the places. So are leaders (to-do 272, 16 S97): a connection's `<look>` and the profile's
//! `<leaders>` section of loose leaders go too, so a look, a spine or a loose leader that changed
//! never differs.

use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{parse_element, Element, Node};

const PLACE: &str = "place";

/// A deep copy of `element` with every `<place>` and every `<connect>`'s `<look>` removed, at
/// any depth, and a profile's `<frames>` and `<leaders>` sections (FRAMES, pf9/frames; leaders,
/// to-do 272).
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
                Node::Element(child) if connect && child.tag == super::leader::LOOK => None,
                Node::Element(child) => Some(Node::Element(strip_places(child))),
                Node::Text(text) => Some(Node::Text(text.clone())),
            })
            .collect(),
    }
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
