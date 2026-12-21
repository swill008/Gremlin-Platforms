use super::*;
use crate::clock::SystemClock;
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary folder, removed at the end of the test.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("gremlin-config-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap_or_default();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("configuration.json")
    }

    fn bad_copies(&self) -> Vec<PathBuf> {
        std::fs::read_dir(&self.0)
            .map(|rd| {
                rd.filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with("configuration.json.bad-"))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(dir: &Dir) -> Config {
    Config::open(dir.file(), Arc::new(SystemClock))
}

fn props(v: Json) -> Map<String, Json> {
    v.as_object().cloned().unwrap_or_default()
}

fn int_range() -> Map<String, Json> {
    props(json!({"min": 0, "max": 100}))
}

fn entry(data_type: &str, value: Json) -> Json {
    json!({"data_type": data_type, "value": value, "properties": {}, "expose": false})
}

fn write(dir: &Dir, text: &str) {
    std::fs::write(dir.file(), text).unwrap_or_default();
}

fn reg_int(cfg: &Config, name: &str, default: i64) {
    cfg.register(
        "global",
        "general",
        name,
        PropertyType::Int,
        Value::Int(default),
        "",
        int_range(),
        false,
    )
    .unwrap_or_default();
}

#[test]
fn set_and_read_values() {
    let dir = Dir::new();
    let cfg = open(&dir);
    cfg.register(
        "test",
        "case",
        "1",
        PropertyType::Int,
        Value::Int(42),
        "",
        props(json!({"min": 1, "max": 20})),
        false,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "2",
        PropertyType::Bool,
        Value::Bool(false),
        "",
        Map::new(),
        false,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "3",
        PropertyType::HatDirection,
        Value::Hat(HatDirection::NorthEast),
        "",
        Map::new(),
        false,
    )
    .unwrap_or_default();
    assert_eq!(cfg.value("test", "case", "1").ok(), Some(Value::Int(42)));
    cfg.set("test", "case", "1", Value::Int(37))
        .unwrap_or_default();
    cfg.set("test", "case", "2", Value::Bool(true))
        .unwrap_or_default();
    cfg.set("test", "case", "3", Value::Hat(HatDirection::SouthWest))
        .unwrap_or_default();
    assert_eq!(cfg.value("test", "case", "1").ok(), Some(Value::Int(37)));
    assert_eq!(cfg.value("test", "case", "2").ok(), Some(Value::Bool(true)));
    assert_eq!(
        cfg.value("test", "case", "3").ok(),
        Some(Value::Hat(HatDirection::SouthWest))
    );
}

#[test]
fn exceptions() {
    let dir = Dir::new();
    let cfg = open(&dir);
    reg_int(&cfg, "one", 42);
    assert!(cfg
        .set("global", "general", "one", Value::Float(2.5))
        .is_err());
    assert!(cfg
        .set("test", "some", "other", Value::Text("x".into()))
        .is_err());
    assert!(cfg.value("does", "not", "exist").is_err());
    // Names, required properties and types are checked.
    let reg = |s: &str, t: PropertyType, p: Map<String, Json>, v: Value| {
        cfg.register(s, "g", "n", t, v, "", p, false)
    };
    assert!(reg(
        "Bad Name",
        PropertyType::Bool,
        Map::new(),
        Value::Bool(true)
    )
    .is_err());
    assert!(reg("ok", PropertyType::Int, Map::new(), Value::Int(1)).is_err());
    assert!(reg(
        "ok",
        PropertyType::Int,
        props(json!({"min": 0.5, "max": 1})),
        Value::Int(1)
    )
    .is_err());
    assert!(reg(
        "ok",
        PropertyType::Float,
        props(json!({"min": 0, "max": 1})),
        Value::Float(0.5)
    )
    .is_err());
    assert!(reg(
        "ok",
        PropertyType::Selection,
        Map::new(),
        Value::Text("a".into())
    )
    .is_err());
    assert!(reg(
        "ok",
        PropertyType::Path,
        Map::new(),
        Value::Text("a".into())
    )
    .is_err());
    assert!(reg(
        "ok",
        PropertyType::InputType,
        Map::new(),
        Value::Text("a".into())
    )
    .is_err());
    assert!(reg(
        "calibration",
        PropertyType::Bool,
        Map::new(),
        Value::Bool(true)
    )
    .is_ok());
}

#[test]
fn save_then_load_keeps_every_type() {
    let dir = Dir::new();
    let cfg = open(&dir);
    reg_int(&cfg, "int", 42);
    let list = Value::Json(json!([1, 2, 3, 4, 5]));
    cfg.register(
        "test",
        "case",
        "list",
        PropertyType::List,
        list.clone(),
        "d",
        Map::new(),
        true,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "dict",
        PropertyType::Dict,
        Value::Json(json!({"a": [1, "x"]})),
        "",
        Map::new(),
        false,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "flt",
        PropertyType::Float,
        Value::Float(1e-5),
        "",
        props(json!({"min": 0.0, "max": 1.0})),
        false,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "hat",
        PropertyType::HatDirection,
        Value::Hat(HatDirection::NorthEast),
        "",
        Map::new(),
        false,
    )
    .unwrap_or_default();
    cfg.register(
        "test",
        "case",
        "sel",
        PropertyType::Selection,
        Value::Text("b".into()),
        "",
        props(json!({"valid_options": ["a", "b"]})),
        false,
    )
    .unwrap_or_default();
    assert!(cfg.is_dirty());
    assert!(cfg.save_if_dirty().is_ok());
    assert!(!cfg.is_dirty());
    assert!(!dir.0.join("configuration.json.tmp").exists());

    let again = Config::open(dir.file(), Arc::new(SystemClock));
    assert_eq!(again.count(), 6);
    assert_eq!(
        again.value("global", "general", "int").ok(),
        Some(Value::Int(42))
    );
    assert_eq!(again.value("test", "case", "list").ok(), Some(list));
    assert_eq!(
        again.value("test", "case", "flt").ok(),
        Some(Value::Float(1e-5))
    );
    assert_eq!(
        again.value("test", "case", "hat").ok(),
        Some(Value::Hat(HatDirection::NorthEast))
    );
    assert_eq!(
        again.data_type("test", "case", "sel").ok(),
        Some(PropertyType::Selection)
    );
    assert_eq!(again.expose("test", "case", "list").ok(), Some(true));
    assert_eq!(again.expose("global", "general", "int").ok(), Some(false));
    // The description is not saved.
    assert_eq!(
        again.description("test", "case", "list").ok(),
        Some(String::new())
    );
}

#[test]
fn bad_settings_fall_back_and_good_ones_are_kept() {
    let dir = Dir::new();
    write(
        &dir,
        &json!({
            "global": {
                "general": {
                    "good": entry("int", json!("42")),
                    "bad-int": entry("int", json!("abc")),
                    "bad-bool": entry("bool", json!("maybe")),
                    "no-type": {"value": "1", "properties": {}, "expose": false},
                    "odd-type": entry("no-such-type", json!("1")),
                    "not-an-entry": "text"
                },
                "broken-group": "not a group"
            },
            "broken-section": 5
        })
        .to_string(),
    );
    let cfg = open(&dir);
    reg_int(&cfg, "good", 1);
    reg_int(&cfg, "bad-int", 7);
    cfg.register(
        "global",
        "general",
        "bad-bool",
        PropertyType::Bool,
        Value::Bool(true),
        "",
        Map::new(),
        false,
    )
    .unwrap_or_default();
    assert_eq!(
        cfg.value("global", "general", "good").ok(),
        Some(Value::Int(42))
    );
    assert_eq!(
        cfg.value("global", "general", "bad-int").ok(),
        Some(Value::Int(7))
    );
    assert_eq!(
        cfg.value("global", "general", "bad-bool").ok(),
        Some(Value::Bool(true))
    );
    assert!(dir.file().is_file(), "a partly bad file is not set aside");
    assert!(cfg.take_notices().is_empty());
}

#[test]
fn unreadable_file_is_kept_aside_and_announced_once() {
    for text in ["[]", "{\"global\": {\"gen", "not json"] {
        let dir = Dir::new();
        write(&dir, text);
        let cfg = open(&dir);
        let copies = dir.bad_copies();
        assert_eq!(copies.len(), 1, "{text}");
        assert_eq!(
            std::fs::read_to_string(&copies[0]).unwrap_or_default(),
            text
        );
        assert!(!dir.file().exists());
        assert_eq!(cfg.count(), 0);
        let notices = cfg.take_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Settings Reset");
        assert!(notices[0]
            .message
            .contains(&copies[0].display().to_string()));
        assert!(cfg.take_notices().is_empty());
    }
}

#[test]
fn invalid_utf8_is_damage() {
    let dir = Dir::new();
    std::fs::write(dir.file(), [0xEF, 0xBB, 0xBF, b'{', b'}', 0xFF]).unwrap_or_default();
    let cfg = open(&dir);
    assert_eq!(dir.bad_copies().len(), 1);
    assert_eq!(cfg.take_notices().len(), 1);
}

#[test]
fn empty_file_is_like_no_file() {
    for text in ["", "  \n"] {
        let dir = Dir::new();
        write(&dir, text);
        let cfg = open(&dir);
        assert!(dir.bad_copies().is_empty());
        assert!(cfg.take_notices().is_empty());
    }
}

#[test]
fn saving_creates_the_settings_folder_and_a_failed_save_is_told_once() {
    let dir = Dir::new();
    let nested = dir.0.join("Gremlin Platforms").join("configuration.json");
    let cfg = Config::open(nested.clone(), Arc::new(SystemClock));
    assert!(cfg.save_now().is_ok());
    assert!(nested.is_file());

    // A file where the folder should be: the write fails.
    let blocked = dir.0.join("blocker");
    std::fs::write(&blocked, "x").unwrap_or_default();
    let cfg = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
    assert!(cfg.save_now().is_err());
    assert!(cfg.save_now().is_err());
    let notices = cfg.take_notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].title, "Settings Not Saved");
    // Gripe 93: the file and the reason in the one wording; nothing stays open, and the
    // raw error text goes to the log only.
    let message = &notices[0].message;
    assert!(
        message.starts_with("configuration.json wasn't saved: ")
            && !message.contains("Settings could not")
            && !message.contains("still open"),
        "{message}"
    );
    // The same file is what a window asking for the last failure names.
    assert!(crate::stores::last_write_failure_notice_closed()
        .starts_with("configuration.json wasn't saved: "));
}

