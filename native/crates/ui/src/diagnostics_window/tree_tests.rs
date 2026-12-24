// SPDX-License-Identifier: GPL-3.0-only

//! The Save Diagnostics file tree (01 S251; pictures save-diagnostics-tree.png and
//! save-diagnostics-suggested.png). None of these build on the code before the tour build:
//! there was no `tree` (the dialog had one tick per part and a separate list of file names).

use serde_json::Value;

use super::tree::*;

const KB: u64 = 1024;
const MB: u64 = 1024 * 1024;

fn file(name: &str, kind: &str, modified: &str, bytes: u64) -> TreeFile {
    TreeFile {
        name: name.to_owned(),
        kind: kind.to_owned(),
        modified: modified.to_owned(),
        bytes,
        // The zip owner's measured packing: logs about 17 times smaller.
        packed: if kind.contains("og") {
            bytes / 17
        } else {
            bytes
        },
        older: kind.starts_with("Older") || name.contains("-before-"),
        estimated: false,
        capped: false,
        selected: false,
        at: None,
    }
}

fn part(id: &str, label: &str, files: Vec<TreeFile>) -> TreePart {
    TreePart {
        id: id.to_owned(),
        label: label.to_owned(),
        fixed: false,
        files,
        open: false,
        note: None,
    }
}

/// The picture's parts, with a few of its files.
fn picture() -> Listing {
    let mut report = part(
        "report",
        "Report (always included: README.txt, versions.json)",
        vec![
            file("README.txt", "Text", "", 7 * KB),
            file("versions.json", "JSON", "", 2 * KB),
        ],
    );
    report.fixed = true;
    let logs = part(
        "logs",
        "Logs (with the trace when there is one)",
        vec![
            file("system.log", "Log", "2026-12-23 05:18", 486 * KB),
            file("trace.log.1", "Older log", "2026-12-15 04:37", 5 * MB),
            file("trace.log", "Log", "2026-12-23 05:17", 2 * MB),
            file("qt.log.1", "Older log", "2026-12-22 04:02", 1100 * KB),
            file("event.log", "Log", "2026-12-13 09:52", 0),
        ],
    );
    let settings = part(
        "settings",
        "Settings",
        vec![file(
            "configuration.json",
            "JSON",
            "2026-12-23 05:00",
            58 * KB,
        )],
    );
    let mut shots = part(
        "screenshots",
        "Window screenshots (every open window)",
        vec![file("screenshots/*.png", "Picture", "", 2 * 250 * KB)],
    );
    shots.files[0].estimated = true;
    let suggested = vec![
        ("logs".to_owned(), "system.log".to_owned()),
        ("logs".to_owned(), "trace.log".to_owned()),
        ("logs".to_owned(), "event.log".to_owned()),
        ("settings".to_owned(), "configuration.json".to_owned()),
        ("screenshots".to_owned(), "screenshots/*.png".to_owned()),
    ];
    Listing {
        parts: vec![report, logs, settings, shots],
        suggested,
        ..Listing::default()
    }
}

fn waiting() -> Tree {
    Tree::waiting(
        picture()
            .parts
            .into_iter()
            .map(|p| PartInfo {
                id: p.id,
                label: p.label,
                fixed: p.fixed,
            })
            .collect(),
    )
}

fn listed() -> Tree {
    let mut tree = waiting();
    tree.set_listing(picture());
    tree
}

fn json(tree: &Tree) -> Value {
    serde_json::from_str(&tree.to_json()).expect("json")
}

fn logs(tree: &Tree) -> &TreePart {
    &tree.parts()[1]
}

/// 01 S252: the parts show at once, before their files are known, with "..." for the sizes.
#[test]
fn the_parts_show_at_once_with_dots_until_the_files_arrive() {
    let tree = waiting();
    assert!(!tree.listed());
    assert_eq!(tree.heading(), "Files in the zip (...)");
    assert_eq!(tree.total_text(), "About ...");
    assert!(!tree.can_save());
    let shown = json(&tree);
    assert_eq!(shown["parts"].as_array().map(Vec::len), Some(4));
    assert_eq!(shown["parts"][1]["size"], "...");
}

