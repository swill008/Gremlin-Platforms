// SPDX-License-Identifier: GPL-3.0-only

//! The Auto Mapping Tool's mapper (08 S90-S99): Map to vJoy actions from input modules onto
//! output modules, in the open profile. The one owner of the mapping and of the
//! result line (D-J3-GATE-2026-12-13-B, answer 11).
//!
//! The profile work is [`generate`] over a [`ProfileModel`]; what the program knows besides the
//! profile (the module lists, the vJoy driver, the output module's file, the plugged-in
//! devices, the first vJoy output a new action takes) is the [`MapperWorld`] port.
//!
//! One run is one History group entry (08 S97, S140): [`generate_recorded`] also gives the
//! [`RunRecord`] (every input the run touched, as it was before and after) that the app
//! writes as that entry; the claims it adds are the output module store's own entries.
//!
//! Edits go through the profile's own edit lock (04 S49): while a Run is going nothing is
//! changed and [`generate`] returns the lock's error.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::action_write::property_node;
use crate::event::InputType;
use crate::flow::{settings_of, Lane, OUT};
use crate::modules::{Claim, Kind};
use crate::profile_model::{
    normalize_uuid, CreateEnv, InputKey, InputSnapshot, ProfileModel, VjoyInput, EDIT_REFUSED_TEXT,
};
use crate::profile_xml::{Element, Node};

const NOT_CLAIMED: &str = "not claimed by the output module";
const USED: &str = "already used by another input in this mode";

/// `AutoMappingToolOptions`: the dialog's choices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub mode: String,
    pub repeat_vjoy_inputs: bool,
    pub overwrite_used_inputs: bool,
    /// Claim the matching outputs on the output module first (off by default).
    pub claim_outputs: bool,
    /// The toolbar's mode (the one being edited); the result says when the actions went into
    /// another (08 S108). Empty: not known, not said.
    pub toolbar_mode: String,
}

/// One row of the input module list (`auto_mapping_tool.input_modules()`).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRow {
    pub slug: String,
    pub name: String,
    /// The bound device id, braces removed (may be empty).
    pub guid: String,
    /// The id key the device's folder holds (`Module::folder_id`, may be empty): names the
    /// device of a module that is not plugged in and has no bound id (D-OFFLINE-EDIT).
    pub folder_id: String,
    pub dir: PathBuf,
    pub claim: Claim,
}

/// One row of the output module list (`auto_mapping_tool.output_modules()`).
#[derive(Debug, Clone, PartialEq)]
pub struct DestRow {
    pub slug: String,
    pub name: String,
    /// The module file (`module.path`), where a claim is written.
    pub path: PathBuf,
    pub vjoy_id: u32,
    pub claim: Claim,
}

impl DestRow {
    /// False for a vJoy device that has no output module yet (03 S119): the row only names
    /// the device and the world makes the module when a run needs it.
    pub fn has_module(&self) -> bool {
        !self.path.as_os_str().is_empty()
    }
}

/// What the vJoy driver gives a device (`output.vjoy_driver_ids`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Limits {
    pub axes: BTreeSet<u32>,
    pub buttons: BTreeSet<u32>,
    pub hats: BTreeSet<u32>,
}

/// What the mapper reads from the program besides the open profile.
pub trait MapperWorld {
    /// `auto_mapping_tool.input_modules()`: one row per device, sorted by name.
    fn input_modules(&self) -> Vec<SourceRow>;
    /// `auto_mapping_tool.output_modules()`: the vJoy output modules in vJoy number order.
    fn output_modules(&self) -> Vec<DestRow>;
    /// The ids of the plugged-in devices whose own folder (03 S1, S6) is `dir`.
    fn devices_in_folder(&self, dir: &Path) -> Vec<String>;
    /// The vJoy device's sizes; empty when it isn't listed; `None` when it is read back as an
    /// input, so it is no output (GL-313).
    fn vjoy_limits(&self, vjoy_id: u32) -> Option<Limits>;
    /// `merge_claim_into_output`'s write: puts `merged` into the output module's file as it is
    /// now. False when it was not written (damaged, or a write error).
    fn write_claim(&self, dest: &DestRow, merged: &Claim) -> bool;
    /// Makes the output module of a vJoy that has none (03 S119) and gives its row (its claim
    /// empty); `None` when it could not be made.
    fn make_output_module(&self, _dest: &DestRow) -> Option<DestRow> {
        None
    }
    /// What a new action of this behaviour reads of the program (`ProfileHost::create_env`).
    fn create_env(&self, behavior: InputType) -> CreateEnv;
}