#[test]
fn a_failed_save_after_the_start_is_delivered_at_once_and_only_once() {
    let dir = Dir::new();
    let blocked = dir.0.join("blocker");
    std::fs::write(&blocked, "x").unwrap_or_default();
    let cfg = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
    let seen: Arc<Mutex<Vec<Notice>>> = Arc::default();
    let sink = Arc::clone(&seen);
    cfg.use_on_notice(Some(Arc::new(move |n| lock(&sink).push(n))));
    assert!(cfg.save_now().is_err());
    assert!(cfg.save_now().is_err());
    let got = lock(&seen).clone();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].title, "Settings Not Saved");
    // Delivered, so nothing is left waiting for the start's hand-over.
    assert!(cfg.take_notices().is_empty());
}

#[test]
fn purge_removes_unregistered_keeps_calibration_and_newer_versions() {
    let dir = Dir::new();
    let file = json!({"global": {"internal": {
        "old": entry("string", json!("x")),
        "settings-version": entry("string", json!("1.0.13")),
    }}, "calibration": {"ABC": {"1": entry("list", json!([1, 2, 3, 4, false]))}}});
    write(&dir, &file.to_string());
    let cfg = open(&dir);
    reg_int(&cfg, "kept", 3);
    assert!(cfg.purge_unused("1.0.15").is_ok());
    assert!(!cfg.exists("global", "internal", "old"));
    assert!(cfg.exists("global", "general", "kept"));
    assert!(cfg.exists("calibration", "ABC", "1"));
    assert_eq!(
        cfg.value("global", "internal", "settings-version").ok(),
        Some(Value::Text("1.0.15".into()))
    );
    assert!(cfg.is_dirty());

    // An older program keeps what a newer one wrote, and the newer version stays recorded.
    let dir = Dir::new();
    write(
        &dir,
        &json!({"global": {"internal": {
            "new-feature": entry("string", json!("x")),
            "settings-version": entry("string", json!("1.0.15")),
        }}})
        .to_string(),
    );
    let cfg = open(&dir);
    assert!(cfg.purge_unused("1.0.13").is_ok());
    assert!(cfg.exists("global", "internal", "new-feature"));
    assert_eq!(
        cfg.value("global", "internal", "settings-version").ok(),
        Some(Value::Text("1.0.15".into()))
    );

    // No stored version: cleaned and stamped.
    let dir = Dir::new();
    write(
        &dir,
        &json!({"global": {"internal": {"new-feature": entry("string", json!("x"))}}}).to_string(),
    );
    let cfg = open(&dir);
    assert!(cfg.purge_unused("1.0.15").is_ok());
    assert!(!cfg.exists("global", "internal", "new-feature"));
    assert_eq!(
        cfg.value("global", "internal", "settings-version").ok(),
        Some(Value::Text("1.0.15".into()))
    );
}

#[test]
fn register_updates_changed_properties_type_and_expose_and_keeps_the_value() {
    let dir = Dir::new();
    write(
        &dir,
        &json!({"global": {"general": {"n": entry("int", json!("5"))}}}).to_string(),
    );
    let cfg = open(&dir);
    cfg.register(
        "global",
        "general",
        "n",
        PropertyType::Int,
        Value::Int(1),
        "d",
        int_range(),
        true,
    )
    .unwrap_or_default();
    assert_eq!(
        cfg.value("global", "general", "n").ok(),
        Some(Value::Int(5))
    );
    assert_eq!(cfg.expose("global", "general", "n").ok(), Some(true));
    assert_eq!(
        cfg.properties("global", "general", "n").ok(),
        Some(int_range())
    );
    assert!(cfg.is_dirty());
    cfg.save_now().unwrap_or_default();
    // Registered the same again: no change.
    cfg.register(
        "global",
        "general",
        "n",
        PropertyType::Int,
        Value::Int(1),
        "d",
        int_range(),
        true,
    )
    .unwrap_or_default();
    assert!(!cfg.is_dirty());
    // Type changed: the old value is kept as it is (Python `register` only
    // replaces the type).
    cfg.register(
        "global",
        "general",
        "n",
        PropertyType::Float,
        Value::Float(0.5),
        "d",
        props(json!({"min": 0.0, "max": 1.0})),
        true,
    )
    .unwrap_or_default();
    assert_eq!(
        cfg.value("global", "general", "n").ok(),
        Some(Value::Int(5))
    );
}

