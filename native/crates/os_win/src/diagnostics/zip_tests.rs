// SPDX-License-Identifier: GPL-3.0-only

//! What the zip gained for 01 S234 (no `*.dmp` in the logs part), S236 (the doctor's list leads
//! README.txt; counts only for an unticked part), S238 (the computer name replaced), S240 (the
//! files with sizes; the privacy check over the zip's files). Each test says why it fails on
//! the old code.

use std::cell::RefCell;
use std::path::PathBuf;

use gremlin_core::doctor::Scope;
use serde_json::Value;

use super::*;
use crate::privacy_check::{self, Kind};

struct ZipSource {
    dir: PathBuf,
    doctor: Option<String>,
    scopes: RefCell<Vec<(bool, bool)>>,
}

impl ZipSource {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("gremlin_zip_test_{}_{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("logs")).expect("logs dir");
        Self {
            dir,
            doctor: None,
            scopes: RefCell::new(Vec::new()),
        }
    }

    fn put(&self, rel: &str, bytes: &[u8]) {
        std::fs::write(self.dir.join(rel), bytes).expect("write");
    }
}

impl Drop for ZipSource {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl DiagSource for ZipSource {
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
        serde_json::json!({"devices": []})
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
    fn doctor_text(&self, scope: Scope) -> Option<String> {
        self.scopes
            .borrow_mut()
            .push((scope.profile, scope.settings));
        self.doctor.clone()
    }
    fn window_count(&self) -> usize {
        3
    }
}

fn now() -> LocalTime {
    process_paths::unix_to_local(1_700_000_000, 0, &|_| Some(5 * 3600)).expect("now")
}

fn plan_of(source: &ZipSource, ticked: &[&str]) -> Plan {
    collect_parts(ticked, source, user_names("Zed", r"C:\Users\Zed"), &now()).expect("collect")
}

fn text_of(list: &[(String, String)], name: &str) -> String {
    list.iter()
        .find(|(n, _)| n == name)
        .map(|(_, t)| t.clone())
        .unwrap_or_else(|| {
            panic!(
                "no entry {name} in {:?}",
                list.iter().map(|e| &e.0).collect::<Vec<_>>()
            )
        })
}

/// Fails on the old code: the logs part took every file of the logs folder, so both dumps (any
/// case of the extension) went in as text entries.
#[test]
fn the_logs_part_takes_no_dump_and_readme_names_the_dumps_with_sizes() {
    let source = ZipSource::new("dmp");
    source.put("logs/system.log", b"line\n");
    source.put("logs/crash-1.dmp", &[7_u8; 3000]);
    source.put("logs/CRASH-2.DMP", &[7_u8; 10]);
    let plan = plan_of(&source, &["logs"]);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let names: Vec<&str> = list.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"logs/system.log"), "{names:?}");
    assert!(
        !names.iter().any(|n| n.to_lowercase().ends_with(".dmp")),
        "{names:?}"
    );
    let readme = text_of(&list, "README.txt");
    assert!(readme.contains("not in this zip"), "{readme}");
    assert!(readme.contains("  crash-1.dmp (2.9 KB)"), "{readme}");
    assert!(readme.contains("  CRASH-2.DMP (10 bytes)"), "{readme}");
}

/// Fails on the old code: the logs size counted the dumps.
#[test]
fn the_logs_size_leaves_the_dumps_out() {
    let source = ZipSource::new("dmpsize");
    source.put("logs/system.log", &[b'a'; 100]);
    source.put("logs/crash-1.dmp", &[7_u8; 5000]);
    let logs = part_sizes(&source)
        .into_iter()
        .find(|(id, _)| *id == "logs")
        .map(|(_, b)| b)
        .expect("logs size");
    assert!(logs < 1000, "{logs}");
}

/// Fails on the old code: README.txt began "Gremlin-Platforms diagnostics" and the source had
/// no doctor to ask (it does not compile).
#[test]
fn readme_starts_with_the_doctors_list() {
    let mut source = ZipSource::new("doctor");
    source.doctor = Some("Doctor:\n  folders: ok".into());
    let plan = plan_of(&source, &["logs"]);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert_eq!(list[0].0, "README.txt");
    assert!(
        list[0]
            .1
            .starts_with("Doctor:\n  folders: ok\n\nGremlin-Platforms diagnostics\n"),
        "{}",
        list[0].1
    );
}

/// Fails on the old code: the doctor was not asked, so no scope reached it. An unticked
/// profile or settings part gives the doctor a scope that allows counts only.
#[test]
fn the_doctor_is_told_which_parts_are_ticked() {
    let source = ZipSource::new("scope");
    plan_of(&source, &["logs", "settings"]);
    plan_of(&source, &["logs", "profile"]);
    plan_of(&source, &["logs"]);
    assert_eq!(
        *source.scopes.borrow(),
        vec![(false, true), (true, false), (false, false)]
    );
}

