// SPDX-License-Identifier: GPL-3.0-only

//! Shared test helpers for the Device Library copy tests.

use super::support::*;
use super::*;
use crate::sync::lock;

mod active;
mod connections;
mod copy;
mod encoding;
mod other;
mod outputs;
mod undo;

const CO1_IN: &[u8] = include_bytes!("../testdata/co1_in.xml");
const A: &str = "{AAAAAAAA-1111-2222-3333-444455556666}";
const B: &str = "{BBBBBBBB-1111-2222-3333-444455556666}";

fn write(dir: &Dir, name: &str, bytes: &[u8]) -> String {
    let p = dir.path(name);
    fs::write(&p, bytes).unwrap();
    p
}

struct Rig<'a> {
    lib: &'a Library,
    profiles: DiskProfiles,
    packs: FakePacks,
    build: FakeBuild<'a>,
    sticks: FakeSticks,
}

impl<'a> Rig<'a> {
    fn new(lib: &'a Library) -> Rig<'a> {
        Rig {
            lib,
            profiles: DiskProfiles::default(),
            packs: FakePacks::new(),
            build: FakeBuild::new(lib),
            sticks: FakeSticks::new(),
        }
    }
    /// A Copier over other profiles than the files (a port that records its batches).
    fn copier_over<'b>(&'b self, profiles: &'b dyn ProfilePort) -> Copier<'b> {
        Copier {
            lib: self.lib,
            profiles,
            packs: &self.packs,
            build: &self.build,
            sticks: &self.sticks,
        }
    }
    fn copier(&self) -> Copier<'_> {
        Copier {
            lib: self.lib,
            profiles: &self.profiles,
            packs: &self.packs,
            build: &self.build,
            sticks: &self.sticks,
        }
    }
}

fn moves(pairs: &[(i64, i64)]) -> BTreeMap<i64, i64> {
    pairs.iter().copied().collect()
}

fn parts(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn setup_of(lib: &Library, key: &str) -> SetupRow {
    lib.devices()
        .into_iter()
        .flat_map(|d| d.setups)
        .find(|s| s.key == key)
        .unwrap()
}

fn copy_rig(lib: &Library) -> (Rig<'_>, String) {
    let mut rig = Rig::new(lib);
    rig.sticks.plugged.push(B.to_owned());
    rig.sticks.known.push(("Stick B".to_owned(), B.to_owned()));
    let key = keep(
        lib,
        "Stick A",
        A,
        "DCS F-16",
        false,
        &["setup", "bindings"],
        None,
        "",
        &[],
    );
    (rig, key)
}

fn stick_a(lib: &Library) -> DeviceRow {
    lib.devices()
        .into_iter()
        .find(|d| same_stick(&d.guid, A))
        .unwrap()
}

/// Files as `DiskProfiles` has them, with the batches asked of it written down; "" is the
/// open, never-saved profile only when `blank_is_open` (it was saved since when not).
struct Spy {
    inner: DiskProfiles,
    batches: std::sync::Mutex<Vec<Vec<String>>>,
    blank_is_open: bool,
}

impl Spy {
    fn new(blank_is_open: bool) -> Spy {
        Spy {
            inner: DiskProfiles::default(),
            batches: std::sync::Mutex::new(Vec::new()),
            blank_is_open,
        }
    }
    fn batches(&self) -> Vec<Vec<String>> {
        lock(&self.batches).clone()
    }
}

impl ProfilePort for Spy {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        self.inner.read(path, f)
    }
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        lock(&self.batches).push(paths.to_vec());
        self.inner.batch(paths, label, change)
    }
    fn exists(&self, stored: &str) -> bool {
        self.inner.exists(stored)
    }
    fn is_the_open_profile(&self, path: &str) -> bool {
        !path.is_empty() || self.blank_is_open
    }
}

/// Files as `DiskProfiles` has them, one of them open (None: no profile is).
#[derive(Default)]
struct Opened {
    inner: DiskProfiles,
    open: Option<String>,
    /// The file that stands for the open, never-saved profile (`open` is "").
    blank: Option<String>,
    running: bool,
}

impl Opened {
    fn file(&self, path: &str) -> String {
        match &self.blank {
            Some(file) if never_saved(path) => file.clone(),
            _ => path.to_owned(),
        }
    }
}

impl ProfilePort for Opened {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        self.inner.read(&self.file(path), f)
    }
    fn batch(&self, paths: &[String], label: &str, change: &mut ChangeFn<'_>) -> BatchResult {
        let files: Vec<String> = paths.iter().map(|p| self.file(p)).collect();
        let mut done = self.inner.batch(&files, label, change);
        for path in &mut done.changed {
            if self.blank.as_ref() == Some(path) {
                path.clear();
            }
        }
        done
    }
    fn exists(&self, stored: &str) -> bool {
        self.inner.exists(stored)
    }
    fn open_path(&self) -> Option<String> {
        self.open.clone()
    }
    fn running(&self) -> bool {
        self.running
    }
}

fn own_stick(lib: &Library) -> Rig<'_> {
    let mut rig = Rig::new(lib);
    rig.sticks.plugged.push(A.to_owned());
    rig.sticks.known.push(("Stick A".to_owned(), A.to_owned()));
    rig
}

fn model_of(path: &str) -> ProfileModel {
    let bytes = fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap()
}