#[test]
fn setting_the_same_value_is_not_a_change() {
    let dir = Dir::new();
    let cfg = open(&dir);
    cfg.register(
        "t",
        "c",
        "entries",
        PropertyType::List,
        Value::Json(json!([])),
        "",
        Map::new(),
        true,
    )
    .unwrap_or_default();
    cfg.save_now().unwrap_or_default();
    cfg.set(
        "t",
        "c",
        "entries",
        Value::Json(json!([["a.xml", "game.exe", true]])),
    )
    .unwrap_or_default();
    assert!(cfg.is_dirty());
    cfg.save_now().unwrap_or_default();
    cfg.set(
        "t",
        "c",
        "entries",
        Value::Json(json!([["a.xml", "game.exe", true]])),
    )
    .unwrap_or_default();
    assert!(!cfg.is_dirty());
}

#[test]
fn listing_is_sorted_and_respects_expose() {
    let dir = Dir::new();
    let cfg = open(&dir);
    for (s, g, n, e) in [
        ("b", "x", "2", true),
        ("a", "y", "1", false),
        ("a", "x", "9", true),
        ("a", "x", "3", true),
    ] {
        cfg.register(
            s,
            g,
            n,
            PropertyType::Bool,
            Value::Bool(true),
            "",
            Map::new(),
            e,
        )
        .unwrap_or_default();
    }
    assert_eq!(cfg.sections(true), ["a", "b"]);
    assert_eq!(cfg.groups("a", true), ["x"]);
    assert_eq!(cfg.groups("a", false), ["x", "y"]);
    assert_eq!(cfg.entries("a", "x", true), ["3", "9"]);
    assert_eq!(cfg.entries("a", "y", true), Vec::<String>::new());
}

#[test]
fn calibration_defaults_and_round_trip() {
    let dir = Dir::new();
    let cfg = open(&dir);
    assert_eq!(cfg.get_calibration("abc", 1), (-32768, 0, 0, 32767, true));
    assert!(cfg.init_calibration("abc", 1).is_ok());
    assert!(cfg.exists("calibration", "ABC", "1"));
    assert!(cfg
        .set_calibration("abc", 1, (-10, -1, 1, 10, false))
        .is_ok());
    assert_eq!(cfg.get_calibration("ABC", 1), (-10, -1, 1, 10, false));
}

#[test]
fn a_second_load_within_a_second_is_skipped() {
    let dir = Dir::new();
    let cfg = open(&dir);
    write(
        &dir,
        &json!({"global": {"general": {"x": entry("int", json!("1"))}}}).to_string(),
    );
    cfg.load();
    assert_eq!(cfg.count(), 0);
}

#[test]
fn python_value_forms_are_read() {
    assert_eq!(parse_py_int(" 4_2 "), Some(42));
    assert_eq!(parse_py_int("+7"), Some(7));
    assert_eq!(parse_py_int("4__2"), None);
    assert_eq!(parse_py_int("1.5"), None);
    // Full-width digits and non-breaking spaces: Python int() reads them.
    assert_eq!(
        parse_value(PropertyType::Int, &json!("\u{ff14}\u{ff12}")),
        Ok(Value::Int(42))
    );
    assert_eq!(
        parse_value(PropertyType::Int, &json!("\u{a0}7\u{a0}")),
        Ok(Value::Int(7))
    );
    assert_eq!(
        parse_value(PropertyType::Int, &json!(4.9)),
        Ok(Value::Int(4))
    );
    assert_eq!(
        parse_value(PropertyType::Int, &json!(-4.9)),
        Ok(Value::Int(-4))
    );
    assert_eq!(
        parse_value(PropertyType::Float, &json!("1e+16")),
        Ok(Value::Float(1e16))
    );
    assert_eq!(
        parse_value(PropertyType::Float, &json!("inf")),
        Ok(Value::Float(f64::INFINITY))
    );
    assert_eq!(
        parse_value(PropertyType::Bool, &json!("TRUE")),
        Ok(Value::Bool(true))
    );
    assert_eq!(
        parse_value(PropertyType::Bool, &json!(true)),
        Ok(Value::Bool(true))
    );
    assert!(parse_value(PropertyType::Bool, &json!("1")).is_err());
    assert!(parse_value(PropertyType::Bool, &json!(1)).is_err());
    assert_eq!(
        parse_value(PropertyType::String, &Json::Null),
        Ok(Value::Text(String::new()))
    );
    assert_eq!(
        parse_value(PropertyType::HatDirection, &json!("North-East")),
        Ok(Value::Hat(HatDirection::NorthEast))
    );
    assert!(parse_value(PropertyType::HatDirection, &json!("up")).is_err());
    assert_eq!(
        parse_value(PropertyType::List, &json!([1, "a"])),
        Ok(Value::Json(json!([1, "a"])))
    );
}

#[test]
fn file_text_escapes_like_python() {
    let mut out = String::new();
    pyjson::write_string(
        "Gr\u{f6}\u{df}e \u{65e5} \"q\" \\ \n \u{1}\u{1f600}\u{7f}",
        &mut out,
    );
    assert_eq!(
        out,
        "\"Gr\\u00f6\\u00dfe \\u65e5 \\\"q\\\" \\\\ \\n \\u0001\\ud83d\\ude00\\u007f\""
    );
}

/// The golden sample written by the Python program (test/golden_files/stores/samples).
fn sample() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/stores/samples/configuration.json"
    );
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n")
}

#[test]
fn golden_sample_is_read_and_written_back_byte_for_byte() {
    let text = sample();
    assert!(text.contains("\"hat_direction\""), "sample not found");
    let dir = Dir::new();
    write(&dir, &text);
    let cfg = open(&dir);
    assert_eq!(cfg.count(), 11);
    let get = |g: &str, n: &str| cfg.value("global", g, n).ok();
    assert_eq!(get("general", "count"), Some(Value::Int(42)));
    assert_eq!(get("general", "ratio"), Some(Value::Float(0.00001)));
    assert_eq!(get("general", "big"), Some(Value::Float(1e16)));
    assert_eq!(get("general", "whole"), Some(Value::Float(1.0)));
    assert_eq!(
        get("general", "hat"),
        Some(Value::Hat(HatDirection::NorthEast))
    );
    assert_eq!(get("general", "on"), Some(Value::Bool(true)));
    assert_eq!(get("general", "off"), Some(Value::Bool(false)));
    assert_eq!(get("general", "pick"), Some(Value::Text("b".into())));
    assert_eq!(
        get("general", "title"),
        Some(Value::Text("Gr\u{f6}\u{df}e \u{65e5}\u{672c} \"q\"".into()))
    );
    assert_eq!(
        get("paths", "folder"),
        Some(Value::Path("C:\\Users\\Test\\Gremlin Platforms".into()))
    );
    assert_eq!(cfg.expose("global", "general", "off").ok(), Some(true));
    assert_eq!(
        cfg.value("display", "window", "placement").ok(),
        Some(Value::Text(
            "{\"screen\": \"DISPLAY1\", \"x\": 10, \"y\": 20}".into()
        ))
    );
    assert!(cfg.save_now().is_ok());
    let saved = std::fs::read_to_string(dir.file()).unwrap_or_default();
    assert_eq!(saved.trim_end(), text.trim_end());
}

