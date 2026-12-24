// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/diagnostics_expected.json` (made by today's Python,
//! `make_diagnostics_expected.py`): the names and scrubbing, the stamps, the versions and
//! devices entries, `collect` over a fake program, and the zip, `save` and `failure_text` over
//! a folder of fixed files in this test's own temp folder. The folder is named `Zed`, the user
//! name the zips scrub.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/diagnostics_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

/// A fixed zone: UTC+5 with no daylight saving (the golden was made with `TZ=XYZ-5`).
fn plus_five(_unix: i64) -> Option<i32> {
    Some(5 * 3600)
}

#[test]
fn user_names_match_python() {
    let g = golden();
    for case in g["user_names"].as_array().expect("cases") {
        let got = user_names(&s(&case["username"]), &s(&case["userprofile"]));
        // Equal lengths come in no particular order in Python (a set).
        let mut want = strs(&case["names"]);
        let mut got_sorted = got.clone();
        want.sort();
        got_sorted.sort();
        assert_eq!(got_sorted, want, "{case}");
        let lengths: Vec<usize> = got.iter().map(|n| n.chars().count()).collect();
        assert!(lengths.windows(2).all(|w| w[0] >= w[1]), "{case}");
    }
}

#[test]
fn scrub_matches_python() {
    let g = golden();
    let cases = g["scrub"].as_array().expect("cases");
    assert_eq!(cases.len(), 11 * 14);
    for case in cases {
        let names = strs(&case["names"]);
        assert_eq!(
            scrub(&s(&case["text"]), &names),
            s(&case["result"]),
            "{case}"
        );
    }
}

#[test]
fn scrub_name_matches_python() {
    let g = golden();
    let cases = g["scrub_name"].as_array().expect("cases");
    assert_eq!(cases.len(), 6 * 15);
    for case in cases {
        let names = strs(&case["names"]);
        assert_eq!(
            scrub_name(&s(&case["name"]), &names),
            s(&case["result"]),
            "{case}"
        );
    }
}

#[test]
fn the_default_name_and_the_made_stamp_match_python() {
    let g = golden();
    for row in g["stamps"].as_array().expect("rows") {
        let epoch = row["epoch"].as_f64().expect("epoch");
        let secs = epoch.floor() as i64;
        let micro = ((epoch - epoch.floor()) * 1e6).round() as u32;
        let local = process_paths::unix_to_local(secs, micro, &plus_five).expect("local");
        assert_eq!(default_name(&local), s(&row["default_name"]), "{row}");
        assert_eq!(made_text(&local), s(&row["made"]), "{row}");
    }
}

#[test]
fn versions_match_python() {
    let g = golden();
    for case in g["versions"].as_array().expect("cases") {
        let opts = &case["opts"];
        let on = |key: &str| opts.get(key).and_then(Value::as_bool) != Some(false);
        let some = |on: bool, text: &str| on.then(|| text.to_owned());
        let facts = VersionFacts {
            version: opts
                .get("program_version")
                .map_or_else(|| "2.0.0-test".to_owned(), s),
            windows: "Windows-11-10.0.26200-SP0".to_owned(),
            python: "3.13.15".to_owned(),
            windows_build: some(on("winver"), "10.0.26200"),
            windows_edition: some(on("winver") && on("edition"), "Professional"),
            qt: some(on("qt"), "6.11.0"),
        };
        let got = versions(&facts);
        assert_eq!(got, case["result"], "{case}");
        assert_eq!(dumps_indent2(&got), s(&case["json"]), "{case}");
    }
}

#[test]
fn devices_match_python() {
    let g = golden();
    for case in g["devices"].as_array().expect("cases") {
        let devs: Result<Vec<DeviceRow>, DiagError> = if case["device_fail"].as_bool() == Some(true)
        {
            Err(DiagError::Failed("no devices".to_owned()))
        } else {
            Ok(case["device_rows"]
                .as_array()
                .expect("rows")
                .iter()
                .map(|r| DeviceRow {
                    name: s(&r[0]),
                    guid: s(&r[1]),
                    is_virtual: r[2].as_bool().expect("virtual"),
                    vendor_id: r[3].as_i64().expect("vid"),
                    product_id: r[4].as_i64().expect("pid"),
                    axes: r[5].as_i64().expect("axes"),
                    buttons: r[6].as_i64().expect("buttons"),
                    hats: r[7].as_i64().expect("hats"),
                })
                .collect())
        };
        let mods: Result<Vec<ModuleRow>, DiagError> = if case["module_fail"].as_bool() == Some(true)
        {
            Err(DiagError::Failed("no modules".to_owned()))
        } else {
            Ok(case["module_rows"]
                .as_array()
                .expect("rows")
                .iter()
                .map(|r| ModuleRow {
                    name: s(&r[0]),
                    bound_guid: s(&r[1]),
                    is_output: r[2].as_bool().expect("output"),
                    folder: s(&r[3]),
                    file_name: s(&r[4]),
                })
                .collect())
        };
        let connected = |guid: &str| -> Result<bool, DiagError> {
            if guid.contains("ee") {
                return Err(DiagError::Failed("x".to_owned()));
            }
            Ok(guid.trim_matches(|c| c == '{' || c == '}').to_lowercase() == "ab-12")
        };
        let got = devices(&devs, &mods, &connected);
        assert_eq!(got, case["result"], "{case}");
        assert_eq!(dumps_indent2(&got), s(&case["json"]), "{case}");
    }
}

