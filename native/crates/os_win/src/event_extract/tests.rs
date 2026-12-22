// SPDX-License-Identifier: GPL-3.0-only

//! The Windows error extract over a fake Event Log (01 S239). Every test fails on the old code:
//! the module did not exist, so none of it compiles there.

use std::sync::Mutex;

use super::*;
use crate::diagnostics;

/// 2026-12-22T12:00:00Z.
const NOW: i64 = 1_797_940_800;

/// A fake Event Log: the XML per channel, the dump files, and the queries it was asked.
#[derive(Default)]
struct Fake {
    application: Vec<String>,
    system: Vec<String>,
    dumps: Vec<(String, i64)>,
    fail: Vec<&'static str>,
    asked: Mutex<Vec<(String, String)>>,
}

impl EventSource for Fake {
    fn events(&self, channel: &str, xpath: &str, _max: usize) -> Result<Vec<String>, String> {
        self.asked
            .lock()
            .unwrap()
            .push((channel.to_owned(), xpath.to_owned()));
        if self.fail.contains(&channel) {
            return Err("access denied".to_owned());
        }
        Ok(if channel == "Application" {
            self.application.clone()
        } else {
            self.system.clone()
        })
    }
    fn dump_files(&self, since_secs: i64) -> Vec<(String, i64)> {
        self.dumps
            .iter()
            .filter(|(_, t)| *t >= since_secs)
            .cloned()
            .collect()
    }
}

/// One rendered event as the Event Log gives it.
fn xml(provider: &str, id: u32, level: u32, secs: i64, data: &str) -> String {
    format!(
        "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
         <Provider Name='{provider}' Guid='{{x}}'/><EventID Qualifiers='0'>{id}</EventID>\
         <Level>{level}</Level><TimeCreated SystemTime='{}.1234567Z'/></System>\
         <EventData><Data Name='p'>{data}</Data></EventData></Event>",
        &iso_time(secs)[..19]
    )
}

fn user_scrub(text: &str) -> String {
    diagnostics::scrub(text, &["Stacie".to_owned()])
}

fn read(fake: &Fake, limit: usize) -> Result<Vec<EventEntry>, String> {
    read_from(fake, NOW, DAYS, limit, &user_scrub)
}

#[test]
fn a_display_driver_reset_is_answered_with_the_user_name_replaced() {
    let fake = Fake {
        system: vec![xml(
            "Display",
            4101,
            3,
            NOW - 3600,
            "Display driver nvlddmkm stopped responding; log C:\\Users\\Stacie\\AppData\\Local\\x.log",
        )],
        ..Fake::default()
    };
    let list = read(&fake, 200).unwrap();
    assert_eq!(list.len(), 1);
    let e = &list[0];
    assert_eq!(
        (e.source.as_str(), e.id, e.level.as_str()),
        ("Display", 4101, "warning")
    );
    assert_eq!(e.time, iso_time(NOW - 3600));
    assert!(e.text.contains("<user name>"), "{}", e.text);
    assert!(!e.text.contains("Stacie"), "{}", e.text);
}

#[test]
fn a_device_instance_serial_becomes_serial() {
    let fake = Fake {
        system: vec![xml(
            "Microsoft-Windows-Kernel-PnP",
            410,
            4,
            NOW - 60,
            "Device HID\\VID_046D&PID_C52B\\7&2A1B3C4D&0&0000 was started (vJoy)",
        )],
        ..Fake::default()
    };
    let list = read(&fake, 200).unwrap();
    assert_eq!(list.len(), 1);
    assert!(
        list[0].text.contains("HID\\VID_046D&PID_C52B\\<serial>"),
        "{}",
        list[0].text
    );
    assert!(!list[0].text.contains("2A1B3C4D"), "{}", list[0].text);
    assert_eq!(
        scrub_serials("USB\\VID_1&PID_2\\ABC123, C:\\Windows\\a\\b"),
        "USB\\VID_1&PID_2\\<serial>, C:\\Windows\\a\\b"
    );
}

