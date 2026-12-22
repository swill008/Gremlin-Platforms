// SPDX-License-Identifier: GPL-3.0-only

//! The check of other running copies (01 S236) over a fake process list. Every case fails on
//! the old code: the doctor had no checks (the module did not exist).

use gremlin_core::doctor::Doctor;

use super::*;

struct Fake {
    others: Vec<u32>,
    lock_owner: Option<u32>,
}

impl CopySource for Fake {
    fn others(&self) -> Vec<u32> {
        self.others.clone()
    }

    fn lock_owner(&self) -> Option<u32> {
        self.lock_owner
    }
}

fn run(others: Vec<u32>, lock_owner: Option<u32>) -> Vec<CheckResult> {
    let doctor = Doctor::new();
    let source = Arc::new(Fake { others, lock_owner });
    for c in checks_with(source, r"C:\Users\Me\Gremlin Platforms".to_owned()) {
        doctor.register(c);
    }
    doctor.run(Some(AREA), &Scope::FULL).checks
}

/// 01 S236: with no other copy running the line is ok.
#[test]
fn no_other_copy_is_ok() {
    let lines = run(Vec::new(), Some(std::process::id()));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].result, Outcome::Ok);
    assert_eq!(lines[0].detail, "No other copy of the program is running.");
}

/// 01 S236: another copy that holds this data folder's lock shares the data folder: a
/// problem; a copy with its own data folder is a warning.
#[test]
fn another_copy_on_this_data_folder_is_a_problem_and_one_elsewhere_a_warning() {
    let lines = run(vec![4120, 5300], Some(4120));
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].result, Outcome::Problem);
    assert_eq!(
        lines[0].detail,
        r"Another copy (process 4120) is running on this data folder (C:\Users\Me\Gremlin Platforms); this copy was started without the folder's lock."
    );
    assert_eq!(lines[0].fix, SHARED_FIX);
    assert_eq!(lines[1].result, Outcome::Warning);
    assert_eq!(
        lines[1].detail,
        "Another copy (process 5300) is running, with another data folder."
    );
    assert_eq!(lines[1].fix, OTHER_FIX);
}
