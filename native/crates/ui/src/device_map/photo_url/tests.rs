// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/photo_url_golden.json` was made by running the real
//! `hardware_profile.py` photo functions (`testdata/gen_photo_url.py`) over real files with fixed
//! times, the real store's plane rules and two faked store questions.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, SystemTime};

use serde_json::json;

use super::super::hardware::{MapStore, StageSrc, StoreError};
use super::*;

const GOLDEN: &str = include_str!("../testdata/photo_url_golden.json");

struct Plane {
    current: BTreeMap<String, bool>,
    wants: RefCell<Vec<Value>>,
}

impl PlaneStore for Plane {
    fn makes_device_photo(&self, doc: &Value, _folder: Option<&Path>) -> bool {
        !(doc.get("direction").and_then(Value::as_str) == Some("dest")
            || truthy(doc.get("noPhoto")))
    }
    fn device_photo_current(&self, folder: &Path, _doc: &Value) -> bool {
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        self.current.get(&name).copied().unwrap_or(false)
    }
    fn want_device_photo(&self, name: &str, guid: &str) {
        self.wants.borrow_mut().push(json!([name, guid]));
    }
}

/// Only the three calls `photo_url` makes.
struct Store {
    modules: PathBuf,
}

impl MapStore for Store {
    fn folder(&self) -> PathBuf {
        self.modules.clone()
    }
    fn device_dir(&self, name: &str, _g: &str) -> PathBuf {
        self.modules.join(name)
    }
    fn module_file(&self, name: &str, _g: &str) -> PathBuf {
        self.modules.join(name).join("module.json")
    }
    fn module_file_in(&self, dir: &Path) -> PathBuf {
        dir.join("module.json")
    }
    fn templates_dir(&self) -> PathBuf {
        unreachable!()
    }
    fn template_dir(&self, _n: &str) -> PathBuf {
        unreachable!()
    }
    fn recovery_path(&self, _n: &str, _g: &str) -> PathBuf {
        unreachable!()
    }
    fn ensure_device_dir(&self, _n: &str, _g: &str) -> Result<(), StoreError> {
        unreachable!()
    }
    fn module_files(&self) -> Vec<PathBuf> {
        unreachable!()
    }
    fn read_path(&self, path: &Path) -> Map<String, Value> {
        let text = fs::read_to_string(path).unwrap_or_default();
        match gremlin_core::pyjson::parse(&text) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }
    fn staged_dir(&self, _n: &str, _g: &str, _o: &str) -> PathBuf {
        unreachable!()
    }
    fn stage_picture(
        &self,
        _n: &str,
        _g: &str,
        _s: StageSrc<'_>,
        _a: &str,
        _o: &str,
    ) -> Result<String, StoreError> {
        unreachable!()
    }
    fn stage_copied(
        &self,
        _n: &str,
        _g: &str,
        _d: &Path,
        _r: &std::collections::BTreeSet<String>,
        _o: &str,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        unreachable!()
    }
    fn put_picture_at(&self, _d: &Path, _s: &Path) -> Result<(), StoreError> {
        unreachable!()
    }
    fn write_bytes(&self, _p: &Path, _d: &[u8]) -> Result<(), StoreError> {
        unreachable!()
    }
    fn damage_of(&self, _p: &Path) -> String {
        unreachable!()
    }
    fn named_refs(&self, _d: &Value) -> std::collections::BTreeSet<String> {
        unreachable!()
    }
    fn device_image_name(&self, _s: &Path) -> String {
        unreachable!()
    }
    fn trace(&self, _a: &str, _w: &str, _f: &str, _t: &str, _r: &str) {}
    fn warn(&self, _t: &str) {}
    fn report_refused(&self, _p: &Path, _r: &str) {}
    fn read_text(&self, _p: &Path) -> Option<String> {
        unreachable!()
    }
    fn update_path(
        &self,
        _p: &Path,
        _c: &mut dyn FnMut(&mut Map<String, Value>) -> bool,
        _w: &str,
    ) -> Result<bool, StoreError> {
        unreachable!()
    }
    fn commit_edit(
        &self,
        _n: &str,
        _g: &str,
        _c: &mut dyn FnMut(&mut Map<String, Value>) -> bool,
        _o: &str,
        _w: &str,
    ) -> String {
        unreachable!()
    }
    fn edit_temp_dir(&self, _n: &str, _g: &str, _o: &str) -> PathBuf {
        unreachable!()
    }
    fn begin_edit(&self, _n: &str, _g: &str, _o: &str) -> Result<(), StoreError> {
        unreachable!()
    }
    fn cancel_edit(&self, _n: &str, _g: &str, _o: &str) {}
    fn recover_edit(&self, _n: &str, _g: &str, _o: &str) -> String {
        unreachable!()
    }
    fn remove_unused_pictures(&self, _n: &str, _g: &str) {}
    fn picture_size(&self, _f: &Path, _r: &str) -> (i64, i64) {
        unreachable!()
    }
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(root: &Path, rel: &str, data: &str, t: u64) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, data).unwrap();
    let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_nanos(t))
        .unwrap();
}