// ------------------------------------------------------------------ collect

struct FakeSource<'a> {
    spec: &'a Value,
    profile_file: PathBuf,
    logged: RefCell<Vec<String>>,
}

impl FakeSource<'_> {
    /// Python's `pick(key, default)`: the spec's value, "fail" raising.
    fn pick(&self, key: &str, default: Value) -> Result<Value, DiagError> {
        match self.spec.get(key) {
            Some(Value::String(f)) if f == "fail" => Err(DiagError::Failed("cannot".to_owned())),
            Some(v) => Ok(v.clone()),
            None => Ok(default),
        }
    }
}

impl DiagSource for FakeSource<'_> {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(PathBuf::from(
            s(&self.pick("logs", r"C:\data\logs".into())?),
        ))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(PathBuf::from(s(&self.pick("settings", r"C:\data".into())?)).join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(PathBuf::from(s(
            &self.pick("tester", r"C:\data\tester".into())?
        )))
    }
    fn devices(&self) -> Value {
        serde_json::json!({"devices": [], "modules": []})
    }
    fn versions(&self) -> Value {
        serde_json::json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        match self.spec.get("profile") {
            Some(Value::Null) => None,
            Some(p) => {
                let fpath = s(&p["fpath"]);
                let fpath = if fpath.ends_with("Real.xml") {
                    self.profile_file.display().to_string()
                } else {
                    fpath
                };
                Some(ProfileFacts {
                    fpath,
                    xml: if p["xml_fails"].as_bool() == Some(true) {
                        Err(DiagError::Failed("bad".to_owned()))
                    } else {
                        Ok(s(&p["xml"]))
                    },
                })
            }
            None => Some(ProfileFacts {
                fpath: r"C:\p\My.xml".into(),
                xml: Ok("<profile/>".into()),
            }),
        }
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok(s(&self.pick("window", "windows: 2".into())?))
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(strs(&self.pick("recent", Value::Array(vec![]))?))
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok(s(&self.pick("snapshot", "state line".into())?))
    }
    fn log_exception(&self, text: &str) {
        self.logged.borrow_mut().push(text.to_owned());
    }
}