// ---- Gap fixes (RUST-CFG-PATH, RUST-CFG-NAN): Python's values from `str(Path(text))` and
// `json.loads` / `json.dumps`.

#[test]
fn path_values_are_normalised_as_python_does() {
    let cases: [(&str, &str); 28] = [
        ("", "."),
        (".", "."),
        ("a/b", "a\\b"),
        ("a//b/./c/", "a\\b\\c"),
        ("C:", "C:"),
        ("C:\\", "C:\\"),
        ("C:/x//y/", "C:\\x\\y"),
        ("C:rel/x", "C:rel\\x"),
        ("\\rooted\\x/", "\\rooted\\x"),
        ("\\\\srv\\share", "\\\\srv\\share\\"),
        ("\\\\srv\\share\\", "\\\\srv\\share\\"),
        ("\\\\srv\\share\\d\\..\\e", "\\\\srv\\share\\d\\..\\e"),
        ("\\\\srv", "\\\\srv"),
        ("//?/UNC/srv/share", "\\\\?\\UNC\\srv\\share\\"),
        ("\\\\?\\C:\\x", "\\\\?\\C:\\x"),
        ("\\\\.\\dev", "\\\\.\\dev"),
        ("./a/../b", "a\\..\\b"),
        (
            "c:/Users/Ünï/ファイル.json",
            "c:\\Users\\Ünï\\ファイル.json",
        ),
        ("  spaced  ", "  spaced  "),
        ("a\\\\b", "a\\b"),
        // UNC shares with a colon, recorded from Python's `str(Path(text))` (J2W1B-UNC-COLON).
        ("//localhost/C:/a.py", "\\\\localhost\\C:\\a.py"),
        ("//localhost/C:", "\\\\localhost\\C:\\"),
        ("//localhost/C:/", "\\\\localhost\\C:\\"),
        ("//srv/sh:are/x/y", "\\\\srv\\sh:are\\x\\y"),
        ("//srv/C:x", "\\\\srv\\C:x\\"),
        ("//?/C:/a", "\\\\?\\C:\\a"),
        ("//srv/share/C:/a", "\\\\srv\\share\\C:\\a"),
        ("//localhost/c:/a/../b.py", "\\\\localhost\\c:\\a\\..\\b.py"),
    ];
    for (text, want) in cases {
        assert_eq!(normalise_path(text), want, "{text:?}");
    }
    let dir = Dir::new();
    let doc = json!({"g": {"o": {"p": {
        "data_type": "path", "value": "C:/a//b/", "properties": {"is_folder": true},
        "expose": false}}}});
    std::fs::write(dir.file(), doc.to_string()).unwrap();
    let cfg = Config::open(dir.file(), Arc::new(SystemClock));
    assert_eq!(
        cfg.value("g", "o", "p").ok(),
        Some(Value::Path(r"C:\a\b".into()))
    );
}

#[test]
fn python_constants_in_a_setting_do_not_damage_the_file() {
    let dir = Dir::new();
    // Python wrote: json.dumps({... "min": -inf, "max": nan, "list": [inf]})
    let text = r#"{"g": {"o": {
        "f": {"data_type": "float", "value": "1.5", "expose": false,
              "properties": {"min": -Infinity, "max": NaN}},
        "l": {"data_type": "list", "value": [Infinity, 1, "NaN", 1e999], "expose": false,
              "properties": {}}}}}"#;
    std::fs::write(dir.file(), text).unwrap();
    let cfg = Config::open(dir.file(), Arc::new(SystemClock));
    assert!(dir.bad_copies().is_empty());
    assert_eq!(cfg.value("g", "o", "f").ok(), Some(Value::Float(1.5)));
    let props = cfg.properties("g", "o", "f").unwrap();
    assert_eq!(json_float(&props["min"]), Some(f64::NEG_INFINITY));
    assert!(json_float(&props["max"]).is_some_and(f64::is_nan));
    // A real string "NaN" stays a string; the too-big number is infinity.
    let Ok(Value::Json(Json::Array(list))) = cfg.value("g", "o", "l") else {
        panic!("list");
    };
    assert_eq!(json_float(&list[0]), Some(f64::INFINITY));
    assert_eq!(list[2], json!("NaN"));
    assert_eq!(json_float(&list[3]), Some(f64::INFINITY));
    // Saved again as Python writes them.
    cfg.set("g", "o", "f", Value::Float(2.0)).unwrap();
    cfg.save_if_dirty().unwrap();
    let written = std::fs::read_to_string(dir.file()).unwrap();
    assert!(written.contains("\"min\": -Infinity"), "{written}");
    assert!(written.contains("\"max\": NaN"), "{written}");
    assert!(written.contains("Infinity,\n"), "{written}");
    assert!(written.contains("\"NaN\""), "{written}");
    assert!(!written.contains("py-float"), "{written}");
}