/// The dialog opens on Suggested, and the button's edge shows while the selection matches.
#[test]
fn the_dialog_opens_on_suggested() {
    let mut tree = listed();
    assert!(tree.on_suggested());
    // The report's two files count: they are in the zip.
    assert_eq!(tree.heading(), "Files in the zip (7 selected)");
    assert_eq!(json(&tree)["onSuggested"], true);
    tree.select_file("logs", "qt.log.1", true);
    assert!(
        !tree.on_suggested(),
        "one more file: not Suggested any more"
    );
    tree.select_suggested();
    assert!(tree.on_suggested());
    assert!(!logs(&tree).files[3].selected, "qt.log.1 cleared again");
}

/// A part shows a check when all its files are selected, a dash when only some are, nothing when
/// none are; its size reads "X of Y" while only some are selected.
#[test]
fn a_part_shows_a_check_a_dash_or_nothing() {
    let mut tree = listed();
    assert_eq!(Tree::mark(logs(&tree)), Mark::Some);
    let selected = 486 * KB + 2 * MB;
    let whole = 486 * KB + 5 * MB + 2 * MB + 1100 * KB;
    assert_eq!(
        tree.part_size_text(logs(&tree)),
        part_of_text(selected, whole)
    );
    assert_eq!(tree.part_size_text(logs(&tree)), "2.5 of 8.5 MB");
    assert!(tree.select_part("logs", true));
    assert_eq!(Tree::mark(logs(&tree)), Mark::All);
    assert_eq!(tree.part_size_text(logs(&tree)), "8.5 MB");
    assert!(tree.select_part("logs", false));
    assert_eq!(Tree::mark(logs(&tree)), Mark::None);
    assert_eq!(json(&tree)["parts"][1]["mark"], "none");
    assert!(!tree.select_part("nosuch", true));
    assert!(!tree.select_file("logs", "nosuch.log", true));
}

/// The report is always included and can't be cleared, by its part, by a file or by None.
#[test]
fn the_report_cannot_be_cleared() {
    let mut tree = listed();
    assert!(!tree.select_part("report", false));
    assert!(!tree.select_file("report", "README.txt", false));
    tree.select_none();
    assert_eq!(Tree::mark(&tree.parts()[0]), Mark::All);
    assert_eq!(tree.heading(), "Files in the zip (2 selected)");
    assert!(tree.selected().is_empty(), "nothing besides the report");
    assert!(!tree.can_save());
    assert_eq!(tree.total_text(), "Nothing selected");
}

/// All selects every file; None clears every file but the report's.
#[test]
fn all_and_none_set_every_file() {
    let mut tree = listed();
    tree.select_all();
    assert_eq!(tree.selected_count(), 2 + 5 + 1 + 1);
    assert!(tree.parts().iter().all(|p| Tree::mark(p) == Mark::All));
    assert!(!tree.on_suggested());
    tree.select_none();
    assert_eq!(tree.selected_count(), 2);
}

/// The total beside Save… is the zip's real size: each selected file's packed size (01 S251).
#[test]
fn the_total_is_the_zips_real_size() {
    let mut tree = listed();
    tree.select_none();
    tree.select_file("logs", "trace.log", true);
    // The files' packed sizes and the zip's one end record.
    let want = 9 * KB + 2 * MB / 17 + gremlin_os_win::diagnostics::ZIP_END_BYTES;
    assert_eq!(tree.zip_bytes(), want);
    assert_eq!(tree.total_text(), format!("About {}", bytes_text(want)));
    assert!(tree.can_save());
}

/// The window pictures are a guess until the zip is written: "about 500 KB".
#[test]
fn a_guessed_size_says_about() {
    let tree = listed();
    assert_eq!(tree.part_size_text(&tree.parts()[3]), "about 500 KB");
    assert_eq!(json(&tree)["parts"][3]["files"][0]["size"], "about 500 KB");
    assert_eq!(estimate_text(MB), "about 1 MB");
}

