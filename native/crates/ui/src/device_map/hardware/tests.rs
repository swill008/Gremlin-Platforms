// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/hardware_golden.json` was made by running the real
//! The old hardware_profile code (saved answers, kept by hand) over a fake module store on a
//! temporary folder. The same fake store and the same starting files are built here; every
//! step's result, the object's state, the files changed, the log lines and the signals must be
//! the same.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gremlin_core::device_zip::template::local_path;
use gremlin_core::modules::folder_name_for;
use gremlin_core::pyjson;
use serde_json::{json, Map, Value};

use std::sync::Arc;

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Config;

use super::super::edit::{
    note_colour, note_picture_folder, recent_colours, register_picture_folder,
    register_recent_colours, PictureSizes, PICTURE_FOLDER, RECENT_KEY,
};
use super::super::options;
use super::super::pictures::{layer_refs, picture_ref, safe_picture_name, PICTURES};
use super::*;

const GOLDEN: &str = include_str!("../testdata/hardware_golden.json");
const NOW: &str = "2026-01-02T03:04:05";

struct Fake {
    root: PathBuf,
    log: RefCell<Vec<Value>>,
    staged_log: RefCell<Vec<Value>>,
}

impl Fake {
    fn modules(&self) -> PathBuf {
        self.root.join("modules")
    }
    fn io(e: &std::io::Error) -> StoreError {
        StoreError(e.to_string())
    }
}