#[test]
fn a_damaged_file_still_counts_as_damaged() {
    let dir = Dir::new();
    std::fs::write(dir.file(), r#"{"a": NaNa}"#).unwrap();
    let _cfg = Config::open(dir.file(), Arc::new(SystemClock));
    assert_eq!(dir.bad_copies().len(), 1);
}

// --- the hooks: History, trace, deferred save (Python `use()`, `save`, `_record_history`) ---

use crate::clock::VirtualClock;
use crate::history::{Entry as HistoryEntry, FolderFiles, HistoryHost, KeptFiles};
use std::io;
use std::time::UNIX_EPOCH;

/// A History host that does nothing but name settings.
struct Host;

impl HistoryHost for Host {
    fn local_offset(&self, _at: f64) -> i64 {
        0
    }
    fn module_text(&self, _doc: &HistoryEntry, _shown: Option<&[String]>) -> String {
        String::new()
    }
    fn entry_title(&self, name: &str, _key: &str) -> String {
        name.to_owned()
    }
    fn shown_choice(&self, _s: &str, _g: &str, _n: &str, value: &Json) -> String {
        value.to_string()
    }
    fn settings_history_title(&self, keys: &[String]) -> String {
        keys.join(", ")
    }
    fn library_text(&self, _side: Option<&HistoryEntry>) -> String {
        String::new()
    }
    fn restore_library(&self, _e: &HistoryEntry, _s: Option<&HistoryEntry>) -> (bool, String) {
        (true, String::new())
    }
    fn restore_input(&self, _e: &HistoryEntry, _s: Option<&HistoryEntry>) -> (bool, String) {
        (true, String::new())
    }
    fn restore_module(
        &self,
        _e: &HistoryEntry,
        _s: &HistoryEntry,
        _k: &dyn KeptFiles,
    ) -> (bool, String) {
        (true, String::new())
    }
    fn settings_values(
        &self,
        _side: Option<&HistoryEntry>,
    ) -> std::result::Result<Vec<(String, String, String, Json)>, String> {
        Ok(Vec::new())
    }
    fn set_setting(&self, _s: &str, _g: &str, _n: &str, _v: &Json) {}
    fn file_exists(&self, _path: &Path) -> bool {
        false
    }
    fn inside_profiles_dir(&self, _folder: &Path) -> bool {
        false
    }
    fn write_profile_copy(&self, _path: &Path, _text: &str) -> io::Result<()> {
        Ok(())
    }
}

fn history_in(dir: &Dir, clock: Arc<dyn Clock>) -> Arc<History> {
    Arc::new(History::new(
        Box::new(FolderFiles::new(dir.0.join("history"))),
        Arc::new(Host),
        clock,
    ))
}

fn bool_option(cfg: &Config, group: &str, name: &str, initial: bool, expose: bool) {
    cfg.register(
        "global",
        group,
        name,
        PropertyType::Bool,
        Value::Bool(initial),
        "",
        Map::new(),
        expose,
    )
    .unwrap();
}

/// test_batch2_B1.py `test_a_change_before_a_new_settings_first_save_is_a_history_entry`.
#[test]
fn a_change_before_a_new_settings_first_save_is_a_history_entry() {
    let dir = Dir::new();
    let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
    let cfg = Config::open(dir.file(), clock.clone());
    let history = history_in(&dir, clock);
    cfg.use_hooks(None, None, Some(Arc::clone(&history)));
    bool_option(&cfg, "general", "dark-mode", true, true);
    bool_option(&cfg, "general", "other", false, true);
    // Within the same second.
    cfg.set("global", "general", "dark-mode", Value::Bool(false))
        .unwrap();
    cfg.save_now().unwrap(); // one write
    let entries = history.entries(Some("settings"));
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    assert_eq!(e["area"], "settings");
    assert_eq!(e["title"], "Changed dark-mode");
    // The changed setting only: a first appearance isn't a change (08 S16).
    assert_eq!(e["subject"], json!({"keys": ["global/general/dark-mode"]}));
    assert_eq!(e["before"], json!({"global/general/dark-mode": "True"})); // stored as text
    assert_eq!(e["after"], json!({"global/general/dark-mode": "False"}));
    // Nothing changed since: a second save records nothing.
    cfg.save_now().unwrap();
    assert_eq!(history.entries(Some("settings")).len(), 1);
}

/// 08 S16, 01 S35: a first-time default the program fills in itself (`set_initial`) is not
/// a History entry; the user's own change after it is. Fails on the old code, where the
/// fill went through `set` and the next save recorded "Changed ..." (before the default).
#[test]
fn a_program_filled_first_time_default_is_not_a_history_entry() {
    let dir = Dir::new();
    let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
    let cfg = Config::open(dir.file(), clock.clone());
    let history = history_in(&dir, clock);
    cfg.use_hooks(None, None, Some(Arc::clone(&history)));
    bool_option(&cfg, "general", "dark-mode", true, true);
    cfg.set_initial("global", "general", "dark-mode", Value::Bool(false))
        .unwrap();
    cfg.save_now().unwrap();
    assert!(history.entries(Some("settings")).is_empty());
    cfg.set("global", "general", "dark-mode", Value::Bool(true))
        .unwrap();
    cfg.save_now().unwrap();
    assert_eq!(history.entries(Some("settings")).len(), 1);
}

/// History is for configuration (config.py `_view_entry`): not window places, diagnostics,
/// Screen Saver Mode, the keep-on trace, an unexposed setting or an internal one.
#[test]
fn history_leaves_out_what_the_program_remembers_for_itself() {
    let dir = Dir::new();
    let clock = Arc::new(VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000)));
    let cfg = Config::open(dir.file(), clock.clone());
    let history = history_in(&dir, clock);
    cfg.use_hooks(None, None, Some(Arc::clone(&history)));
    let int = |section: &str, group: &str, name: &str, expose: bool| {
        cfg.register(
            section,
            group,
            name,
            PropertyType::Int,
            Value::Int(1),
            "",
            int_range(),
            expose,
        )
        .unwrap();
    };
    int("global", "general", "log-level", true);
    int("global", "screen-saver-mode", "idle", true);
    int("global", "trace", "keep-on", true);
    int("global", "internal", "x", true);
    int("global", "general", "hidden", false);
    int("display", "hidhide", "window-width", false); // a place, even though HidHide
    int("display", "hidhide", "blocked", false); // HidHide settings need no expose
    int("global", "general", "shown", true);
    for (g, n) in [
        ("general", "log-level"),
        ("screen-saver-mode", "idle"),
        ("trace", "keep-on"),
        ("internal", "x"),
        ("general", "hidden"),
        ("general", "shown"),
    ] {
        cfg.set("global", g, n, Value::Int(2)).unwrap();
    }
    cfg.set("display", "hidhide", "window-width", Value::Int(2))
        .unwrap();
    cfg.set("display", "hidhide", "blocked", Value::Int(2))
        .unwrap();
    cfg.save_now().unwrap();
    let entries = history.entries(Some("settings"));
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0]["subject"],
        json!({"keys": ["display/hidhide/blocked", "global/general/shown"]})
    );
}

/// config.py `settings_history_title`: the names Options shows, a repeated name once.
#[test]
fn history_titles_use_the_names_options_shows() {
    let keys: Vec<String> = ["a/b/ui-scale", "a/c/tempo", "a/d/tempo"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    assert_eq!(
        settings_history_title(None, &keys),
        "Changed ui-scale, tempo"
    );
    let title: TitleFn = Arc::new(|name, key| match name {
        "ui-scale" => "UI scale".to_owned(),
        "tempo" => format!("Tempo {}", key.split('/').nth(1).unwrap_or("")),
        other => other.to_owned(),
    });
    assert_eq!(
        settings_history_title(Some(&title), &keys),
        "Changed UI scale, Tempo c, Tempo d"
    );
}

/// config.py `save()` through `deferred_write`: one write about a second after the last
/// change; a later change moves it later; flush writes at once.
#[test]
fn the_deferred_save_waits_a_second_after_the_last_change() {
    let dir = Dir::new();
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
    let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
    cfg.defer_saves(Some(SAVE_DELAY));
    let ms = Duration::from_millis;
    cfg.register(
        "global",
        "g",
        "n",
        PropertyType::Int,
        Value::Int(1),
        "",
        int_range(),
        false,
    )
    .unwrap();
    assert!(cfg.save_pending());
    clock.step(ms(900));
    assert!(!dir.file().exists());
    cfg.set("global", "g", "n", Value::Int(2)).unwrap(); // moves the write later
    clock.step(ms(900));
    assert!(!dir.file().exists(), "moved later");
    assert_eq!(clock.timers(), 1);
    clock.step(ms(100));
    assert!(dir.file().is_file());
    assert!(!cfg.is_dirty() && !cfg.save_pending());
    // An unchanged value schedules nothing.
    cfg.set("global", "g", "n", Value::Int(2)).unwrap();
    assert!(!cfg.save_pending());
    // flush (quit, or before a re-read) writes the waiting save at once.
    cfg.set("global", "g", "n", Value::Int(3)).unwrap();
    assert!(cfg.save_pending());
    cfg.flush();
    assert!(!cfg.save_pending() && !cfg.is_dirty());
    assert_eq!(clock.timers(), 0);
    assert!(std::fs::read_to_string(dir.file())
        .unwrap()
        .contains("\"3\""));
    // Removed settings are saved the same way.
    cfg.set("global", "g", "n", Value::Int(4)).unwrap();
    cfg.flush();
    let again = Config::open(dir.file(), Arc::new(clock));
    assert_eq!(again.value("global", "g", "n").ok(), Some(Value::Int(4)));
}

/// Python `load` flushes the waiting save first, so the file read is current.
#[test]
fn a_reload_writes_the_waiting_save_first() {
    let dir = Dir::new();
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
    let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
    cfg.defer_saves(Some(SAVE_DELAY));
    cfg.register(
        "global",
        "g",
        "n",
        PropertyType::Int,
        Value::Int(7),
        "",
        int_range(),
        false,
    )
    .unwrap();
    clock.step(Duration::from_millis(1500)); // past the one-second skip
    cfg.register(
        "global",
        "g",
        "m",
        PropertyType::Int,
        Value::Int(8),
        "",
        int_range(),
        false,
    )
    .unwrap();
    // The step above wrote `n`; `m` waits. A load now keeps it.
    assert!(cfg.save_pending());
    cfg.load();
    assert_eq!(cfg.value("global", "g", "m").ok(), Some(Value::Int(8)));
}

type Calls = Arc<Mutex<Vec<[String; 5]>>>;

fn recorder() -> (TraceFn, Calls) {
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&calls);
    let hook: TraceFn = Arc::new(move |a, b, c, d, e| {
        lock(&seen).push([a, b, c, d, e].map(str::to_owned));
    });
    (hook, calls)
}

