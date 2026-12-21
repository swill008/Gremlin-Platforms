// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/photo_golden.json` was made by running the real
//! The old device_photo code (saved answers, kept by hand) over a fake module store, fake timers
//! and a token counter. Every step's effects (render requests and timer starts and stops) and
//! store calls (log lines, notices) must be the same here, and so must the files left.

use std::cell::{Cell, RefCell};
use std::fs;

use serde_json::{json, Value};

use super::*;

const GOLDEN: &str = include_str!("../testdata/photo_golden.json");

struct Fake {
    root: PathBuf,
    log: RefCell<Vec<Value>>,
    count: Cell<u32>,
}

impl Fake {
    fn modules(&self) -> PathBuf {
        self.root.join("modules")
    }
    fn photo(folder: &Path) -> PathBuf {
        folder.join("pictures").join("device-photo.png")
    }
}

impl PhotoStore for Fake {
    fn device_dir(&self, name: &str, _guid: &str) -> Result<PathBuf, String> {
        if name == "Boom" {
            return Err("no such device".to_owned());
        }
        Ok(self.modules().join(name))
    }
    fn device_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = fs::read_dir(self.modules())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        dirs
    }
    fn read_doc(&self, folder: &Path) -> Value {
        let text = fs::read_to_string(folder.join("module.json")).unwrap_or_default();
        match gremlin_core::pyjson::parse(&text) {
            Ok(v) if v.is_object() => v,
            _ => json!({}),
        }
    }
    fn background_key(&self, doc: &Value, _folder: &Path) -> String {
        match doc.get("bg") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        }
    }
    fn device_photo_key(&self, folder: &Path) -> String {
        let text = fs::read_to_string(Self::photo(folder)).unwrap_or_default();
        text.strip_prefix("KEY:")
            .map(str::to_owned)
            .unwrap_or_default()
    }
    fn device_photo_exists(&self, folder: &Path) -> bool {
        Self::photo(folder).exists()
    }
    fn remove_device_photo(&self, folder: &Path) -> Result<(), String> {
        if folder.file_name().is_some_and(|n| n == "Stuck") {
            return Err("stuck".to_owned());
        }
        let _ = fs::remove_file(Self::photo(folder));
        Ok(())
    }
    fn notify_module_files(&self) {
        self.log.borrow_mut().push(json!(["notify"]));
    }
    fn temp_dir(&self) -> PathBuf {
        self.modules().join("cache").join("device-photo")
    }
    fn write_device_photo(&self, folder: &Path, png: &[u8]) -> Result<(), String> {
        if folder.file_name().is_some_and(|n| n == "NoWrite") {
            return Err("no write".to_owned());
        }
        let p = Self::photo(folder);
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(p, png).map_err(|e| e.to_string())
    }
    fn new_token(&self) -> String {
        self.count.set(self.count.get() + 1);
        format!("tok{:03}", self.count.get())
    }
    fn local_file_url(&self, path: &Path) -> String {
        // `QUrl.fromLocalFile(path).toString()`: a space stays a space.
        format!("file:///{}", path.display().to_string().replace('\\', "/"))
    }
    fn log_exception(&self, text: &str) {
        self.log.borrow_mut().push(json!(["exception", text]));
    }
    fn warn(&self, text: &str) {
        self.log.borrow_mut().push(json!(["warning", text]));
    }
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn norm(value: &Value, root: &str) -> Value {
    match value {
        Value::String(s) => Value::String(s.replace('\\', "/").replace(root, "<R>")),
        Value::Array(a) => Value::Array(a.iter().map(|v| norm(v, root)).collect()),
        other => other.clone(),
    }
}

fn effect_json(e: &Effect) -> Value {
    match e {
        Effect::RenderWanted {
            token,
            nodes,
            pictures,
            side,
            out,
        } => {
            json!([
                "render",
                token,
                nodes,
                pictures,
                side,
                out.display().to_string()
            ])
        }
        Effect::JobTimerStart(ms) => json!(["job_timer_start", ms]),
        Effect::JobTimerStop => json!(["job_timer_stop"]),
        Effect::StartTimerStart(ms) => json!(["start_timer_start", ms]),
        Effect::StartTimerStop => json!(["start_timer_stop"]),
    }
}