impl MapStore for Fake {
    fn folder(&self) -> PathBuf {
        self.modules()
    }
    fn device_dir(&self, name: &str, _guid: &str) -> PathBuf {
        self.modules().join(folder_name_for(name))
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.device_dir(name, guid).join("module.json")
    }
    fn module_file_in(&self, dir: &Path) -> PathBuf {
        dir.join("module.json")
    }
    fn templates_dir(&self) -> PathBuf {
        self.modules().join("templates")
    }
    fn template_dir(&self, name: &str) -> PathBuf {
        self.templates_dir().join(folder_name_for(name))
    }
    fn recovery_path(&self, name: &str, guid: &str) -> PathBuf {
        self.device_dir(name, guid).join("recovery.json")
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> Result<(), StoreError> {
        fs::create_dir_all(self.device_dir(name, guid)).map_err(|e| Self::io(&e))
    }
    fn module_files(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(self.modules())
            .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        found.sort();
        found
            .into_iter()
            .filter(|p| {
                p.is_dir()
                    && p.join("module.json").is_file()
                    && !RESERVED.contains(&pytext::lower(&file_name(p)).as_str())
            })
            .map(|p| p.join("module.json"))
            .collect()
    }
    fn read_path(&self, path: &Path) -> Map<String, Value> {
        let text = fs::read_to_string(path).unwrap_or_default();
        match pyjson::parse(&text) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }
    fn staged_dir(&self, name: &str, _guid: &str, owner: &str) -> PathBuf {
        let who = if owner.is_empty() { "map" } else { owner };
        self.root
            .join("edit")
            .join(who)
            .join(folder_name_for(name))
            .join("added")
    }
    fn stage_picture(
        &self,
        name: &str,
        guid: &str,
        src: StageSrc<'_>,
        as_name: &str,
        owner: &str,
    ) -> Result<String, StoreError> {
        let added = self.staged_dir(name, guid, owner);
        fs::create_dir_all(&added).map_err(|e| Self::io(&e))?;
        let data = match src {
            StageSrc::File(p) => fs::read(p).map_err(|e| Self::io(&e))?,
            StageSrc::Bytes(b) => b.to_vec(),
        };
        let clean = safe_picture_name(as_name, "image.jpg");
        self.staged_log
            .borrow_mut()
            .push(json!([name, clean, owner]));
        fs::write(added.join(&clean), data).map_err(|e| Self::io(&e))?;
        Ok(picture_ref(&clean))
    }
    fn stage_copied(
        &self,
        name: &str,
        guid: &str,
        src_dir: &Path,
        refs: &BTreeSet<String>,
        owner: &str,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        let added = self.staged_dir(name, guid, owner);
        fs::create_dir_all(&added).map_err(|e| Self::io(&e))?;
        let mut moved = BTreeMap::new();
        for reference in refs {
            let Some(src) = find_picture(src_dir, reference, None) else {
                continue;
            };
            fs::copy(&src, added.join(file_name(&src))).map_err(|e| Self::io(&e))?;
            moved.insert(reference.clone(), picture_ref(&file_name(&src)));
        }
        Ok(moved)
    }
    fn put_picture_at(&self, dest: &Path, src: &Path) -> Result<(), StoreError> {
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| Self::io(&e))?;
        fs::copy(src, dest).map(|_| ()).map_err(|e| Self::io(&e))
    }
    fn write_bytes(&self, path: &Path, data: &[u8]) -> Result<(), StoreError> {
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| Self::io(&e))?;
        fs::write(path, data).map_err(|e| Self::io(&e))
    }
    fn damage_of(&self, path: &Path) -> String {
        if path.display().to_string().contains("Damaged") {
            "bad file".to_owned()
        } else {
            String::new()
        }
    }
    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        layer_refs(doc)
    }
    fn device_image_name(&self, src: &Path) -> String {
        let ext = pytext::lower(suffix(&file_name(src)));
        let ok = [".png", ".jpg", ".jpeg", ".webp", ".bmp"].contains(&ext.as_str());
        format!("device-image{}", if ok { ext } else { ".jpg".to_owned() })
    }
    fn trace(&self, action: &str, who: &str, function: &str, target: &str, result: &str) {
        self.log
            .borrow_mut()
            .push(json!(["trace", action, who, function, target, result]));
    }
    fn warn(&self, text: &str) {
        self.log.borrow_mut().push(json!(["warning", text]));
    }
    fn report_refused(&self, path: &Path, reason: &str) {
        self.log
            .borrow_mut()
            .push(json!(["refused", path.display().to_string(), reason]));
    }
    fn read_text(&self, path: &Path) -> Option<String> {
        fs::read(path).ok().and_then(|b| String::from_utf8(b).ok())
    }
    fn update_path(&self, path: &Path, mut change: Change, _who: &str) -> Result<bool, StoreError> {
        if path.display().to_string().contains("Locked") {
            return Err(StoreError("disk locked".to_owned()));
        }
        let mut doc = if path.is_file() {
            self.read_path(path)
        } else {
            Map::new()
        };
        if !change(&mut doc) {
            return Ok(false);
        }
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| Self::io(&e))?;
        let text = pyjson::dumps(&Value::Object(doc), &pyjson::Style::indent(2));
        fs::write(path, text).map_err(|e| Self::io(&e))?;
        Ok(true)
    }
    fn commit_edit(
        &self,
        name: &str,
        guid: &str,
        change: Change,
        owner: &str,
        who: &str,
    ) -> String {
        let path = self.device_dir(name, guid).join("module.json");
        let temp = self.edit_temp_dir(name, guid, owner);
        if let Err(e) = self.update_path(&path, change, who) {
            return e.0;
        }
        let added = temp.join("added");
        if added.is_dir() {
            let mut files: Vec<PathBuf> = fs::read_dir(&added)
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .collect();
            files.sort();
            for f in files {
                let dest = self
                    .device_dir(name, guid)
                    .join("pictures")
                    .join(file_name(&f));
                self.put_picture_at(&dest, &f).unwrap();
            }
        }
        let _ = fs::remove_dir_all(&temp);
        String::new()
    }
    fn commit_map_edit(
        &self,
        name: &str,
        guid: &str,
        change: Change,
        owner: &str,
        who: &str,
    ) -> String {
        // This fake never removes unused pictures at a commit; the real one's difference is
        // tested in core (`commit_edit_keeping_pictures`).
        self.commit_edit(name, guid, change, owner, who)
    }
    fn edit_temp_dir(&self, name: &str, _guid: &str, owner: &str) -> PathBuf {
        let who = if owner.is_empty() { "map" } else { owner };
        self.root.join("edit").join(who).join(folder_name_for(name))
    }
    fn begin_edit(&self, name: &str, guid: &str, owner: &str) -> Result<(), StoreError> {
        let temp = self.edit_temp_dir(name, guid, owner);
        fs::create_dir_all(&temp).map_err(|e| Self::io(&e))?;
        fs::write(temp.join("state.json"), "{}").map_err(|e| Self::io(&e))
    }
    fn cancel_edit(&self, name: &str, guid: &str, owner: &str) {
        let _ = fs::remove_dir_all(self.edit_temp_dir(name, guid, owner));
    }
    fn recover_edit(&self, _name: &str, _guid: &str, _owner: &str) -> String {
        String::new()
    }
    fn remove_unused_pictures(&self, name: &str, _guid: &str) {
        self.log.borrow_mut().push(json!(["remove_unused", name]));
    }
    fn picture_size(&self, folder: &Path, reference: &str) -> (i64, i64) {
        match find_picture(folder, reference, None) {
            Some(p) => (i64::try_from(fs::read(p).unwrap().len()).unwrap(), 10),
            None => (0, 0),
        }
    }
}