/// Number ranges: 1, 2, 3, 7 -> "1-3, 7".
pub fn ranges(numbers: &[u32]) -> String {
    let values: BTreeSet<u32> = numbers.iter().copied().collect();
    let mut out: Vec<String> = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for value in values {
        run = match run {
            Some((start, prev)) if value == prev + 1 => Some((start, value)),
            Some((start, prev)) => {
                out.push(range_text(start, prev));
                Some((value, value))
            }
            None => Some((value, value)),
        };
    }
    if let Some((start, prev)) = run {
        out.push(range_text(start, prev));
    }
    out.join(", ")
}

fn range_text(start: u32, end: u32) -> String {
    if start == end {
        start.to_string()
    } else {
        format!("{start}-{end}")
    }
}

fn plural(kind: &str) -> &str {
    match kind {
        "axis" => "axes",
        "button" => "buttons",
        "hat" => "hats",
        other => other,
    }
}

/// `dill.GUID.from_str(text).uuid`: the id in the profile's form; `None` for text that is not
/// an id.
fn parse_uuid(text: &str) -> Option<String> {
    let id = normalize_uuid(text);
    let bytes = id.as_bytes();
    let shaped = bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    shaped.then_some(id)
}

/// The input module's device by id, never by its name (twins share a name,
/// 03 S90a): its bound id; else the id its folder holds, so a device that is not plugged in
/// gets its bindings under its own id (03 S150); else the one plugged-in device whose folder
/// is this module's.
fn source_device(world: &dyn MapperWorld, source: &SourceRow) -> Option<String> {
    let text = source.guid.trim();
    if !text.is_empty() {
        return parse_uuid(text);
    }
    let folder_id = source.folder_id.trim();
    if !folder_id.is_empty() {
        return parse_uuid(folder_id);
    }
    if source.dir.as_os_str().is_empty() {
        return None;
    }
    let mut users = world.devices_in_folder(&source.dir);
    if users.len() == 1 {
        users.pop().map(|id| normalize_uuid(&id))
    } else {
        None
    }
}

/// `merge_claim_into_output`'s merge: what the output module claims now plus the input module's
/// selection (a Keyboard list and the friendly names kept).
fn merged_claim(current: &Claim, claim: &Claim) -> Claim {
    let mut friendly = current.friendly.clone();
    for (key, value) in &claim.friendly {
        friendly.insert(key.clone(), value.clone());
    }
    Claim {
        buttons: current.buttons.union(&claim.buttons).copied().collect(),
        axes: current.axes.union(&claim.axes).copied().collect(),
        hats: current.hats.union(&claim.hats).copied().collect(),
        keys: current.keys.clone(),
        friendly,
        keys_chosen: false,
    }
}

/// Puts `text` into the property `name`, made with its type when missing.
fn set_property(action: &mut Element, name: &str, xml_type: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name) {
            continue;
        }
        for inner in &mut p.children {
            if let Node::Element(v) = inner {
                if v.tag == "value" {
                    v.set_text(text);
                    return;
                }
            }
        }
        p.children
            .push(Node::Element(Element::with_text("value", text)));
        return;
    }
    action
        .children
        .push(Node::Element(property_node(xml_type, name, text)));
}

/// The state of one run (`AutoMappingTool`'s fields).
#[derive(Default)]
struct Run {
    created: usize,
    retained: usize,
    /// Each input the run touched, as it was before (first touch), in the order touched.
    touched: Vec<(InputKey, Option<InputSnapshot>)>,
    skipped: BTreeMap<(String, String, String), Vec<u32>>,
}

impl Run {
    /// Keeps what `key` holds now, before the run changes it (once per input).
    fn touch(&mut self, model: &ProfileModel, key: &InputKey) {
        if self.touched.iter().any(|(k, _)| k == key) {
            return;
        }
        self.touched
            .push((key.clone(), model.input_snapshot_keeping_empty(key)));
    }

