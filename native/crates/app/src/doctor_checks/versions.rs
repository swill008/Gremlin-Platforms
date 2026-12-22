// SPDX-License-Identifier: GPL-3.0-only

//! The doctor's version check (01 S236): the program files and resources are of one version.
//!
//! The resources' version is `version.json` in the program folder (what the program read at
//! start). Each shipped program file carries the same version in its Windows version
//! information, made from that file at the build (`native/build_support/resource.rs`), so a
//! file left from another install shows a different one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};

pub(super) const AREA: &str = "versions";
pub(super) const CHECK: &str = "Program files and resources of one version";
const SOURCE: &str = "version.json and the program files' version information";
pub(super) const REINSTALL_FIX: &str =
    "Install the program again: its files are from different installs.";

/// The gremlin-ctl program's file name.
const CTL_EXE: &str = "gremlin-ctl.exe";

/// The shipped programs that sit beside the main program, by their installed names.
const BESIDE: [&str; 3] = [
    gremlin_core::screen_saver::disabler::HELPER_EXE,
    CTL_EXE,
    gremlin_os_win::input_tester_link::TESTER_EXE,
];

/// Reads a file's version ("a.b.c.d"; "" when it has none).
pub(super) type VersionOf = Arc<dyn Fn(&Path) -> String + Send + Sync>;

pub(super) fn checks(root: &Path, exe: &Path, version: &str) -> Vec<DoctorCheck> {
    checks_with(
        root,
        exe,
        version,
        Arc::new(|file: &Path| gremlin_os_win::registry::file_version(&file.to_string_lossy())),
    )
}

/// [`checks`] with the version reader handed in.
pub(super) fn checks_with(
    root: &Path,
    exe: &Path,
    version: &str,
    version_of: VersionOf,
) -> Vec<DoctorCheck> {
    let root = root.to_path_buf();
    let exe = exe.to_path_buf();
    let version = version.to_owned();
    vec![DoctorCheck {
        page: "01",
        area: AREA,
        name: CHECK,
        run: Arc::new(move |_: &Scope| lines(&root, &exe, &version, &*version_of)),
    }]
}

/// "2.0.7" as the version information writes it: four numbers ("2.0.7.0").
fn four_numbers(version: &str) -> String {
    let mut parts: Vec<u64> = version
        .split('.')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    parts.resize(4, 0);
    parts
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

fn line(result: Outcome, detail: String, fix: &str) -> CheckResult {
    CheckResult::new(AREA, CHECK, result, detail, fix, SOURCE)
}

pub(super) fn lines(
    root: &Path,
    exe: &Path,
    version: &str,
    version_of: &dyn Fn(&Path) -> String,
) -> Vec<CheckResult> {
    let json = root.join("version.json");
    if !json.is_file() {
        return vec![line(
            Outcome::Problem,
            format!("{} is missing.", json.display()),
            REINSTALL_FIX,
        )];
    }
    let want = four_numbers(version);
    let folder = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut files: Vec<PathBuf> = vec![exe.to_path_buf()];
    files.extend(BESIDE.iter().map(|name| folder.join(name)));
    let mut found = Vec::new();
    for file in &files {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !file.is_file() {
            found.push(line(
                Outcome::Warning,
                format!("{name} is not beside the program in {}.", folder.display()),
                REINSTALL_FIX,
            ));
            continue;
        }
        let got = version_of(file);
        if got.is_empty() {
            found.push(line(
                Outcome::Warning,
                format!("{name} has no version information."),
                REINSTALL_FIX,
            ));
        } else if got != want {
            found.push(line(
                Outcome::Problem,
                format!("{name} is version {got}; version.json says {version}."),
                REINSTALL_FIX,
            ));
        }
    }
    if found.is_empty() {
        found.push(line(
            Outcome::Ok,
            format!(
                "version.json and the {} program files are version {version}.",
                files.len()
            ),
            "",
        ));
    }
    found
}

#[cfg(test)]
mod tests;
