// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device fixes, agent X5 (D-XI-FIXES): the destination name, the question
//! before replacing, the refusal before the autosave, the export that belongs to the
//! backend, the plan given back, the size for the selected modes. The window's own QML is
//! pinned by its source here only where it can't be run; X6's tests drive it.

use super::tests::Fake;
use super::*;

fn rules(sc: Value) -> DevicePackRules<Fake> {
    DevicePackRules::new(Fake::new(sc))
}

fn base() -> Value {
    json!({"fake": {"assemble": {"built": 7}, "plan_pack": {"built": 8},
                    "save_pack": {"ok": true, "path": "x"}},
           "files": [], "sizes": {}, "args": [], "state": {}})
}

fn calls(rules: &DevicePackRules<Fake>) -> Vec<Value> {
    rules.backend.calls.lock().unwrap().clone()
}

/// Old code replaced what follows a dot ("Throttle v2.1" became "Throttle v2.gmap").
#[test]
fn a_name_with_a_dot_gets_gmap_added_not_in_its_place() {
    let r = rules(base());
    r.export_pack("Stick A", "C:\\Docs\\Throttle v2.1", "")
        .unwrap();
    let save = calls(&r)
        .into_iter()
        .find(|c| c[0] == "save_pack")
        .expect("saved");
    assert_eq!(save[2], "C:\\Docs\\Throttle v2.1.gmap");
}

/// Old code wrote over an existing file the Save dialog had not asked about.
#[test]
fn a_file_the_dialog_did_not_name_is_asked_about_first() {
    let mut sc = base();
    sc["existing"] = json!(["C:\\Docs\\Throttle v2.1.gmap"]);
    let r = rules(sc);
    let asked = r
        .export_pack("Stick A", "C:\\Docs\\Throttle v2.1", "")
        .unwrap();
    assert!(asked.contains("\"ask\": true"), "{asked}");
    assert!(asked.contains("Replace Throttle v2.1.gmap?"), "{asked}");
    assert!(calls(&r).iter().all(|c| c[0] != "save_pack"));
    // The held plan is given back.
    assert_eq!(*r.backend.discarded.lock().unwrap(), vec![7]);
    // Yes: it is written.
    let done = r
        .export_pack("Stick A", "C:\\Docs\\Throttle v2.1", "{\"replace\": true}")
        .unwrap();
    assert!(done.contains("\"ok\": true"), "{done}");
}

/// A name the dialog showed (it ends in .gmap) is the dialog's own question: no second one.
#[test]
fn a_gmap_name_the_dialog_showed_is_not_asked_again() {
    let mut sc = base();
    sc["existing"] = json!(["C:\\Docs\\out.gmap"]);
    let r = rules(sc);
    let done = r.export_pack("Stick A", "C:\\Docs\\out.gmap", "").unwrap();
    assert!(done.contains("\"ok\": true"), "{done}");
}

/// Old code kept the plan of a refused export in the backend until the program ended.
#[test]
fn a_refused_destination_gives_the_plan_back() {
    let mut r = rules(base());
    let text = r
        .export_pack_async("Stick A", "", "", Box::new(|_| {}))
        .unwrap();
    assert!(
        text.contains("The program can't save to that location. Choose another folder."),
        "{text}"
    );
    assert_eq!(*r.backend.discarded.lock().unwrap(), vec![8]);
    assert!(!r.pack_exporting());
}

/// Old code asked the core after the autosave; a refused import left an autosave behind.
#[test]
fn a_refused_import_writes_nothing_not_even_the_autosave() {
    let mut sc = base();
    sc["files"] = json!(["C:\\f.gmap"]);
    sc["fake"]["refusal"] = json!("The profile is running.");
    sc["fake"]["direction_for"] = json!("source");
    sc["fake"]["match_device"] = json!({"name": "Stick A", "guid": "{AAA}"});
    let mut r = rules(sc);
    let text = r
        .import_pack(
            "C:\\f.gmap",
            "Stick A",
            "{\"items\": [\"a\"], \"outputs\": {}, \"target\": \"existing\", \"targetGuid\": \"{AAA}\"}",
        )
        .unwrap();
    assert!(text.contains("The profile is running."), "{text}");
    let names: Vec<String> = calls(&r)
        .iter()
        .map(|c| c[0].as_str().unwrap().to_owned())
        .collect();
    assert!(!names.contains(&"autosave".to_owned()), "{names:?}");
    assert!(!names.contains(&"apply_zip".to_owned()), "{names:?}");
}