/// A new empty temp folder under this process's temp folder.
fn fresh_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_diag_test_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn collect_matches_python() {
    let g = golden();
    let root = fresh_dir("collect");
    std::fs::create_dir_all(root.join("p")).expect("dir");
    let profile_file = root.join("p").join("Real.xml");
    std::fs::write(&profile_file, b"\xef\xbb\xbf<profile>\xc3\xa4</profile>").expect("write");
    let now = process_paths::unix_to_local(1_700_000_000, 250_000, &plus_five).expect("now");
    let cases = g["collect"].as_array().expect("cases");
    assert_eq!(cases.len(), 10);
    for case in cases {
        let source = FakeSource {
            spec: &case["spec"],
            profile_file: profile_file.clone(),
            logged: RefCell::new(Vec::new()),
        };
        let include = case["include"].as_bool().expect("include");
        let mut ticked = default_ticked();
        if include {
            ticked.push("profile");
        }
        let plan = collect_parts(&ticked, &source, user_names("Zed", r"C:\Users\Zed"), &now)
            .unwrap_or_else(|e| panic!("collect {case}: {e}"));
        let want = &case["plan"];
        let path = |p: &Option<PathBuf>| p.as_ref().map(|p| shown(p));
        let want_path = |k: &str| want[k].as_str().map(str::to_owned);
        assert_eq!(path(&plan.logs), want_path("logs"), "{case}");
        assert_eq!(path(&plan.settings), want_path("settings"), "{case}");
        assert_eq!(path(&plan.tester), want_path("tester"), "{case}");
        assert_eq!(plan.devices, want["devices"], "{case}");
        assert_eq!(plan.versions, want["versions"], "{case}");
        assert_eq!(plan.profile_name, s(&want["profile_name"]), "{case}");
        assert_eq!(
            plan.profile_text.as_deref(),
            want["profile_text"].as_str(),
            "{case}"
        );
        assert_eq!(plan.names, strs(&want["names"]), "{case}");
        assert_eq!(plan.made, s(&want["made"]), "{case}");
        assert_eq!(plan.window_state, s(&want["window_state"]), "{case}");
        assert_eq!(plan.recent_events, s(&want["recent_events"]), "{case}");
        assert_eq!(plan.state, s(&want["state"]), "{case}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

// ------------------------------------------------------------------ the zip

struct Tree {
    root: PathBuf,
    base: PathBuf,
}

impl Tree {
    /// The folder the golden's `Zed` folder was, with its files, logs, tester, out and an
    /// `out/isdir` folder.
    fn make(tag: &str) -> Self {
        let g = golden();
        let root = fresh_dir(tag);
        let base = root.join("Zed");
        for dir in ["logs", "logs/subdir", "tester", "out", "out/isdir"] {
            std::fs::create_dir_all(base.join(dir)).expect("dir");
        }
        let zw = &g["write_zip"];
        for (rel, data) in zw["files"].as_object().expect("files") {
            std::fs::write(base.join(rel), b64(&s(data))).expect("file");
        }
        std::fs::write(
            base.join("logs/subdir/inner.log"),
            b"in a subfolder: not taken",
        )
        .expect("inner");
        std::fs::write(base.join("configuration.json"), b64(&s(&zw["settings"])))
            .expect("settings");
        Self { root, base }
    }

    /// The golden's `<ROOT>` marks, the way the generator made them: this folder's path,
    /// plain or scrubbed, in either slash form, written as `<ROOT>`.
    fn mark(&self, text: &str) -> String {
        let plain = self.base.display().to_string();
        let mut text = text.to_owned();
        for form in [plain.clone(), plain.replace('\\', "\\\\")] {
            text = text
                .replace(&scrub(&form, &["Zed".to_owned()]), "<ROOT>")
                .replace(&form, "<ROOT>");
        }
        text
    }

    /// A golden path with its `<ROOT>` mark made real.
    fn real(&self, text: &str) -> PathBuf {
        PathBuf::from(text.replace("<ROOT>", &self.base.display().to_string()))
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn b64(text: &str) -> Vec<u8> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for byte in text.bytes().filter(|b| *b != b'=') {
        let value = TABLE.iter().position(|t| *t == byte).expect("base64") as u32;
        acc = (acc << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn plan_from(tree: &Tree, default: &Value, kw: &Value) -> Plan {
    let field = |key: &str| kw.get(key).unwrap_or(&default[key]);
    let path = |key: &str| field(key).as_str().map(|t| tree.real(t));
    Plan {
        logs: path("logs"),
        settings: path("settings"),
        devices: field("devices").clone(),
        versions: field("versions").clone(),
        profile_name: s(field("profile_name")),
        profile_text: field("profile_text").as_str().map(str::to_owned),
        tester: path("tester"),
        names: strs(field("names")),
        made: s(field("made")),
        window_state: s(field("window_state")),
        recent_events: s(field("recent_events")),
        state: s(field("state")),
        ..Plan::default()
    }
}

fn zip_entries(path: &Path) -> Vec<(String, String, u16)> {
    let file = std::fs::File::open(path).expect("zip");
    let mut archive = zip::ZipArchive::new(file).expect("archive");
    let mut out = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("entry");
        let method = match entry.compression() {
            zip::CompressionMethod::Deflated => 8,
            zip::CompressionMethod::Stored => 0,
            _ => 99,
        };
        let name = entry.name().expect("name").into_owned();
        let mut text = String::new();
        entry.read_to_string(&mut text).expect("text");
        out.push((name, text, method));
    }
    out
}

fn stamp() -> LocalTime {
    process_paths::unix_to_local(1_700_000_000, 0, &plus_five).expect("stamp")
}

#[test]
fn the_zip_has_the_entries_python_writes() {
    let g = golden();
    let zw = &g["write_zip"];
    let max = zw["max_log_bytes"].as_u64().expect("max");
    let tree = Tree::make("zip");
    let cases = zw["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 7);
    for case in cases {
        let label = s(&case["label"]);
        let plan = plan_from(&tree, &zw["default_plan"], &case["kw"]);
        let dest = tree.base.join("out").join(format!("{label}.zip"));
        write_zip_limited(&plan, &dest, &stamp(), max).unwrap_or_else(|e| panic!("{label}: {e}"));
        let got: Vec<(String, String, u16)> = zip_entries(&dest)
            .into_iter()
            .map(|(n, t, m)| (tree.mark(&n), tree.mark(&t), m))
            .collect();
        let want: Vec<(String, String, u16)> = case["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .map(|e| {
                (
                    s(&e["name"]),
                    s(&e["text"]),
                    e["method"].as_u64().expect("m") as u16,
                )
            })
            .collect();
        assert_eq!(got.len(), want.len(), "{label}");
        for (g, w) in got.iter().zip(&want) {
            if w.0 == "README.txt" {
                // 01 S240: README.txt's contents list now gives sizes (and the doctor's
                // list leads it, 01 S236): the names and their order are the golden's.
                assert_eq!((&g.0, g.2), (&w.0, w.2), "{label}");
                let names = |t: &str, sized: bool| -> Vec<String> {
                    t.lines()
                        .skip_while(|l| *l != "Contents:")
                        .skip(1)
                        .take_while(|l| l.starts_with("  "))
                        .map(|l| match l.rsplit_once(" (").filter(|_| sized) {
                            Some((name, _)) => name.to_owned(),
                            None => l.to_owned(),
                        })
                        .collect()
                };
                assert_eq!(names(&g.1, true), names(&w.1, false), "{label}");
                continue;
            }
            assert_eq!(g, w, "{label}");
        }
        assert!(
            !dest.with_file_name(format!("{label}.zip.part")).exists(),
            "{label}"
        );
    }
}

#[test]
fn save_and_failure_text_match_python() {
    let g = golden();
    let zw = &g["write_zip"];
    let tree = Tree::make("save");
    let plan = plan_from(
        &tree,
        &zw["default_plan"],
        &Value::Object(Default::default()),
    );
    for case in g["save"].as_array().expect("cases") {
        let label = s(&case["label"]);
        let dest = tree.real(&s(&case["dest"]));
        let mut lines: Vec<String> = Vec::new();
        let context = CheckContext {
            names: &plan.names,
            computer: &plan.computer,
            allowed: &[],
        };
        let saved = save_checked_files(
            &plan,
            &PrivacyCache::new(),
            &context,
            &|_, _, _| {},
            &dest,
            &stamp(),
            &mut |l| lines.push(l.to_owned()),
        );
        let (ok, message) = (saved.ok, saved.message);
        assert_eq!(ok, case["ok"].as_bool().expect("ok"), "{label}");
        assert_eq!(tree.mark(&message), s(&case["message"]), "{label}");
        let want: Vec<String> = case["log"]
            .as_array()
            .expect("log")
            .iter()
            .map(|l| s(&l[1]))
            .collect();
        let got: Vec<String> = lines.iter().map(|l| tree.mark(l)).collect();
        assert_eq!(got, want, "{label}");
        assert!(
            !dest
                .with_file_name(format!("{}.part", file_name(&dest)))
                .exists(),
            "{label}"
        );
    }
    let fails = g["failure_text"].as_array().expect("cases");
    assert_eq!(fails.len(), 8);
    for case in fails {
        let dest = tree.real(&s(&case["dest"]));
        let failure = case["exc"].as_array().map(|exc| {
            let class = s(&exc[0]);
            let is_os = matches!(
                class.as_str(),
                "OSError" | "PermissionError" | "FileNotFoundError"
            );
            let strerror = s(&exc[2]);
            Failure {
                os_class: is_os.then_some(class),
                reason: if strerror.is_empty() || strerror == "None" {
                    s(&exc[3])
                } else {
                    strerror
                },
            }
        });
        assert_eq!(
            tree.mark(&failure_text(&dest, failure.as_ref())),
            s(&case["text"]),
            "{}",
            s(&case["label"])
        );
    }
}

#[test]
fn a_log_over_the_limit_keeps_its_tail_and_says_so() {
    let tree = Tree::make("limit");
    let path = tree.base.join("logs").join("Big.log");
    let text = read_text(&path, 2048).expect("read");
    assert!(
        text.starts_with("[only the last 2 KB of 5 KB]\n"),
        "{}",
        &text[..40]
    );
    let small = read_text(&tree.base.join("logs").join("a.log"), 2048).expect("small");
    assert_eq!(small, "first");
}

#[test]
fn the_default_limit_is_eight_megabytes() {
    assert_eq!(MAX_LOG_BYTES, 8 * 1024 * 1024);
    let names: HashSet<&str> = TESTER_FILES.iter().copied().collect();
    assert_eq!(names.len(), 4);
}

// ------------------------------------------------ R15: header fields, rows kept on failure

fn rows_golden() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../test/golden_files/diagnostics_rows_expected.json"
    ))
    .expect("diagnostics_rows_expected.json")
}

/// J1-G (d): the zip's header fields (creator version, flags, `external_attr`, no extra field,
/// no comment, one disk) are those `ZipFile.writestr` leaves in Python's `write_zip`.
#[test]
fn the_zip_header_fields_are_those_python_writes() {
    let want = rows_golden()["zip"].clone();
    let g = golden();
    let zw = &g["write_zip"];
    let tree = Tree::make("zip-headers");
    let plan = plan_from(&tree, &zw["default_plan"], &json!({}));
    let dest = tree.base.join("out").join("headers.zip");
    write_zip_limited(&plan, &dest, &stamp(), 2048).expect("zip");
    let data = std::fs::read(&dest).expect("bytes");
    let u16_at = |at: usize| u64::from(u16::from_le_bytes([data[at], data[at + 1]]));
    let u32_at = |at: usize| {
        u64::from(u32::from_le_bytes([
            data[at],
            data[at + 1],
            data[at + 2],
            data[at + 3],
        ]))
    };
    let (mut local, mut central) = (Vec::new(), Vec::new());
    let mut at = 0;
    while data[at..].starts_with(b"PK\x03\x04") {
        local.push(json!({"version": u16_at(at + 4), "flags": u16_at(at + 6),
            "method": u16_at(at + 8), "extra": u16_at(at + 28)}));
        at += 30 + (u16_at(at + 26) + u16_at(at + 28) + u32_at(at + 18)) as usize;
    }
    let cd = data
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .expect("central directory");
    at = cd;
    while data[at..].starts_with(b"PK\x01\x02") {
        central.push(json!({"made_by": u16_at(at + 4), "needed": u16_at(at + 6),
            "flags": u16_at(at + 8), "method": u16_at(at + 10), "extra": u16_at(at + 30),
            "comment": u16_at(at + 32), "disk": u16_at(at + 34), "internal": u16_at(at + 36),
            "external": u32_at(at + 38)}));
        at += 46 + (u16_at(at + 28) + u16_at(at + 30) + u16_at(at + 32)) as usize;
    }
    let eocd = json!({"disk": u16_at(at + 4), "cd_disk": u16_at(at + 6), "here": u16_at(at + 8),
        "total": u16_at(at + 10), "comment": u16_at(at + 20)});
    assert!(!local.is_empty());
    assert_eq!(local.len(), central.len());
    for entry in &local {
        assert_eq!(entry, &want["local"][0], "local header");
    }
    for entry in &central {
        assert_eq!(entry, &want["central"][0], "central directory entry");
    }
    assert_eq!(eocd["disk"], want["eocd"]["disk"]);
    assert_eq!(eocd["cd_disk"], want["eocd"]["cd_disk"]);
    assert_eq!(eocd["comment"], want["eocd"]["comment"]);
    assert_eq!(eocd["here"], eocd["total"]);
}

/// The rows a read made before it failed after `after` of them (None: it did not fail).
fn cut<T>(rows: Vec<T>, after: &Value, text: &str) -> ListRead<T> {
    let n = after.as_u64().map_or(rows.len(), |n| n as usize);
    ListRead {
        rows: rows.into_iter().take(n).collect(),
        error: after.as_u64().map(|_| DiagError::Failed(text.to_owned())),
    }
}

/// J1-G (e): rows made before a read failed stay in the list, with the error beside them.
#[test]
fn rows_made_before_a_failure_are_kept() {
    let g = rows_golden();
    let cases = g["partial"].as_array().expect("cases");
    assert_eq!(cases.len(), 4);
    for case in cases {
        let device_rows: Vec<DeviceRow> = case["device_rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| DeviceRow {
                name: s(&r[0]),
                guid: s(&r[1]),
                is_virtual: r[2].as_bool().expect("virtual"),
                vendor_id: r[3].as_i64().expect("vid"),
                product_id: r[4].as_i64().expect("pid"),
                axes: r[5].as_i64().expect("axes"),
                buttons: r[6].as_i64().expect("buttons"),
                hats: r[7].as_i64().expect("hats"),
            })
            .collect();
        let module_rows: Vec<ModuleRow> = case["module_rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| ModuleRow {
                name: s(&r[0]),
                bound_guid: s(&r[1]),
                is_output: r[2].as_bool().expect("output"),
                folder: s(&r[3]),
                file_name: s(&r[4]),
            })
            .collect();
        let devs = cut(device_rows, &case["device_after"], "stopped");
        let mods = cut(module_rows, &case["module_after"], "cut");
        let connected = |guid: &str| -> Result<bool, DiagError> {
            if guid.contains("ee") {
                return Err(DiagError::Failed("x".to_owned()));
            }
            Ok(guid.trim_matches(|c| c == '{' || c == '}').to_lowercase() == "ab-12")
        };
        let got = devices_read(&devs, &mods, &connected);
        assert_eq!(got, case["result"], "{case}");
        assert_eq!(dumps_indent2(&got), s(&case["json"]), "{case}");
    }
}

// ------------------------------------------------------------------ the parts (01 S132, S212)

/// A program with one of everything: the parts' data come from here.
struct PartsSource {
    dir: PathBuf,
}

impl DiagSource for PartsSource {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("tester"))
    }
    fn devices(&self) -> Value {
        serde_json::json!({"devices": [], "modules": []})
    }
    fn versions(&self) -> Value {
        serde_json::json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        Some(ProfileFacts {
            fpath: r"C:\p\My.xml".into(),
            xml: Ok("<profile/>".into()),
        })
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("windows: 2".into())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(vec![])
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".into())
    }
    fn log_exception(&self, _text: &str) {}
    fn module_files(&self) -> Vec<(String, String)> {
        vec![(
            "Stick".into(),
            r#"{"path": "C:\\Users\\Zed\\modules"}"#.into(),
        )]
    }
    fn device_exports(&self) -> Vec<Item> {
        vec![
            ("Stick".into(), Ok(b"GMAP".to_vec())),
            ("Zed pedals".into(), Ok(b"GMAP2".to_vec())),
            ("Broken".into(), Err("The module file is damaged.".into())),
        ]
    }
    fn history_files(&self) -> Vec<(String, String)> {
        vec![("settings.jsonl".into(), "{\"a\":1}\n".into())]
    }
    fn vjoy_report(&self) -> String {
        "vJoy 1: 8 axes, 32 buttons, 1 hat\n".into()
    }
    fn window_count(&self) -> Option<usize> {
        Some(3)
    }
    fn window_screenshots(&self) -> Vec<Item> {
        vec![("Main".into(), Ok(vec![0x89, b'P', b'N', b'G']))]
    }
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        Ok(vec![EventEntry {
            time: "2026-12-20T10:00:00Z".into(),
            source: "Display".into(),
            id: 4101,
            level: "warning".into(),
            text: scrub(r"Display driver stopped responding (C:\Users\Zed\log.txt)"),
        }])
    }
}

