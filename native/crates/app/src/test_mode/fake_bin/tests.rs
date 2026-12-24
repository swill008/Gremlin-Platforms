// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's Recycle Bin over temporary homes (W-13). Nothing here reaches the real Recycle
//! Bin or the user's own folders. Every test fails on the old code: there is no fake bin (test
//! mode's Recycle Bin was the real port, refusing).

use super::*;
use crate::test_mode::snapshots::TEST_HOME_MARKER;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fake-bin-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A marked test home in `dir`.
fn marked(dir: &Path) -> PathBuf {
    let home = dir.join("home");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join(TEST_HOME_MARKER), b"").unwrap();
    home
}

/// Guard 2: the fake can only be made, and so only switched on, over a home that passed the
/// marker check; an unmarked home is refused and nothing is made in it. (By construction too:
/// [`FakeBin::over`] is its only maker and runs `check_marked` first.)
#[test]
fn an_unmarked_home_cannot_switch_the_fake_on() {
    let dir = temp("unmarked");
    let home = dir.join("home");
    fs::create_dir_all(&home).unwrap();
    let why = FakeBin::over(&home).unwrap_err();
    assert!(why.contains(TEST_HOME_MARKER), "{why}");
    assert!(switch_on(&home).is_err());
    if let Some(bin) = on() {
        assert_ne!(bin.home, home, "an unmarked home was switched on");
    }
    assert!(!home.join(FOLDER).exists());
    let _ = fs::remove_dir_all(&dir);
}

/// Guard 1: a path outside the marked test home is refused, with a log line, and nothing moves;
/// so are the home itself, its marker and the fake's own folder.
#[test]
fn a_path_outside_the_test_home_is_refused_and_nothing_moves() {
    let dir = temp("outside");
    let home = marked(&dir);
    let bin = FakeBin::over(&home).unwrap();
    let outside = dir.join("elsewhere");
    fs::create_dir_all(&outside).unwrap();
    let file = outside.join("keep.txt");
    fs::write(&file, b"x").unwrap();
    // A path that only looks inside: `..` leads out of the home.
    let sneaky = home.join("..").join("elsewhere").join("keep.txt");
    for path in [
        file.clone(),
        outside.clone(),
        sneaky,
        home.clone(),
        home.join(TEST_HOME_MARKER),
    ] {
        let why = bin.recycle(&path).unwrap_err();
        assert!(why.contains("only what is inside the test home"), "{why}");
    }
    fs::create_dir_all(bin.folder()).unwrap();
    assert!(bin.recycle(&bin.folder()).is_err());
    assert!(file.is_file(), "a refused path moved");
    assert!(home.join(TEST_HOME_MARKER).is_file());
    assert!(bin.sent().is_empty());
    assert_eq!(fs::read_dir(bin.folder()).unwrap().count(), 0);
    let _ = fs::remove_dir_all(&dir);
}

/// A folder and a file inside the home move into `<home>\Recycle Bin` and are recorded, in
/// order, with the paths as given.
#[test]
fn what_is_inside_the_home_moves_into_its_recycle_bin_and_is_recorded() {
    let dir = temp("inside");
    let home = marked(&dir);
    let bin = FakeBin::over(&home).unwrap();
    let old = home.join("Gremlin Platforms").join("Old layout");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("a.xml"), b"<profile/>").unwrap();
    let log = home.join("Gremlin Platforms").join("system.log");
    fs::write(&log, b"line").unwrap();
    bin.recycle(&old).unwrap();
    bin.recycle(&log).unwrap();
    assert!(!old.exists() && !log.exists());
    let sent = bin.sent();
    assert_eq!(
        sent,
        vec![
            Sent {
                path: old,
                kept: home.join(FOLDER).join("1 Old layout"),
            },
            Sent {
                path: log,
                kept: home.join(FOLDER).join("2 system.log"),
            },
        ]
    );
    assert!(sent[0].kept.join("a.xml").is_file());
    assert_eq!(fs::read(&sent[1].kept).unwrap(), b"line");
    let _ = fs::remove_dir_all(&dir);
}

/// A later start over the same test home (its count begins again at 1) numbers on from what is
/// already in the fake's folder, so an item of the same name never replaces an earlier one.
/// Fails on the old code: the second start's `system.log` was kept as `1 system.log` too, over the
/// first start's.
#[test]
fn a_later_start_over_the_same_home_never_replaces_an_earlier_item() {
    let dir = temp("restart");
    let home = marked(&dir);
    let log = home.join("system.log");
    fs::write(&log, b"first start").unwrap();
    FakeBin::over(&home).unwrap().recycle(&log).unwrap();
    // The program started again over the same home: a new fake, counting from nothing.
    fs::write(&log, b"second start").unwrap();
    let again = FakeBin::over(&home).unwrap();
    again.recycle(&log).unwrap();
    let first = home.join(FOLDER).join("1 system.log");
    let second = home.join(FOLDER).join("2 system.log");
    assert_eq!(fs::read(&first).unwrap(), b"first start");
    assert_eq!(fs::read(&second).unwrap(), b"second start");
    assert_eq!(again.sent()[0].kept, second);
    let _ = fs::remove_dir_all(&dir);
}

/// The switch is one-way and keeps its home: switching on again over it is a no-op, over another
/// marked home it is refused and the first stays.
#[test]
fn the_switch_is_one_way_and_keeps_its_home() {
    let first = test_bin();
    let dir = temp("second");
    let other = marked(&dir);
    assert!(switch_on(&first.home).is_ok());
    let why = switch_on(&other).unwrap_err();
    assert!(why.contains("already on"), "{why}");
    assert!(std::ptr::eq(on().unwrap(), first));
    let _ = fs::remove_dir_all(&dir);
}

/// `test.recycle_bin` (test mode's calls, over the fakes) answers what the fake was given and
/// where each is now. Fails on the old code: the call did not exist.
#[test]
fn test_recycle_bin_answers_what_the_fake_was_given() {
    let bin = test_bin();
    let dir = bin.folder().parent().unwrap().join("fake-bin-call");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("old.log");
    fs::write(&file, b"x").unwrap();
    bin.recycle(&file).unwrap();
    let (engine, engine_dir) = crate::test_mode::tests::engine("fake-bin-call");
    let api = crate::test_mode::calls::control_api(&engine, "test");
    let reply = api.dispatch("test.recycle_bin", Some(&serde_json::json!({})));
    let r = &reply["result"];
    assert_eq!(r["on"], serde_json::json!(true), "{reply}");
    assert_eq!(
        r["folder"],
        serde_json::json!(bin.folder().display().to_string())
    );
    let row = r["sent"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["path"] == serde_json::json!(file.display().to_string()))
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(PathBuf::from(row["kept"].as_str().unwrap()).is_file());
    engine.shutdown();
    let _ = fs::remove_dir_all(&engine_dir);
    let _ = fs::remove_dir_all(&dir);
}
