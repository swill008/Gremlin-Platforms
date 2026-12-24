// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): **Delete Old Files…** (16 S299, S301): the Old layout folder, and nothing
//! else, goes to the Recycle Bin. The originals of the converted files are the only files in it:
//! a failed file stays in its place, and one left there by a run that stopped is put back in its
//! place first, so the next start lists it again (16 S280). Before anything goes, every converted
//! file whose original is in the folder is read back, checked against it again and opened with
//! the program's own reader (H9); one that doesn't read back, pass or open keeps the whole folder
//! with its reason (box review E-2), so an original goes only when its converted file opens.

use super::run::check_again;
use super::{ConvertPorts, Report};

/// ONE-TIME (OT-8): sends the Old layout folder to the Recycle Bin.
pub fn delete_old(report: &Report, ports: &dyn ConvertPorts) -> Result<(), String> {
    let Some(folder) = &report.old_folder else {
        return Ok(());
    };
    let fs = ports.fs();
    for (item, _) in &report.converted {
        if item.in_place {
            continue;
        }
        let kept = folder.join(&item.zip_name);
        let Ok(original) = fs.read(&kept) else {
            continue;
        };
        let unsafe_to_delete = |why: String| {
            format!(
                "{} doesn't read back as it was converted ({why}), so the {} folder was kept.",
                item.shown,
                super::OLD_FOLDER
            )
        };
        let converted = fs
            .read(&item.path)
            .map_err(|e| unsafe_to_delete(e.to_string()))?;
        check_again(&original, &converted).map_err(unsafe_to_delete)?;
    }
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
