// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): finding a file in the old layout by its shape, not by a number (16 S279): a
//! profile, a Device Pack or Library configuration (its bindings' blocks), a recovery copy (its
//! inner profile). A file already in the new layout is never converted; a profile in it that says
//! version 14, 15 or 16 is listed, so the report says why (Q3 F6).

use super::convert::wires_root;
use super::ConvertError;
use crate::device_zip::WIRES_ENTRY;
use crate::flow;
use crate::profile_xml::{self, parse_element, Element};
use crate::stores::{PackMembers, RecoveryCopy};

/// ONE-TIME (OT-8): the profile versions of the old layout. A profile with one of them and no
/// shape either way (an empty old profile) is found and converted, as the reader refuses it.
const OLD_VERSIONS: [u32; 3] = [14, 15, 16];

/// The version 14, 15 or 16 a profile root says it is, if it says one.
fn says_old_version(root: &Element) -> Option<u32> {
    let version = root.attribute("version")?.trim().parse::<u32>().ok()?;
    (root.tag == "profile" && OLD_VERSIONS.contains(&version)).then_some(version)
}

/// True when the root has the new layout's shape: a start (`<binding>`) in an input, or a
/// connection or a lane in a box.
fn has_new_shape(root: &Element) -> bool {
    let sections = |tag: &'static str| root.elements().filter(move |e| e.tag == tag);
    let starts = sections("inputs")
        .flat_map(|s| s.elements().filter(|e| e.tag == "input"))
        .any(|input| input.elements().any(|e| e.tag == "binding"));
    starts
        || sections("library")
            .flat_map(|l| l.elements().filter(|a| a.tag == "action"))
            .any(|a| !flow::connections_of(a).is_empty() || flow::lane_of(a).is_some())
}

/// ONE-TIME (OT-8): Ok for an old profile root (16 S279): the old shape
/// (`profile_xml::is_old_layout`), or version 14, 15 or 16 without the new shape. A root in the
/// new layout that says version 14, 15 or 16 is not converted, and says so (Q3 F6).
pub(super) fn check_old_root(root: &Element) -> Result<(), ConvertError> {
    if profile_xml::is_old_layout(root) {
        return Ok(());
    }
    match says_old_version(root) {
        Some(version) if has_new_shape(root) => Err(ConvertError::AlreadyNewLayout(version)),
        Some(_) => Ok(()),
        None => Err(ConvertError::NotOldLayout),
    }
}

/// ONE-TIME (OT-8): true when the text is a profile in the old layout, or one that says version
/// 14, 15 or 16: the window lists it, so the report can say why one in the new layout is not
/// converted ([`check_old_root`]).
pub fn is_old_layout_profile(text: &str) -> bool {
    parse_element(text).is_ok_and(|root| {
        root.tag == "profile"
            && (profile_xml::is_old_layout(&root) || says_old_version(&root).is_some())
    })
}

/// ONE-TIME (OT-8): true when the pack's bindings are in the old layout, whatever its number
/// (a pack with no bindings is read as it is).
pub fn is_old_layout_pack(bytes: &[u8]) -> bool {
    let Ok(pack) = PackMembers::read(bytes) else {
        return false;
    };
    let Some((_, wires)) = pack.members.iter().find(|(name, _)| name == WIRES_ENTRY) else {
        return false;
    };
    let Ok(wires) = serde_json::from_slice::<serde_json::Value>(wires) else {
        return false;
    };
    // A block that can't be read can't be converted either: the pack is left as it is.
    wires_root(&wires).is_ok_and(|root| profile_xml::is_old_layout(&root))
}

/// ONE-TIME (OT-8): true when the recovery copy's inner profile is in the old layout.
pub fn is_old_layout_recovery(json: &str) -> bool {
    RecoveryCopy::read(json).is_ok_and(|copy| is_old_layout_profile(&copy.xml))
}
