// SPDX-License-Identifier: GPL-3.0-only

//! A shared item edited right on a box (16 S325, 09 S200; the user's answer 2, 2026-12-24): a Send OSC target's
//! address (host:port, picture C-2) or a Logical Device input's name. It follows the insert rule (D-Q10 a): the item
//! is changed in memory, the file that holds it shows `*` (OSC's file, the Logical Device's file), nothing is saved,
//! the next File › Save Profile writes it, and the editor's list takes it back in one Undo step.
//!
//! The step's page part is D-OWNERS' [`OutsideState`]: `before` names the item as it was, `after` as edited, and
//! nothing else, so the one FlowEditor restore ([`OutsideOwners::page_restore`]) puts back an insert's step and an
//! edit's step alike, the edited item in place.

use serde_json::Value;

use crate::flow_insert::outside::{OutsideOwners, OutsideState};
use crate::logical_rows::Ref;
use crate::notices::Topic;
use crate::owners::Doc;

/// What a box edits of a shared item. Carries values its ui caller has already checked (the OSC address by Module
/// Setup's own `check_target`, contract 3.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedEdit {
    /// The Send OSC box's "host:port" (C-2), checked.
    OscTargetAddress { id: String, host: String, port: i64 },
    /// The Logical Device input's own name, its user label (`LogicalRows::set_user_label`; its only rule: the text
    /// stripped, the system name cleared).
    LogicalName { uid: String, name: String },
}

/// The two sides of a shared edit's page part: each names only the one item edited (the target under
/// `osc_targets` by id, the input under `logical` by uid). `before == after` when the item already read so.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedChange {
    pub before: OutsideState,
    pub after: OutsideState,
}

impl OutsideOwners {
    /// 16 S325, 09 S200, answer 2: the change in memory (`dirty()`; the file that holds it shows `*`); nothing is
    /// saved; the next File › Save Profile writes it (D-OWNERS 1.3: the pending targets written with the inputs in
    /// one write). A target: the held row (the list waiting in memory, else the file's), its host and port changed,
    /// set where it is (`replace_target_unsaved`), then OSC's target readers are told. A name: set through the
    /// rows' own rule (`set_user_label`), the row read before and after in the same edit; the rows say their own
    /// notice. Answers the item as it was and as edited. Err, and nothing changed: the item isn't there any more
    /// (the words the box's "can't send" mark uses), or the owner's own sentence. Call it before the profile's lock
    /// (R7), as `make`.
    pub fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String> {
        match edit {
            SharedEdit::OscTargetAddress { id, host, port } => self.edit_target(id, host, *port),
            SharedEdit::LogicalName { uid, name } => self.edit_name(uid, name),
        }
    }

    fn held_targets(&self) -> Result<Vec<Doc>, String> {
        match self.osc.targets_unsaved() {
            Some(waiting) => Ok(waiting),
            None => self.osc.files.read_targets().map_err(|e| e.to_string()),
        }
    }

    fn held_target(&self, id: &str) -> Result<Option<Doc>, String> {
        Ok(self
            .held_targets()?
            .into_iter()
            .find(|held| target_id(held) == id.trim()))
    }

    fn edit_target(&self, id: &str, host: &str, port: i64) -> Result<SharedChange, String> {
        let gone = || target_gone(id);
        let before = self.held_target(id)?.ok_or_else(gone)?;
        let mut edited = before.clone();
        edited.insert("host".into(), Value::String(host.to_owned()));
        edited.insert("port".into(), Value::from(port));
        let changed = self.osc.replace_target_unsaved(&edited)?;
        // Ok(false): gone meanwhile, or the same already; only the second is an answer.
        let after = self.held_target(id)?.ok_or_else(gone)?;
        if changed {
            self.osc.say(Topic::OscServerSettingsChanged);
        }
        let side = |target: Doc| OutsideState {
            osc_targets: [(target_id(&target), Some(target))].into(),
            ..OutsideState::default()
        };
        Ok(SharedChange {
            before: side(before),
            after: side(after),
        })
    }

    fn edit_name(&self, uid: &str, name: &str) -> Result<SharedChange, String> {
        let rows = self.logical.edit(|rows| {
            let ident = rows.by_uid(uid)?.ident();
            let before = rows.by_uid(uid)?.to_json();
            Some(
                rows.set_user_label(Ref::Ident(ident), name)
                    .map(|()| (before, rows.by_uid(uid).map(|row| row.to_json()))),
            )
        });
        let (before, after) = rows
            .ok_or_else(|| input_gone(uid))?
            .map_err(|error| error.value().to_owned())?;
        let after = after.ok_or_else(|| input_gone(uid))?;
        let side = |row: Value| OutsideState {
            logical: [(uid.to_owned(), Some(row))].into(),
            ..OutsideState::default()
        };
        Ok(SharedChange {
            before: side(before),
            after: side(after),
        })
    }
}

/// A target's id, trimmed ("" when it has none), as OSC's owner reads it.
fn target_id(target: &Doc) -> String {
    crate::osc_files::stripped(target.get("id"))
}

/// The box's "can't send" words for a target that isn't there (`health::osc_cant_send`, a box with no saved name:
/// the id is shown).
fn target_gone(id: &str) -> String {
    format!("OSC target {} is not Found.", id.trim())
}

/// The box's "can't send" words for a Logical Device input that isn't there (`usages::actions::logical_ref`), by
/// the one name the edit carries.
fn input_gone(uid: &str) -> String {
    format!("Logical Device {uid} is not Found.")
}
