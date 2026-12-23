// SPDX-License-Identifier: GPL-3.0-only

//! The computer-name scrub and the privacy check (01 S238, S240). Every test fails on the old
//! code: the module did not exist (the tests do not compile there).

use std::path::PathBuf;

use super::*;

fn one(text: &str) -> Vec<(String, String)> {
    vec![("a.txt".to_owned(), text.to_owned())]
}

fn kinds(text: &str, allowed: &[PathBuf]) -> Vec<Kind> {
    check(
        &one(text),
        &["Zed".to_owned()],
        &["ZEDS-PC".to_owned()],
        allowed,
    )
    .findings
    .iter()
    .map(|f| f.kind)
    .collect()
}

#[test]
fn the_computer_name_is_replaced_as_a_whole_word_in_any_case() {
    let names = computer_names_of("ZEDS-PC");
    assert_eq!(
        scrub_computer(
            "on zeds-pc and \\\\ZEDS-PC\\share, not ZEDS-PCX or xZEDS-PC",
            &names
        ),
        "on <computer name> and \\\\<computer name>\\share, not ZEDS-PCX or xZEDS-PC"
    );
    assert_eq!(
        scrub_computer_name("logs/ZEDS-PC-trace.log", &names),
        "logs/(computer)-trace.log"
    );
    // A name of one character is not used (it would damage every text).
    assert!(computer_names_of("X").is_empty());
    assert!(computer_names_of("").is_empty());
}

#[test]
fn a_user_name_left_in_a_text_is_found_but_our_own_marks_are_not() {
    assert_eq!(kinds("owner is zed here", &[]), vec![Kind::UserName]);
    assert_eq!(
        kinds("<user name> and (user) and Zedd", &[]),
        Vec::<Kind>::new()
    );
    // A user called "user" is not found inside the mark that replaced the name.
    let report = check(&one("a <user name> b"), &["user".to_owned()], &[], &[]);
    assert!(report.is_clean(), "{report:?}");
}

#[test]
fn the_computer_name_is_found_when_it_is_still_there() {
    assert_eq!(kinds("host zeds-pc up", &[]), vec![Kind::ComputerName]);
    assert!(kinds("host <computer name> up", &[]).is_empty());
}

#[test]
fn an_email_address_is_found() {
    assert_eq!(
        kinds("mail bob.x+y@mail.example.org now", &[]),
        vec![Kind::Email]
    );
    assert!(kinds("a@b and @handle and x@y.z1", &[]).is_empty());
}

#[test]
fn network_addresses_are_found_and_versions_and_loopback_are_not() {
    assert_eq!(
        kinds("peer 192.168.1.20:9000", &[]),
        vec![Kind::NetworkAddress]
    );
    assert_eq!(
        kinds("mac 00:1A:2B:3C:4D:5E ok", &[]),
        vec![Kind::NetworkAddress]
    );
    assert_eq!(
        kinds("mac 00-1a-2b-3c-4d-5e", &[]),
        vec![Kind::NetworkAddress]
    );
    for quiet in [
        "listen 127.0.0.1:9000",
        "any 0.0.0.0",
        "driver 31.0.15.4601",
        "v1.2.3.4",
        "five 1.2.3.4.5",
        "time 03:04:05",
    ] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
}

#[test]
fn a_dotted_number_after_a_version_word_is_not_an_address_but_real_addresses_are() {
    for version in [
        "ok drivers \u{b7} vJoy is healthy: Version 2.2.2.0.",
        "Version 2.2.2.0",
        "v2.2.2.0",
        "ver. 2.2.2.0",
        "build: 10.0.26200.1",
        "\"version\": \"2.2.2.0\"",
    ] {
        assert!(kinds(version, &[]).is_empty(), "{version}");
    }
    for address in ["192.168.1.23", "host 10.0.0.5:4242"] {
        assert_eq!(kinds(address, &[]), vec![Kind::NetworkAddress], "{address}");
    }
}

