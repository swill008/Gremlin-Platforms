// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the converter's tests. The old-shape fixtures are kept only in
//! `converter/testdata/` (16 RB5); the builders below write old-layout XML for one case each.

mod carriers;
mod conditions;
mod damaged;
mod files;
mod handed_on;
mod lists;
mod points;
mod safety;
mod splits;
mod written;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

use super::{ConvertFs, ConvertPorts};
use crate::flow::{BoxConnection, FlowGraph};
use crate::profile_xml::{self, Element, Profile};

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Ids "n1", "n2"... for what the converter makes.
pub(super) fn counter() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("n{n}")
    }
}

pub(super) fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

pub(super) fn list(tag: &str, ids: &[&str]) -> String {
    let ids: String = ids
        .iter()
        .map(|id| format!("<action-id>{id}</action-id>"))
        .collect();
    format!("<{tag}>{ids}</{tag}>")
}

pub(super) fn action(id: &str, kind: &str, body: &str) -> String {
    format!("<action id=\"{id}\" type=\"{kind}\">{body}</action>")
}

/// A root action with a label and its list.
pub(super) fn root(id: &str, label: &str, children: &[&str]) -> String {
    action(
        id,
        "root",
        &format!(
            "{}{}{}",
            list("actions", children),
            prop("string", "action-label", label),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    )
}

/// A Map to vJoy for button `button` of vJoy 1.
pub(super) fn vjoy(id: &str, button: u32) -> String {
    action(
        id,
        "map-to-vjoy",
        &format!(
            "{}{}{}{}",
            prop("int", "vjoy-id", "1"),
            prop("string", "input-type", "button"),
            prop("int", "vjoy-input-id", &button.to_string()),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

pub(super) fn tempo(id: &str, short: &[&str], long: &[&str]) -> String {
    action(
        id,
        "tempo",
        &format!(
            "{}{}{}",
            list("long-actions", long),
            list("short-actions", short),
            prop("float", "threshold", "0.5")
        ),
    )
}

pub(super) fn curve(id: &str) -> String {
    action(id, "response-curve", &prop("string", "mode", "bezier"))
}

/// An `<input>` with one `<action-configuration>` per root.
pub(super) fn input(kind: &str, id: &str, mode: &str, roots: &[&str]) -> String {
    let entries: String = roots
        .iter()
        .map(|r| {
            format!(
                "<action-configuration><root-action>{r}</root-action><behavior>{kind}</behavior>\
                 </action-configuration>"
            )
        })
        .collect();
    format!(
        "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>\
         <input-id>{id}</input-id>{entries}</input>"
    )
}

pub(super) fn profile(version: u32, inputs: &[String], actions: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"{version}\"><inputs>{}</inputs><settings/>\
         <library>{}</library><modes><mode>Default</mode><mode>Combat</mode></modes>\
         <scripts/><devices/></profile>",
        inputs.concat(),
        actions.concat()
    )
}

/// Converts and reads back with the version 17 reader.
pub(super) fn converted(old: &str) -> (super::Converted, Profile) {
    let done = super::convert_profile_text(old, &mut counter()).expect("converts");
    let profile = profile_xml::read(&done.text).expect("the version 17 reader reads it");
    (done, profile)
}

/// The boxes connected from `from`'s point `point`, in their order (kinds).
pub(super) fn kinds_after(profile: &Profile, from: &str, point: &str) -> Vec<String> {
    let graph = FlowGraph::of(profile);
    let connections = graph.out(from, point);
    connections
        .iter()
        .map(|c| graph.kind(&c.to).unwrap_or("?").to_owned())
        .collect()
}

pub(super) fn outs(profile: &Profile, from: &str, point: &str) -> Vec<BoxConnection> {
    FlowGraph::of(profile).out(from, point).to_vec()
}

pub(super) fn boxes_of_kind<'p>(profile: &'p Profile, kind: &str) -> Vec<&'p Element> {
    profile
        .library
        .iter()
        .filter(|a| a.attribute("type") == Some(kind))
        .collect()
}

/// The start ids of the first input.
pub(super) fn starts(profile: &Profile) -> Vec<String> {
    profile.inputs[0]
        .bindings
        .iter()
        .map(|b| b.id.clone())
        .collect()
}

pub(super) fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/converter/testdata")
        .join(name);
    std::fs::read(path).expect("fixture")
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary folder, removed at the end of the test.
pub(super) struct Dir(pub PathBuf);

impl Dir {
    pub(super) fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("gremlin-converter-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp folder");
        Self(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The disk under a test folder, with a switch that damages every zip written.
#[derive(Default)]
pub(super) struct TestFs {
    pub damage_zips: bool,
    pub refuse_writes_to: Option<PathBuf>,
    /// A part file's rename to this path fails (a file lock, for example).
    pub refuse_renames_to: Option<PathBuf>,
    /// Every write, flush and rename, in order: "write P", "sync P", "rename A -> B".
    pub done: RefCell<Vec<String>>,
}

impl ConvertFs for TestFs {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.done
            .borrow_mut()
            .push(format!("write {}", path.display()));
        if self.refuse_writes_to.as_deref() == Some(path) {
            return Err(std::io::Error::other("no space left"));
        }
        let is_zip = path.to_string_lossy().ends_with(".zip.part");
        if self.damage_zips && is_zip {
            return std::fs::write(path, &bytes[..bytes.len() / 2]);
        }
        std::fs::write(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        let from_part = from.to_string_lossy().ends_with(".part");
        if from_part && self.refuse_renames_to.as_deref() == Some(to) {
            return Err(std::io::Error::other("the file is in use"));
        }
        self.done
            .borrow_mut()
            .push(format!("rename {} -> {}", from.display(), to.display()));
        std::fs::rename(from, to)
    }
    fn sync(&self, path: &Path) -> std::io::Result<()> {
        self.done
            .borrow_mut()
            .push(format!("sync {}", path.display()));
        Ok(())
    }
    fn remove(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(path)
    }
    fn list(&self, folder: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        let mut pending = vec![folder.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir)? {
                let path = entry?.path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    out.push(path);
                }
            }
        }
        Ok(out)
    }
    fn size(&self, path: &Path) -> std::io::Result<u64> {
        let meta = std::fs::metadata(path)?;
        if meta.is_file() {
            Ok(meta.len())
        } else {
            Err(std::io::Error::other("not a file"))
        }
    }
}

/// The ports with a Recycle Bin that only records what it was given.
#[derive(Default)]
pub(super) struct TestPorts {
    pub fs: TestFs,
    pub trashed: RefCell<Vec<PathBuf>>,
}

impl ConvertPorts for TestPorts {
    fn fs(&self) -> &dyn ConvertFs {
        &self.fs
    }
    fn trash(&self, folder: &Path) -> Result<(), String> {
        self.trashed.borrow_mut().push(folder.to_path_buf());
        Ok(())
    }
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_766_000_000)
    }
}

/// The ids of every box made for the old action `id` (empty when it stayed one box).
pub(super) fn copies_of(done: &super::Converted, id: &str) -> Vec<String> {
    let copies: &HashMap<String, Vec<String>> = &done.copies;
    copies.get(id).cloned().unwrap_or_default()
}