fn temp_config() -> (Dir, Config) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin_h23_hwcfg_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&dir).unwrap();
    let clock = VirtualClock::new(std::time::SystemTime::UNIX_EPOCH, std::time::Duration::ZERO);
    let cfg = Config::open(dir.join("configuration.json"), Arc::new(clock));
    (Dir(dir), cfg)
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file and folder under `root` as `relative path` ("/" ends a folder) to its text.
fn tree(root: &Path) -> BTreeMap<String, Value> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Value>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for p in entries {
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                out.insert(format!("{rel}/"), Value::Null);
                walk(&p, root, out);
            } else {
                let raw = fs::read(&p).unwrap();
                out.insert(
                    rel,
                    Value::String(String::from_utf8_lossy(&raw).into_owned()),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// The old program's text for a JSON value in the golden, with the temporary folder and path
/// separators normalised.
fn norm(value: &Value, root: &str) -> Value {
    match value {
        Value::String(s) => Value::String(s.replace('\\', "/").replace(root, "<R>")),
        Value::Array(a) => Value::Array(a.iter().map(|v| norm(v, root)).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, v)| (k.clone(), norm(v, root))).collect())
        }
        other => other.clone(),
    }
}

fn unfix(value: &Value, root: &str) -> Value {
    match value {
        Value::String(s) if s.contains("<R>") => Value::String(s.replace("<R>", root)),
        Value::String(s) if s == "NaN" => json!(f64::NAN.to_string()),
        Value::Array(a) => Value::Array(a.iter().map(|v| unfix(v, root)).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, v)| (k.clone(), unfix(v, root))).collect())
        }
        other => other.clone(),
    }
}

fn s(a: &[Value], i: usize) -> String {
    a[i].as_str().unwrap_or("").to_owned()
}

fn url_to_path(text: &str) -> PathBuf {
    local_path(text)
}

/// A float argument: the golden writes NaN and the infinities as text.
fn float_arg(v: &Value) -> Value {
    match v.as_str() {
        Some("NaN") | Some("Infinity") | Some("-Infinity") => v.clone(),
        _ => v.clone(),
    }
}

fn look_arg(v: &Value) -> Value {
    // Held non-finite values: NaN / Infinity floats in the saved answers; serde has no such number,
    // so the text stands for the float here (`look_values` reads text as a number the same way:
    // float("NaN"), float("Infinity")).
    match v {
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, x)| (k.clone(), float_arg(x))).collect())
        }
        other => other.clone(),
    }
}