/// Old code kept the flag in the model: a second window could start a second export.
#[test]
fn the_backend_holds_the_export_for_every_window() {
    let mut first = rules(base());
    first
        .export_pack_async("A", "C:\\x\\a.gmap", "", Box::new(|_| {}))
        .unwrap();
    // Another window over the same backend sees it and is refused.
    let mut second = DevicePackRules::from_arc(first.backend.clone());
    assert!(second.pack_exporting());
    let busy = second
        .export_pack_async("A", "C:\\x\\a.gmap", "", Box::new(|_| {}))
        .unwrap();
    assert!(busy.contains("\"busy\": true"), "{busy}");
}

/// Old code dropped the result when the window had closed: the next window takes it once.
#[test]
fn a_result_that_came_with_no_window_is_taken_by_the_next_one() {
    let r = rules(base());
    r.backend.export_begin();
    r.backend.export_end(Some("{\"ok\": true}".into()));
    assert!(!r.pack_exporting());
    assert_eq!(r.take_export_result(), "{\"ok\": true}");
    assert_eq!(r.take_export_result(), "");
}

/// The result is told once, with the exporting signal first.
#[test]
fn pack_done_tells_the_kept_result_once() {
    let mut r = rules(base());
    r.backend.export_begin();
    r.backend.export_end(Some("{\"ok\": false}".into()));
    r.pack_done();
    assert_eq!(
        r.take_events(),
        vec![
            Event::PackExportingChanged,
            Event::PackExported("{\"ok\": false}".into())
        ]
    );
    r.pack_done();
    assert_eq!(r.take_events(), vec![Event::PackExportingChanged]);
}

/// Old code gave the size of the files, leaving out the wires of the selected modes.
#[test]
fn the_size_is_asked_for_the_ticked_modes() {
    let mut sc = base();
    sc["fake"]["size"] = json!(1029120);
    let r = rules(sc);
    let text = r
        .peek_pack_size("Stick A", "{AAA}", "{\"modes\": [\"Default\"]}")
        .unwrap();
    assert!(
        text.contains("\"ok\": true") && text.contains("\"bytes\": 1029120"),
        "{text}"
    );
    let mut sc = base();
    sc["fake"]["size"] = json!({"error": "This device is too big for one file."});
    let r = rules(sc);
    let text = r.peek_pack_size("Stick A", "", "").unwrap();
    assert!(text.contains("too big"), "{text}");
}

/// Export with no profile open is told (the window shows "No profile is open ...").
#[test]
fn no_profile_is_known_to_the_window() {
    let mut sc = base();
    sc["fake"]["no_profile"] = json!(true);
    assert!(!rules(sc).has_profile().unwrap());
    assert!(rules(base()).has_profile().unwrap());
}

/// The window and the pieces it was split into (`qml/DevicePack*.qml`, 2026-12-20).
const QML_FILES: [&str; 5] = [
    include_str!("../../../../../qml/DialogDevicePack.qml"),
    include_str!("../../../../../qml/DevicePackExportPage.qml"),
    include_str!("../../../../../qml/DevicePackImportPage.qml"),
    include_str!("../../../../../qml/DevicePackWarnDialog.qml"),
    include_str!("../../../../../qml/DevicePackMark.qml"),
];

/// Source pins where the QML can't be run here (X6 drives the window).
#[test]
fn the_window_source_keeps_the_fixed_shapes() {
    let window = QML_FILES.join("\n").replace("\r\n", "\n");
    // 19: the output names are set before the rows that read them.
    let targets = window.find("        targets = names\n").expect("targets");
    let sections = window.find("        sections = rows\n").expect("sections");
    assert!(targets < sections);
    // 18: the question closes at once and Import waits for the import.
    assert!(window.contains("exit: null"));
    assert!(window.contains("enabled: !_win._importing"));
    // 9: grey during a Run with its reason, and only "The profile is running."
    assert!(window.contains("RunningNote {}"));
    assert!(window.contains("DisabledReason { target: _importButton"));
    // G10: buttons can be reached with Tab.
    assert!(!window.contains("Qt.NoFocus"));
    // G11: the new-device page does not say "choose below".
    assert!(window.contains(
        "_win.importTarget === \"existing\"\n                      ? \"This is the Windows name"
    ));
}
