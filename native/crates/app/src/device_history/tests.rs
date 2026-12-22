// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the device history (02 S154). None of them can compile on the code before the
//! history existed: there was no `device_history` module, no file and no recorder.

use super::*;

use std::fs;
use std::time::Duration;

use gremlin_core::clock::VirtualClock;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-devhist-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// 2000-02-29 00:00:00 UTC.
fn start() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(951_782_400)
}

fn recorder(dir: &Path) -> Recorder {
    Recorder::new(dir, Arc::new(VirtualClock::new(start(), Duration::ZERO)))
}

fn dev(n: u32) -> Seen {
    Seen {
        ids: format!("00000000-0000-0000-0000-{n:012}"),
        name: format!("Stick {n}"),
        vendor_id: 0x044F,
        product_id: 0x0400 + n,
        kind: "physical",
    }
}

fn changes(dir: &Path) -> Vec<(String, String)> {
    read(dir)
        .0
        .iter()
        .map(|l| {
            (
                l["change"].as_str().unwrap().to_owned(),
                l["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn pair(change: &str, name: &str) -> (String, String) {
    (change.to_owned(), name.to_owned())
}

// Fails on the old code: no device history existed (no module, so it does not compile).
#[test]
fn the_first_list_is_written_as_present_at_start() {
    let dir = temp("start");
    let rec = recorder(&dir);
    rec.update(vec![dev(2), dev(1)]);
    assert_eq!(
        changes(&dir),
        vec![pair(PRESENT, "Stick 1"), pair(PRESENT, "Stick 2")]
    );
    let line = &read(&dir).0[0];
    assert_eq!(line["time"], "2000-02-29T00:00:00Z");
    assert_eq!(line["vendor_id"], "044F");
    assert_eq!(line["product_id"], "0401");
    assert_eq!(line["kind"], "physical");
    assert_eq!(line["ids"], "00000000-0000-0000-0000-000000000001");
}

// Fails on the old code: a plug and an unplug left no line anywhere (02 S154).
#[test]
fn a_plug_and_an_unplug_write_two_lines() {
    let dir = temp("plug");
    let rec = recorder(&dir);
    rec.update(vec![dev(1)]);
    rec.update(vec![dev(1), dev(2)]);
    rec.update(vec![dev(1)]);
    assert_eq!(
        changes(&dir),
        vec![
            pair(PRESENT, "Stick 1"),
            pair(ARRIVED, "Stick 2"),
            pair(REMOVED, "Stick 2")
        ]
    );
}

// Fails on the old code: no recorder, so nothing could be told "no change".
#[test]
fn a_list_that_did_not_change_writes_nothing() {
    let dir = temp("same");
    let rec = recorder(&dir);
    rec.update(vec![dev(1)]);
    let size = fs::metadata(dir.join(FILE)).unwrap().len();
    rec.update(vec![dev(1)]);
    assert_eq!(fs::metadata(dir.join(FILE)).unwrap().len(), size);
}

// Fails on the old code: no file, so nothing was capped.
#[test]
fn past_the_shared_cap_the_oldest_lines_go() {
    let dir = temp("cap");
    // The other file takes 4 KB of the 20 KB, so this file keeps at most 16 KB.
    fs::write(dir.join(OTHER_FILE), vec![b'x'; 4 * 1024]).unwrap();
    let rec = recorder(&dir).with_cap(20 * 1024);
    for n in 1..=300 {
        rec.update(vec![dev(n)]);
    }
    let size = fs::metadata(dir.join(FILE)).unwrap().len();
    assert!(size <= 16 * 1024, "{size} bytes");
    assert!(
        size > 8 * 1024,
        "{size} bytes: lines went that should have stayed"
    );
    let (lines, bytes) = read(&dir);
    assert_eq!(bytes, size);
    // Every kept line is whole; the oldest are gone and the newest stays.
    let all = fs::read_to_string(dir.join(FILE)).unwrap();
    assert_eq!(all.lines().count(), lines.len());
    assert_ne!(lines[0]["name"], "Stick 1");
    // The last list wrote "Stick 300 arrived", then "Stick 299 removed".
    let tail: Vec<(&str, &str)> = lines[lines.len() - 2..]
        .iter()
        .map(|l| (l["change"].as_str().unwrap(), l["name"].as_str().unwrap()))
        .collect();
    assert_eq!(tail, vec![(ARRIVED, "Stick 300"), (REMOVED, "Stick 299")]);
}

// Fails on the old code: no file, so no floor either.
#[test]
fn a_large_other_file_cannot_empty_the_history() {
    let dir = temp("floor");
    fs::write(dir.join(OTHER_FILE), vec![b'x'; 30 * 1024]).unwrap();
    let rec = recorder(&dir).with_cap(20 * 1024);
    for n in 1..=300 {
        rec.update(vec![dev(n)]);
    }
    let size = fs::metadata(dir.join(FILE)).unwrap().len();
    assert!(size <= MIN_BUDGET, "{size} bytes");
    assert!(size > MIN_BUDGET / 2, "{size} bytes");
}

// Fails on the old code: no function wrote a time in this form.
#[test]
fn times_are_written_in_utc_from_the_program_clock() {
    assert_eq!(iso_utc(UNIX_EPOCH), "1970-01-01T00:00:00Z");
    assert_eq!(iso_utc(start()), "2000-02-29T00:00:00Z");
    let dir = temp("clock");
    let clock = Arc::new(VirtualClock::new(start(), Duration::ZERO));
    let rec = Recorder::new(&dir, clock.clone());
    rec.update(vec![dev(1)]);
    let _ = clock.step(Duration::from_secs(3 * 3600 + 5 * 60 + 9));
    rec.update(vec![]);
    let (lines, _) = read(&dir);
    assert_eq!(lines[1]["time"], "2000-02-29T03:05:09Z");
    assert_eq!(lines[1]["change"], REMOVED);
}

// Fails on the old code: no reader of the file existed.
#[test]
fn reading_skips_a_line_that_is_not_json_and_a_missing_file_is_empty() {
    let dir = temp("read");
    assert_eq!(read(&dir), (Vec::new(), 0));
    fs::write(
        dir.join(FILE),
        "{\"change\":\"arrived\"}\nnot json\n{\"change\":\"removed\"}\n",
    )
    .unwrap();
    let (lines, bytes) = read(&dir);
    assert_eq!(lines.len(), 2);
    assert_eq!(bytes, 51);
}
