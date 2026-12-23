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
