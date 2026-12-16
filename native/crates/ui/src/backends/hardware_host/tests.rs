// SPDX-License-Identifier: GPL-3.0-only

//! The Device Mapping Editor's host against the Python program's own backend
//! (`test/golden_files/make_hardware_host_expected.py`: `rust_install._ProfileHardwareBackend`
//! over a temporary modules folder). The cases without Qt run here over a fake picture port;
//! the Qt cases (the look cache, the models' pictures, the area export, the clipboard) run in
//! a child copy of this test program on Qt's off-screen platform, asserted before any picture,
//! clipboard or window is touched. No test opens a printer or reads the real clipboard.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_core::library_build::as_uri;
use gremlin_core::module_store::ModuleHistoryPort;
use gremlin_core::modules::DeviceContext;
use gremlin_core::store_host::{StoreEnv, StoreHost};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use super::*;

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/hardware_host_expected.json");

/// What the program knows, as the tests set it.
#[derive(Default)]
struct World {
    export: PathBuf,
    wanted: Mutex<Vec<(String, String)>>,
    hooks: AtomicUsize,
    mode: Mutex<Option<PrintMode>>,
}

impl HardwareWorld for World {
    fn now(&self) -> String {
        "2026-12-12T10:00:00".to_owned()
    }
    fn install_root(&self) -> PathBuf {
        PathBuf::from("c:\\program")
    }
    fn home(&self) -> PathBuf {
        PathBuf::from("c:\\home")
    }
    fn pictures_location(&self) -> String {
        "c:\\pictures".to_owned()
    }
    fn export_dir(&self) -> PathBuf {
        self.export.clone()
    }
    fn label_profile(&self, guid: &str) -> Value {
        json!({ "asked": guid })
    }
    fn hook_profile_generation(&self) {
        self.hooks.fetch_add(1, Ordering::SeqCst);
    }
    fn hook_clipboard(&self) {
        self.hooks.fetch_add(10, Ordering::SeqCst);
    }
    fn want_device_photo(&self, device_name: &str, guid: &str) {
        self.wanted
            .lock()
            .unwrap()
            .push((device_name.to_owned(), guid.to_owned()));
    }
    fn print_mode(&self) -> PrintMode {
        self.mode
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(PrintMode::Dialog)
    }
}

struct Env;

impl StoreEnv for Env {
    fn notify_module_files(&self) {}
    fn devices(&self) -> DeviceContext {
        DeviceContext::default()
    }
}

struct NoHistory;

impl ModuleHistoryPort for NoHistory {
    fn is_module_file(&self, _: &Path) -> bool {
        false
    }
    fn text_before(&self, _: &Path) -> Option<String> {
        None
    }
    fn before_change(&self, _: &Path) {}
    fn note_write(&self, _: &Path, _: &str, _: Option<&str>) {}
    fn deleting(
        &self,
        _: &Path,
        _: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        delete()
    }
}

/// The picture port without Qt: every call is recorded, none draws.
#[derive(Default)]
struct Recorded {
    calls: Mutex<Vec<String>>,
}

impl HardwarePictures for Recorded {
    fn color_at(&self, address: u64, x: f64, y: f64) -> String {
        self.calls
            .lock()
            .unwrap()
            .push(format!("color_at {address} {x} {y}"));
        "#102030".to_owned()
    }
    fn image_size(&self, source: &str) -> (i64, i64) {
        self.calls
            .lock()
            .unwrap()
            .push(format!("image_size {source}"));
        (7, 9)
    }
    fn save_area(&self, raw: &[u8], w: i32, h: i32, path: &Path, fmt: &str, s: &PageSetup) -> bool {
        self.calls.lock().unwrap().push(format!(
            "save_area {} {w}x{h} {} {fmt} {s:?}",
            raw.len(),
            path.display()
        ));
        true
    }
    fn print_area(
        &self,
        _: &[u8],
        w: i32,
        h: i32,
        title: &str,
        s: &PageSetup,
        pdf: Option<&Path>,
    ) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(format!("print_area {w}x{h} {title} {s:?} {pdf:?}"));
        true
    }
    fn clipboard_has_image(&self) -> bool {
        false
    }
    fn clipboard_pictures(&self) -> (bool, Vec<PathBuf>, Option<Vec<u8>>) {
        (false, Vec::new(), None)
    }
    fn png_of(&self, _: &[u8]) -> Option<Vec<u8>> {
        None
    }
    fn readable(&self, _: &str) -> bool {
        false
    }
    fn adjusted_png(&self, _: &str, _: f64, _: f64, _: f64) -> Option<Vec<u8>> {
        None
    }
}