fn zip_names(path: &Path) -> Vec<String> {
    let file = std::fs::File::open(path).expect("zip");
    let archive = zip::ZipArchive::new(file).expect("archive");
    archive
        .file_names()
        .map(|name| name.expect("zip entry name").into_owned())
        .collect()
}

fn zip_bytes(path: &Path, name: &str) -> Vec<u8> {
    let file = std::fs::File::open(path).expect("zip");
    let mut archive = zip::ZipArchive::new(file).expect("archive");
    let mut entry = archive.by_name(name).expect("entry");
    let mut data = Vec::new();
    entry.read_to_end(&mut data).expect("bytes");
    data
}

fn parts_zip(tag: &str, ticked: &[&str]) -> PathBuf {
    let dir = fresh_dir(tag);
    let source = PartsSource { dir: dir.clone() };
    let now = process_paths::unix_to_local(1_700_000_000, 0, &plus_five).expect("now");
    let plan =
        collect_parts(ticked, &source, user_names("Zed", r"C:\Users\Zed"), &now).expect("collect");
    let dest = dir.join("out.zip");
    write_plan_zip(&plan, &dest, &now).expect("zip");
    dest
}

/// Fails on the old code: there was no `PARTS`, no ids and no labels (it does not compile).
#[test]
fn the_ten_parts_have_their_labels_and_default_ticks() {
    let ids: Vec<&str> = PARTS.iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        [
            "logs",
            "settings",
            "devices",
            "modules",
            "exports",
            "history",
            "vjoy_report",
            "screenshots",
            "profile",
            "windows-errors"
        ]
    );
    let labels: Vec<&str> = PARTS.iter().map(|p| p.label).collect();
    assert_eq!(
        labels,
        [
            "Logs (with the trace when there is one)",
            "Settings",
            "Devices",
            "Module files",
            "Device exports (.gmap, all modes)",
            "History",
            "vJoy driver report",
            "Window screenshots (every open window)",
            "The open profile",
            "Windows errors",
        ]
    );
    for part in PARTS {
        let unticked = ["screenshots", "profile", "windows-errors"].contains(&part.id);
        assert_eq!(part.ticked, !unticked, "{}", part.id);
    }
    assert_eq!(
        default_ticked(),
        [
            "logs",
            "settings",
            "devices",
            "modules",
            "exports",
            "history",
            "vjoy_report"
        ]
    );
}