#[test]
fn photo_urls_match_python() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let t = golden["T"].as_u64().unwrap();
    let base = std::env::temp_dir().join(format!(
        "gremlin_h23_pu_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&base).unwrap();
    let _guard = Dir(base.clone());
    let root = base.canonicalize().unwrap();
    let root_text = root
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let root = PathBuf::from(&root_text);
    put(&root, "other/x.png", "X", t);
    let mut current = BTreeMap::new();
    for (name, spec) in golden["devices"].as_object().unwrap() {
        let doc = serde_json::to_string(&spec[0])
            .unwrap()
            .replace("<R>", &root_text);
        put(&root, &format!("modules/{name}/module.json"), &doc, t);
        for f in spec[1].as_array().unwrap() {
            let f = f.as_str().unwrap();
            put(
                &root,
                &format!("modules/{name}/pictures/{f}"),
                &format!("PIC-{f}"),
                t,
            );
        }
        current.insert(name.clone(), spec[2].as_bool().unwrap());
    }
    fs::create_dir_all(root.join("modules/NoDoc")).unwrap();
    let store = Store {
        modules: root.join("modules"),
    };
    let plane = Plane {
        current,
        wants: RefCell::new(vec![]),
    };
    let now = || String::new();
    let mut rules = HardwareRules::new(&store, &now, root.join("none"));
    for p in golden["photos"].as_array().unwrap() {
        if let Some(g) = p.get("guid") {
            rules.set_device_guid(g.as_str().unwrap());
        }
        plane.wants.borrow_mut().clear();
        let url = rules.photo_url(
            &plane,
            p["name"].as_str().unwrap(),
            p["with_image"].as_bool().unwrap(),
        );
        let url = url.replace('\\', "/").replace(&root_text, "<R>");
        assert_eq!(url, p["url"].as_str().unwrap(), "{p}");
        assert_eq!(
            Value::Array(plane.wants.borrow().clone()),
            p["wants"],
            "{p}"
        );
    }
}

#[test]
fn look_cache_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for (n, entry) in golden["looks"].as_array().unwrap().iter().enumerate() {
        let look = &entry["look"];
        let want_name = entry["url_name"].as_str().unwrap();
        match look_of(look) {
            None => assert_eq!(want_name, "", "look {n}: {look}"),
            Some((b, c, g)) => {
                let name = look_file_name(
                    entry["source"].as_str().unwrap(),
                    entry["stamp"].as_str().unwrap(),
                    b,
                    c,
                    g,
                );
                assert_eq!(name, want_name, "look {n}: {look}");
                let before: Vec<String> = entry["before"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect();
                let mtimes = entry["before_mtimes"].as_object().unwrap();
                let after: Vec<String> = if before.contains(&name) {
                    before.clone()
                } else {
                    let mut files: Vec<(PathBuf, i128)> = before
                        .iter()
                        .map(|f| (PathBuf::from(f), i128::from(mtimes[f].as_u64().unwrap())))
                        .collect();
                    files.push((
                        PathBuf::from(&name),
                        i128::from(entry["mtime"].as_u64().unwrap()),
                    ));
                    files.sort();
                    let stale = stale_look_files(&files);
                    files
                        .iter()
                        .map(|(p, _)| p.to_string_lossy().into_owned())
                        .filter(|f| !stale.iter().any(|s| s.to_string_lossy() == *f))
                        .collect()
                };
                let want: Vec<String> = entry["after"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect();
                assert_eq!(after, want, "look {n}: prune");
            }
        }
    }
}
