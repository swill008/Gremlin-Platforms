// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the device history (02 S154). None of them can compile on the code before the
//! history existed: there was no `device_history` module, no file and no recorder.

use super::*;

use std::fs;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;

/// A temp folder that goes when the test ends.
struct TempDir(PathBuf);

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp(tag: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!("gremlin-devhist-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    TempDir(dir)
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
    let size = fs::metadata(start_records::path(&dir, Record::DeviceHistory))
        .unwrap()
        .len();
    rec.update(vec![dev(1)]);
    assert_eq!(
        fs::metadata(start_records::path(&dir, Record::DeviceHistory))
            .unwrap()
            .len(),
        size
    );
}

// Fails on the old code: no function wrote a time in this form.
#[test]
fn times_are_written_in_utc_from_the_program_clock() {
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

// Fails on the old code: `Seen::line` ended with a newline that `start_records::append`
// turned into a space, so every history line ended in a space (02 S154).
#[test]
fn no_history_line_ends_in_a_space() {
    let dir = temp("space");
    let rec = recorder(&dir);
    rec.update(vec![dev(1)]);
    rec.update(vec![dev(1), dev(2)]);
    rec.update(vec![dev(1)]);
    let text = fs::read_to_string(start_records::path(&dir, Record::DeviceHistory)).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert!(
        text.lines().all(|l| !l.ends_with(' ') && l.ends_with('}')),
        "{text:?}"
    );
}

// Fails on the old code: no reader of the file existed.
#[test]
fn reading_skips_a_line_that_is_not_json_and_a_missing_file_is_empty() {
    let dir = temp("read");
    assert_eq!(read(&dir), (Vec::new(), 0));
    fs::write(
        start_records::path(&dir, Record::DeviceHistory),
        "{\"change\":\"arrived\"}\nnot json\n{\"change\":\"removed\"}\n",
    )
    .unwrap();
    let (lines, bytes) = read(&dir);
    assert_eq!(lines.len(), 2);
    assert_eq!(bytes, 51);
}

fn raw(name: &str) -> DeviceInfo {
    DeviceInfo {
        guid: "00000000-0000-0000-0000-000000000001".to_owned(),
        name: name.to_owned(),
        vendor_id: 0x231D,
        product_id: 0x0200,
        axes: Vec::new(),
        axis_lookup: Vec::new(),
        button_count: 0,
        hat_count: 0,
        vjoy_id: 0,
    }
}

// Fails on the old code: `Seen::of` wrote the driver's padded name as it came (02 S151, S154):
// " VKBsim Gladiator EVO R  " kept its padding.
#[test]
fn a_device_is_written_under_the_naming_rule_not_the_drivers_padding() {
    let driver = raw(" VKBSim NXT  SEM THQ FSM.GA ");
    assert_eq!(
        Seen::of(&driver, String::new()).name,
        "VKBSim NXT SEM THQ FSM.GA"
    );
    assert_eq!(
        Seen::of(&driver, " VKBsim Gladiator EVO R  ".to_owned()).name,
        "VKBsim Gladiator EVO R"
    );
}

// Fails on the old code: the fallback was tested on the raw shown name, so a spaces-only shown
// name was cleaned to "" and written as "" (02 S151: clean, then the driver's name, then
// "Unnamed device").
#[test]
fn a_spaces_only_shown_name_falls_back_to_the_driver_then_unnamed() {
    let driver = raw(" VKB  Gladiator ");
    assert_eq!(Seen::of(&driver, "   ".to_owned()).name, "VKB Gladiator");
    assert_eq!(
        Seen::of(&raw("  "), "\t ".to_owned()).name,
        "Unnamed device"
    );
}
