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

// ---------------------------------------------------------------- tour T2 (01 S132, S240)

const INSTALL: &str = r"C:\Users\Zed\AppData\Local\Programs\Gremlin-Platforms";

fn install() -> Vec<PathBuf> {
    vec![PathBuf::from(INSTALL)]
}

/// Fails on the old code: `<user name>` became a control character that ended the path, so the
/// scrubbed install folder was read as `C:\Users\` and flagged as a full path.
#[test]
fn a_placeholder_inside_a_path_is_part_of_the_path() {
    let text =
        r"C:\Users\<user name>\AppData\Local\Programs\Gremlin-Platforms\Gremlin Input Tester.exe";
    assert_eq!(kinds(text, &install()), Vec::<Kind>::new());
}

/// Fails on the old code: the same, through a JSON string inside a JSON string (four
/// backslashes between the parts, configuration.json line 616); the old check made pairs into
/// single backslashes once and so still saw two.
#[test]
fn a_json_in_json_install_path_is_left_out() {
    let text = r#"{"path": "C:\\\\Users\\\\<user name>\\\\AppData\\\\Local\\\\Programs\\\\Gremlin-Platforms\\\\Gremlin Input Tester.exe"}"#;
    assert_eq!(kinds(text, &install()), Vec::<Kind>::new());
}

/// Fails on the old code: the allowed folder was compared as it is on disk, with the real user
/// name, so a scrubbed path never matched it.
#[test]
fn the_allowed_folders_are_compared_in_their_scrubbed_form() {
    let keys = allowed_keys(&install(), &["Zed".to_owned()], &[]);
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert!(keys.iter().any(|k| k.contains('\u{E000}')), "{keys:?}");
}

/// Guard: a path that is not allowed is still one full path, with its placeholder inside, and
/// a path with no drive (a placeholder stands first) is not a full path at all.
#[test]
fn a_placeholder_path_outside_the_allowed_folders_is_one_full_path() {
    assert_eq!(
        kinds(r"C:\Users\<user name>\Other\x.txt", &install()),
        vec![Kind::FullPath]
    );
    assert_eq!(
        kinds(r"<user folder>\Other\x.txt", &install()),
        Vec::<Kind>::new()
    );
    assert_eq!(
        kinds(r"<Documents>\GitHub\x and <Desktop>\y", &[]),
        Vec::<Kind>::new()
    );
}

/// Fails on the old code: only the word straight before the number counted as a version word.
#[test]
fn a_dotted_number_after_the_word_version_on_the_line_is_a_version() {
    // vjoy_install.log lines 136-137.
    assert_eq!(
        kinds("Version of our file: 1.0.0.0", &[]),
        Vec::<Kind>::new()
    );
    assert_eq!(
        kinds("Version of existing file: 2.2.1.5", &[]),
        Vec::<Kind>::new()
    );
    // Guard: a number with no "version" before it is still an address.
    assert_eq!(
        kinds("peer at 10.1.2.3 answered", &[]),
        vec![Kind::NetworkAddress]
    );
    // The rule is "earlier on the line": a "version" after the number does not count.
    assert_eq!(
        kinds("10.1.2.3 is the version host", &[]),
        vec![Kind::NetworkAddress]
    );
}

/// Fails on the old code: IPv6 was never looked for, so an OSC listener or sender on IPv6 (a
/// doctor line, README.txt) passed the check.
#[test]
fn an_ipv6_address_is_a_network_address() {
    for line in [
        "OSC listens on [2601:2c3:8100:5a0::1a2b]:9000.",
        "5 message(s) from [fd12:3456:789a::5]:50000 were blocked",
        "link fe80::1c2b:3d4e:5f6a:7b8c%12",
        "peer 2001:db8:0:0:0:0:0:7 up",
        "blocked fd12::5: more",
    ] {
        assert_eq!(kinds(line, &[]), vec![Kind::NetworkAddress], "{line}");
    }
    // Quiet, as IPv4 loopback and 0.0.0.0 are; times, hex ids, MAC and C++ names are not addresses.
    for quiet in [
        "listen [::1]:9000",
        "any [::]:9000",
        "at 12:30:45 today",
        "id FF0123456789 and deadbeef",
        "std::string and Foo::bar",
    ] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
    // One address is one finding (an IPv4-mapped one is read by the dotted scan only).
    assert_eq!(
        kinds("from ::ffff:192.168.1.5 x", &[]),
        vec![Kind::NetworkAddress]
    );
    assert_eq!(
        kinds("mac 00:1A:2B:3C:4D:5E", &[]),
        vec![Kind::NetworkAddress]
    );
}