#[test]
fn only_the_listed_events_are_taken() {
    let fake = Fake {
        application: vec![
            xml(
                "Application Error",
                1000,
                2,
                NOW - 10,
                "Faulting application gremlin_platforms.exe",
            ),
            xml(
                "Application Error",
                1000,
                2,
                NOW - 20,
                "Faulting application notepad.exe",
            ),
        ],
        system: vec![
            // A USB memory stick is not a HID or game device (setting 41 a).
            xml(
                "Microsoft-Windows-Kernel-PnP",
                410,
                4,
                NOW - 30,
                "Device USB\\VID_1&PID_2\\A was started",
            ),
            xml(
                "Service Control Manager",
                7000,
                2,
                NOW - 40,
                "The vjoy service failed to start",
            ),
            xml(
                "Service Control Manager",
                7000,
                2,
                NOW - 50,
                "The Spooler service failed to start",
            ),
            xml(
                "Microsoft-Windows-WindowsUpdateClient",
                19,
                4,
                NOW - 60,
                "Installation Successful: KB1",
            ),
            xml(
                "BugCheck",
                1001,
                2,
                NOW - 70,
                "The computer has rebooted from a bugcheck",
            ),
            xml("Some Other Source", 4101, 2, NOW - 80, "no"),
        ],
        ..Fake::default()
    };
    let list = read(&fake, 200).unwrap();
    let texts: Vec<&str> = list.iter().map(|e| e.text.as_str()).collect();
    assert_eq!(list.len(), 4, "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("gremlin_platforms.exe")));
    assert!(texts.iter().any(|t| t.contains("vjoy")));
    assert!(texts.iter().any(|t| t.contains("KB1")));
    assert!(texts.iter().any(|t| t.contains("bugcheck")));
}

#[test]
fn entries_are_newest_first_capped_and_cut_to_the_window() {
    let mut system = Vec::new();
    for n in 0..10 {
        system.push(xml("Display", 4101, 3, NOW - 100 * (n + 1), "reset"));
    }
    system.push(xml("Display", 4101, 3, NOW - 8 * 86_400, "too old"));
    let fake = Fake {
        system,
        ..Fake::default()
    };
    let list = read(&fake, 5).unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0].time, iso_time(NOW - 100));
    assert!(list.windows(2).all(|w| w[0].time >= w[1].time));
    assert!(read(&fake, 200)
        .unwrap()
        .iter()
        .all(|e| e.text != "too old"));
    let long = Fake {
        system: vec![xml("Display", 4101, 3, NOW - 1, &"x".repeat(900))],
        ..Fake::default()
    };
    assert_eq!(read(&long, 200).unwrap()[0].text.chars().count(), TEXT_MAX);
}

#[test]
fn one_unreadable_channel_is_skipped_and_all_unreadable_is_an_error() {
    let one = Fake {
        system: vec![xml("Display", 4101, 3, NOW - 1, "reset")],
        fail: vec!["Application"],
        ..Fake::default()
    };
    assert_eq!(read(&one, 200).unwrap().len(), 1);
    let all = Fake {
        fail: vec!["Application", "System"],
        ..Fake::default()
    };
    let error = read(&all, 200).unwrap_err();
    assert!(
        error.contains("access denied") && error.contains("System"),
        "{error}"
    );
}

#[test]
fn crash_dump_files_are_listed_by_name_and_date_only() {
    let fake = Fake {
        dumps: vec![
            ("122226-1234-01.dmp".to_owned(), NOW - 500),
            ("old.dmp".to_owned(), NOW - 30 * 86_400),
        ],
        ..Fake::default()
    };
    let list = read(&fake, 200).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].source, "Crash dump file");
    assert_eq!(list[0].text, "122226-1234-01.dmp");
    assert_eq!(list[0].time, iso_time(NOW - 500));
}

#[test]
fn the_query_asks_only_for_the_listed_events_since_the_window_start() {
    let fake = Fake::default();
    read(&fake, 200).unwrap();
    let asked = fake.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    let system = &asked.iter().find(|(c, _)| c == "System").unwrap().1;
    assert!(
        system.contains("Provider[@Name='Display'] and (EventID=4101)"),
        "{system}"
    );
    assert!(system.contains(&format!(
        "@SystemTime>='{}'",
        iso::format_query(NOW - 7 * 86_400)
    )));
    assert!(!system.contains("Application Error"), "{system}");
}

#[test]
fn the_computer_name_is_replaced_as_a_whole_word_only() {
    assert_eq!(
        scrub_computer(
            "on STACIE-PC and stacie-pcx and \\\\Stacie-PC\\share",
            "Stacie-PC"
        ),
        "on <computer name> and stacie-pcx and \\\\<computer name>\\share"
    );
    assert_eq!(scrub_computer("same", ""), "same");
}

#[test]
fn the_part_text_lists_the_entries_or_says_none() {
    assert!(part_text(&[]).contains("none"));
    let text = part_text(&[EventEntry {
        time: "2026-12-22T10:00:00Z".to_owned(),
        source: "Display".to_owned(),
        id: 4101,
        level: "warning".to_owned(),
        text: "reset".to_owned(),
    }]);
    assert!(text.starts_with("Windows errors: 1 entries"), "{text}");
    assert!(
        text.contains("2026-12-22T10:00:00Z  warning  Display 4101  reset"),
        "{text}"
    );
}

#[test]
fn times_round_trip_as_text() {
    assert_eq!(iso_time(0), "1970-01-01T00:00:00Z");
    assert_eq!(parse_iso(&iso_time(NOW)), Some(NOW));
    assert_eq!(parse_iso("2026-12-22"), Some(NOW - 12 * 3600));
    assert_eq!(parse_iso("2026-12-22T12:00:00.5Z"), Some(NOW));
    assert_eq!(parse_iso("yesterday"), None);
    assert_eq!(parse_iso("2026-13-01"), None);
}
