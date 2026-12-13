// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `gremlin/process_monitor.py` `list_current_processes`
//! (J3 checklist item 3). Golden: `test/golden_files/parity2_expected.json`
//! (`make_parity2_expected.py` calls the Python function with a fake process list and
//! records its result: `os.path.normpath`, `\` to `/`, `sorted(set(...))`).
//!
//! Not covered: `ProcessMonitor` (the foreground-window loop and `QueryFullProcessImageNameW`
//! need the OS; its path rule is the same normalisation) and the WMI read itself.

use std::collections::HashSet;

use super::*;

struct Listed(Vec<String>);

impl ProcessSource for Listed {
    fn processes(&self, _wanted: Option<&HashSet<String>>) -> Vec<Program> {
        self.0.iter().map(|p| (p.clone(), None)).collect()
    }
}

#[test]
fn the_process_list_matches_python_for_a_mixed_set_of_paths() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_owned())
            .collect()
    };
    let input = strings(&all["process_list"]["input"]);
    let want = strings(&all["process_list"]["output"]);
    let list = ProgramProcesses {
        source: Box::new(Listed(input)),
    };
    assert_eq!(list.processes(), want);
}