/// Fails on the old code: only text after the word "serial" counted, so the USB instance part
/// of a Reset Devices line (system.log) passed.
#[test]
fn a_usb_instance_serial_is_serial_like_text() {
    assert_eq!(
        kinds(
            r"Reset Devices: VPC Stick (USB\VID_3344&PID_412F\FF0123456789) -> reset",
            &[]
        ),
        vec![Kind::Serial]
    );
    assert_eq!(
        kinds(r#"{"usb_id": "USB\\VID_3344&PID_412F\\FF0123456789"}"#, &[]),
        vec![Kind::Serial]
    );
    for quiet in [
        r"Reset Devices: Stick (USB\VID_3344&PID_412F\7&2a3b4c&0&3) -> reset",
        r"USB\VID_3344&PID_412F\<serial>",
        r"HID\VID_3344&PID_412F\",
        r"C:\Windows\System32\x",
    ] {
        let found = kinds(quiet, &[PathBuf::from(r"C:\Windows")]);
        assert!(found.is_empty(), "{quiet}: {found:?}");
    }
}

/// Fails on the old code: "version" inside a longer word counted as the word.
#[test]
fn conversion_is_not_the_word_version() {
    assert_eq!(
        kinds("conversion done; target 192.168.1.5", &[]),
        vec![Kind::NetworkAddress]
    );
    assert!(kinds("Gremlin version 1.2.3, build 10.0.0.1", &[]).is_empty());
}

/// Fails on the old code: one version word hid every dotted number after it on the line.
#[test]
fn a_second_dotted_number_after_a_version_word_is_still_an_address() {
    assert_eq!(
        kinds(
            "Gremlin version 1.2.3.4, OSC sender 192.168.1.5 blocked",
            &[]
        ),
        vec![Kind::NetworkAddress]
    );
    assert!(kinds("DriverVersion 2.1.9.1", &[]).is_empty());
    assert!(kinds("Gremlin version 1.2.3.4", &[]).is_empty());
}

/// Fails on the old code: `C:\Users\Public` and `C:\ProgramData` were reported as private paths.
#[test]
fn the_public_and_program_data_folders_are_not_private() {
    let list = allowed_folders();
    for var in ["PUBLIC", "ProgramData"] {
        if let Some(value) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            assert!(list.contains(&PathBuf::from(value)), "{var}: {list:?}");
        }
    }
    let allowed = vec![
        PathBuf::from(r"C:\Users\Public"),
        PathBuf::from(r"C:\ProgramData"),
    ];
    assert!(kinds(r"read C:\Users\Public\Documents\x.txt", &allowed).is_empty());
    assert!(kinds(r"read C:\ProgramData\Gremlin\x.log", &allowed).is_empty());
    assert_eq!(
        kinds(r"read C:\Users\Publicity\x.txt", &allowed),
        vec![Kind::FullPath]
    );
}