/// Fails on the old code: the contents list had names only.
#[test]
fn readmes_contents_list_gives_every_file_its_size() {
    let source = ZipSource::new("sizes");
    source.put("logs/system.log", &[b'a'; 2048]);
    let plan = plan_of(&source, &["logs"]);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let readme = text_of(&list, "README.txt");
    for (name, text) in list.iter().skip(1) {
        let want = format!(
            "  {name} ({})",
            crate::diag_readme::size_text(text.len() as u64)
        );
        assert!(readme.contains(&want), "{want} not in {readme}");
    }
    assert!(readme.contains("  logs/system.log (2.0 KB)"), "{readme}");
}

/// Fails on the old code: only the user name was replaced; the computer name stayed in texts
/// and in file names.
#[test]
fn the_computer_name_is_replaced_in_texts_and_file_names() {
    let source = ZipSource::new("computer");
    source.put("logs/ZEDS-PC.log", b"host zeds-pc up\n");
    let mut plan = plan_of(&source, &["logs"]);
    plan.computer = privacy_check::computer_names_of("ZEDS-PC");
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert_eq!(
        text_of(&list, "logs/(computer).log"),
        "host <computer name> up\n"
    );
    assert!(
        list.iter()
            .all(|(n, t)| !n.contains("ZEDS") && !t.to_uppercase().contains("ZEDS-PC")),
        "{list:?}"
    );
}

/// Fails on the old code: `collect_parts` did not read the computer name.
#[test]
fn a_plan_carries_the_program_computer_name() {
    let source = ZipSource::new("computer_env");
    assert_eq!(
        plan_of(&source, &["logs"]).computer,
        privacy_check::computer_names()
    );
}

/// The files of the ticked parts, as the dialog lists them (the plan made without the
/// pictures, `shots` the open windows).
fn files_of(source: &ZipSource, ticked: &[&str], shots: Option<usize>) -> Vec<(String, u64)> {
    let plan = plan_of(source, ticked);
    let texts = entries(&plan, MAX_LOG_BYTES).expect("entries");
    file_list(&plan, &texts, shots)
}

/// Fails on the old code: there was no `file_list` (it does not compile).
#[test]
fn file_list_gives_readme_first_then_each_file_with_its_size() {
    let source = ZipSource::new("list");
    source.put("logs/system.log", &[b'a'; 300]);
    source.put("logs/crash-1.dmp", &[7_u8; 900]);
    let list = files_of(&source, &["logs"], Some(source.window_count()));
    assert_eq!(list[0].0, "README.txt");
    assert!(list[0].1 > 0);
    let size = |name: &str| list.iter().find(|(n, _)| n == name).map(|(_, b)| *b);
    assert_eq!(size("logs/system.log"), Some(300));
    assert_eq!(
        size("versions.json"),
        Some("{\n  \"program\": \"x\"\n}".len() as u64)
    );
    assert_eq!(size("logs/crash-1.dmp"), None);
    // The windows are not photographed: one row, the estimate for each open window.
    assert_eq!(size("screenshots/*.png"), Some(3 * SHOT_ESTIMATE_BYTES));
    // Unticked parts are not listed.
    let plain = files_of(&source, &["logs"], None);
    assert!(
        plain.iter().all(|(n, _)| !n.starts_with("screenshots")),
        "{plain:?}"
    );
    assert!(
        plain.iter().all(|(n, _)| !n.starts_with("settings")),
        "{plain:?}"
    );
}

/// Fails on the old code: no privacy check existed. A part still holding the user name is
/// found; a path in the program's install folder is not.
#[test]
fn the_check_over_a_zip_finds_the_user_name_and_not_an_install_folder_path() {
    let source = ZipSource::new("privacy");
    let install = std::env::current_exe()
        .expect("exe")
        .parent()
        .map(|p| p.display().to_string())
        .expect("folder");
    source.put(
        "logs/system.log",
        format!("started by zed\nloaded {install}\\gremlin.dll\n").as_bytes(),
    );
    let plan = plan_of(&source, &["logs"]);
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    let report = privacy_check::check(
        &list,
        &plan.names,
        &plan.computer,
        &privacy_check::allowed_folders(),
    );
    assert_eq!(report.count(Kind::UserName), 1, "{report:?}");
    assert_eq!(report.count(Kind::FullPath), 0, "{report:?}");
    assert_eq!(report.findings[0].file, "logs/system.log");
    assert_eq!(report.findings[0].line, 1);
}