    fn skip(&mut self, dest: &DestRow, kind: &str, reason: &str, hid: u32) {
        let name = if dest.name.is_empty() {
            format!("vJoy {}", dest.vjoy_id)
        } else {
            dest.name.clone()
        };
        self.skipped
            .entry((name, kind.to_owned(), reason.to_owned()))
            .or_default()
            .push(hid);
    }

    fn skipped_report(&self) -> Vec<String> {
        self.skipped
            .iter()
            .map(|((name, kind, reason), ids)| {
                format!("Skipped {name} {} {}: {reason}.", plural(kind), ranges(ids))
            })
            .collect()
    }

    fn created_report(&self, mode: &str) -> String {
        let (made, kept) = (self.created, self.retained);
        let actions = if made == 1 { "action" } else { "actions" };
        let kept_text = if kept == 1 {
            "1 input kept its actions".to_owned()
        } else {
            format!("{kept} inputs kept their actions")
        };
        format!("Made {made} {actions} in {mode}; {kept_text}.")
    }

    fn toolbar_note(&self, options: &Options) -> Vec<String> {
        let toolbar = &options.toolbar_mode;
        if self.created == 0 || toolbar.is_empty() || *toolbar == options.mode {
            return Vec::new();
        }
        vec![format!(
            "The toolbar shows {toolbar}: switch to {} to see them.",
            options.mode
        )]
    }
}

/// A Map to vJoy box on the input: a new binding start of the input, connected to it, the box
/// made for the input's type and not placed (the Binding Flow Editor lays it out, 08 S90).
/// False: no such box can be made here (no vJoy output), and nothing is left behind.
fn create_mapping(
    model: &mut ProfileModel,
    world: &dyn MapperWorld,
    key: &InputKey,
    target: &VjoyInput,
) -> bool {
    let env = world.create_env(key.input_type);
    let lane = Lane {
        mode: key.mode.clone(),
        binding: None,
    };
    let Ok(made) = model.add_box("map-to-vjoy", key.input_type, lane, None, &env) else {
        return false;
    };
    let Some(mut settings) = model.action(&made).map(settings_of) else {
        return false;
    };
    set_property(
        &mut settings,
        "vjoy-device-id",
        "int",
        &target.vjoy_id.to_string(),
    );
    set_property(
        &mut settings,
        "vjoy-input-id",
        "int",
        &target.input_id.to_string(),
    );
    set_property(
        &mut settings,
        "vjoy-input-type",
        "input_type",
        target.input_type.name(),
    );
    let done = model.set_box_settings(&made, &settings).is_ok()
        && model
            .add_start(key, key.input_type)
            .and_then(|start| {
                model.connect(&start, OUT, &made).map_err(|refused| {
                    let _ = model.remove_start(&start);
                    refused
                })
            })
            .is_ok();
    if !done {
        let _ = model.delete_boxes(&[made.as_str()], &[]);
    }
    done
}

/// One input a run touched, as it was before and after (None: not in the profile).
#[derive(Debug, Clone, PartialEq)]
pub struct TouchedInput {
    pub key: InputKey,
    pub before: Option<InputSnapshot>,
    pub after: Option<InputSnapshot>,
}

/// What one run changed (08 S140): written by the app as one History group entry.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunRecord {
    pub mode: String,
    /// Actions made.
    pub created: usize,
    /// The inputs the run changed (an input left as it was is not here).
    pub inputs: Vec<TouchedInput>,
}

impl RunRecord {
    /// The group entry's title (08 S140).
    pub fn title(&self) -> String {
        let actions = if self.created == 1 {
            "action"
        } else {
            "actions"
        };
        format!(
            "Auto Mapping Tool: made {} {actions} in {}",
            self.created, self.mode
        )
    }
}

/// `generate_module_mappings`: the result line the dialog shows. `Err` is the edit lock's text
/// while a Run is going (nothing is changed).
///
/// # Errors
/// The profile is running (04 S49).
pub fn generate(
    model: &mut ProfileModel,
    world: &dyn MapperWorld,
    source_slugs: &[String],
    dest_slugs: &[String],
    options: &Options,
) -> Result<String, String> {
    generate_recorded(model, world, source_slugs, dest_slugs, options).map(|(line, _)| line)
}