/// config.py `_trace("READ"/"SAVE", "Program Settings", ...)`.
#[test]
fn load_and_save_are_traced() {
    let dir = Dir::new();
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
    let cfg = Config::open(dir.file(), Arc::new(clock.clone()));
    let (hook, calls) = recorder();
    cfg.use_hooks(Some(hook), None, None);
    let path = dir.file().display().to_string();
    let row =
        |a: &str, c: &str, r: &str| [a, "Program Settings", c, path.as_str(), r].map(str::to_owned);
    cfg.save_now().unwrap();
    assert_eq!(lock(&calls).last(), Some(&row("SAVE", "save", "ok")));
    // A second later: the file is read again.
    clock.step(Duration::from_millis(1100));
    cfg.load();
    assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "ok")));
    // A file that can't be read is kept aside.
    std::fs::write(dir.file(), "{not json").unwrap();
    clock.step(Duration::from_millis(1100));
    cfg.load();
    assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "damaged")));
    clock.step(Duration::from_millis(1100));
    cfg.load();
    assert_eq!(lock(&calls).last(), Some(&row("READ", "load", "missing")));
    // A write that fails.
    let blocked = dir.0.join("blocker");
    std::fs::write(&blocked, "x").unwrap();
    let bad = Config::open(blocked.join("configuration.json"), Arc::new(SystemClock));
    let (hook, calls) = recorder();
    bad.use_hooks(Some(hook), None, None);
    assert!(bad.save_now().is_err());
    assert_eq!(lock(&calls)[0][0], "SAVE");
    assert_eq!(lock(&calls)[0][4], "failed");
}

fn auto_loading(cfg: &Config, rows: Json) {
    cfg.register(
        "profile",
        "automation",
        "entries-auto-loading",
        PropertyType::List,
        Value::Json(json!([])),
        "",
        Map::new(),
        false,
    )
    .unwrap();
    cfg.set(
        "profile",
        "automation",
        "entries-auto-loading",
        Value::Json(rows),
    )
    .unwrap();
}

/// test_autoload_and_mode_prompts.py `test_typed_path_matches_whatever_the_slashes_and_case`.
#[test]
fn a_typed_path_matches_whatever_the_slashes_and_case() {
    let dir = Dir::new();
    let cfg = open(&dir);
    auto_loading(&cfg, json!([["game.xml", "C:\\Games\\Sim\\SIM.exe", true]]));
    assert_eq!(
        get_profile_with_regex(&cfg, "C:/Games/Sim/sim.exe").unwrap(),
        Some("game.xml".to_owned())
    );
    assert_eq!(
        get_profile(&cfg, "c:/games/./sim/../sim/sim.EXE").unwrap(),
        Some("game.xml".to_owned())
    );
    assert_eq!(get_profile(&cfg, "C:/Games/Other.exe").unwrap(), None);
    // An unticked row is never used.
    auto_loading(
        &cfg,
        json!([["game.xml", "C:\\Games\\Sim\\SIM.exe", false]]),
    );
    assert_eq!(get_profile(&cfg, "C:/Games/Sim/sim.exe").unwrap(), None);
}

/// test_autoload_and_mode_prompts.py `test_every_ticked_pattern_is_tried`.
#[test]
fn every_ticked_pattern_is_tried() {
    let dir = Dir::new();
    let cfg = open(&dir);
    auto_loading(
        &cfg,
        json!([
            ["a.xml", "alpha\\.exe$", true],
            ["b.xml", "bravo\\.exe$", true]
        ]),
    );
    assert_eq!(
        get_profile_with_regex(&cfg, "C:/x/bravo.exe").unwrap(),
        Some("b.xml".to_owned())
    );
    // Ignoring case; the exact path wins over a pattern.
    assert_eq!(
        get_profile_with_regex(&cfg, "C:/x/ALPHA.EXE").unwrap(),
        Some("a.xml".to_owned())
    );
    auto_loading(
        &cfg,
        json!([
            ["re.xml", "sim", true],
            ["exact.xml", "C:\\x\\sim.exe", true]
        ]),
    );
    assert_eq!(
        get_profile_with_regex(&cfg, "C:/x/sim.exe").unwrap(),
        Some("exact.xml".to_owned())
    );
}

/// test_autoload_and_mode_prompts.py `test_blank_and_broken_patterns_match_nothing`.
#[test]
fn blank_and_broken_patterns_match_nothing() {
    let dir = Dir::new();
    let cfg = open(&dir);
    auto_loading(
        &cfg,
        json!([
            ["blank.xml", "  ", true],
            ["broken.xml", "(unclosed", true],
            ["off.xml", "any", false]
        ]),
    );
    assert_eq!(
        get_profile_with_regex(&cfg, "C:/x/anything.exe").unwrap(),
        None
    );
    // Not registered: Python's `value` raises, so does this.
    let bare = Config::open(dir.0.join("none.json"), Arc::new(SystemClock));
    assert!(get_profile(&bare, "x").is_err());
    // Same program: blank never matches, normpath and case are ignored.
    assert!(!same_program("  ", "  "));
    assert!(same_program("C:\\A\\..\\B\\x.EXE ", "c:/b/x.exe"));
    assert!(!same_program("a.exe", "b.exe"));
}

