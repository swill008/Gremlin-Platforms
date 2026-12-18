// SPDX-License-Identifier: GPL-3.0-only

//! The mapper over the program's pieces: the slot, the open profile's owner, the module lists,
//! the output module's file and the devices (fakes only).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeMap;
use std::path::PathBuf;

use gremlin_core::modules::Direction;
use gremlin_core::owners::{Doc, FileOwner};
use gremlin_core::profile_model::EDIT_REFUSED_TEXT;

use super::*;
use crate::profile_host::tests::world;

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

fn claim(buttons: &[u32]) -> Claim {
    Claim {
        buttons: buttons.iter().copied().collect(),
        ..Claim::default()
    }
}

fn module(slug: &str, direction: Direction, bound: &str, buttons: &[u32]) -> Module {
    Module {
        slug: slug.to_owned(),
        dir: PathBuf::from(format!("M/{slug}")),
        name: slug.to_owned(),
        bound_guid: bound.to_owned(),
        direction,
        claim: claim(buttons),
        calibration: BTreeMap::new(),
        folder_id: String::new(),
    }
}

/// The module lists and the folder rule: the device named "Stick" has the folder `M/stick`.
struct Lists {
    inputs: Vec<Module>,
    vjoys: Vec<(u32, Module)>,
}

impl ModuleRegistry for Lists {
    fn inputs(&self) -> Result<Vec<Module>, String> {
        Ok(self.inputs.clone())
    }
    fn device_dir(&self, name: &str, _guid: &str) -> PathBuf {
        PathBuf::from(format!("M/{}", name.to_lowercase()))
    }
    fn vjoy_modules(&self) -> Result<Vec<(u32, Module)>, String> {
        Ok(self.vjoys.clone())
    }
    fn connected(&self, _module: &Module) -> bool {
        true
    }
}

/// A module store that keeps what was written.
#[derive(Default)]
struct Written(Mutex<Vec<(PathBuf, Value)>>);

