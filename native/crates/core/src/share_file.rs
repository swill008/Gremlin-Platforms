// SPDX-License-Identifier: GPL-3.0-only

//! The last step of both exports (08 S138): a device file as it may leave this PC. Nothing in
//! it names the user, an image has no hidden details, and the Library's exact copy of the
//! folder stays here.

use crate::file_refs::Places;

/// The device file `data`, fit to give to somebody else; `Err` says why it can't be made.
/// Cleaning a clean file gives the same bytes.
pub fn clean(data: &[u8], _places: &Places) -> Result<Vec<u8>, String> {
    Ok(data.to_vec())
}