#[test]
fn every_step_matches_python() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let base = std::env::temp_dir().join(format!(
        "gremlin_h23_hw_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let root_path = base.canonicalize().unwrap_or(base.clone());
    fs::create_dir_all(&root_path).unwrap();
    let root_path = root_path.canonicalize().unwrap();
    let _guard = Dir(root_path.clone());
    // `\\?\` prefixes from canonicalize are not wanted.
    let root_text = root_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let root = PathBuf::from(&root_text);
    for (rel, text) in golden["world"].as_object().unwrap() {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text.as_str().unwrap()).unwrap();
    }
    let fake = Fake {
        root: root.clone(),
        log: RefCell::new(vec![]),
        staged_log: RefCell::new(vec![]),
    };
    let now = || NOW.to_owned();
    let mut rules = HardwareRules::new(&fake, &now, root.join("no_install_root"));
    let (_cfg_dir, cfg) = temp_config();
    options::register(&cfg).unwrap();
    register_recent_colours(&cfg);
    let mut sizes = PictureSizes::default();
    let mut prev = tree(&root);
    for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let op = step["op"].as_str().unwrap();
        let args: Vec<Value> = step["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| unfix(a, &root_text))
            .collect();
        let label = format!("step {n}: {op} {}", step["args"]);
        let result: Value = match op {
            "is_hex_colour" => json!(is_hex_colour(&args[0])),
            "look_values" => {
                let (a, b, c) = look_values(&look_arg(&args[0]));
                json!([a, b, c])
            }
            "setup_of" => setup_of(args[0].as_str().unwrap_or("")),
            "missing_template" => {
                let path = args[1].as_str().map(PathBuf::from);
                json!(missing_template(
                    args[0].as_str().unwrap(),
                    path.as_deref(),
                    args[2].as_str().unwrap()
                ))
            }
            "is_picture" => json!(is_picture(args[0].as_object().unwrap())),
            "pack_options" => {
                let (modes, notes, guid) = pack_options(&s(&args, 0));
                json!([modes, notes, guid])
            }
            "layout_dir" => json!(layout_dir(&fake, &s(&args, 0)).map(|p| file_name(&p))),
            "local_image_raw" => {
                json!(local_image(&s(&args, 0), &url_to_path)
                    .map(|p| p.to_string_lossy().into_owned()))
            }
            "hasPictureFiles_paths" => {
                let paths: Vec<PathBuf> = args[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| PathBuf::from(v.as_str().unwrap()))
                    .collect();
                json!(image_files(&paths)
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>())
            }
            "savedLayouts" => json!(rules.saved_layouts(&s(&args, 0))),
            "layoutNodes" => json!(rules.layout_nodes(
                &s(&args, 0),
                &args.get(1).map_or(String::new(), |_| s(&args, 1))
            )),
            "templates" => json!(rules.templates()),
            "templateExists" => json!(rules.template_exists(&s(&args, 0))),
            "templateNodes" => json!(rules.template_nodes(
                &s(&args, 0),
                &args.get(1).map_or(String::new(), |_| s(&args, 1))
            )),
            "saveTemplate" => json!(rules.save_template(&s(&args, 0), &s(&args, 1), &s(&args, 2))),
            "renameTemplate" => json!(rules.rename_template(&s(&args, 0), &s(&args, 1))),
            "templateError" => json!(rules.template_error()),
            "deleteTemplate" => json!(rules.delete_template(&s(&args, 0))),
            "saveRecovery" => json!(rules.save_recovery(&s(&args, 0), &s(&args, 1))),
            "loadRecovery" => json!(rules.load_recovery(&s(&args, 0))),
            "clearRecovery" => {
                rules.clear_recovery(&s(&args, 0));
                Value::Null
            }
            "copyOverlay" => {
                let src = url_to_path(&s(&args, 0));
                json!(rules.copy_overlay(&src, &s(&args, 1)))
            }
            "copyImage" => {
                let src = local_image(&s(&args, 0), &url_to_path);
                json!(rules.copy_image(src.as_deref(), &s(&args, 1)))
            }
            "keepImage" | "keepPhoto" => {
                let src = local_image(&s(&args, 1), &url_to_path);
                if op == "keepImage" {
                    json!(rules.keep_image(&s(&args, 0), src.as_deref()))
                } else {
                    // keepPhoto(device_name, url) is copyImage(url, device_name).
                    json!(rules.copy_image(src.as_deref(), &s(&args, 0)))
                }
            }
            "choosePictureFor" => {
                let src = local_image(&s(&args, 1), &url_to_path);
                json!(rules.choose_picture_for(src.as_deref()))
            }
            "safe_picture_name" => json!(safe_picture_name(&s(&args, 0), &s(&args, 1))),
            "picture_ref" => json!(picture_ref(&s(&args, 0))),
            "normal_ref" => json!(super::super::pictures::normal_ref(&s(&args, 0))),
            "find_picture_rel" => {
                let rel = s(&args, 0);
                let base = if Path::new(&rel).is_absolute() {
                    PathBuf::from(&rel)
                } else {
                    root.join(&rel)
                };
                let staged = args[2].as_str().map(|p| root.join(p));
                json!(find_picture(&base, &s(&args, 1), staged.as_deref())
                    .map(|p| p.to_string_lossy().into_owned()))
            }
            "export_failure" => json!(export_failure(
                Path::new(&s(&args, 0)),
                &s(&args, 1),
                &s(&args, 2),
                &s(&args, 3)
            )),
            "load" => json!(rules.load(&s(&args, 0)).0),
            "imageUrl" => json!(rules.image_url(&s(&args, 0))),
            "hasDeviceImage" => json!(rules.has_device_image(&s(&args, 0))),
            "imageAspect" => json!(rules.image_aspect(&s(&args, 0))),
            "pictureSize" => sizes.size_of(&s(&args, 0), &url_to_path, &|_| (0, 0), &|p| {
                fake.picture_size(p.parent().unwrap(), &p.display().to_string())
            }),
            "save" => json!(rules.save(&s(&args, 0), &s(&args, 1))),
            "saveUi" => json!(rules.save_ui(&s(&args, 0), &s(&args, 1))),
            "beginEditFor" => {
                rules.begin_edit_for(&s(&args, 0), &s(&args, 1));
                Value::Null
            }
            "editActiveFor" => json!(rules.edit_active_for(&s(&args, 0), &s(&args, 1))),
            "cancelEditFor" => json!(rules.cancel_edit_for(&s(&args, 0), &s(&args, 1))),
            "recoverEditFor" => json!(rules.recover_edit_for(&s(&args, 0), &s(&args, 1))),
            "commitEditFor" => json!(rules.commit_edit_for(&s(&args, 0), &s(&args, 1))),
            "recentColours" => json!(recent_colours(&cfg)),
            "noteColour" => {
                if note_colour(&cfg, &s(&args, 0)) {
                    rules.signals.push("recentColoursChanged");
                }
                Value::Null
            }
            "set_recent_count" => {
                options::set_value(&cfg, "recent-colours", &args[0]).unwrap();
                Value::Null
            }
            "notePictureFolder" => {
                note_picture_folder(&cfg, &url_to_path(&s(&args, 0)));
                Value::Null
            }
            "picture_folder_value" => {
                register_picture_folder(&cfg);
                options::json_of(
                    &cfg.value(PICTURE_FOLDER.0, PICTURE_FOLDER.1, PICTURE_FOLDER.2)
                        .unwrap(),
                )
            }
            "setDeviceGuid" => {
                rules.set_device_guid(args[0].as_str().unwrap_or(""));
                Value::Null
            }
            other => panic!("unknown op {other}"),
        };
        // setDeviceGuid(None) in the old program is `str(guid or "")`.
        let want = &step["result"];
        assert_eq!(norm(&result, &root_text), *want, "{label}");
        let state = &step["state"];
        assert_eq!(
            rules.device_name(),
            state["_device_name"].as_str().unwrap(),
            "{label}: name"
        );
        assert_eq!(
            rules.device_guid(),
            state["_device_guid"].as_str().unwrap(),
            "{label}: guid"
        );
        assert_eq!(
            rules.owner(),
            state["_owner"].as_str().unwrap(),
            "{label}: owner"
        );
        assert_eq!(
            rules
                .template_error()
                .replace('\\', "/")
                .replace(&root_text, "<R>"),
            state["_template_error"].as_str().unwrap(),
            "{label}: error"
        );
        assert_eq!(
            norm(&Value::Array(fake.log.borrow().clone()), &root_text),
            step["log"],
            "{label}: log"
        );
        fake.log.borrow_mut().clear();
        assert_eq!(
            Value::Array(fake.staged_log.borrow().clone()),
            step["staged"],
            "{label}: staged"
        );
        fake.staged_log.borrow_mut().clear();
        assert_eq!(json!(rules.signals), step["signals"], "{label}: signals");
        rules.signals.clear();
        let now_tree = tree(&root);
        let changed: BTreeMap<String, Value> = now_tree
            .iter()
            .filter(|(k, v)| prev.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let want_files: BTreeMap<String, Value> = step["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        assert_eq!(changed, want_files, "{label}: files");
        let gone: Vec<&String> = prev.keys().filter(|k| !now_tree.contains_key(*k)).collect();
        let want_gone: Vec<String> = step["gone"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            gone.into_iter().cloned().collect::<Vec<_>>(),
            want_gone,
            "{label}: gone"
        );
        prev = now_tree;
    }
    let _ = PICTURES;
}

/// Gripe 52: the two device-map memories are internal; registering them must not expose them, or
/// Options lists them under "Other" once the mapping editor has been opened. Fails on the old
/// code, which registered both with `expose` true.
#[test]
fn the_picture_folder_and_recent_colours_memories_are_not_exposed_settings() {
    let (_dir, cfg) = temp_config();
    options::register(&cfg).unwrap();
    register_recent_colours(&cfg);
    register_picture_folder(&cfg);
    assert_eq!(
        cfg.expose(RECENT_KEY.0, RECENT_KEY.1, RECENT_KEY.2).ok(),
        Some(false)
    );
    assert_eq!(
        cfg.expose(PICTURE_FOLDER.0, PICTURE_FOLDER.1, PICTURE_FOLDER.2)
            .ok(),
        Some(false)
    );
}

// Gripe 35: the windows that open on a device ask why its module file can't be read, and say
// it in their own window. (Fails on the old code: HardwareRules has no module_damage.)
#[test]
fn module_damage_is_the_stores_reason_for_that_devices_file() {
    let fake = Fake {
        root: PathBuf::from("no_such_root"),
        log: RefCell::new(vec![]),
        staged_log: RefCell::new(vec![]),
    };
    let now = || NOW.to_owned();
    let mut rules = HardwareRules::new(&fake, &now, PathBuf::from("no_install_root"));
    // The fake store calls a file damaged when its path says "Damaged".
    assert_eq!(rules.module_damage("Damaged Stick"), "bad file");
    assert_eq!(rules.module_damage("Good Stick"), "");
}

/// Pins the page a saved map is stamped with (07 S68): since 2026-12-21 (G13) it is made from
/// the module store's `PAGE_W`, `PAGE_H` and photo frame and is what the editor reads in QML
/// (`DeviceMapPage`); the text in the module file stays as it was, whole numbers for the sides.
#[test]
fn page_size_is_the_saved_page() {
    let text = serde_json::to_string(&Value::Object(page_size())).unwrap();
    assert_eq!(
        text,
        r#"{"page":32000,"pageW":32000,"pageH":18000,"photoWell":0.75}"#
    );
}