/// The parts' rows for the dialog's tree, with the program read as for a zip of every part.
fn rows_of(tag: &str) -> (PartsSource, Vec<PartFiles>) {
    let source = PartsSource {
        dir: fresh_dir(tag),
    };
    std::fs::write(source.dir.join("configuration.json"), "{}").expect("settings");
    let now = process_paths::unix_to_local(1_700_000_000, 0, &plus_five).expect("now");
    let plan = collect_parts(
        &PARTS.map(|p| p.id),
        &source,
        user_names("Zed", r"C:\Users\Zed"),
        &now,
    )
    .expect("collect");
    let parts = files_by_part(&plan);
    (source, parts)
}

/// The guard: a part added to `PARTS` without a label, or without its rows in `files_by_part`,
/// fails here. Fails on the old code: no parts existed.
#[test]
fn every_part_has_a_label_and_its_rows() {
    let (_source, parts) = rows_of("rows_guard");
    assert_eq!(parts[0].id, REPORT_ID);
    assert_eq!(parts.len(), PARTS.len() + 1, "the report, then every part");
    for (part, listed) in PARTS.iter().zip(&parts[1..]) {
        assert_eq!(part.id, listed.id);
        assert!(!part.label.trim().is_empty(), "{} has no label", part.id);
        assert!(!listed.files.is_empty(), "{} lists no file", part.id);
    }
}

