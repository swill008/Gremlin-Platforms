// SPDX-License-Identifier: GPL-3.0-only

//! Device Pack import (the import side; 08 S72-S79, S106;
//! 10 S23-S24, S35, S60-S64). No UI.
//!
//! Function for function: [`read_zip`], `pack_item_ids`
//! ([`item_ids`]), [`PackImport::plan_wires`],
//! [`device_limits`], the module merge, the picture writer, the wires apply and
//! `apply_zip` ([`PackImport::apply_zip`]). [`PackImport`] implements
//! [`PackPort`](crate::library_copy::PackPort), the port Copy to Another Stick and
//! Restore use.
//!
//! What is not in Rust yet is behind two small traits the app implements (tests fake
//! them), as `library_copy` does:
//!
//! - [`PackStore`]: the module store (device folders, damage
//!   checks, the History-recording writes, known and live devices).
//! - [`PackWorld`]: the Logical Device's and OSC's own files (`LogicalDevice`,
//!   `osc_persist`), which an import can add inputs to. [`NoWorld`] has neither.
//!
//! Differences from the old program are listed on page 14 and in the doc of the function.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::device_zip::{normal_ref, picture_ref};
use crate::event::InputType;
use crate::file_refs::Places;
use crate::json_value::truthy;
use crate::modules::{guid_key, is_output_name, UUID_OSC};
use crate::pack_refs::{refs_of, FileMoves, PackRef, RefMoves};
use crate::profile_model::actions::et_tostring;
use crate::profile_model::{normalize_uuid, InputKey, ProfileModel};
use crate::profile_xml::{parse_element, Element};
use crate::references::{axis_name_in, control_word};
use crate::stores::{pack_safe_member, DevicePack};

const PICTURES: &str = "pictures";
const IMPORTED: &str = "imported";
const DEVICE_IMAGE_KEY: &str = "deviceImage";
const DEVICE_PHOTO: &str = "device-photo.png";
const LAYOUT_KEY: &str = "layout";
const LOGICAL_KEY: &str = "logical-device";
const OSC_KEYS: [&str; 4] = ["inputs", "server", "targets", "feedback"];
const OSC_NAME: &str = "osc:";
const KEY_NAME: &str = "key:";
pub(crate) const MAP_VIEW_KEYS: [&str; 11] = [
    "gridOn",
    "snapOn",
    "snapEntOn",
    "gridSize",
    "viewPct",
    "panX",
    "panY",
    "guidesX",
    "guidesY",
    "guidesOn",
    "linkSize",
];
const PRINT_KEYS: [&str; 2] = ["printArea", "print"];
const VIEW_WORDS: [&str; 16] = [
    "layout",
    "showPads",
    "showHats",
    "showMeters",
    "meterStyle",
    "meterWidth",
    "buttonSize",
    "buttonColumns",
    "buttonWidth",
    "colorLive",
    "colorMeter",
    "colorPress",
    "padAX",
    "padAY",
    "padBX",
    "padBY",
];
const INPUT_KEYS: [&str; 11] = [
    "in.checks",
    "in.names",
    "in.calibration",
    "in.view",
    "in.groups",
    "in.layout",
    "in.mapview",
    "in.print",
    "in.logical",
    "in.osc",
    "in.image",
];
const PICTURE_EXT: [&str; 5] = [".jpg", ".jpeg", ".png", ".webp", ".bmp"];

type Doc = Map<String, Value>;
/// A file an import wrote: its path and what it held before (None: it was new).
pub type Written = (PathBuf, Option<Vec<u8>>);

/// A pack that could not be opened: "This file can't be read." (gripe 92); the system's own
/// words (`[Errno 2] No such file or directory: 'path'`) go to the log.
pub fn read_failure(e: &std::io::Error, path: &str) -> String {
    plain_pack_problem(&crate::os_errors::os_error_text(
        e,
        path,
        crate::os_errors::OsStyle::Errno,
    ))
}

/// Who an import's writes name in History and the logs.
pub const WHO: &str = "Export / Import Device";

/// The shown path: `<device folder>\module.json`.
pub fn shown_path(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(Path::file_name) {
        Some(parent) => format!("{}\\{name}", parent.to_string_lossy()),
        None => name,
    }
}

// ---- the import --------------------------------------------------------------------