/// Files sort inside their part: by Size, biggest first, as the dialog opens; a click on the
/// same heading turns the order round, another heading sorts by it.
#[test]
fn a_click_on_a_heading_sorts_the_files_inside_their_part() {
    let mut tree = listed();
    let names = |tree: &Tree| -> Vec<String> {
        tree.sorted_files(logs(tree))
            .into_iter()
            .map(|f| f.name.clone())
            .collect()
    };
    assert_eq!(tree.sort(), (Column::Size, true));
    assert_eq!(
        names(&tree),
        [
            "trace.log.1",
            "trace.log",
            "qt.log.1",
            "system.log",
            "event.log"
        ]
    );
    tree.sort_by(Column::Size);
    assert_eq!(tree.sort(), (Column::Size, false));
    assert_eq!(names(&tree)[0], "event.log");
    tree.sort_by(Column::Name);
    assert_eq!(tree.sort(), (Column::Name, false));
    assert_eq!(
        names(&tree),
        [
            "event.log",
            "qt.log.1",
            "system.log",
            "trace.log",
            "trace.log.1"
        ]
    );
    tree.sort_by(Column::Date);
    assert_eq!(names(&tree)[0], "system.log", "newest first");
    tree.sort_by(Column::Type);
    assert_eq!(
        names(&tree)[0],
        "event.log",
        "Log before Older log, then by name"
    );
    let shown = json(&tree);
    assert_eq!(shown["sort"], "Type");
    assert_eq!(shown["parts"][1]["files"][0]["name"], "event.log");
    assert_eq!(Column::from_label(" size "), Some(Column::Size));
    assert_eq!(Column::from_label("colour"), None);
}

/// A part opens and folds; one opened before the files arrived stays open.
#[test]
fn a_part_opens_and_stays_open_when_the_files_arrive() {
    let mut tree = waiting();
    assert!(tree.set_open("logs", true));
    tree.set_listing(picture());
    assert!(logs(&tree).open);
    assert_eq!(json(&tree)["parts"][1]["open"], true);
    assert!(tree.set_open("logs", false));
    assert!(!tree.set_open("nosuch", true));
}

/// The selection for the zip: (part, file) of every selected file but the report's.
#[test]
fn the_selection_for_the_zip_names_part_and_file() {
    let tree = listed();
    assert_eq!(
        tree.selected(),
        [
            ("logs".to_owned(), "system.log".to_owned()),
            ("logs".to_owned(), "trace.log".to_owned()),
            ("logs".to_owned(), "event.log".to_owned()),
            ("settings".to_owned(), "configuration.json".to_owned()),
            ("screenshots".to_owned(), "screenshots/*.png".to_owned()),
        ]
    );
    let shown = json(&tree);
    let older = &shown["parts"][1]["files"][0];
    assert_eq!(older["name"], "trace.log.1");
    assert_eq!(older["older"], true);
    assert_eq!(older["selected"], false);
    assert_eq!(older["type"], "Older log");
    assert_eq!(older["date"], "2026-12-15 04:37");
    assert_eq!(older["size"], "5.0 MB");
}

/// 01 S251 (pictures save-diagnostics-tree.png, -suggested.png): a file shows its name after its
/// part's folder ("system.log"), while its zip name stays the row's key for the selection and the
/// control API. Fails on the old code: the tree had no `shown`, so the window showed
/// "logs/system.log".
#[test]
fn a_file_shows_its_name_after_its_parts_folder() {
    let mut listing = picture();
    listing.parts[1].files[0].name = "logs/system.log".to_owned();
    listing.suggested[0].1 = "logs/system.log".to_owned();
    let mut tree = waiting();
    tree.set_listing(listing);
    tree.sort_by(Column::Name);
    let shown = json(&tree);
    let files = shown["parts"][1]["files"].as_array().expect("files");
    let system = files
        .iter()
        .find(|f| f["name"] == "logs/system.log")
        .expect("the row keeps its zip name");
    assert_eq!(system["shown"], "system.log");
    assert_eq!(system["selected"], true);
    assert!(tree.select_file("logs", "logs/system.log", false));
    let shots = &shown["parts"][3]["files"][0];
    assert_eq!(shots["shown"], "*.png");
    assert_eq!(
        shown_name("modules", "modules/Stick/module.json"),
        "Stick/module.json"
    );
    assert_eq!(shown_name("logs", "tester/tester.log"), "tester/tester.log");
    assert_eq!(shown_name("logs", "state.txt"), "state.txt");
}