/// A temporary folder holding the modules folder (`modules/`) and the export folder.
struct Rig {
    top: PathBuf,
    root: PathBuf,
    host: RustHardwareHost,
    world: Arc<World>,
}

impl Rig {
    fn new(name: &str, pictures: Arc<dyn HardwarePictures>) -> Self {
        let made = std::env::temp_dir().join(format!("gp-hwhost-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&made);
        std::fs::create_dir_all(made.join("modules")).unwrap();
        std::fs::create_dir_all(made.join("export")).unwrap();
        let top = std::fs::canonicalize(&made).unwrap();
        let top = PathBuf::from(top.to_string_lossy().trim_start_matches(r"\\?\"));
        let root = top.join("modules");
        let env: Arc<dyn StoreEnv> = Arc::new(Env);
        let clock = Arc::new(VirtualClock::starting_now());
        let owner = Arc::new(StoreHost::new(
            root.clone(),
            Arc::new(NoHistory),
            clock.clone(),
            env.clone(),
        ));
        let world = Arc::new(World {
            export: top.join("export"),
            ..World::default()
        });
        let host = RustHardwareHost::new(owner, env, clock, world.clone(), pictures);
        Rig {
            top,
            root,
            host,
            world,
        }
    }

    fn setup(&self, files: &serde_json::Map<String, Value>) {
        for (rel, data) in files {
            let bytes = match data.get("hex").and_then(Value::as_str) {
                Some(hex) => hex::decode(hex).unwrap(),
                None => data.as_str().unwrap().as_bytes().to_vec(),
            };
            let path = self.root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }

    /// The generator's `clean`: its backslash rule, then the run's folders by name.
    fn clean(&self, text: &str) -> String {
        let text = text.replace("\\\\", "\\").replace('\\', "/");
        let posix = |p: &Path| p.to_string_lossy().replace('\\', "/");
        text.replace(&as_uri(&self.root), "<root-uri>")
            .replace(&as_uri(&self.top), "<top-uri>")
            .replace(&posix(&self.root), "<root>")
            .replace(&posix(&self.top), "<top>")
    }

    fn arg(&self, value: &Value) -> Value {
        match value {
            Value::Object(o) if o.contains_key("p") => {
                let rel = o["p"].as_str().unwrap();
                if rel.is_empty() {
                    json!("")
                } else {
                    json!(self.root.join(rel).to_string_lossy())
                }
            }
            Value::Object(o) if o.contains_key("uri") => {
                let mut text = as_uri(&self.root.join(o["uri"].as_str().unwrap()))
                    + o["suffix"].as_str().unwrap_or("");
                if let Some(scheme) = o.get("scheme").and_then(Value::as_str) {
                    text = format!("{scheme}{}", &text["file:".len()..]);
                }
                json!(text)
            }
            Value::Object(o) if o.contains_key("doc") => o["doc"].clone(),
            Value::Object(o) if o.contains_key("look") => o["look"].clone(),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.arg(v)).collect()),
            other => other.clone(),
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn sha(data: &[u8]) -> String {
    hex::encode(Sha1::digest(data))[..16].to_owned()
}

/// `_tree`: the folder's files; a `.gtemplate` as its members and their SHA-1s.
fn tree(top: &Path, qt: bool) -> serde_json::Map<String, Value> {
    fn walk(dir: &Path, top: &Path, qt: bool, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = path
                .strip_prefix(top)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.push((rel, "<dir>".to_owned()));
                walk(&path, top, qt, out);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().to_lowercase();
            let data = std::fs::read(&path).unwrap();
            let shown = if name.ends_with(".gtemplate") {
                let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
                let mut members = BTreeMap::new();
                for i in 0..zip.len() {
                    let mut member = zip.by_index(i).unwrap();
                    let mut bytes = Vec::new();
                    std::io::Read::read_to_end(&mut member, &mut bytes).unwrap();
                    members.insert(member.name().unwrap().to_string(), sha(&bytes));
                }
                // `json.dumps(members, sort_keys=True)`.
                let members: Vec<String> = members
                    .iter()
                    .map(|(name, sum)| format!("\"{name}\": \"{sum}\""))
                    .collect();
                format!("zip:{{{}}}", members.join(", "))
            } else if name.ends_with(".png")
                || name.ends_with(".jpg")
                || name.ends_with(".bin")
                || !name.contains('.')
            {
                if qt && rel.contains("cache/look") {
                    continue;
                }
                format!("sha1:{}:{}", sha(&data), data.len())
            } else {
                match String::from_utf8(data.clone()) {
                    Ok(text) => text,
                    Err(_) => format!("hex:{}", hex::encode(&data)),
                }
            };
            out.push((rel, shown));
        }
    }
    let mut found = Vec::new();
    walk(top, top, qt, &mut found);
    found.sort_by_key(|(rel, _)| rel.to_lowercase());
    found.into_iter().map(|(k, v)| (k, json!(v))).collect()
}

/// The result of one op, in the golden file's form.
fn run_op(rig: &Rig, method: &str, args: &[Value]) -> Value {
    let host = &rig.host;
    let clean = |t: &str| rig.clean(t);
    match method {
        "to_local_path" => json!(clean(&host.to_local_path(text(&args[0])).to_string_lossy())),
        "local_image" => host
            .local_image(text(&args[0]))
            .map_or(Value::Null, |p| json!(clean(&p.to_string_lossy()))),
        "picture_files" => Value::Array(
            host.picture_files(&args[0])
                .iter()
                .map(|p| json!(clean(&p.to_string_lossy())))
                .collect(),
        ),
        "default_export_url" => json!(clean(
            &host.default_export_url(text(&args[0]), text(&args[1]))
        )),
        "export_template" => json!(clean(&host.export_template(text(&args[0]), text(&args[1])))),
        "import_template" => json!(clean(&host.import_template(text(&args[0])))),
        "makes_device_photo" => {
            let folder = args[1].as_str().map(PathBuf::from);
            json!(host.plane().makes_device_photo(&args[0], folder.as_deref()))
        }
        "device_photo_current" => {
            json!(host
                .plane()
                .device_photo_current(Path::new(text(&args[0])), &args[1]))
        }
        other => panic!("op {other} is not replayed here"),
    }
}

#[test]
fn the_host_answers_as_the_python_backend_did() {
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    let mut ran = 0;
    for case in cases.iter().filter(|c| c["qt"] == false) {
        let name = case["name"].as_str().unwrap();
        let rig = Rig::new(name, Arc::new(Recorded::default()));
        rig.setup(case["setup"].as_object().unwrap());
        let mut results = Vec::new();
        for op in case["ops"].as_array().unwrap() {
            let op = op.as_array().unwrap();
            let args: Vec<Value> = op[1..].iter().map(|a| rig.arg(a)).collect();
            results.push(run_op(&rig, text(&op[0]), &args));
        }
        assert_eq!(Value::Array(results), case["results"], "{name}");
        assert_eq!(
            Value::Object(tree(&rig.top, false)),
            case["tree"],
            "{name}: the files"
        );
        ran += 1;
    }
    assert_eq!(ran, 4);
}

#[test]
fn the_world_and_the_hooks_are_asked_as_python_asked() {
    let rig = Rig::new("world", Arc::new(Recorded::default()));
    let host = &rig.host;
    assert_eq!(host.now(), "2026-12-12T10:00:00");
    assert_eq!(host.install_root(), PathBuf::from("c:\\program"));
    assert_eq!(host.home(), PathBuf::from("c:\\home"));
    assert_eq!(host.pictures_location(), "c:\\pictures");
    assert_eq!(host.export_dir(), rig.top.join("export"));
    assert_eq!(host.label_profile("{G}"), json!({"asked": "{G}"}));
    host.persist_log("never printed");
    host.hook_profile_generation();
    host.hook_clipboard();
    assert_eq!(rig.world.hooks.load(Ordering::SeqCst), 11);
    host.plane().want_device_photo("Stick", "{G}");
    assert_eq!(
        *rig.world.wanted.lock().unwrap(),
        vec![("Stick".to_owned(), "{G}".to_owned())]
    );
    // The folder is the store's: the one the module files live in.
    assert_eq!(host.store().folder(), rig.root);
}

#[test]
fn the_print_dialog_follows_the_test_mode_answer() {
    let pictures = Arc::new(Recorded::default());
    let rig = Rig::new("print", pictures.clone());
    let setup = r#"{"paper": "a4", "landscape": 1, "margin": "half"}"#;
    // A real run: the dialog (no file).
    assert!(rig.host.print_area(b"raw", 10, 5, "", setup));
    // Test mode with no answer: cancelled, nothing printed.
    *rig.world.mode.lock().unwrap() = Some(PrintMode::Answer(None));
    assert!(!rig.host.print_area(b"raw", 10, 5, "T", setup));
    // Test mode with an answer: that PDF file, no dialog.
    *rig.world.mode.lock().unwrap() = Some(PrintMode::Answer(Some(PathBuf::from("x.pdf"))));
    assert!(rig.host.print_area(b"raw", 10, 5, "T", "bad json"));
    let calls = pictures.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[0].contains(r#"print_area 10x5 Device Map PageSetup { paper: "a4", landscape: true, margin: 0.5 } None"#),
        "{}",
        calls[0]
    );
    assert!(
        calls[1].contains(r#"print_area 10x5 T PageSetup { paper: "", landscape: false, margin: 0.25 } Some("x.pdf")"#),
        "{}",
        calls[1]
    );
}

#[test]
fn print_and_export_settings_read_as_page_layout_reads_them() {
    let read = |v: Value| page_setup(&v);
    let fit = read(json!({}));
    assert_eq!(
        (fit.paper.as_str(), fit.landscape, fit.margin),
        ("", false, 0.25)
    );
    let a3 = read(json!({"paper": "a3", "landscape": true, "margin": "none"}));
    assert_eq!(
        (a3.paper.as_str(), a3.landscape, a3.margin),
        ("a3", true, 0.0)
    );
    // Python truthiness for the orientation; anything unknown is fit / quarter.
    assert!(read(json!({"landscape": "yes"})).landscape);
    assert!(!read(json!({"landscape": 0})).landscape);
    assert!(!read(json!({"landscape": ""})).landscape);
    assert_eq!(read(json!({"paper": "A4"})).paper, "");
    assert_eq!(read(json!({"paper": 4})).paper, "");
    assert_eq!(read(json!({"margin": "huge"})).margin, 0.25);
    assert_eq!(read(json!({"margin": "half"})).margin, 0.5);
}

#[test]
fn the_area_export_runs_on_its_own_thread_and_says_when_done() {
    let pictures = Arc::new(Recorded::default());
    let rig = Rig::new("area", pictures.clone());
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let started = rig.host.start_area_export(
        b"raw bytes",
        8,
        6,
        &as_uri(&rig.root.join("a.png")),
        "PNG",
        r#"{"paper": "letter"}"#,
        Box::new(move |ok, error| {
            tx.lock().unwrap().send((ok, error)).unwrap();
        }),
    );
    assert!(started);
    let (ok, error) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("done is called");
    assert!(ok);
    assert_eq!(error, "");
    let calls = pictures.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].starts_with("save_area 9 8x6 "), "{}", calls[0]);
    assert!(
        calls[0].contains(r#"PageSetup { paper: "letter""#),
        "{}",
        calls[0]
    );
}

#[test]
fn a_color_at_no_window_is_empty_and_a_window_is_asked() {
    let pictures = Arc::new(Recorded::default());
    let rig = Rig::new("color", pictures.clone());
    assert_eq!(rig.host.color_at(0, 1.0, 2.0), "");
    assert_eq!(rig.host.color_at(4096, 1.0, 2.0), "#102030");
    assert_eq!(rig.host.qrc_size("qrc:/x.png"), (7, 9));
}

// --- the Qt cases: a child copy of this test program, on the off-screen platform ---------------

const NAME: &str = "backends::hardware_host::tests::the_qt_cases_match_python";
const CHILD: &str = "GREMLIN_HARDWARE_HOST_CHILD";

/// Runs this test alone in a child copy of the test program: Qt allows one application per
/// process. The wait is bounded (3 min); a child still running then is stopped.
fn in_own_process() {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(180);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 3 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

/// The models' raw picture (`gremlin_ui_image_raw`: width, height, bytes per line and format
/// as four little-endian i32, then the bits) of the shim's test pattern.
fn host_raw(spec: &Value) -> Vec<u8> {
    use gremlin_ui_shim::pictures_ffi::{image_raw, test_seams};
    let s = spec.as_array().unwrap();
    let (w, h, f, dpr) = (
        s[0].as_i64().unwrap() as i32,
        s[1].as_i64().unwrap() as i32,
        s[2].as_i64().unwrap() as i32,
        s[3].as_f64().unwrap(),
    );
    let shim = image_raw(&test_seams::image(w, h, f, dpr));
    let format = i32::from_le_bytes(shim[8..12].try_into().unwrap());
    let depth = if format == 24 { 8 } else { 32 };
    let tight = (w * depth / 8) as usize;
    let per_line = (((w * depth + 31) / 32) * 4) as usize;
    let mut out = Vec::new();
    for v in [w, h, per_line as i32, format] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for row in shim[20..].chunks(tight) {
        out.extend_from_slice(row);
        out.resize(out.len() + per_line - tight, 0);
    }
    out
}

fn raw_arg(arg: &Value) -> Vec<u8> {
    host_raw(&arg["img"])
}

/// A bare `photo-<16 hex>.png` name becomes `photo-<key>.png`.
fn key_hidden(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("photo-") {
        let (before, after) = rest.split_at(at + 6);
        out.push_str(before);
        let hex_len = after.chars().take_while(char::is_ascii_hexdigit).count();
        if hex_len == 16 && after[16..].starts_with(".png") {
            out.push_str("<key>");
            rest = &after[16..];
        } else {
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn qt_op(rig: &Rig, method: &str, raw_args: &[Value]) -> Value {
    use gremlin_ui_shim::pictures_ffi::test_seams;
    let host = &rig.host;
    let clean = |t: &str| rig.clean(t);
    let args: Vec<Value> = raw_args.iter().map(|a| rig.arg(a)).collect();
    let png = |bytes: Option<Vec<u8>>| {
        bytes.map_or(Value::Null, |b| json!({"sha1": sha(&b), "len": b.len()}))
    };
    match method {
        "adjusted_photo_url" => json!(key_hidden(&clean(
            &host.adjusted_photo_url(text(&args[0]), &args[1])
        ))),
        "png_of" => png(host.png_of(&raw_arg(&raw_args[0]))),
        "qrc_size" => {
            let (w, h) = host.qrc_size(text(&args[0]));
            json!([w, h])
        }
        "start_area_export" => {
            let (tx, rx) = mpsc::channel();
            let tx = Mutex::new(tx);
            let started = host.start_area_export(
                &raw_arg(&raw_args[0]),
                args[1].as_i64().unwrap() as i32,
                args[2].as_i64().unwrap() as i32,
                text(&args[3]),
                text(&args[4]),
                text(&args[5]),
                Box::new(move |ok, error| tx.lock().unwrap().send((ok, error)).unwrap()),
            );
            let (ok, error) = rx.recv_timeout(Duration::from_secs(60)).expect("done");
            json!([started, ok, clean(&error)])
        }
        "clipboard_clear" => {
            test_seams::clipboard_clear();
            Value::Null
        }
        "clipboard_set_image" => {
            let s = raw_args[0]["img"].as_array().unwrap();
            test_seams::clipboard_set_image(&test_seams::image(
                s[0].as_i64().unwrap() as i32,
                s[1].as_i64().unwrap() as i32,
                s[2].as_i64().unwrap() as i32,
                s[3].as_f64().unwrap(),
            ));
            Value::Null
        }
        "clipboard_set_files" => {
            let files: Vec<String> = args[0]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| text(f).to_owned())
                .collect();
            test_seams::clipboard_set_files(&files);
            Value::Null
        }
        "clipboard_has_image" => json!(host.clipboard_has_image()),
        "clipboard_pictures" => {
            let (there, files, bytes) = host.clipboard_pictures();
            json!([
                there,
                files
                    .iter()
                    .map(|f| clean(&f.to_string_lossy()))
                    .collect::<Vec<_>>(),
                png(bytes)
            ])
        }
        other => panic!("op {other} is not replayed here"),
    }
}

/// The look cache drops its oldest file, and two written in one step of Windows' clock have
/// the same time (then either may go): each new file gets its own time, in the order written.
fn age_look_files(root: &Path, aged: &mut Vec<PathBuf>) {
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    for entry in std::fs::read_dir(root.join("cache").join("look"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = entry.path();
        if aged.contains(&path) {
            continue;
        }
        let time = long_ago + std::time::Duration::from_secs(aged.len() as u64);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
        aged.push(path);
    }
}

#[test]
fn the_qt_cases_match_python() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is asserted before any picture, clipboard or window work.
    let platform = gremlin_ui_shim::pictures_ffi::test_seams::app_start();
    assert_eq!(
        platform, "offscreen",
        "the tests need Qt's off-screen platform"
    );
    let cases: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    let mut ran = 0;
    for case in cases.iter().filter(|c| c["qt"] == true) {
        let name = case["name"].as_str().unwrap();
        let rig = Rig::new(name, Arc::new(QtPictures));
        rig.setup(case["setup"].as_object().unwrap());
        let mut results = Vec::new();
        let mut aged = Vec::new();
        for op in case["ops"].as_array().unwrap() {
            let op = op.as_array().unwrap();
            results.push(qt_op(&rig, text(&op[0]), &op[1..]));
            age_look_files(&rig.root, &mut aged);
        }
        assert_eq!(Value::Array(results), case["results"], "{name}");
        assert_eq!(
            Value::Object(tree(&rig.top, true)),
            case["tree"],
            "{name}: the files"
        );
        let mut look: Vec<String> = std::fs::read_dir(rig.root.join("cache").join("look"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| {
                let data = std::fs::read(e.path()).unwrap();
                format!("sha1:{}:{}", sha(&data), data.len())
            })
            .collect();
        look.sort();
        assert_eq!(json!(look), case["look"], "{name}: the look cache");
        ran += 1;
    }
    assert_eq!(ran, 5);
}

/// `hardware_profile.save_area_async` logs `Could not start the export` with `.exception`,
/// whose traceback ends `RuntimeError: can't start new thread` (`threading.Thread.start()`
/// through `gremlin/threads.py:78`).
#[test]
fn an_export_thread_that_did_not_start_reads_as_pythons_runtime_error() {
    let error = gremlin_core::error::GremlinError::ThreadStart {
        name: "gremlin: Device Map export".into(),
        source: std::io::Error::other("no memory"),
    };
    assert_eq!(
        export_start_failure(&error),
        "Device Map export: RuntimeError: can't start new thread"
    );
}