/// What the window's rows picked (`apply_zip`'s `selection`).
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub items: Vec<String>,
    /// Output slug -> the module name it is put on.
    pub outputs: BTreeMap<String, String>,
    pub create_logical: bool,
    pub target_guid: String,
    /// The programs and profiles the user linked: the path in the file (`file_refs::shown`)
    /// -> the file on this PC (08 S137).
    pub links: BTreeMap<String, String>,
    /// A setup the user saved here: its programs and profiles stay linked as they are.
    pub keep_links: bool,
    /// Make Active of the program's own automatic backup (an autosave, the Swap's among them):
    /// the wires keep the places they were saved at, like a restore (16 S97, 10 S87; the user,
    /// question 36 a). Every other import lands as one block below everything.
    pub keep_places: bool,
}

/// `apply_zip`'s answer, with what Restore Import needs.
#[derive(Debug, Clone, Default)]
pub struct ApplyOutcome {
    pub ok: bool,
    pub error: String,
    pub device: String,
    pub report: String,
    /// Every file the import wrote, with what it held before (None: new).
    pub files: Vec<Written>,
    pub wires: Option<WiresUndo>,
    /// Files were written and the wires were not (the answer is still "ok").
    pub partial: bool,
    /// The device folders this import made; Restore Import removes them again.
    pub made_dirs: Vec<PathBuf>,
}

impl ApplyOutcome {
    fn fail(error: impl Into<String>) -> ApplyOutcome {
        ApplyOutcome {
            error: error.into(),
            ..ApplyOutcome::default()
        }
    }
}

/// The Device Pack import: [`PackPort`] over a [`PackStore`] and a [`PackWorld`].
pub struct PackImport<'a> {
    pub store: &'a dyn PackStore,
    pub world: &'a dyn PackWorld,
    /// What Export hides in a path, so the user's own file is known again (08 S116).
    pub places: Places,
}

mod apply;
mod describe;
mod export;
mod facts;
mod files;
mod lookups;
mod merge;
mod new_device;
mod plan;
pub(crate) mod plan_lines;
mod port;
mod read;
mod refs;
mod sounds;
mod undo;
mod values;
mod wires;
mod world;
pub mod xml_error;

use sounds::SoundPlan;

#[cfg(test)]
use apply::feedback_moved;
pub(crate) use describe::{
    base_name, calibration_text, groups_lines, logical_lines, mouse_word, osc_lines, view_lines,
};
pub use describe::{driver_notes, history_module_text, needs};
pub use export::{pack_mode_inputs, pack_modes, ExportInfo, ExportPlan, ExportWorld, PackExport};
pub(crate) use facts::{and_list, named};
pub use facts::{Facts, LinkFact};
use files::*;
pub use new_device::{ImportDevice, ImportPieces, ModulePiece};
pub use plan::parse_guid;
pub(crate) use read::vjoy_number;
pub use read::{item_ids, read_zip, too_new, wires_problem, Pictures};
pub(crate) use refs::member_kind;
pub use refs::{normalize_layout, safe_picture_name};
pub use undo::{has_actions, UndoOutcome};
pub use values::module_text;
pub(crate) use values::path_name;
pub use world::{KnownDevice, LiveDevice, NoWorld, OscIdent, PackStore, PackWorld};

// The records and the file rules are the one Undo Import owner's (08 gap #22).
pub use crate::import_undo::{ImportUndo, LastImport};

// The wires part of a record (`LastImport::wires`).
pub(crate) use plan::WiresUndo;

use plan::{
    input_xml, is_osc_block, key_of, match_modes, mode_or_default, move_library, moved_blocks,
    osc_uid_of_block, output_clash, output_moves, roots_of, set_osc_ref, tree_get, tree_of,
    InputBack, Plan, Tree,
};
use read::{
    checked_ids, checked_keys, claim_ids, controls_of, device_limits, error_text, friendly_kind,
    node_controls, pack_label, plain_pack_problem, Loaded,
};
use refs::{
    capitalize, device_image_ref, doc_direction, find_child_mut, find_text, id_key, ids_in,
    input_ref, is_background, is_picture, layout_is_empty, named_refs, plain_refs,
};
use values::{collapse, dict_of, first_text, py_int, py_int_strict, py_str, stem_of, suffix_of};
use wires::{block_id, copy_names_onto_nodes, ids_value, skeleton};

#[cfg(test)]
use plan::{vjoy_moves, xbox_number};
#[cfg(test)]
use refs::gmap_ref;
#[cfg(test)]
use wires::put_inputs_back;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn key_label_reads_python_int() {
        assert_eq!(NoWorld.key_label("1_0"), "Key 10");
        assert_eq!(NoWorld.key_label("\u{ff17}"), "Key 7");
    }
}