/// Python's texts for a setting that does not exist (`Configuration.set` quotes the key
/// tuple, `_retrieve_value` does not), the key printed as `str(tuple)` does; and Python's
/// `isinstance(True, int)`: a bool is accepted for an Int setting, kept as a bool and saved
/// as `"True"` (all checked against the program's own Python, 2026-12-11).
#[test]
fn missing_key_text_and_bool_in_an_int_setting_are_pythons() {
    let dir = Dir::new();
    let cfg = open(&dir);
    reg_int(&cfg, "int", 1);
    let text = |r: Result<()>| r.err().map(|e| e.to_string());
    assert_eq!(
        text(cfg.set("no", "such", "key", Value::Int(1))).as_deref(),
        Some("No parameter with key '('no', 'such', 'key')' exists.")
    );
    assert_eq!(
        text(cfg.set("it's", "g", "n", Value::Int(1))).as_deref(),
        Some(r#"No parameter with key '("it's", 'g', 'n')' exists."#)
    );
    assert_eq!(
        cfg.value("no", "such", "key")
            .err()
            .map(|e| e.to_string())
            .as_deref(),
        Some("No parameter with key ('no', 'such', 'key') exists.")
    );
    assert!(cfg
        .set("global", "general", "int", Value::Bool(true))
        .is_ok());
    assert_eq!(
        cfg.value("global", "general", "int").ok(),
        Some(Value::Bool(true))
    );
    assert!(cfg.save_now().is_ok());
    let saved: Json = serde_json::from_str(&std::fs::read_to_string(dir.file()).unwrap()).unwrap();
    assert_eq!(saved["global"]["general"]["int"]["value"], json!("True"));
}

/// Python's `Configuration.set` refusal texts (typo "expted" included), one per refused
/// (setting type, value kind): generated with the program's own Python
/// (`Configuration.register` then `set`, `GremlinError.value`), 87 cases.
#[test]
fn wrong_type_text_is_pythons() {
    const GOLDEN: [(&str, &str, &str); 87] = [
        (
            "Bool",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'int'>'"#,
        ),
        (
            "Bool",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'float'>'"#,
        ),
        (
            "Bool",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'str'>'"#,
        ),
        (
            "Bool",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'list'>'"#,
        ),
        (
            "Bool",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'dict'>'"#,
        ),
        (
            "Bool",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'NoneType'>'"#,
        ),
        (
            "Bool",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'int'>'"#,
        ),
        (
            "Bool",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'float'>'"#,
        ),
        (
            "Bool",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Bool",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Bool' got '<enum 'HatDirection'>'"#,
        ),
        (
            "Int",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'float'>'"#,
        ),
        (
            "Int",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'str'>'"#,
        ),
        (
            "Int",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'list'>'"#,
        ),
        (
            "Int",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'dict'>'"#,
        ),
        (
            "Int",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'NoneType'>'"#,
        ),
        (
            "Int",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'float'>'"#,
        ),
        (
            "Int",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Int",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Int' got '<enum 'HatDirection'>'"#,
        ),
        (
            "Float",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'int'>'"#,
        ),
        (
            "Float",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'bool'>'"#,
        ),
        (
            "Float",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'str'>'"#,
        ),
        (
            "Float",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'list'>'"#,
        ),
        (
            "Float",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'dict'>'"#,
        ),
        (
            "Float",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'NoneType'>'"#,
        ),
        (
            "Float",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'int'>'"#,
        ),
        (
            "Float",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Float",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Float' got '<enum 'HatDirection'>'"#,
        ),
        (
            "List",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'int'>'"#,
        ),
        (
            "List",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'float'>'"#,
        ),
        (
            "List",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'bool'>'"#,
        ),
        (
            "List",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'str'>'"#,
        ),
        (
            "List",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'dict'>'"#,
        ),
        (
            "List",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'NoneType'>'"#,
        ),
        (
            "List",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'int'>'"#,
        ),
        (
            "List",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'float'>'"#,
        ),
        (
            "List",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "List",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.List' got '<enum 'HatDirection'>'"#,
        ),
        (
            "String",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'int'>'"#,
        ),
        (
            "String",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'float'>'"#,
        ),
        (
            "String",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'bool'>'"#,
        ),
        (
            "String",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'list'>'"#,
        ),
        (
            "String",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'dict'>'"#,
        ),
        (
            "String",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'NoneType'>'"#,
        ),
        (
            "String",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'int'>'"#,
        ),
        (
            "String",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'float'>'"#,
        ),
        (
            "String",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "String",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.String' got '<enum 'HatDirection'>'"#,
        ),
        (
            "Selection",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'int'>'"#,
        ),
        (
            "Selection",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'float'>'"#,
        ),
        (
            "Selection",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'bool'>'"#,
        ),
        (
            "Selection",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'list'>'"#,
        ),
        (
            "Selection",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'dict'>'"#,
        ),
        (
            "Selection",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'NoneType'>'"#,
        ),
        (
            "Selection",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'int'>'"#,
        ),
        (
            "Selection",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'float'>'"#,
        ),
        (
            "Selection",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Selection",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Selection' got '<enum 'HatDirection'>'"#,
        ),
        (
            "HatDirection",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'int'>'"#,
        ),
        (
            "HatDirection",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'float'>'"#,
        ),
        (
            "HatDirection",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'bool'>'"#,
        ),
        (
            "HatDirection",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'str'>'"#,
        ),
        (
            "HatDirection",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'list'>'"#,
        ),
        (
            "HatDirection",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'dict'>'"#,
        ),
        (
            "HatDirection",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'NoneType'>'"#,
        ),
        (
            "HatDirection",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'int'>'"#,
        ),
        (
            "HatDirection",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'float'>'"#,
        ),
        (
            "HatDirection",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.HatDirection' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Path",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'int'>'"#,
        ),
        (
            "Path",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'float'>'"#,
        ),
        (
            "Path",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'bool'>'"#,
        ),
        (
            "Path",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'str'>'"#,
        ),
        (
            "Path",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'list'>'"#,
        ),
        (
            "Path",
            "dict",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'dict'>'"#,
        ),
        (
            "Path",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'NoneType'>'"#,
        ),
        (
            "Path",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'int'>'"#,
        ),
        (
            "Path",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<class 'float'>'"#,
        ),
        (
            "Path",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Path' got '<enum 'HatDirection'>'"#,
        ),
        (
            "Dict",
            "int",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'int'>'"#,
        ),
        (
            "Dict",
            "float",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'float'>'"#,
        ),
        (
            "Dict",
            "bool",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'bool'>'"#,
        ),
        (
            "Dict",
            "str",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'str'>'"#,
        ),
        (
            "Dict",
            "list",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'list'>'"#,
        ),
        (
            "Dict",
            "none",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'NoneType'>'"#,
        ),
        (
            "Dict",
            "bigint",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'int'>'"#,
        ),
        (
            "Dict",
            "nan",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'float'>'"#,
        ),
        (
            "Dict",
            "path",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<class 'pathlib._local.WindowsPath'>'"#,
        ),
        (
            "Dict",
            "hat",
            r#"Value has wrong data type, expted: 'PropertyType.Dict' got '<enum 'HatDirection'>'"#,
        ),
    ];
    let dir = Dir::new();
    let cfg = open(&dir);
    for (member, kind, text) in GOLDEN {
        let name = member.to_lowercase();
        let (data_type, initial, properties) = match member {
            "Bool" => (PropertyType::Bool, Value::Bool(false), Map::new()),
            "Int" => (PropertyType::Int, Value::Int(1), int_range()),
            "Float" => (
                PropertyType::Float,
                Value::Float(1.0),
                props(json!({"min": 0.0, "max": 9.0})),
            ),
            "List" => (PropertyType::List, Value::Json(json!([])), Map::new()),
            "String" => (PropertyType::String, Value::Text(String::new()), Map::new()),
            "Selection" => (
                PropertyType::Selection,
                Value::Text("a".to_owned()),
                props(json!({"valid_options": ["a"]})),
            ),
            "HatDirection" => (
                PropertyType::HatDirection,
                Value::Hat(HatDirection::North),
                Map::new(),
            ),
            "Path" => (
                PropertyType::Path,
                Value::path("."),
                props(json!({"is_folder": false})),
            ),
            _ => (PropertyType::Dict, Value::Json(json!({})), Map::new()),
        };
        if cfg
            .register("t", "g", &name, data_type, initial, "", properties, false)
            .is_err()
        {
            panic!("register {member}");
        }
        let value = match kind {
            "int" => Value::Int(5),
            "float" => Value::Float(1.5),
            "bool" => Value::Bool(true),
            "str" => Value::Text("s".to_owned()),
            "list" => Value::Json(json!([1])),
            "dict" => Value::Json(json!({"a": 1})),
            "none" => Value::Json(Json::Null),
            "path" => Value::path("x"),
            "bigint" => Value::Json(json!("\u{0}py-int:1000000000000000000000000000000")),
            "nan" => Value::Json(json!("\u{0}py-float:NaN")),
            _ => Value::Hat(HatDirection::North),
        };
        let got = cfg.set("t", "g", &name, value).err().map(|e| e.to_string());
        assert_eq!(got.as_deref(), Some(text), "{member} <- {kind}");
    }
}

// ---- the wire form, the change hook, the writer ----------------------------------------

#[test]
fn the_wire_form_round_trips_every_kind() {
    let values = [
        Value::Text("caf\u{e9}".to_owned()),
        Value::path("C:/a/../b"),
        Value::Int(-7),
        Value::Float(1e-5),
        Value::Float(f64::INFINITY),
        Value::Bool(true),
        Value::Hat(HatDirection::SouthWest),
        Value::Json(json!({"b": [1, 1.5, null], "a": "x"})),
    ];
    for value in values {
        let (kind, text) = value.wire();
        assert_eq!(Value::from_wire(kind, &text), Ok(value.clone()), "{kind}");
    }
    assert!(Value::from_wire("int", "x").is_err());
    assert!(Value::from_wire("bool", "true").is_err());
    assert!(Value::from_wire("other", "").is_err());
}

#[test]
fn the_change_hook_runs_where_python_saves() {
    let dir = Dir::new();
    let cfg = open(&dir);
    let saves = Arc::new(Mutex::new(0_u32));
    let seen = Arc::clone(&saves);
    cfg.use_on_change(Some(Arc::new(move || *lock(&seen) += 1)));
    cfg.register(
        "global",
        "general",
        "n",
        PropertyType::Int,
        Value::Int(1),
        "",
        int_range(),
        true,
    )
    .unwrap_or_default();
    assert_eq!(*lock(&saves), 1);
    // The same value again is no change; a different one is one.
    cfg.set("global", "general", "n", Value::Int(1))
        .unwrap_or_default();
    assert_eq!(*lock(&saves), 1);
    assert_eq!(
        cfg.set_changed("global", "general", "n", Value::Int(4))
            .ok(),
        Some(true)
    );
    assert_eq!(*lock(&saves), 2);
}

#[test]
fn a_writer_takes_the_place_of_the_safe_write_and_its_failure_is_told() {
    let dir = Dir::new();
    let cfg = open(&dir);
    let written = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&written);
    cfg.use_writer(Some(Arc::new(move |_path, text| {
        lock(&sink).push(text.to_owned());
        Err(std::io::Error::other("Permission denied"))
    })));
    reg_int(&cfg, "n", 1);
    let failed = cfg.save_now().err().map(|e| e.to_string());
    assert!(failed.is_some_and(|text| text.contains("Permission denied")));
    assert_eq!(lock(&written).len(), 1);
    assert!(cfg.is_dirty());
    assert_eq!(cfg.take_notices().len(), 1);
}