/// Fails on the old code: no part but the old ones had a size (the dialog's sizes are the rows'
/// now, `part_sizes` is gone).
#[test]
fn the_rows_count_what_each_part_adds() {
    let (source, parts) = rows_of("rows_sizes");
    let size = |id: &str| -> u64 {
        parts
            .iter()
            .find(|p| p.id == id)
            .map_or(0, |p| p.files.iter().map(|f| f.bytes).sum())
    };
    assert_eq!(size("modules"), source.module_files()[0].1.len() as u64);
    assert_eq!(
        size("exports"),
        9 + "The module file is damaged.".len() as u64,
        "GMAP + GMAP2 and the note of the one that failed"
    );
    assert_eq!(size("history"), 8);
    assert_eq!(size("vjoy_report"), source.vjoy_report().len() as u64);
    assert_eq!(size("screenshots"), 4, "the picture taken");
    assert_eq!(size("profile"), "<profile/>".len() as u64);
}

/// Fails on the old code: the zip never held modules, exports, History, the vJoy report or
/// window pictures.
#[test]
fn the_zip_holds_each_ticked_parts_files() {
    let dest = parts_zip("all", &PARTS.map(|p| p.id));
    let names = zip_names(&dest);
    for want in [
        "modules/Stick/module.json",
        "exports/Stick.gmap",
        "exports/Broken.not-exported.txt",
        "history/settings.jsonl",
        "vjoy-report.txt",
        "screenshots/Main.png",
        "profile/My.xml",
        "windows-errors.txt",
        "devices.json",
        "window-state.txt",
    ] {
        assert!(
            names.iter().any(|n| n == want),
            "{want} missing in {names:?}"
        );
    }
    assert_eq!(zip_bytes(&dest, "exports/Stick.gmap"), b"GMAP");
    assert_eq!(zip_bytes(&dest, "screenshots/Main.png")[1..4], *b"PNG");
    let readme = String::from_utf8(zip_bytes(&dest, "README.txt")).expect("text");
    assert!(readme.contains("exports/Stick.gmap"), "{readme}");
}