/// [`generate`] with what the run changed (08 S97, S140), for the History group entry.
///
/// # Errors
/// The profile is running (04 S49).
pub fn generate_recorded(
    model: &mut ProfileModel,
    world: &dyn MapperWorld,
    source_slugs: &[String],
    dest_slugs: &[String],
    options: &Options,
) -> Result<(String, RunRecord), String> {
    let sources: Vec<SourceRow> = world
        .input_modules()
        .into_iter()
        .filter(|row| source_slugs.contains(&row.slug))
        .collect();
    let mut dests: Vec<DestRow> = world
        .output_modules()
        .into_iter()
        .filter(|row| dest_slugs.contains(&row.slug))
        .collect();
    if sources.is_empty() {
        return Ok(("No input module selected".to_owned(), RunRecord::default()));
    }
    if dests.is_empty() {
        return Ok(("No output module selected".to_owned(), RunRecord::default()));
    }
    if model.refuse_edit() {
        return Err(EDIT_REFUSED_TEXT.to_owned());
    }
    let mut run = Run::default();
    let pairs: Vec<(usize, usize)> = if options.repeat_vjoy_inputs {
        (0..sources.len()).map(|s| (s, s % dests.len())).collect()
    } else {
        (0..sources.len().min(dests.len()))
            .map(|i| (i, i))
            .collect()
    };
    // More input modules than outputs: the rest get nothing (said, not silently dropped).
    let unpaired: Vec<String> = sources[pairs.len()..]
        .iter()
        .map(|s| {
            if s.name.is_empty() {
                s.slug.clone()
            } else {
                s.name.clone()
            }
        })
        .collect();
    let mut used: HashSet<VjoyInput> = model.vjoy_outputs_used(&options.mode).into_iter().collect();
    for (source_at, dest_at) in pairs {
        let source = &sources[source_at];
        let Some(device) = source_device(world, source) else {
            continue;
        };
        if [Kind::Axis, Kind::Button, Kind::Hat]
            .iter()
            .all(|kind| source.claim.ids(*kind).is_empty())
        {
            continue;
        }
        let vjoy_id = dests[dest_at].vjoy_id;
        let as_input = format!("vJoy {vjoy_id} is used as an input");
        let Some(limits) = world.vjoy_limits(vjoy_id) else {
            // Read back as an input (Options): it can't be sent to, and a Map to vJoy action
            // can't be made for it (GL-313).
            for (kind, name) in [
                (Kind::Axis, "axis"),
                (Kind::Button, "button"),
                (Kind::Hat, "hat"),
            ] {
                for hid in source.claim.ids(kind) {
                    run.skip(&dests[dest_at], name, &as_input, hid);
                }
            }
            continue;
        };
        // 03 S119: a vJoy with no output module gets its module first; the claims "Also claim
        // the matching outputs" adds then go into it.
        if !dests[dest_at].has_module() {
            match world.make_output_module(&dests[dest_at]) {
                Some(made) => dests[dest_at] = made,
                None => {
                    let none =
                        format!("vJoy {vjoy_id} has no output module and one could not be made");
                    for (kind, name) in [
                        (Kind::Axis, "axis"),
                        (Kind::Button, "button"),
                        (Kind::Hat, "hat"),
                    ] {
                        for hid in source.claim.ids(kind) {
                            run.skip(&dests[dest_at], name, &none, hid);
                        }
                    }
                    continue;
                }
            }
        }
        if options.claim_outputs {
            let merged = merged_claim(&dests[dest_at].claim, &source.claim);
            if world.write_claim(&dests[dest_at], &merged) {
                dests[dest_at].claim = merged;
            }
        }
        let out_claim = dests[dest_at].claim.clone();
        let jobs = [
            (InputType::JoystickAxis, Kind::Axis, "axis", &limits.axes),
            (
                InputType::JoystickButton,
                Kind::Button,
                "button",
                &limits.buttons,
            ),
            (InputType::JoystickHat, Kind::Hat, "hat", &limits.hats),
        ];
        for (input_type, kind, name, on_driver) in jobs {
            let claimed_out = out_claim.ids(kind);
            for hid in source.claim.ids(kind) {
                // The output module is the limit; the driver must have it.
                if !on_driver.contains(&hid) {
                    run.skip(&dests[dest_at], name, "not on the vJoy device", hid);
                    continue;
                }
                if !claimed_out.contains(&hid) {
                    run.skip(&dests[dest_at], name, NOT_CLAIMED, hid);
                    continue;
                }
                let key = InputKey::new(&device, input_type, i64::from(hid), &options.mode);
                run.touch(model, &key);
                // An input is made where an output is skipped, as in the old program.
                let _ = model.get_or_create_input(&key);
                let existing = model.starts_of(&key).len();
                let target = VjoyInput {
                    vjoy_id: i64::from(vjoy_id),
                    input_type,
                    input_id: i64::from(hid),
                };
                let mut kept = existing;
                if options.overwrite_used_inputs {
                    // 08 S95: every start of the input in this mode goes with its boxes, except a
                    // box another control still reaches (04 S71, the model's one removal rule).
                    for start in model.starts_of(&key).into_iter().rev() {
                        let _ = model.remove_start(&start);
                    }
                    kept = 0;
                    used.remove(&target);
                }
                if kept > 0 {
                    run.retained += 1;
                    continue;
                }
                // S94: not used again; a skip, not an input that kept its actions (08 S109).
                if used.contains(&target) {
                    run.skip(&dests[dest_at], name, USED, hid);
                    continue;
                }
                if !create_mapping(model, world, &key, &target) {
                    run.skip(&dests[dest_at], name, &as_input, hid);
                    continue;
                }
                run.created += 1;
                used.insert(target);
            }
        }
    }
    let record = RunRecord {
        mode: options.mode.clone(),
        created: run.created,
        inputs: run
            .touched
            .iter()
            .filter_map(|(key, before)| {
                let after = model.input_snapshot_keeping_empty(key);
                (after != *before).then(|| TouchedInput {
                    key: key.clone(),
                    before: before.clone(),
                    after,
                })
            })
            .collect(),
    };
    Ok((report(&run, &unpaired, options), record))
}

