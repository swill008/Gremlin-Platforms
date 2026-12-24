// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): finding a file in the old layout by its shape, not by a number (16 S279): a
//! profile, a Device Pack or Library configuration (its bindings' blocks), a recovery copy (its
//! inner profile). A file already in the new layout is never found.

use super::convert::wires_root;
use crate::device_zip::WIRES_ENTRY;
use crate::profile_xml::{self, parse_element, Element};
use crate::stores::{PackMembers, RecoveryCopy};

/// ONE-TIME (OT-8): the profile versions of the old layout: always old, with no list too (an
/// empty old profile is found and converted, as the reader refuses it).
const OLD_VERSIONS: [u32; 3] = [14, 15, 16];

/// ONE-TIME (OT-8): an old profile root: the old shape (`profile_xml::is_old_layout`), or a
/// profile of version 14, 15 or 16.
pub(super) fn is_old_root(root: &Element) -> bool {
    let old_version = root.tag == "profile"
        && root
            .attribute("version")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .is_some_and(|v| OLD_VERSIONS.contains(&v));
    old_version || profile_xml::is_old_layout(root)
}

/// ONE-TIME (OT-8): true when the text is a profile in the old layout.
pub fn is_old_layout_profile(text: &str) -> bool {
    parse_element(text).is_ok_and(|root| root.tag == "profile" && is_old_root(&root))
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
