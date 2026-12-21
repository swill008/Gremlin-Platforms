// SPDX-License-Identifier: GPL-3.0-only
//! Writing to Elite (S27'): the plans the host writes (`rebind_plan`, `make_active_plan`), `made_active` and `verify`.

use super::{err, is_active_name, path_text, text_arg, Plugin, PluginError, Res, Swaps};
use crate::binds::{self, Slot};
use crate::commands::{self, AREAS};
use crate::control_text::{self, ControlText, DeviceId};
use crate::hardware::{self, Swap};
use crate::settings::{self, START_PRESET_FILE};
use crate::store::{self, Store};
use crate::{import, patch};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

impl Plugin {
    /// The user's devices as `control_text` needs them, from the `devices` of the call (the
    /// host's `devices()`): sticks with VID, PID and their place among the user's sticks of the
    /// same model; vJoy devices with Elite's DeviceIndex from the vJoy Order.
    pub(crate) fn device_ids(&self, args: &Value) -> Result<Vec<DeviceId>, PluginError> {
        let order = self.order()?;
        let list = args
            .get("devices")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out: Vec<DeviceId> = Vec::new();
        for d in &list {
            let Some(guid) = d.get("guid").and_then(Value::as_str) else {
                continue;
            };
            let hex = |k: &str| u16::from_str_radix(&hardware::hex4(d.get(k)), 16).unwrap_or(0);
            let (vid, pid) = (hex("vid"), hex("pid"));
            let is_vjoy = d.get("isVjoy").and_then(Value::as_bool).unwrap_or(false);
            let device_index = if is_vjoy {
                d.get("vjoyId")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .map(|n| {
                        order
                            .devices
                            .iter()
                            .find(|e| e.vjoy == n)
                            .map_or(n.saturating_sub(1), |e| e.elite_index)
                    })
            } else if vid == 0 && pid == 0 {
                None
            } else {
                // ASSUMED, check in the game: Elite counts twins in the order the host lists them.
                u32::try_from(out.iter().filter(|o| o.vid == vid && o.pid == pid).count()).ok()
            };
            out.push(DeviceId {
                guid: guid.to_string(),
                vid,
                pid,
                device_index,
                elite_name: None,
            });
        }
        Ok(out)
    }