impl FileOwner for Written {
    fn owner_name(&self) -> &'static str {
        "module_store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for Written {
    fn read_path(&self, _path: &Path) -> Doc {
        Doc::new()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> gremlin_core::error::Result<bool> {
        let mut doc = Doc::new();
        let wrote = change(&mut doc);
        if wrote {
            lock(&self.0).push((path.to_owned(), doc["claim"].clone()));
        }
        Ok(wrote)
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> gremlin_core::error::Result<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> gremlin_core::error::Result<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

struct Facts {
    physical: Vec<(String, String)>,
    listed: Vec<u32>,
    outputs: Vec<u32>,
    buttons: u32,
}

impl MapperFacts for Facts {
    fn physical(&self) -> Vec<(String, String)> {
        self.physical.clone()
    }
    fn listed_vjoy(&self) -> Vec<u32> {
        self.listed.clone()
    }
    fn output_vjoy(&self) -> Vec<u32> {
        self.outputs.clone()
    }
    fn driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        if !self.listed.contains(&vjoy_id) || kind != Kind::Button {
            return BTreeSet::new();
        }
        (1..=self.buttons).collect()
    }
}

struct Setup {
    slot: MapperSlot,
    store: Arc<Written>,
    world: crate::profile_host::tests::World,
}

/// A mapper over a fresh open profile: stick NXT (id DEVICE, buttons 1-3) and vJoy 1 (claims
/// buttons 1-2, the driver has 3).
fn setup(inputs: Vec<Module>, physical: Vec<(String, String)>) -> Setup {
    let world = world("mapper-slot", 0);
    let store = Arc::new(Written::default());
    let registry = Arc::new(Lists {
        inputs,
        vjoys: vec![(1, module("vjoy_1", Direction::Dest, "", &[1, 2]))],
    });
    let slot = MapperSlot::default();
    let facts = Arc::new(Facts {
        physical,
        listed: vec![1],
        outputs: vec![1],
        buttons: 3,
    });
    let for_env = Arc::clone(&world.host);
    let mapper_world = AppMapperWorld {
        lists: RustAutoMappingBackend::new(Arc::clone(&registry) as Arc<dyn ModuleRegistry>),
        registry,
        store: Arc::clone(&store) as Arc<dyn ModuleStoreOwner>,
        facts,
        // The program's `ProfileHost::create_env` reads the vJoy output the facts give; this
        // test world has none, so the first output is given here.
        create_env: Arc::new(move |behavior| CreateEnv {
            vjoy_first: Some((1, Some(1))),
            ..for_env.create_env(behavior)
        }),
    };
    slot.install(Arc::new(AppMapper::new(
        Arc::clone(&world.host),
        mapper_world,
    )));
    Setup { slot, store, world }
}

fn stick() -> Vec<Module> {
    vec![module("nxt", Direction::Source, DEVICE, &[1, 2, 3])]
}

fn options() -> Options {
    Options {
        mode: "Default".to_owned(),
        ..Options::default()
    }
}

fn run(setup: &Setup, options: &Options) -> Result<String, String> {
    setup
        .slot
        .run(&["nxt".to_owned()], &["vjoy_1".to_owned()], options)
}

/// The slot runs the mapper over the open profile: each claimed button the output module
/// claims and the driver has gets a Map to vJoy action on the same number (the third is not
/// claimed, so it is said). Fails on the old code: `run_mapper` answered `TODO (TMP-83)` and
/// the open profile stayed empty.
#[test]
fn the_slot_maps_in_the_open_profile() {
    let setup = setup(stick(), Vec::new());
    let answer = run(&setup, &options()).unwrap();
    assert!(
        answer.starts_with("Made 2 actions in Default; 0 inputs kept their actions."),
        "{answer}"
    );
    assert!(answer.contains("Skipped vjoy_1 buttons 3: not claimed by the output module."));
    setup.world.host.with_open(|model| {
        let made: Vec<(String, String)> = model
            .inputs()
            .filter(|i| !i.bindings.is_empty())
            .map(|i| {
                let root = &i.bindings[0].root_action;
                let child = model.container(root, "actions").unwrap().remove(0);
                let action = model.action(&child).unwrap();
                assert_eq!(action.attribute("type"), Some("map-to-vjoy"));
                (i.input_id.clone(), i.device_id.clone())
            })
            .collect();
        assert_eq!(
            made,
            vec![
                ("1".to_owned(), DEVICE.to_owned()),
                ("2".to_owned(), DEVICE.to_owned())
            ]
        );
    });
}

/// Also claim the matching outputs: the output module's file is written with the union.
#[test]
fn claiming_the_outputs_writes_the_output_modules_file() {
    let setup = setup(stick(), Vec::new());
    let answer = run(
        &setup,
        &Options {
            claim_outputs: true,
            ..options()
        },
    )
    .unwrap();
    assert!(answer.starts_with("Made 3 actions in Default;"), "{answer}");
    let written = lock(&setup.store.0).clone();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, PathBuf::from("M/vjoy_1/module.json"));
    assert_eq!(written[0].1["buttons"], json!([1, 2, 3]));
}

/// A Run is going: nothing is changed and the edit lock's text comes back. Fails on the old
/// code: there was no mapper to refuse.
#[test]
fn it_is_refused_while_the_profile_runs() {
    let setup = setup(stick(), Vec::new());
    *lock(&setup.world.env.run_going) = Some(Arc::new(|| true));
    assert_eq!(run(&setup, &options()), Err(EDIT_REFUSED_TEXT.to_owned()));
    setup
        .world
        .host
        .with_open(|model| assert_eq!(model.inputs().count(), 0));
    assert!(lock(&setup.store.0).is_empty());
}

/// A module with no bound id is the device whose own folder it is: the one plugged-in device
/// of that folder; two such devices, or none, map nothing (03 S90a).
#[test]
fn a_module_without_an_id_finds_its_device_by_folder() {
    let unbound = vec![module("nxt", Direction::Source, "", &[1])];
    let one = setup(unbound.clone(), vec![("NXT".to_owned(), DEVICE.to_owned())]);
    assert!(run(&one, &options())
        .unwrap()
        .starts_with("Made 1 action in"));
    let twins = setup(
        unbound,
        vec![
            ("NXT".to_owned(), DEVICE.to_owned()),
            (
                "NXT".to_owned(),
                "22222222-2222-4222-8222-222222222222".to_owned(),
            ),
        ],
    );
    assert!(run(&twins, &options())
        .unwrap()
        .starts_with("Input module has no selected buttons or axes"));
}

/// A device that is not plugged in and whose module has no bound id (only its folder's id) gets
/// its bindings under that id, never under another or the zero id (D-OFFLINE-EDIT, 03 S150).
/// Fails on the old code: with nothing plugged in the device could not be found and "Input
/// module has no selected buttons or axes" came back with the profile unchanged.
#[test]
fn an_unplugged_device_gets_its_bindings_under_its_folders_id() {
    let mut unplugged = module("nxt", Direction::Source, "", &[1, 2]);
    unplugged.folder_id = "11111111111141118111111111111111".to_owned();
    let setup = setup(vec![unplugged], Vec::new());
    let answer = run(&setup, &options()).unwrap();
    assert!(answer.starts_with("Made 2 actions in Default"), "{answer}");
    setup.world.host.with_open(|model| {
        let ids: Vec<String> = model
            .inputs()
            .filter(|i| !i.bindings.is_empty())
            .map(|i| i.device_id.clone())
            .collect();
        assert_eq!(ids, vec![DEVICE.to_owned(), DEVICE.to_owned()]);
    });
}

/// Before the runtime is up the slot says so instead of changing anything.
#[test]
fn an_empty_slot_has_no_profile() {
    let slot = MapperSlot::default();
    assert!(slot.run(&[], &[], &options()).is_err());
}
