// SPDX-License-Identifier: GPL-3.0-only

//! The version check (01 S236) over a temporary program folder and a fake version reader
//! (a test cannot build program files with version information). Every case fails on the old
//! code: the doctor had no checks (the module did not exist).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::doctor::Doctor;

use super::*;

/// A program folder with version.json and the four program files, removed at the end.
struct Install(PathBuf);

impl Install {
    fn new(version: &str) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "gremlin-doctor-versions-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join("version.json"),
            format!("{{\"name\": \"Gremlin-Platforms R2\", \"version\": \"{version}\"}}"),
        )
        .unwrap();
        for name in ["gremlin_platforms.exe"].iter().chain(BESIDE.iter()) {
            std::fs::write(path.join(name), "not a real program").unwrap();
        }
        Self(path)
    }

    fn exe(&self) -> PathBuf {
        self.0.join("gremlin_platforms.exe")
    }
}

impl Drop for Install {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The check's lines with each file's version from `versions` (by file name; "2.0.7.0"
/// when not named).
fn run(install: &Install, version: &str, versions: &[(&str, &str)]) -> Vec<CheckResult> {
    let versions: BTreeMap<String, String> = versions
        .iter()
        .map(|(f, v)| ((*f).to_owned(), (*v).to_owned()))
        .collect();
    let doctor = Doctor::new();
    let reader: VersionOf = Arc::new(move |file: &Path| {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        versions
            .get(&name)
            .cloned()
            .unwrap_or_else(|| "2.0.7.0".to_owned())
    });
    for c in checks_with(&install.0, &install.exe(), version, reader) {
        doctor.register(c);
    }
    doctor.run(Some(AREA), &Scope::FULL).checks
}

/// 01 S236: version.json and the four program files of one version give one ok line.
#[test]
fn files_of_one_version_are_ok() {
    let install = Install::new("2.0.7");
    let lines = run(&install, "2.0.7", &[]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].result, Outcome::Ok);
    assert_eq!(
        lines[0].detail,
        "version.json and the 4 program files are version 2.0.7."
    );
}

/// 01 S236: a program file of another version is a problem naming the file and both
/// versions.
#[test]
fn a_program_file_of_another_version_is_a_problem() {
    let install = Install::new("2.0.7");
    let lines = run(&install, "2.0.7", &[("gremlin-ctl.exe", "2.0.6.0")]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].result, Outcome::Problem);
    assert_eq!(
        lines[0].detail,
        "gremlin-ctl.exe is version 2.0.6.0; version.json says 2.0.7."
    );
    assert_eq!(lines[0].fix, REINSTALL_FIX);
}

/// 01 S236: a shipped program missing beside the main one, or one with no version
/// information, is a warning; a missing version.json is a problem.
#[test]
fn a_missing_file_or_version_is_named() {
    let install = Install::new("2.0.7");
    std::fs::remove_file(install.0.join(CTL_EXE)).unwrap();
    let lines = run(&install, "2.0.7", &[("Gremlin Input Tester.exe", "")]);
    let found: Vec<(Outcome, &str)> = lines
        .iter()
        .map(|l| (l.result, l.detail.as_str()))
        .collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].0, Outcome::Warning);
    assert!(found[0]
        .1
        .starts_with("gremlin-ctl.exe is not beside the program"));
    assert_eq!(
        found[1],
        (
            Outcome::Warning,
            "Gremlin Input Tester.exe has no version information."
        )
    );

    std::fs::remove_file(install.0.join("version.json")).unwrap();
    let lines = run(&install, "0.0.0", &[]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert!(lines[0].detail.ends_with("version.json is missing."));
}