    /// `rebind_plan {command, slot, control, keybinds?, devices?}` -> `{files, label}`: the active
    /// keybinds file with one slot changed to the pressed control. Writes nothing.
    pub(super) fn rebind_plan(&self, args: &Value) -> Res {
        if !is_active_name(text_arg(args, "keybinds").unwrap_or("")) {
            return Err(err(
                "refused",
                "Rebind in Elite changes only the keybinds Elite uses now.",
            ));
        }
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "rebind_plan needs a command."));
        };
        let slot = patch::Slot::parse(text_arg(args, "slot").unwrap_or(""))
            .ok_or_else(|| err("bad_request", "slot must be primary, secondary or binding."))?;
        let control = args
            .get("control")
            .filter(|c| c.is_object())
            .ok_or_else(|| {
                err(
                    "bad_request",
                    "rebind_plan needs the control that was pressed.",
                )
            })?;
        let info = commands::table().info(command);
        let idx = AREAS.iter().position(|(a, _)| *a == info.area).unwrap_or(0);
        let set = self.set_named("")?;
        let path = self.area_file(&set, idx)?;
        let folder = self.bindings_folder();
        if path.parent() != folder.as_deref() {
            return Err(err(
                "not_in_bindings",
                "These keybinds are one of Elite's own presets, kept with the game. Rebind changes only keybinds in your Bindings folder: change any control in Elite once so it saves your own copy.",
            ));
        }
        let devices = self.device_ids(args)?;
        let text =
            control_text::from_heard(control, &devices).map_err(|t| err("bad_control", t))?;
        let raw = store::read_bytes_limited(&path, binds::MAX_FILE_BYTES).map_err(|t| {
            err(
                "bad_file",
                format!("{} could not be read: {t}", path.display()),
            )
        })?;
        let new = patch::set_slot(&raw, command, slot, &text)
            .map_err(|e| err("patch_failed", e.to_string()))?;
        let expect = patch::Expect {
            command: command.to_string(),
            slot,
            text,
        };
        if !patch::verify_change(&raw, &new, &expect) {
            return Err(err(
                "patch_failed",
                "The change did not read back as wanted; nothing was changed.",
            ));
        }
        Ok(json!({
            "files": [file_plan(&path, &raw, &new, false)],
            "label": format!("Rebind {} in Elite", info.name),
        }))
    }

    /// `make_active_plan {keybinds, name, devices?}` -> `{files, label, name, cleared}`: their
    /// file with the hardware swap applied and its own name, added to the Bindings folder as
    /// `<Name>.<major>.<minor>.binds` (the source file's own version, e.g. 4.2 for Odyssey), then
    /// `StartPreset.4.start` switched to it in all four areas (last). Writes nothing in Elite.
    pub(super) fn make_active_plan(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        if is_active_name(id) {
            return Err(err(
                "refused",
                "These keybinds are already the ones Elite uses.",
            ));
        }
        let entry = self.imported(id)?;
        let wanted = store::clean_text(text_arg(args, "name").unwrap_or(&entry.name));
        if !patch::name_ok(&wanted) {
            return Err(err(
                "bad_name",
                "The name can't be empty, longer than 100 characters, end in a dot or a space, be a name Windows keeps for itself (CON, PRN, AUX, NUL, COM1-9, LPT1-9), or hold < > : \" / \\ | ? * .. & '.",
            ));
        }
        let folder = settings::bindings_check(self.bindings_folder().as_deref())?;
        let st = Store::load(self.data()?);
        let raw = store::read_bytes_limited(&st.file_path(&entry), binds::MAX_FILE_BYTES)
            .map_err(|t| err("bad_file", t))?;
        let imported = import::parse(raw).map_err(|t| err("bad_file", t))?;

        // The hardware swap: every command, every slot.
        let swaps = self.swaps_for(&entry, &imported.file, args)?;
        let devices = self.device_ids(args)?;
        let mut cleared: Vec<String> = Vec::new();
        let mut changes: Vec<patch::Change> = Vec::new();
        let table = commands::table();
        for cmd in &imported.file.commands {
            for (name, slot) in cmd.bound_slots() {
                let Some(text) = swapped_text(slot, &swaps, &devices) else {
                    continue;
                };
                let Some(which) = patch::Slot::parse(name) else {
                    continue;
                };
                let shown = table.info(&cmd.id).name;
                if text.is_none() && !cleared.contains(&shown) {
                    cleared.push(shown);
                }
                changes.push(patch::Change {
                    command: cmd.id.clone(),
                    slot: which,
                    text,
                });
            }
        }
        // Every slot against one read of the file, checked once (M15).
        let bytes = patch::set_slots(&imported.bytes, &changes).map_err(|e| {
            let shown = match &e {
                patch::PatchError::NoCommand(c) | patch::PatchError::NoSlot { command: c, .. } => {
                    format!("{}: ", table.info(c).name)
                }
                _ => String::new(),
            };
            err("patch_failed", format!("{shown}{e}"))
        })?;

        // Its own name inside and outside; never over an existing file of any version.
        let mut name = wanted.clone();
        let mut n = 2;
        while binds::find_preset_file(&folder, &name).is_some() {
            name = format!("{wanted} {n}");
            n += 1;
        }
        let bytes = patch::set_preset_name(&bytes, &name)
            .map_err(|e| err("patch_failed", e.to_string()))?;
        let (major, minor) = imported.version;
        let new_path = folder.join(format!("{name}.{major}.{minor}.binds"));

        let start_path = folder.join(START_PRESET_FILE);
        let start_raw = store::read_bytes_limited(&start_path, 64 * 1024).map_err(|t| {
            err(
                "bad_file",
                format!("{START_PRESET_FILE} could not be read: {t}"),
            )
        })?;
        let n4 = Some(name.as_str());
        let start_new = patch::start_preset_lines(&start_raw, [n4, n4, n4, n4])
            .map_err(|e| err("patch_failed", e.to_string()))?;

        // "Made active as" is recorded by `made_active`, once the host has written the files.
        Ok(json!({
            "files": [
                file_plan(&new_path, &[], &bytes, true),
                file_plan(&start_path, &start_raw, &start_new, false),
            ],
            "label": format!("Make {name} active in Elite"),
            "name": name,
            "cleared": cleared,
        }))
    }

    /// `made_active {keybinds, name}` -> `{recorded}`: the host wrote Make Active's files, so the
    /// imported keybinds are recorded as made active under `name`. Recorded only when Elite's
    /// Bindings folder holds that preset now (the write is confirmed, not taken on trust).
    pub(super) fn made_active(&self, args: &Value) -> Res {
        let id = text_arg(args, "keybinds").unwrap_or("");
        let name = text_arg(args, "name").unwrap_or("");
        let entry = self.imported(id)?;
        if !patch::name_ok(name) {
            return Err(err(
                "bad_name",
                "made_active needs the name Make Active wrote.",
            ));
        }
        let folder = settings::bindings_check(self.bindings_folder().as_deref())?;
        if binds::find_preset_file(&folder, name).is_none() {
            return Err(err(
                "not_written",
                format!(
                    "Elite's Bindings folder has no keybinds named {name}; nothing was recorded."
                ),
            ));
        }
        let mut st = Store::load(self.data()?);
        st.set_made_active_as(&entry.id, name)
            .map_err(|t| err("save_failed", t))?;
        Ok(json!({"recorded": true}))
    }

    /// `verify {path, bytes_b64, command?, slot?, control?, devices?}` -> `{ok, problem}`: the
    /// file in Elite's Bindings folder holds exactly these bytes and reads as Elite keybinds;
    /// with `command`, `slot` and `control` also that the slot holds that control.
    pub(super) fn verify(&self, args: &Value) -> Res {
        let path = PathBuf::from(text_arg(args, "path").unwrap_or(""));
        let in_bindings = self
            .bindings_folder()
            .is_some_and(|f| path.parent() == Some(f.as_path()));
        if !in_bindings || !path.parent().is_some_and(|p| self.allowed(p)) {
            return Err(err(
                "refused",
                "verify reads only files in Elite's Bindings folder.",
            ));
        }
        let expected = store::from_b64(text_arg(args, "bytes_b64").unwrap_or(""))
            .map_err(|t| err("bad_request", t))?;
        let problem = |t: &str| -> Res { Ok(json!({"ok": false, "problem": t})) };
        let disk = match store::read_bytes_limited(&path, binds::MAX_FILE_BYTES) {
            Ok(b) => b,
            Err(t) => return problem(&format!("The file could not be read: {t}")),
        };
        if disk != expected {
            return problem("The file does not hold what was written.");
        }
        let is_binds = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("binds"));
        if is_binds
            && !store::text_of(&disk)
                .ok()
                .is_some_and(|t| binds::parse(t).is_ok())
        {
            return problem("The file does not read as Elite keybinds.");
        }
        if let (Some(command), Some(slot), Some(control)) = (
            text_arg(args, "command"),
            text_arg(args, "slot").and_then(patch::Slot::parse),
            args.get("control").filter(|c| c.is_object()),
        ) {
            let text = control_text::from_heard(control, &self.device_ids(args)?)
                .map_err(|t| err("bad_control", t))?;
            let expect = patch::Expect {
                command: command.to_string(),
                slot,
                text,
            };
            if !patch::verify(&disk, &expect) {
                return problem("The slot does not hold the control that was chosen.");
            }
        }
        Ok(json!({"ok": true, "problem": ""}))
    }
}