/// Fails on the old code: every part was written whatever was asked for.
#[test]
fn an_unticked_part_is_left_out() {
    let dest = parts_zip("some", &["modules", "vjoy_report"]);
    let names = zip_names(&dest);
    assert!(names.iter().any(|n| n == "modules/Stick/module.json"));
    assert!(names.iter().any(|n| n == "vjoy-report.txt"));
    for gone in [
        "devices.json",
        "window-state.txt",
        "state.txt",
        "history/settings.jsonl",
    ] {
        assert!(!names.iter().any(|n| n == gone), "{gone} in {names:?}");
    }
    assert!(!names
        .iter()
        .any(|n| n.starts_with("exports/") || n.starts_with("screenshots/")));
    assert!(!names.iter().any(|n| n.starts_with("profile/")));
}

/// Fails on the old code: the new parts' files and names were not scrubbed (they did not exist).
#[test]
fn the_user_name_is_replaced_in_the_new_parts() {
    let dest = parts_zip("scrub", &PARTS.map(|p| p.id));
    let module = String::from_utf8(zip_bytes(&dest, "modules/Stick/module.json")).expect("text");
    assert!(
        module.contains("<user name>") && !module.contains("Zed"),
        "{module}"
    );
    let names = zip_names(&dest);
    assert!(
        names.iter().any(|n| n == "exports/(user) pedals.gmap"),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n.contains("Zed")), "{names:?}");
}

