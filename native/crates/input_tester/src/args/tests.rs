// SPDX-License-Identifier: GPL-3.0-only

//! The tester's command line (02 S155).

use super::*;

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn reads_both_forms_and_ignores_the_rest() {
    assert_eq!(gremlin_dir(&v(&[])), None);
    assert_eq!(gremlin_dir(&v(&["--other"])), None);
    assert_eq!(
        gremlin_dir(&v(&["--gremlin-dir", "C:/g", "x"])),
        Some("C:/g".to_owned())
    );
    assert_eq!(
        gremlin_dir(&v(&["--gremlin-dir=C:/g"])),
        Some("C:/g".to_owned())
    );
    assert_eq!(
        gremlin_dir(&v(&["--gremlin-dir", "a", "--gremlin-dir=b"])),
        Some("b".to_owned())
    );
    assert_eq!(gremlin_dir(&v(&["--gremlin-dir"])), None);
}

// 02 S155: the tester reads the flags the program passes on, and its own `--memory-lines`.
// Fails on the old code: the reader ignored everything but `--gremlin-dir` (no `TesterArgs`;
// does not compile).
#[test]
fn reads_the_shared_flags_the_program_passes_on() {
    let read = TesterArgs::read(&v(&[
        "--gremlin-dir",
        r"E:\h\Gremlin Platforms",
        "--qml-debug",
        "--qml-census",
        "--test-home",
        r"E:\h",
        "--memory-lines",
    ]));
    assert_eq!(read.gremlin_dir.as_deref(), Some(r"E:\h\Gremlin Platforms"));
    assert!(read.tools.qml_debug.is_some());
    assert!(read.tools.qml_census && read.tools.memory_lines);
    assert!(read.tools.refused.is_empty(), "{:?}", read.tools.refused);
    // Without a flag, nothing changes (setting 15).
    let plain = TesterArgs::read(&v(&["--gremlin-dir", r"E:\g"]));
    assert_eq!(plain.tools, gremlin_core::tool_flags::ToolFlags::default());
}

// 02 S155: `--test-home` gives the tester the test copy's user folder only; `--gremlin-dir`
// still names the data folder when both are given. Fails on the old code: `--test-home` was
// ignored, so a tester started with it alone was a plain tester.
#[test]
fn the_test_home_is_the_user_folder_when_no_data_folder_is_named() {
    assert_eq!(
        gremlin_dir(&v(&["--test-home", r"E:\RustBuild\mem\x"])),
        Some(r"E:\RustBuild\mem\x\Gremlin Platforms".to_owned())
    );
    assert_eq!(
        gremlin_dir(&v(&["--gremlin-dir", r"E:\d", "--test-home", r"E:\h"])),
        Some(r"E:\d".to_owned())
    );
    // A relative test home is refused, as the program refuses it.
    assert_eq!(gremlin_dir(&v(&["--test-home", "home"])), None);
}

// 02 S116, S106, S107 (question 14 a, D-TESTERLOG): `--tester-root` names the folder whose
// `tester\` holds tester.log, expected.json and result.json; `--gremlin-dir` stays the user
// folder. Without `--tester-root` it is the user folder (the data folder not moved). Fails on
// the old code: there was no `--tester-root` (no `tester_root`, does not compile), so the log
// was always under the `--gremlin-dir` folder.
#[test]
fn tester_root_overrides_the_gremlin_dir_for_the_log() {
    let both = TesterArgs::read(&v(&[
        "--gremlin-dir",
        r"C:\u\Gremlin Platforms",
        "--tester-root",
        r"E:\moved",
    ]));
    assert_eq!(
        both.user_folder().as_deref(),
        Some(r"C:\u\Gremlin Platforms")
    );
    assert_eq!(both.tester_root().as_deref(), Some(r"E:\moved"));
    assert_eq!(
        crate::log::log_path(std::path::Path::new(r"E:\moved")),
        std::path::Path::new(r"E:\moved\tester\tester.log")
    );
    assert!(both.tools.refused.is_empty(), "{:?}", both.tools.refused);
    let inline = TesterArgs::read(&v(&["--gremlin-dir=C:/u", "--tester-root=E:/d"]));
    assert_eq!(inline.tester_root().as_deref(), Some("E:/d"));
    // Not moved: the user folder.
    let one = TesterArgs::read(&v(&["--gremlin-dir", r"C:\u"]));
    assert_eq!(one.tester_root().as_deref(), Some(r"C:\u"));
    let home = TesterArgs::read(&v(&["--test-home", r"E:\h"]));
    assert_eq!(
        home.tester_root().as_deref(),
        Some(r"E:\h\Gremlin Platforms")
    );
    // A plain tester has neither.
    let plain = TesterArgs::read(&v(&[]));
    assert_eq!((plain.user_folder(), plain.tester_root()), (None, None));
}