#[test]
fn load_now_reads_again_whatever_the_clock_says() {
    let dir = Dir::new();
    let cfg = open(&dir);
    reg_int(&cfg, "n", 1);
    cfg.save_now().unwrap_or_default();
    cfg.load();
    assert_eq!(cfg.count(), 1);
    write(&dir, "{}");
    cfg.load();
    assert_eq!(cfg.count(), 1, "skipped: read less than a second ago");
    cfg.load_now();
    assert_eq!(cfg.count(), 0);
}

#[test]
fn a_snapshot_puts_the_settings_back_as_they_were() {
    let dir = Dir::new();
    let cfg = open(&dir);
    reg_int(&cfg, "n", 1);
    let before = cfg.snapshot();
    cfg.set("global", "general", "n", Value::Int(9))
        .unwrap_or_default();
    reg_int(&cfg, "m", 2);
    cfg.restore(before);
    assert_eq!(cfg.count(), 1);
    assert_eq!(
        cfg.value("global", "general", "n").ok(),
        Some(Value::Int(1))
    );
}

#[test]
fn registering_tells_pythons_texts() {
    let dir = Dir::new();
    let cfg = open(&dir);
    let register = |data_type, value, properties| {
        cfg.register("s", "g", "n", data_type, value, "", properties, false)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    };
    assert_eq!(
        register(PropertyType::Uuid, Value::Text(String::new()), Map::new()),
        "Attempting to register an entry with unsupported data type: PropertyType.UUID in ('s', 'g', 'n')"
    );
    assert_eq!(
        register(PropertyType::Int, Value::Int(1), props(json!({"max": 3}))),
        "Missing property 'min' of type <class 'int'> in entry '('s', 'g', 'n')'"
    );
    assert_eq!(
        register(
            PropertyType::Float,
            Value::Float(1.0),
            props(json!({"min": 1, "max": 3.0}))
        ),
        "Incorrect type for property 'min', expected '<class 'float'>' but got '<class 'int'>' in entry ('s', 'g', 'n')"
    );
}

/// 11a: a new option records its default; an option already in the file keeps the file's
/// value and records the registered default; an entry never registered has none.
/// Fails on the old code: `Entry` had no default (`default_of` did not exist).
#[test]
fn entry_keeps_its_registered_default() {
    let dir = Dir::new();
    write(
        &dir,
        &json!({"global": {"general": {"a": entry("int", json!("7"))}}}).to_string(),
    );
    let cfg = open(&dir);
    cfg.load_now();
    let key = |n: &str| ("global".to_owned(), "general".to_owned(), n.to_owned());
    assert_eq!(cfg.default_of(&key("a")), None);
    reg_int(&cfg, "a", 3);
    reg_int(&cfg, "b", 5);
    assert_eq!(
        cfg.value("global", "general", "a").ok(),
        Some(Value::Int(7))
    );
    assert_eq!(cfg.default_of(&key("a")), Some(Value::Int(3)));
    assert_eq!(cfg.default_of(&key("b")), Some(Value::Int(5)));
    cfg.set("global", "general", "b", Value::Int(9))
        .unwrap_or_default();
    assert_eq!(cfg.default_of(&key("b")), Some(Value::Int(5)));
    assert_eq!(cfg.default_of(&key("zz")), None);
}
