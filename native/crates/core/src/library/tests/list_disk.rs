// SPDX-License-Identifier: GPL-3.0-only

//! Tests: the list on disk.

use super::*;

#[test]
fn the_golden_list_reads_into_rows_newest_first() {
    // test_device_library_LS_store.py::test_set_up_connected_and_deleted_devices_are_listed
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let rows = f.lib.devices();
    let row = rows.iter().find(|r| !r.built_in).unwrap();
    assert_eq!(row.key, "dev-6d30b8b5");
    assert_eq!(row.state, "not_connected");
    assert_eq!(row.seen, "2026-12-11T10:30:00");
    // Both were made in the same second: the later one first.
    let keys: Vec<&str> = row.setups.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["set-00000002", "set-00000001"]);
    let auto = &row.setups[0];
    assert_eq!(auto.origin, "autosave");
    assert_eq!(auto.covers.as_ref().unwrap().len(), 5);
    assert_eq!(auto.module_file, "module.json");
    assert_eq!(row.setups[1].holds, ["setup", "device_map", "calibration"]);
    assert!(row.setups[1].covers.is_none());
    assert!(row.setups[1].pack.ends_with("2026-12-11 103000.gmap"));
    // Reading and writing the list again keeps its meaning.
    let doc = f.lib.load().ok().unwrap();
    let again = LibraryFile::read(&LibraryFile { doc }.write()).unwrap();
    assert_eq!(
        crate::stores::same_json(
            &serde_json::from_str(GOLDEN_LIST).unwrap(),
            &Value::Object(again.doc)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_damaged_list_is_never_written_over() {
    // test_device_library_LS_store.py::test_a_damaged_library_list_is_never_written_over
    let f = fx();
    f.module(NAME, GUID);
    f.write_list("{ broken");
    let out = autosave(&f, "before Copy");
    assert!(!out.ok);
    assert!(out.error.contains("can't be read"), "{}", out.error);
    assert_eq!(
        f.lib.fs.read(LIST_NAME).unwrap().unwrap(),
        b"{ broken".to_vec()
    );
    assert_eq!(f.gmaps(), 0);
    assert!(!f.lib.rename("x", "Name").ok);
}

#[test]
fn rows_that_cant_be_read_are_left_out_and_kept() {
    // S57: an unreadable library.json row is left out, kept in the file.
    let f = fx();
    f.write_list(
        r#"{"format":1,"devices":[
            {"key":"dev-ok","name":"Fine","guid":"","kind":"setup","setups":[
                {"key":"set-1","file":"x/a.gmap"},
                {"key":"","file":"x/b.gmap"},
                {"key":"set-3","holds":"nope"}]},
            {"key":"","name":"No key"},
            {"key":"dev-bad","name":["list"]},
            "not an object"]}"#,
    );
    let rows = f.lib.devices();
    let rows: Vec<&DeviceRow> = rows.iter().filter(|r| !r.built_in).collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].setups.len(), 1);
    assert_eq!(rows[0].setups[0].key, "set-1");
    assert_eq!(f.lib.read()["devices"].as_array().unwrap().len(), 4);
}
