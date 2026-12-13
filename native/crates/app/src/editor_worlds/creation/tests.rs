// SPDX-License-Identifier: GPL-3.0-only

//! What a new action takes from the program: the first vJoy output and its first axis, the
//! Logical Device's first control of a type, OSC's first target. Over the test-mode runtime
//! (the fake vJoy driver, the program's Logical Device rows) and fakes.

use std::collections::BTreeSet;

use gremlin_core::modules::Claim;

use super::*;
use crate::editor_worlds::claims::EngineClaims;
use crate::editor_worlds::testkit::kit;

struct Source {
    outputs: Vec<u32>,
    axes: Vec<u32>,
}

impl ClaimSource for Source {
    fn modules(&self) -> Vec<(u32, Claim)> {
        Vec::new()
    }

    fn outputs(&self) -> Vec<u32> {
        self.outputs.clone()
    }

    fn driver_ids(&self, _vjoy: u32, kind: Kind) -> BTreeSet<u32> {
        match kind {
            Kind::Axis => self.axes.iter().copied().collect(),
            _ => BTreeSet::new(),
        }
    }
}

type Doc = serde_json::Map<String, Value>;

/// OSC's file with the given targets.
struct Targets(Vec<Value>);

impl gremlin_core::owners::FileOwner for Targets {
    fn owner_name(&self) -> &'static str {
        "osc_files"
    }
    fn owned_paths(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

type OscResult<T> = gremlin_core::osc_files::OscResult<T>;

impl OscFilesOwner for Targets {
    fn read_server(&self) -> OscResult<Doc> {
        Ok(Doc::new())
    }
    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        Ok(self
            .0
            .iter()
            .filter_map(|t| t.as_object().cloned())
            .collect())
    }
    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn write_server(&self, _: &Doc, _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn write_targets(&self, _: &[Doc], _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn write_feedback(&self, _: &[Doc], _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn save_if_dirty(&self, _: &str) -> OscResult<bool> {
        Ok(false)
    }
    fn new_id(&self) -> OscResult<String> {
        Ok(String::new())
    }
}

fn over(kit: &crate::editor_worlds::testkit::Kit, targets: Vec<Value>) -> AppCreation {
    AppCreation::new(
        Arc::clone(&kit.owners.logical),
        Arc::new(EngineClaims::new(kit.engine())),
        Arc::new(Targets(targets)),
    )
}

// MapToVjoyData.__init__: devices[0].vjoy_id and devices[0].axis_map[0].axis_index. The
// test-mode engine's device list has vJoy 1 (the fake driver: 8 axes).
#[test]
fn the_first_vjoy_output_and_its_first_axis_come_from_the_engines_device_list() {
    let kit = kit("creation-vjoy", |_| {});
    assert_eq!(over(&kit, Vec::new()).vjoy_first(), Some((1, Some(1))));
    kit.finish();
}

#[test]
fn sparse_axes_start_on_the_first_one_the_driver_has_and_none_means_no_output() {
    let kit = kit("creation-sparse", |_| {});
    let creation = |outputs: &[u32], axes: &[u32]| {
        let kit_free = AppCreation::new(
            Arc::clone(&kit.owners.logical),
            Arc::new(Source {
                outputs: outputs.to_vec(),
                axes: axes.to_vec(),
            }),
            Arc::new(Targets(Vec::new())),
        );
        kit_free.vjoy_first()
    };
    // Axes can be sparse (1, 2, 6): here the first is 2.
    assert_eq!(creation(&[3, 5], &[2, 6]), Some((3, Some(2))));
    assert_eq!(creation(&[1], &[]), Some((1, None)), "no axis: none");
    assert_eq!(
        creation(&[], &[1]),
        None,
        "no vJoy output: a Map to vJoy can't be created"
    );
    kit.finish();
}

// MapToLogicalDeviceData.__init__: the first control of the type (natural order), else None.
#[test]
fn the_logical_devices_first_control_of_a_type() {
    let kit = kit("creation-logical", |_| {});
    let creation = over(&kit, Vec::new());
    assert_eq!(creation.logical_first(InputType::JoystickAxis), None);
    let rows = &kit.owners.logical;
    for _ in 0..2 {
        rows.edit(|r| r.create(InputType::JoystickButton, None, None, "", "", None))
            .unwrap();
    }
    let (number, uid) = creation.logical_first(InputType::JoystickButton).unwrap();
    assert_eq!(number, 1);
    assert_eq!(Some(uid), rows.uid_of(InputType::JoystickButton, 1));
    assert_eq!(creation.logical_first(InputType::JoystickHat), None);
    kit.finish();
}

// MapToLogicalDeviceData.create: a new Map to Logical Device on a Logical Device with no control
// of the type makes one (`logical.create(input_type)`); one that has it makes none.
#[test]
fn a_new_map_to_logical_device_makes_the_control_when_there_is_none() {
    let kit = kit("creation-ensure-logical", |_| {});
    let creation = over(&kit, Vec::new());
    let rows = &kit.owners.logical;
    assert_eq!(creation.logical_first(InputType::JoystickAxis), None);
    let (number, uid) = creation.ensure_logical(InputType::JoystickAxis).unwrap();
    assert_eq!(number, 1);
    assert_eq!(Some(uid), rows.uid_of(InputType::JoystickAxis, 1));
    assert_eq!(rows.inputs_of_type(&[InputType::JoystickAxis]).len(), 1);
    // Asked again, it makes no second control.
    creation.ensure_logical(InputType::JoystickAxis).unwrap();
    assert_eq!(rows.inputs_of_type(&[InputType::JoystickAxis]).len(), 1);
    assert!(rows.inputs_of_type(&[InputType::JoystickButton]).is_empty());
    kit.finish();
}

// Send OSC: `_first_target`: str(targets[0]["id"]), the reply target when there is none.
#[test]
fn osc_starts_on_its_first_target() {
    let kit = kit("creation-osc", |_| {});
    assert_eq!(over(&kit, Vec::new()).osc_first_target(), None);
    let targets = vec![
        serde_json::json!({"id": "t1", "name": "Mixer", "host": "h", "port": 1}),
        serde_json::json!({"id": 2, "name": null}),
    ];
    assert_eq!(
        over(&kit, targets).osc_first_target(),
        Some(("t1".to_owned(), "Mixer".to_owned()))
    );
    let numeric = vec![serde_json::json!({"id": 7})];
    assert_eq!(
        over(&kit, numeric).osc_first_target(),
        Some(("7".to_owned(), String::new()))
    );
    kit.finish();
}
