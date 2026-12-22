// SPDX-License-Identifier: GPL-3.0-only

//! README.txt's text (01 S236, S240, S234). Every test fails on the old code: the module did
//! not exist (it does not compile there).

use super::*;

fn rows(list: &[(&str, u64)]) -> Vec<(String, u64)> {
    list.iter().map(|(n, b)| ((*n).to_owned(), *b)).collect()
}

#[test]
fn sizes_read_in_bytes_kilobytes_and_megabytes() {
    assert_eq!(size_text(0), "0 bytes");
    assert_eq!(size_text(1023), "1023 bytes");
    assert_eq!(size_text(1024), "1.0 KB");
    assert_eq!(size_text(3482), "3.4 KB");
    assert_eq!(size_text(1024 * 1024), "1.0 MB");
    assert_eq!(size_text(5 * 1024 * 1024 + 600_000), "5.5 MB");
}

#[test]
fn the_doctors_list_comes_first_then_the_title() {
    let text = build(
        "2026-01-02T03:04:05",
        Some("Doctor:\n  folders: ok\n"),
        true,
        &rows(&[("versions.json", 20)]),
        &[],
    );
    assert!(
        text.starts_with("Doctor:\n  folders: ok\n\nGremlin-Platforms diagnostics\n"),
        "{text}"
    );
}

#[test]
fn without_a_doctor_the_title_is_first() {
    let text = build("t", None, true, &[], &[]);
    assert!(
        text.starts_with("Gremlin-Platforms diagnostics\nMade: t\n"),
        "{text}"
    );
    assert!(build("t", Some("  \n"), true, &[], &[]).starts_with("Gremlin-Platforms"));
}

#[test]
fn every_file_in_the_contents_list_has_its_size() {
    let text = build(
        "t",
        None,
        true,
        &rows(&[("versions.json", 20), ("logs/system.log", 2048)]),
        &[],
    );
    assert!(
        text.contains("Contents:\n  versions.json (20 bytes)\n  logs/system.log (2.0 KB)\n"),
        "{text}"
    );
}

#[test]
fn the_text_names_the_computer_name_and_an_absent_profile_and_left_out_dumps() {
    let text = build(
        "t",
        None,
        false,
        &rows(&[("versions.json", 1)]),
        &rows(&[("crash-1.dmp", 4096)]),
    );
    assert!(text.contains("<computer name>"), "{text}");
    assert!(text.contains("The open profile isn't included."), "{text}");
    assert!(
        text.contains("not in this zip (send one only by choice):\n  crash-1.dmp (4.0 KB)\n"),
        "{text}"
    );
    let with = build("t", None, true, &[], &[]);
    assert!(
        !with.contains("isn't included") && !with.contains("crash"),
        "{with}"
    );
}
