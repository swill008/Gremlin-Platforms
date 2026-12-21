// SPDX-License-Identifier: GPL-3.0-only

//! The expected results come from the old program (saved answers, kept by hand,
//! which runs `device_zip.import_gtemplate` and `store._local_path` on the input files in
//! `testdata/gtemplate/inputs`). Compared: the answer and every file written under the
//! templates folder, byte for byte.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::template::{
    build_gtemplate, import_gtemplate, local_path, read_template_doc, TemplateEnv,
};
use crate::modules::folder_name_for;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/device_zip/testdata/gtemplate")
}

fn expected() -> Value {
    let text = fs::read_to_string(data_dir().join("gtemplate.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// A modules folder in a temporary place, started as the generator starts it.
struct Env {
    root: PathBuf,
}

impl Env {
    fn new(tag: &str) -> Env {
        let root = std::env::temp_dir().join(format!("gtemplate-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let modules = root.join("modules");
        fs::create_dir_all(modules.join("old_stick")).unwrap();
        fs::write(modules.join("old_stick/here.png"), b"here").unwrap();
        let env = Env { root };
        let desk = env.template_dir("Desk");
        fs::create_dir_all(&desk).unwrap();
        fs::write(
            desk.join("template.json"),
            br#"{"kind": "device-map-template", "name": "Desk", "nodes": [{"shape": "image", "kind": "image", "src": "pictures/panel.png"}]}"#,
        )
        .unwrap();
        env
    }

    /// Every file under the templates folder: path with "/" and the bytes as latin-1 text
    /// (the generator's form).
    fn snapshot(&self) -> BTreeMap<String, String> {
        fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, base, out);
                } else {
                    let rel = path
                        .strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    let text: String = fs::read(&path)
                        .unwrap()
                        .iter()
                        .map(|&b| b as char)
                        .collect();
                    out.insert(rel, text);
                }
            }
        }
        let mut out = BTreeMap::new();
        let base = self.root.join("modules/templates");
        walk(&base, &base, &mut out);
        out
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl TemplateEnv for Env {
    fn makes_device_photo(&self, _doc: &Value) -> bool {
        true
    }
    fn modules_folder(&self) -> PathBuf {
        self.root.join("modules")
    }
    fn template_dir(&self, name: &str) -> PathBuf {
        self.root
            .join("modules/templates")
            .join(folder_name_for(name))
    }
    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)
    }
}

fn expected_files(case: &Value) -> BTreeMap<String, String> {
    case["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect()
}

#[test]
fn every_golden_case_answers_and_writes_as_python_does() {
    let all = expected();
    let cases = all["cases"].as_object().unwrap();
    assert!(cases.len() > 30);
    for (name, case) in cases {
        if name == "twice" {
            continue;
        }
        let env = Env::new(&format!("case{}", name.len()));
        let got = import_gtemplate(&data_dir().join("inputs").join(name), &env);
        assert_eq!(got, case["name"].as_str().unwrap(), "{name}: answer");
        assert_eq!(env.snapshot(), expected_files(case), "{name}: files");
    }
}

#[test]
fn a_second_import_takes_the_next_free_number() {
    let all = expected();
    let case = &all["cases"]["twice"];
    let env = Env::new("twice");
    let path = data_dir().join("inputs/good.gtemplate");
    let first = import_gtemplate(&path, &env);
    let second = import_gtemplate(&path, &env);
    assert_eq!(format!("{first}|{second}"), case["name"].as_str().unwrap());
    assert_eq!(env.snapshot(), expected_files(case));
}

#[test]
fn a_file_that_is_not_a_template_changes_nothing() {
    let all = expected();
    let cases = all["cases"].as_object().unwrap();
    let mut refused = 0;
    for (name, case) in cases {
        if case["name"].as_str() != Some("") {
            continue;
        }
        refused += 1;
        let env = Env::new(&format!("refused{refused}"));
        let before = env.snapshot();
        assert_eq!(
            import_gtemplate(&data_dir().join("inputs").join(name), &env),
            ""
        );
        assert_eq!(env.snapshot(), before, "{name}");
    }
    assert!(refused >= 17, "{refused}");
}

#[test]
fn a_write_that_fails_answers_nothing() {
    struct Failing(Env);
    impl TemplateEnv for Failing {
        fn makes_device_photo(&self, doc: &Value) -> bool {
            self.0.makes_device_photo(doc)
        }
        fn modules_folder(&self) -> PathBuf {
            self.0.modules_folder()
        }
        fn template_dir(&self, name: &str) -> PathBuf {
            self.0.template_dir(name)
        }
        fn write_file(&self, _path: &Path, _data: &[u8]) -> io::Result<()> {
            Err(io::Error::from_raw_os_error(5))
        }
    }
    let env = Failing(Env::new("failing"));
    assert_eq!(
        import_gtemplate(&data_dir().join("inputs/good.gtemplate"), &env),
        ""
    );
}

#[test]
fn read_template_doc_wants_an_object_with_nodes() {
    assert!(read_template_doc(br#"{"nodes": [1]}"#).is_some());
    assert!(read_template_doc(br#"{"nodes": []}"#).is_none());
    assert!(read_template_doc(br#"{"nodes": {}}"#).is_none());
    assert!(read_template_doc(b"[1]").is_none());
    assert!(read_template_doc(b"\xff").is_none());
    assert!(read_template_doc(b"{").is_none());
}

#[test]
fn local_path_matches_python() {
    let all = expected();
    for (text, want) in all["local_path"].as_object().unwrap() {
        let got = local_path(text);
        let got = if got.as_os_str().is_empty() {
            ".".to_owned()
        } else {
            // The old program's Path shows a Windows path with "\\"; Rust keeps what was given.
            got.to_string_lossy().replace('/', "\\")
        };
        assert_eq!(got, want.as_str().unwrap(), "{text:?}");
    }
}

// ---- build_gtemplate (RUST-GTEMPLATE-BUILD) -----------------------------------------
// Expected results: saved answers, kept by hand. The old program stamps
// every zip member with the time of the call, so names, order, contents and the
// compression method are compared (not timestamps); the old program lists the pictures in set
// order, so they are compared sorted, after `template.json`.

fn latin1(text: &str) -> Vec<u8> {
    text.chars().map(|c| c as u8).collect()
}

fn build_expected() -> Value {
    let text =
        fs::read_to_string(data_dir().join("../gtemplate_build/gtemplate_build.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// An environment holding just this case's template.
fn build_env(tag: &str, case: &Value) -> Env {
    let env = Env::new(tag);
    let desk = env.template_dir("Desk");
    fs::remove_dir_all(&desk).unwrap();
    let base = env.template_dir(case["name"].as_str().unwrap());
    for (rel, data) in case["files"].as_object().unwrap() {
        let path = base.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, latin1(data.as_str().unwrap())).unwrap();
    }
    env
}

type Member = (String, bool, Vec<u8>);

fn members_of(bytes: &[u8]) -> Vec<Member> {
    let mut archive = zip::ZipArchive::new(io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            io::Read::read_to_end(&mut file, &mut data).unwrap();
            (
                String::from_utf8_lossy(file.name_raw()).into_owned(),
                file.compression() == zip::CompressionMethod::Deflated,
                data,
            )
        })
        .collect()
}

fn expected_members(case: &Value) -> Vec<Member> {
    case["result"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m[0].as_str().unwrap().to_owned(),
                m[1].as_i64() == Some(8),
                latin1(m[2].as_str().unwrap()),
            )
        })
        .collect()
}

fn template_first_pictures_sorted(mut members: Vec<Member>) -> Vec<Member> {
    assert_eq!(members[0].0, "template.json");
    members[1..].sort();
    members
}

#[test]
fn every_golden_build_answers_as_python_does() {
    let all = build_expected();
    let cases = all.as_object().unwrap();
    assert!(cases.len() >= 25);
    let (mut built, mut refused) = (0, 0);
    for (key, case) in cases {
        let env = build_env(&format!("build{}", key.len()), case);
        let got = build_gtemplate(case["name"].as_str().unwrap(), &env);
        match case["result"]["error"].as_str() {
            None => {
                built += 1;
                let bytes = got.unwrap_or_else(|e| panic!("{key}: {e}"));
                assert_eq!(
                    template_first_pictures_sorted(members_of(&bytes)),
                    template_first_pictures_sorted(expected_members(case)),
                    "{key}"
                );
            }
            Some(text) => {
                refused += 1;
                let err = got.expect_err(key);
                if text.ends_with("is not a template") {
                    assert!(err.to_string().ends_with("is not a template"), "{key}");
                    assert!(err.to_string().contains("template.json"), "{key}");
                } else {
                    assert_eq!(err.kind(), io::ErrorKind::NotFound, "{key}");
                }
            }
        }
    }
    assert!(
        built >= 16 && refused >= 9,
        "{built} built, {refused} refused"
    );
}

#[test]
fn a_built_template_imports_back_as_a_copy() {
    let all = build_expected();
    let case = &all["basic"];
    let env = build_env("roundtrip", case);
    let bytes = build_gtemplate("Desk", &env).unwrap();
    let file = env.root.join("Desk.gtemplate");
    fs::write(&file, &bytes).unwrap();
    assert_eq!(import_gtemplate(&file, &env), "Desk 2");
    let files = env.snapshot();
    assert_eq!(files["Desk 2/pictures/panel.png"], "panel");
    assert!(!files.contains_key("Desk 2/pictures/spare.png"));
    let doc: Value = serde_json::from_str(&files["Desk 2/template.json"]).unwrap();
    assert_eq!(doc["name"], "Desk 2");
    assert_eq!(doc["nodes"][0]["src"], "pictures/panel.png");
}

#[test]
fn a_build_reads_but_never_writes() {
    let all = build_expected();
    let case = &all["background"];
    let env = build_env("readonly", case);
    let before = env.snapshot();
    build_gtemplate("Backed", &env).unwrap();
    assert_eq!(env.snapshot(), before);
}

/// RUST-GTEMPLATE-WIRE: the entries carry the call's local time and `writestr`'s
/// `external_attr` (`0o600 << 16`), as the old program's `build_gtemplate` writes them.
#[test]
fn a_built_template_is_stamped_with_the_call_time() {
    let all = build_expected();
    let env = build_env("stamped", &all["basic"]);
    let bytes = build_gtemplate("Desk", &env).unwrap();
    let mut archive = zip::ZipArchive::new(io::Cursor::new(&bytes[..])).unwrap();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).unwrap();
        let stamp = entry.last_modified().unwrap();
        assert!(stamp.year() >= 2026, "{}: {stamp:?}", entry.name().unwrap());
        assert_eq!(entry.external_attributes(), 0o600 << 16);
    }
}