/// The result line: the first part, what was skipped, the outputs left out and the note.
fn report(run: &Run, unpaired: &[String], options: &Options) -> String {
    let left_out = if unpaired.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "No output module left for {}: select more outputs, or turn on Combine onto selected outputs.",
            unpaired.join(", ")
        )]
    };
    let nothing = run.created == 0 && run.retained == 0;
    let reasons: BTreeSet<&str> = run.skipped.keys().map(|(_, _, r)| r.as_str()).collect();
    let first = if nothing && run.skipped.is_empty() {
        vec![
            "Input module has no selected buttons or axes that this output module can take."
                .to_owned(),
        ]
    } else if nothing && reasons == BTreeSet::from([NOT_CLAIMED]) {
        // Every output skipped as the output module claims none (S109).
        let names: BTreeSet<&str> = run.skipped.keys().map(|(n, _, _)| n.as_str()).collect();
        let names: Vec<&str> = names.into_iter().collect();
        vec![format!(
            "The output module {} claims none of these outputs: turn on Also claim the matching \
             outputs on the output module, or claim them in its Module Setup.",
            names.join(" and ")
        )]
    } else {
        let mut first = vec![run.created_report(&options.mode)];
        first.extend(run.toolbar_note(options));
        first
    };
    first
        .into_iter()
        .chain(run.skipped_report())
        .chain(left_out)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::Run;

    fn report(created: usize, retained: usize) -> String {
        let run = Run {
            created,
            retained,
            ..Run::default()
        };
        run.created_report("Default")
    }

    /// 01 S74 wording (full check D5): one is singular, many plural. The old text said
    /// "1 inputs kept their actions" and "Made 1 actions".
    #[test]
    fn the_made_report_is_singular_for_one_and_plural_for_many() {
        assert_eq!(
            report(2, 1),
            "Made 2 actions in Default; 1 input kept its actions."
        );
        assert_eq!(
            report(2, 2),
            "Made 2 actions in Default; 2 inputs kept their actions."
        );
        assert_eq!(
            report(1, 0),
            "Made 1 action in Default; 0 inputs kept their actions."
        );
    }
}