/// Fails on the old code: "serial_no" and "serial no" gave no hit.
#[test]
fn serial_no_is_found_as_serial_number_is() {
    assert_eq!(
        kinds(r#""serial_no": "FF0123456789""#, &[]),
        vec![Kind::Serial]
    );
    assert_eq!(kinds("serial no: AB12-3456", &[]), vec![Kind::Serial]);
    assert!(kinds("serial no", &[]).is_empty());
}

/// Fails on the old code: any three-part capitalised backslash text counted as an instance serial.
#[test]
fn only_real_device_instance_ids_are_serials_not_other_backslash_text() {
    for quiet in [
        r"ROOT\HIDCLASS\0000",
        r"SWD\MMDEVAPI\{0.0.0.00000000}.{abcdef12-3456}",
        r"HKLM\SYSTEM\CurrentControlSet\Services\HidHide",
        r"DCS\Config\Input\joystick",
    ] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
    // Guard: real ones are still found.
    assert_eq!(
        kinds(r"Stick (HID\VID_3344&PID_412F\FF0123456789)", &[]),
        vec![Kind::Serial]
    );
}

/// Fails on the old code: "version" joined to a word did not count, so these were addresses.
#[test]
fn a_word_that_ends_in_version_counts_but_conversion_does_not() {
    for line in [
        "DriverVersion 2.1.9.1",
        r#""programVersion": "1.4.0.2""#,
        "fileversion=3.1.2.9",
    ] {
        assert!(kinds(line, &[]).is_empty(), "{line}");
    }
    assert_eq!(
        kinds("conversion 10.1.2.3", &[]),
        vec![Kind::NetworkAddress]
    );
}

/// Fails on the old code: hex words around `::` were IPv6, and "fd12::5." at a sentence end was missed.
#[test]
fn hex_words_around_double_colon_are_not_ipv6_but_a_sentence_end_address_is() {
    for quiet in ["see ab::cd here", "dead::beef", "ns::face"] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
    for line in [
        "blocked fd12::5.",
        "peer fd12::5. Next",
        "from 2001:db8::1.",
    ] {
        assert_eq!(kinds(line, &[]), vec![Kind::NetworkAddress], "{line}");
    }
}

/// Fails on the old code: a word ending in "version" (inversion) hid the address after it.
#[test]
fn only_words_that_name_a_version_exempt_an_address() {
    assert_eq!(
        kinds("the inversion 10.0.0.5", &[]),
        vec![Kind::NetworkAddress]
    );
    assert_eq!(
        kinds("Subversion 10.0.0.5", &[]),
        vec![Kind::NetworkAddress]
    );
    assert!(kinds("file_version 3.1.2.9", &[]).is_empty());
}

/// Fails on the old code: a compressed address of letters only was no longer flagged.
#[test]
fn a_compressed_letters_only_address_is_flagged() {
    assert_eq!(
        kinds("peer fdab:cdef:abcd::beef up", &[]),
        vec![Kind::NetworkAddress]
    );
    for quiet in ["see ab::cd here", "dead::beef", "ns::face"] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
}

// ---------------------------------------------------------------- after the checkpoint (FX-PRIV)

/// Fails on the old code: the character after the folder's name only had to be no letter or
/// digit, so the `.` of `Windows.old` (the old user's files) and of `Program Files.bak` passed.
#[test]
fn an_allowed_folder_is_not_a_prefix_of_a_longer_folder_name() {
    let allowed = vec![
        PathBuf::from(r"C:\Windows"),
        PathBuf::from(r"C:\Program Files"),
    ];
    assert_eq!(
        kinds(r"C:\Windows.old\Users\<user name>\Desktop\x", &allowed),
        vec![Kind::FullPath]
    );
    assert_eq!(
        kinds(r"C:\Program Files.bak\Secret", &allowed),
        vec![Kind::FullPath]
    );
    assert!(kinds(r"C:\Windows\System32\hid.dll", &allowed).is_empty());
    assert!(kinds(r"C:\Windows.", &allowed).is_empty());
    assert!(kinds(r"C:\Program Files", &allowed).is_empty());
}

/// Fails on today's code: an allowed folder followed by text was read as a longer path, so a
/// sentence that names the folder was a finding (01 S240 only asks for longer folder names).
#[test]
fn an_allowed_folder_followed_by_text_is_still_that_folder() {
    let allowed = vec![
        PathBuf::from(r"C:\Windows"),
        PathBuf::from(r"C:\Program Files"),
    ];
    for line in [
        r"C:\Windows in 3 ms",
        r"(C:\Windows)",
        r"C:\Program Files: 2 files",
        r"C:\Windows, then more",
    ] {
        assert!(kinds(line, &allowed).is_empty(), "{line}");
    }
    assert_eq!(kinds(r"C:\WindowsX\a", &allowed), vec![Kind::FullPath]);
}

/// Fails on the old code: `(user)` is one placeholder character after the scrub and the local
/// part of an email did not take it.
#[test]
fn a_scrubbed_local_part_is_still_an_email() {
    assert_eq!(kinds("(user)@williamsonfamily.net", &[]), vec![Kind::Email]);
    assert!(kinds("(user) wrote", &[]).is_empty());
}

/// Fails on the old code: `computer_names_with` did not exist (it does not compile there), and
/// with only the 15-character short name the text kept `RIG`.
#[test]
fn the_dns_host_name_is_scrubbed_before_the_short_one() {
    let names = computer_names_with("STACIES-GAMING-", Some("STACIES-GAMING-RIG"));
    assert_eq!(names[0], "STACIES-GAMING-RIG");
    assert_eq!(
        scrub_computer("host STACIES-GAMING-RIG.local", &names),
        "host <computer name>.local"
    );
    // Guard: the same name twice is one entry; a one-character name is left out.
    assert_eq!(computer_names_with("ZEDS-PC", Some("zeds-pc")), ["ZEDS-PC"]);
    assert!(computer_names_with("X", None).is_empty());
}

/// Fails on the old code: the IPv6 scan and the MAC scan each counted the same eight bytes.
#[test]
fn an_eight_group_hex_run_is_one_address_not_two() {
    assert_eq!(
        kinds("ab:cd:ef:01:23:45:67:89", &[]),
        vec![Kind::NetworkAddress]
    );
    assert_eq!(kinds("00:1a:2b:3c:4d:5e", &[]), vec![Kind::NetworkAddress]);
}

/// Fails on the old code: `=` did not end a token, the bus was read in capitals only and the
/// full stop after "no" was not a separator.
#[test]
fn instance_serials_after_an_equals_sign_or_in_lower_case_are_found() {
    for text in [
        r"usb_id=USB\VID_3344&PID_412F\FF0123456789",
        r"usb\vid_3344&pid_412f\ff0123456789",
        "serial no. 123456",
    ] {
        assert_eq!(kinds(text, &[]), vec![Kind::Serial], "{text}");
    }
    for quiet in [
        r"ROOT\HIDCLASS\0000",
        r"hkey\system\x",
        r"usb\vid_3344&pid_412f\7&2a3b4c&0&3",
    ] {
        assert!(kinds(quiet, &[]).is_empty(), "{quiet}");
    }
}

/// Fails on the old code: `allowed_keys_with` did not exist (it does not compile there), and
/// the 8.3 form was never compared, so `C:\PROGRA~1\...` was a full path.
#[test]
fn the_short_form_of_an_allowed_folder_is_allowed_too() {
    let folder = vec![PathBuf::from(r"C:\Program Files")];
    let keys = allowed_keys_with(&folder, &[], &[], &|p| {
        (p == r"C:\Program Files").then(|| r"C:\PROGRA~1".to_owned())
    });
    let line: Vec<char> = r"C:\PROGRA~1\vJoy\x64\vJoyInterface.dll".chars().collect();
    let mut found = Vec::new();
    path_hits(&line, &keys, &mut found);
    assert!(found.is_empty(), "{keys:?}");
    // Guard: with no short form the same line is a full path.
    let plain = allowed_keys_with(&folder, &[], &[], &|_| None);
    path_hits(&line, &plain, &mut found);
    assert_eq!(found, vec![Kind::FullPath]);
}