/// One file of a write plan: `{path, bytes_b64, expectHash, newHash, create}`. `expectHash` is
/// the SHA-256 (hex) of the file as the plan read it ("" for a file that must not exist yet);
/// the host refuses when the file changed since. `newHash` is the SHA-256 of the new bytes, for
/// the read-back.
pub(crate) fn file_plan(path: &Path, old: &[u8], new: &[u8], create: bool) -> Value {
    json!({
        "path": path_text(path),
        "bytes_b64": store::to_b64(new),
        "expectHash": if create { String::new() } else { store::sha256_hex(old) },
        "newHash": store::sha256_hex(new),
        "create": create,
    })
}

/// A control of theirs written as it is (keyboard, mouse, their vJoy).
fn kept_part(c: &binds::Control) -> control_text::Part {
    control_text::Part {
        device: c.device.clone(),
        device_index: (c.device == "vJoy").then_some(c.device_index),
        key: c.key.clone(),
    }
}

/// What a slot of theirs becomes after the swap: None when nothing in it is a stick (keyboard,
/// mouse, their vJoy stay as they are); `ControlText::none()` (the slot left empty) when its
/// stick is left empty, has no swap, or the control can't be named on the user's device.
fn swapped_text(slot: &Slot, swaps: &Swaps, devices: &[DeviceId]) -> Option<ControlText> {
    let swappable = |c: &binds::Control| hardware::kind_of(&c.device).swappable();
    if !std::iter::once(&slot.control)
        .chain(slot.modifiers.iter())
        .any(swappable)
    {
        return None;
    }
    let heard_of = |c: &binds::Control| match swaps.get(&import::key_of(c)) {
        Some((Swap::Device(m), _)) => hardware::heard_for(c, m),
        _ => None,
    };
    let part_of = |c: &binds::Control| -> Option<control_text::Part> {
        if !swappable(c) {
            return Some(kept_part(c));
        }
        let heard = heard_of(c)?;
        control_text::from_heard(&heard, devices)
            .ok()
            .map(|t| t.part())
    };
    let Some(main) = part_of(&slot.control) else {
        return Some(ControlText::none());
    };
    let mut modifiers = Vec::new();
    for m in &slot.modifiers {
        let Some(p) = part_of(m) else {
            return Some(ControlText::none());
        };
        modifiers.push(p);
    }
    Some(ControlText {
        device: main.device,
        device_index: main.device_index,
        key: main.key,
        modifiers,
    })
}
