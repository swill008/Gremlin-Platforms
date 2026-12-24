// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): **Delete Old Files…** (16 S299, S301): the Old layout folder, and nothing
//! else, goes to the Recycle Bin. The originals of the converted files are the only files in it:
//! a failed file stays in its place, and one left there by a run that stopped is put back in its
//! place first, so the next start lists it again (16 S280).

use super::{ConvertPorts, Report};

/// ONE-TIME (OT-8): sends the Old layout folder to the Recycle Bin.
pub fn delete_old(report: &Report, ports: &dyn ConvertPorts) -> Result<(), String> {
    let Some(folder) = &report.old_folder else {
        return Ok(());
    };
    let fs = ports.fs();
    for (item, _) in &report.failed {
        if item.in_place {
            continue;
        }
        let kept = folder.join(&item.zip_name);
        if fs.size(&kept).is_ok() && fs.size(&item.path).is_err() {
            fs.rename(&kept, &item.path)
                .map_err(|e| format!("{} couldn't be put back in its place: {e}", item.shown))?;
        }
    }
    ports.trash(folder)
}