// ------------------------------------------------------------------ folder paths (01 S132)

fn mine() -> Vec<Folder> {
    let mut folders = user_folders(r"C:\Users\Zed");
    folders.extend(folder_pairs(&[
        (r"C:\Users\Zed\Documents\Gremlin Platforms", DATA_FOLDER),
        (r"E:\Pads\Device Library", LIBRARY_FOLDER),
    ]));
    folders
}

/// Fails on the old code: a path in a log came out as `C:\Users\<user name>\Documents\...` (only the
/// name was replaced; `scrub_folders` and `user_folders` did not exist, so it does not compile).
#[test]
fn the_user_folder_in_a_path_becomes_user_folder() {
    let got = scrub_folders(r"opened C:\Users\Zed\Documents\notes.txt now", &mine());
    assert_eq!(got, r"opened <user folder>\Documents\notes.txt now");
}

/// Fails on the old code (it does not compile).
#[test]
fn a_path_outside_the_user_folder_is_kept() {
    let text = r"loaded C:\Program Files\Gremlin\app.exe and D:\Users\Other\x";
    assert_eq!(scrub_folders(text, &mine()), text);
}

/// Fails on the old code (it does not compile).
#[test]
fn the_data_and_library_folders_have_their_own_marks_and_the_longest_wins() {
    let got = scrub_folders(
        r"a C:\Users\Zed\Documents\Gremlin Platforms\logs\x.log b E:\Pads\Device Library\setup.json",
        &mine(),
    );
    assert_eq!(
        got,
        r"a <data folder>\logs\x.log b <Device Library folder>\setup.json"
    );
}

/// Fails on the old code (it does not compile).
#[test]
fn any_case_slash_or_json_escape_of_the_folder_is_found() {
    let got = scrub_folders(
        r#"c:/users/ZED/x and "C:\\Users\\Zed\\y" and C:\USERS\zed"#,
        &mine(),
    );
    assert_eq!(
        got,
        r#"<user folder>/x and "<user folder>\\y" and <user folder>"#
    );
}

/// Fails on the old code (it does not compile).
#[test]
fn a_longer_name_is_not_the_folder() {
    let text = r"C:\Users\Zedd\x and XC:\Users\Zed\y";
    assert_eq!(scrub_folders(text, &mine()), text);
}

/// Fails on the old code: every text file of the zip kept `C:\Users\<user name>\...`.
#[test]
fn every_text_of_the_zip_is_scrubbed_of_folders_and_the_name() {
    let plan = Plan {
        names: user_names("Zed", r"C:\Users\Zed"),
        folders: mine(),
        window_state: r"file C:\Users\Zed\Documents\a.txt in C:\Program Files\X".into(),
        recent_events: r"E:\Pads\Device Library\b.json".into(),
        state: r"C:\Users\Zed\Documents\Gremlin Platforms\c".into(),
        versions: serde_json::json!({"path": r"C:\Users\Zed\v"}),
        ..Plan::default()
    };
    let all = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let text = |name: &str| -> String {
        all.iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| panic!("{name} in {all:?}"))
    };
    assert_eq!(
        text("window-state.txt"),
        r"file <user folder>\Documents\a.txt in C:\Program Files\X"
    );
    assert_eq!(
        text("recent-window-events.txt"),
        r"<Device Library folder>\b.json"
    );
    assert_eq!(text("state.txt"), r"<data folder>\c");
    assert!(text("versions.json").contains(r"<user folder>\\v"));
    assert!(!all.iter().any(|(_, t)| t.contains("Zed")), "{all:?}");
}