/// 01 S251 (question 24): equal sizes list by name A to Z whichever way the Size heading
/// sorts. Fails on the old code: ascending listed equal sizes Z to A.
#[test]
fn equal_sizes_keep_name_order_in_both_directions() {
    let mut listing = picture();
    listing.parts[1].files = vec![
        file("b.log", "Log", "", 5 * KB),
        file("a.log", "Log", "", 5 * KB),
        file("c.log", "Log", "", 9 * KB),
    ];
    listing.suggested.clear();
    let mut tree = waiting();
    tree.set_listing(listing);
    let names = |tree: &Tree| -> Vec<String> {
        json(tree)["parts"][1]["files"]
            .as_array()
            .expect("files")
            .iter()
            .map(|f| f["name"].as_str().expect("name").to_owned())
            .collect()
    };
    // Size starts biggest first (descending): c, then the pair A to Z.
    assert_eq!(tree.sort(), (Column::Size, true));
    assert_eq!(names(&tree), ["c.log", "a.log", "b.log"]);
    tree.sort_by(Column::Size);
    assert_eq!(tree.sort(), (Column::Size, false));
    assert_eq!(names(&tree), ["a.log", "b.log", "c.log"]);
}

/// 01 S251 (question 20): a log cut at the cap says "last 8 MB" in its Size cell, in place of
/// its size; the other rows show their sizes. Fails on the old code: `TreeFile` had no
/// `capped`, and the cell read "8.0 MB".
#[test]
fn a_capped_row_says_last_8_mb_in_its_size_cell() {
    let mut listing = picture();
    let mut big = file("big.log", "Log", "", 8 * MB);
    big.capped = true;
    listing.parts[1].files = vec![big, file("small.log", "Log", "", 3 * KB)];
    listing.suggested.clear();
    let mut tree = waiting();
    tree.set_listing(listing);
    let shown = json(&tree);
    let files = shown["parts"][1]["files"].as_array().expect("files");
    let size_of = |name: &str| {
        files
            .iter()
            .find(|f| f["name"] == name)
            .map(|f| f["size"].as_str().expect("size").to_owned())
    };
    assert_eq!(size_of("big.log").as_deref(), Some("last 8 MB"));
    assert_eq!(size_of("small.log").as_deref(), Some("3 KB"));
}

/// 01 S251, S252 (question 23 a): a part whose files couldn't be listed shows its note where
/// the size goes, and the other parts stay selectable and can be saved. Fails on the old code:
/// the whole listing failed, so nothing could be selected or saved.
#[test]
fn a_part_with_a_note_shows_it_and_the_other_parts_stay_selectable() {
    let mut listing = picture();
    listing.parts[1].files.clear();
    listing.parts[1].note = Some("the logs folder couldn't be read (access is denied)".to_owned());
    let mut tree = waiting();
    tree.set_listing(listing);
    let shown = json(&tree);
    let note = "the logs folder couldn't be read (access is denied)";
    assert_eq!(shown["parts"][1]["size"], note);
    assert_eq!(shown["parts"][1]["note"], note);
    assert_eq!(shown["parts"][0]["note"], Value::Null);
    // Another part's file can be chosen and saved.
    tree.select_none();
    assert!(tree.select_part("settings", true));
    assert!(tree.can_save());
}
