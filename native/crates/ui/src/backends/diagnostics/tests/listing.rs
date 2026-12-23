// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's file list over the backend (01 S251, S252): the quick first listing, the
//! complete one, a listing that fails, and what the dialog's check reads.

use super::checked_save::Noted;
use super::*;
use crate::diagnostics_window::tree::PartInfo;

/// A backend over [`Noted`] facts on a fresh folder with `logs/system.log` of `log_bytes` bytes,
/// and a clock that gives `time` (the clock's failure makes a plan fail).
fn noted_backend(
    tag: &str,
    log_bytes: usize,
    time: SystemTime,
) -> (Arc<Noted>, RustDiagnosticsBackend) {
    let base = fresh(tag);
    std::fs::write(base.join("logs").join("system.log"), "a".repeat(log_bytes)).expect("log");
    let facts = Arc::new(Noted {
        facts: Facts {
            base,
            profile: None,
        },
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        Arc::new(VirtualClock::new(time, Duration::ZERO)),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    (facts, b)
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_250)
}

fn waiting(b: &RustDiagnosticsBackend) -> Tree {
    Tree::waiting(
        b.parts()
            .into_iter()
            .map(|p| PartInfo {
                id: p.id,
                label: p.label,
                fixed: p.fixed,
            })
            .collect(),
    )
}

fn files_of(tree: &Tree, part: &str) -> Vec<String> {
    tree.parts()
        .iter()
        .find(|p| p.id == part)
        .map(|p| p.files.iter().map(|f| f.name.clone()).collect())
        .unwrap_or_default()
}

/// 01 S252 (SF3 fix 3): the list shows at once. The quick listing reads no device export, no
/// Event Log and no Running now; its slow parts wait with no files, in the dialog's order, and
/// the other parts have their real files and sizes. Fails on the old code: the list was made only
/// after every export, the Event Log and Running now were read.
#[test]
fn the_quick_listing_reads_no_export_no_event_log_and_no_running_now() {
    let (facts, b) = noted_backend("quick", 17_000, now());
    let listing = b.list_first()();
    let asked = facts.take();
    for slow in ["device_exports", "windows_errors", "running_now"] {
        assert!(!asked.contains(&slow), "{slow} read: {asked:?}");
    }
    assert_eq!(listing.pending, ["exports", "windows-errors"]);
    let ids: Vec<&str> = listing.parts.iter().map(|p| p.id.as_str()).collect();
    let mut want: Vec<&str> = vec!["report"];
    want.extend(diagnostics::PARTS.iter().map(|p| p.id));
    assert_eq!(ids, want, "every part, the slow ones waiting, in order");
    let part = |id: &str| listing.parts.iter().find(|p| p.id == id).expect(id);
    assert!(part("exports").files.is_empty() && part("windows-errors").files.is_empty());
    let log = part("logs")
        .files
        .iter()
        .find(|f| f.name == "logs/system.log")
        .expect("the log is listed");
    assert_eq!(log.bytes, 17_000);
    assert!(log.packed > 0 && log.packed < log.bytes, "{}", log.packed);
}

/// 01 S252, S251 (SF3 fix 3): the complete listing fills the waiting parts in and keeps what the
/// person chose meanwhile; a file new to the tree takes Suggested's choice; the total is the
/// zip's whole size only then. Fails on the old code: a second listing reset the selection.
#[test]
fn the_complete_listing_fills_in_and_keeps_the_persons_choice() {
    let (_facts, b) = noted_backend("complete", 17_000, now());
    let mut tree = waiting(&b);
    tree.set_listing(b.list_first()());
    assert!(
        !tree.can_save(),
        "a quick listing alone lacks the slow parts (01 S212)"
    );
    assert!(!tree.complete());
    assert_eq!(tree.total_text(), "About ...");
    let exports = tree
        .parts()
        .iter()
        .find(|p| p.id == "exports")
        .expect("exports");
    assert_eq!(tree.part_size_text(exports), "...");
    assert!(tree.select_file("logs", "logs/system.log", false));
    tree.set_listing(b.list()());
    assert!(tree.complete());
    assert!(
        tree.can_save(),
        "the complete listing allows Save (01 S212)"
    );
    assert!(
        !tree
            .parts()
            .iter()
            .flat_map(|p| p.files.iter().map(move |f| (p, f)))
            .any(|(p, f)| p.id == "logs" && f.name == "logs/system.log" && f.selected),
        "the log the person cleared stays cleared"
    );
    assert_eq!(files_of(&tree, "exports"), ["exports/Stick.gmap"]);
    assert!(
        tree.parts()
            .iter()
            .filter(|p| p.id == "exports")
            .flat_map(|p| p.files.iter())
            .all(|f| f.selected),
        "a file that is new takes Suggested's choice"
    );
    assert_ne!(tree.total_text(), "About ...");
}

/// 01 S251 (SF3 fix 3, finding nit 1): the total is the zip owner's estimate of the selected
/// files, with the zip's end record once. Fails on the old code: each file carried its own end
/// record (22 bytes over for every file but one).
#[test]
fn the_total_is_the_zip_owners_estimate_of_the_selected_real_files() {
    let (_facts, b) = noted_backend("total", 17_000, now());
    let listing = b.list()();
    let plan = listing
        .held
        .get::<ZipPlan>()
        .expect("the kept plan")
        .clone();
    let mut tree = waiting(&b);
    tree.set_listing(listing);
    let selected: Vec<(String, String)> = tree
        .parts()
        .iter()
        .flat_map(|p| p.files.iter().map(move |f| (&p.id, f)))
        .filter(|(_, f)| f.selected)
        .map(|(id, f)| (id.clone(), f.name.clone()))
        .collect();
    let rows: Vec<diagnostics::FileRow> = diagnostics::files_by_part(&plan)
        .into_iter()
        .flat_map(|p| p.files.into_iter().map(move |f| (p.id, f)))
        .filter(|(id, f)| selected.iter().any(|(i, n)| i == id && *n == f.name))
        .map(|(_, f)| f)
        .collect();
    assert!(rows.len() >= 4, "{rows:?}");
    assert_eq!(tree.zip_bytes(), diagnostics::zip_estimate(&rows));
}

/// 01 S251, S252 (SF3 fix 3): a listing that can't be made says why instead of leaving an empty
/// tree: the listing carries the reason, the tree is listed (not "..." forever) with Save off,
/// and the dialog's result line takes the reason. Fails on the old code: the failure was an empty
/// listing whose reason never reached the person.
#[test]
fn a_listing_that_fails_carries_its_reason() {
    let (_facts, b) = noted_backend(
        "failed",
        10,
        SystemTime::UNIX_EPOCH - Duration::from_secs(5),
    );
    let listing = b.list()();
    let why = listing.failed.clone().expect("a reason");
    assert!(why.starts_with("The files couldn't be listed"), "{why}");
    assert!(!listing.is_blank());
    let mut tree = waiting(&b);
    tree.set_listing(listing);
    assert!(tree.listed() && tree.complete());
    assert!(!tree.can_save());
    assert!(!tree.parts().is_empty(), "the parts stay");
}

/// 01 S254 (SF3 fix 3): the dialog's check of a selection without the Running now file never
/// reads Running now. Fails on the old code: the check built its plan and read Running now
/// whatever was chosen.
#[test]
fn the_check_of_one_log_does_not_read_running_now() {
    let (facts, b) = noted_backend("checkrun", 10, now());
    let selection = Selection {
        files: vec![("logs".to_owned(), "logs/system.log".to_owned())],
        ..Selection::default()
    };
    let _ = b.check(&selection, &Held::default())(&|_, _, _| {});
    let asked = facts.take();
    assert!(!asked.contains(&"running_now"), "{asked:?}");
}
