// SPDX-License-Identifier: GPL-3.0-only

//! Driver state reads (01 S237). New with the module; fakes only, no real read.

use super::*;
use std::collections::HashMap;

#[derive(Default)]
struct Fake {
    services: HashMap<&'static str, &'static str>,
    codes: HashMap<&'static str, Vec<u32>>,
    keys: Vec<(&'static str, &'static str)>,
    values: Vec<(&'static str, &'static str, &'static str)>,
    /// When set, the key reads answer `None` (could not be read).
    unreadable: bool,
}

impl StateSeams for Fake {
    fn service_state(&self, service: &str) -> Option<String> {
        self.services.get(service).map(|s| (*s).to_owned())
    }
    fn problem_codes(&self, service: &str) -> Vec<u32> {
        self.codes.get(service).cloned().unwrap_or_default()
    }
    fn key_exists(&self, parent: &str, name: &str) -> Option<bool> {
        if self.unreadable {
            return None;
        }
        Some(self.keys.iter().any(|(p, n)| *p == parent && *n == name))
    }
    fn value(&self, path: &str, name: &str) -> Option<String> {
        self.values
            .iter()
            .find(|(p, n, _)| *p == path && *n == name)
            .map(|(_, _, v)| (*v).to_owned())
    }
}

#[test]
fn each_driver_key_has_its_service_name() {
    assert_eq!(service_of("vjoy"), Some("vjoy"));
    assert_eq!(service_of("vigembus"), Some("ViGEmBus"));
    assert_eq!(service_of("hidhide"), Some("HidHide"));
    assert_eq!(service_of("other"), None);
}

#[test]
fn a_driver_reads_its_service_and_problem_code() {
    let mut fake = Fake::default();
    fake.services.insert("ViGEmBus", "stopped");
    fake.codes.insert("ViGEmBus", vec![0, 28]);
    let state = read_driver(&fake, "vigembus");
    assert_eq!(state.service.as_deref(), Some("stopped"));
    assert_eq!(state.problem_code, Some(28));
}

#[test]
fn no_device_means_no_problem_code_and_all_fine_means_zero() {
    assert_eq!(pick_problem(&[]), None);
    assert_eq!(pick_problem(&[0, 0]), Some(0));
    assert_eq!(pick_problem(&[0, 10, 28]), Some(10));
    let state = read_driver(&Fake::default(), "hidhide");
    assert_eq!(state, DriverState::default());
}

#[test]
fn an_unknown_key_reads_nothing() {
    assert_eq!(
        read_driver(&Fake::default(), "nope"),
        DriverState::default()
    );
}

#[test]
fn a_restart_is_pending_when_any_one_source_says_so() {
    let mut cbs = Fake::default();
    cbs.keys.push((CBS_PARENT, CBS_KEY));
    assert_eq!(restart_pending(&cbs), Some(true));
    let mut wu = Fake::default();
    wu.keys.push((WU_PARENT, WU_KEY));
    assert_eq!(restart_pending(&wu), Some(true));
    let mut renames = Fake::default();
    renames
        .values
        .push((SESSION_MANAGER, PENDING_RENAMES, r"\??\C:\old.dll"));
    assert_eq!(restart_pending(&renames), Some(true));
}

#[test]
fn an_empty_rename_list_is_not_a_pending_restart() {
    // winreg_text renders an empty REG_MULTI_SZ as "[]".
    let mut empty = Fake::default();
    empty.values.push((SESSION_MANAGER, PENDING_RENAMES, "[]"));
    assert_eq!(restart_pending(&empty), Some(false));
}

#[test]
fn no_pending_source_means_no_restart_and_unreadable_means_unknown() {
    assert_eq!(restart_pending(&Fake::default()), Some(false));
    let blank = Fake {
        unreadable: true,
        ..Fake::default()
    };
    assert_eq!(restart_pending(&blank), None);
}

#[test]
fn the_real_reads_answer_nothing_under_test() {
    let real = WindowsSeams;
    assert_eq!(real.service_state("vjoy"), None);
    assert!(real.problem_codes("vjoy").is_empty());
    assert_eq!(real.key_exists(CBS_PARENT, CBS_KEY), None);
    assert_eq!(real.value(SESSION_MANAGER, PENDING_RENAMES), None);
}