fn tree(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap().filter_map(Result::ok) {
            let p = e.path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                out.push(format!("{rel}/"));
                walk(&p, root, out);
            } else {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

#[test]
fn every_step_matches_python() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let base = std::env::temp_dir().join(format!(
        "gremlin_h23_ph_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&base).unwrap();
    let root_path = base.canonicalize().unwrap();
    let _guard = Dir(root_path.clone());
    let root_text = root_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let root = PathBuf::from(&root_text);
    let world = [
        ("A", r#"{"bg": "k1", "nodes": [{"id": 1}]}"#),
        ("B", r#"{"bg": "k2", "nodes": "notalist"}"#),
        ("C", "{}"),
        ("Stuck", "{}"),
        ("BadPic", r#"{"bg": "kb", "nodes": []}"#),
        ("NoWrite", r#"{"bg": "kn", "nodes": []}"#),
        ("Cur", r#"{"bg": "kc"}"#),
        (
            "Spaced Name",
            "{\"bg\": \"ks\", \"nodes\": [{\"x\": \"\u{e9}\"}]}",
        ),
    ];
    for (name, doc) in world {
        put(&root, &format!("modules/{name}/module.json"), doc);
    }
    put(&root, "modules/Cur/pictures/device-photo.png", "KEY:kc");
    put(&root, "modules/C/pictures/device-photo.png", "KEY:old");
    put(&root, "modules/Stuck/pictures/device-photo.png", "KEY:old");
    let fake = Fake {
        root: root.clone(),
        log: RefCell::new(vec![]),
        count: Cell::new(0),
    };
    let mut maker = PhotoMaker::new(&fake);
    let last_pictures = RefCell::new(String::new());
    for (n, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let op = step["op"].as_str().unwrap();
        let args = step["args"].as_array().unwrap();
        let label = format!("step {n}: {op} {}", step["args"]);
        let mut effects: Vec<Value> = Vec::new();
        match op {
            "request" => maker.request(args[0].as_str().unwrap(), args[1].as_str().unwrap()),
            "check_all" => maker.check_all(),
            "set_host_ready" => {
                if maker.set_host_ready(args[0].as_bool().unwrap()) {
                    effects.push(json!(["hostReadyChanged"]));
                }
            }
            "rendered" => {
                // The host saves the two pictures at the job's paths (the generator does the
                // same before the call).
                let token = args[0].as_str().unwrap();
                let tmp = fake.temp_dir();
                let held = maker_job_out(&mut maker, token);
                if let Some(out) = held {
                    fs::write(&out, "black").unwrap();
                    fs::write(white_path(&out), "white").unwrap();
                } else if !token.is_empty() && token.chars().all(char::is_alphanumeric) {
                    fs::create_dir_all(&tmp).unwrap();
                    let late = tmp.join(format!("{token}.png"));
                    fs::write(&late, "late").unwrap();
                    fs::write(white_path(&late), "late").unwrap();
                }
                let pictures = last_pictures.borrow().clone();
                maker.rendered(token, args[1].as_bool().unwrap(), &|_, _, key| {
                    if pictures.contains("BadPic") {
                        None
                    } else {
                        Some(format!("KEY:{key}").into_bytes())
                    }
                });
            }
            "timed_out" => maker.timed_out(),
            "close" => maker.close(),
            "set_bg" => {
                let p = root
                    .join("modules")
                    .join(args[0].as_str().unwrap())
                    .join("module.json");
                let mut doc: Value =
                    serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
                doc["bg"] = args[1].clone();
                fs::write(p, serde_json::to_string(&doc).unwrap()).unwrap();
            }
            other => panic!("unknown op {other}"),
        }
        for e in maker.take_effects() {
            if let Effect::RenderWanted { pictures, .. } = &e {
                *last_pictures.borrow_mut() = pictures.clone();
            }
            effects.push(effect_json(&e));
        }
        let got_effects = norm(&Value::Array(effects), &root_text);
        assert_eq!(got_effects, step["effects"], "{label}: effects");
        let logs = Value::Array(fake.log.borrow().clone());
        fake.log.borrow_mut().clear();
        assert_eq!(
            norm(&logs, &root_text),
            step["store_log"],
            "{label}: store log"
        );
        let files: Vec<Value> = tree(&root).into_iter().map(Value::String).collect();
        assert_eq!(
            norm(&Value::Array(files), &root_text),
            step["files"],
            "{label}: files"
        );
    }
}

/// The out path of the running job when its token is `token` (the test reaches it through the
/// last render request).
fn maker_job_out(maker: &mut PhotoMaker<'_>, token: &str) -> Option<PathBuf> {
    maker.job_out_if(token)
}

#[test]
fn matte_matches_python() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let bytes = |key: &str| -> Vec<u8> {
        golden["matte"][key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
            .collect()
    };
    let black = bytes("black");
    let white = bytes("white");
    let want = bytes("argb32");
    let got = matte(&black, &white);
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got
        .as_chunks::<4>()
        .0
        .iter()
        .zip(want.as_chunks::<4>().0)
        .enumerate()
    {
        // The alpha is the saved one; the colour is the picture on black, which Qt
        // unpremultiplies (the same where the alpha is 0 or 255, within one of a plain formula
        // elsewhere).
        assert_eq!(g[3], w[3], "pixel {i}: alpha");
        if g[3] == 255 {
            assert_eq!(g[..3], w[..3], "pixel {i}: opaque colour");
        }
        if g[3] > 0 && g[3] < 255 {
            for c in 0..3 {
                let plain = (u32::from(g[c]) * 255 + u32::from(g[3]) / 2) / u32::from(g[3]);
                assert!(
                    plain.abs_diff(u32::from(w[c])) <= 1,
                    "pixel {i}: colour {c}"
                );
            }
        }
    }
}