#[test]
fn text_that_looks_like_a_serial_number_is_found() {
    assert_eq!(kinds(r#""serial": "AB12-3456""#, &[]), vec![Kind::Serial]);
    assert_eq!(kinds("Serial Number: 0123456789", &[]), vec![Kind::Serial]);
    assert_eq!(
        kinds(r#""SerialNumber":"X9Y8Z7W6""#, &[]),
        vec![Kind::Serial]
    );
    for quiet in [
        "serial: <serial>",
        "serial: 123",
        "serial: nonumbers",
        "Serialize 1234567",
        "serial port",
    ] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
}

#[test]
fn a_full_path_is_found_unless_it_is_in_an_allowed_folder() {
    let allowed = vec![
        PathBuf::from(r"C:\Program Files\Gremlin"),
        PathBuf::from(r"C:\Windows"),
    ];
    assert_eq!(
        kinds(r"loaded D:\Games\Sim\x.dll", &allowed),
        vec![Kind::FullPath]
    );
    assert_eq!(
        kinds(r"loaded d:/games/x.dll", &allowed),
        vec![Kind::FullPath]
    );
    assert!(kinds(r"loaded C:\Program Files\Gremlin\bin\a.dll", &allowed).is_empty());
    assert!(kinds(r"loaded c:\windows\system32\x.dll", &allowed).is_empty());
    assert_eq!(
        kinds(r"loaded C:\WindowsApps\x.dll", &allowed),
        vec![Kind::FullPath]
    );
    // The doubled backslashes of a JSON file are read as one.
    assert_eq!(
        kinds(r#"{"p": "D:\\Games\\x.dll"}"#, &allowed),
        vec![Kind::FullPath]
    );
    assert!(kinds(r#"{"p": "C:\\Windows\\x.dll"}"#, &allowed).is_empty());
    // The folders the program replaces are marks, not drive paths.
    assert!(kinds(r"<data folder>\x and <user folder>\y", &allowed).is_empty());
    // Two paths in one line count twice.
    assert_eq!(
        kinds(r"copy D:\a\b to E:\c\d", &allowed),
        vec![Kind::FullPath, Kind::FullPath]
    );
    // A URL scheme is not a drive.
    assert!(kinds("see http://example/x", &allowed).is_empty());
}

#[test]
fn the_report_counts_per_kind_and_names_file_and_line() {
    let entries = vec![
        (
            "one.txt".to_owned(),
            "fine\nzed wrote bob@example.org".to_owned(),
        ),
        ("two.txt".to_owned(), "at D:\\x\\y".to_owned()),
    ];
    let report = check(&entries, &["Zed".to_owned()], &[], &[]);
    assert_eq!(report.count(Kind::UserName), 1);
    assert_eq!(report.count(Kind::Email), 1);
    assert_eq!(report.count(Kind::FullPath), 1);
    assert_eq!(report.count(Kind::Serial), 0);
    assert_eq!(
        report.files(),
        vec!["one.txt".to_owned(), "two.txt".to_owned()]
    );
    let first = report.first(2);
    assert_eq!((first[0].file.as_str(), first[0].line), ("one.txt", 2));
    assert_eq!(first[0].text, "zed wrote bob@example.org");
    assert_eq!(report.first(99).len(), 3);
    assert!(!report.is_clean());
    assert!(check(&[], &[], &[], &[]).is_clean());
}

#[test]
fn the_json_answer_has_counts_and_places_and_no_text() {
    let entries = one("zed at 10.1.2.3\nzed again");
    let report = check(&entries, &["Zed".to_owned()], &[], &[]);
    let json = report.to_json();
    assert_eq!(json["counts"]["user_name"], 2);
    assert_eq!(json["counts"]["network_address"], 1);
    assert_eq!(json["counts"]["computer_name"], 0);
    let places = json["places"].as_array().expect("places");
    assert_eq!(places.len(), 3);
    assert_eq!(
        places[0],
        serde_json::json!({"kind": "user_name", "file": "a.txt", "line": 1})
    );
    let shown = json.to_string();
    assert!(
        !shown.contains("again") && !shown.contains("10.1.2.3"),
        "{shown}"
    );
}

#[test]
fn the_places_are_capped_but_the_counts_are_whole() {
    let text = "zed\n".repeat(PLACES_CAP + 50);
    let json = check(&one(&text), &["Zed".to_owned()], &[], &[]).to_json();
    assert_eq!(json["counts"]["user_name"], PLACES_CAP + 50);
    assert_eq!(json["places"].as_array().map(Vec::len), Some(PLACES_CAP));
}

#[test]
fn the_allowed_folders_hold_the_install_folder() {
    let list = allowed_folders();
    let exe_dir = std::env::current_exe()
        .expect("exe")
        .parent()
        .map(PathBuf::from);
    assert!(exe_dir.is_some_and(|d| list.contains(&d)), "{list:?}");
}
