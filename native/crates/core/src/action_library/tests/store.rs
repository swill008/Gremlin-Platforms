// SPDX-License-Identifier: GPL-3.0-only

//! The store (contract A 5.3): its order (16 S154), keys, built-ins (S169), Save (S178, S183),
//! Duplicate (S173), Rename and Edit Description (S172), Delete (S174), Import (S185-S187),
//! Export (S184), the folder read again (S170) and files left out (S176).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::action_library::{
    write_gflow, FileUse, FlowFault, FlowFileError, FlowLevel, FlowNote, FlowTexts, ItemKey,
    ItemOrigin, NameClash, NoteTarget, SavedAt, SavedFlow, StoreError,
};

use super::support::{flow, kind, press, vjoy, World, START};

/// Writes a folder file by hand.
fn put(folder: &Path, file: &str, flow: &SavedFlow, origin: ItemOrigin, saved: u64) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(file);
    let text = write_gflow(flow, FileUse::Folder(origin, SavedAt(saved)), "2.0.7");
    fs::write(&path, text).unwrap();
    path
}

/// A file with no `<origin>` and no `<saved>`, as an export (put there by hand).
fn put_exported(folder: &Path, file: &str, flow: &SavedFlow) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(file);
    fs::write(&path, write_gflow(flow, FileUse::Export, "2.0.7")).unwrap();
    path
}

fn set_modified(path: &Path, secs: u64) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

fn key(file: &str) -> ItemKey {
    ItemKey::File(file.to_owned())
}

/// A world whose folder already holds files when the store first reads it.
fn world_with(tag: &str, built_ins: Vec<SavedFlow>, files: &dyn Fn(&Path)) -> World {
    let dir = super::support::TempDir::new(tag);
    let folder = dir.path().join("action library");
    files(&folder);
    World::over(dir, folder, built_ins)
}

fn with_texts(mut flow: SavedFlow) -> SavedFlow {
    flow.texts = Some(FlowTexts {
        where_to_use: "Anywhere.".to_owned(),
        how_it_flows: vec![FlowNote {
            target: NoteTarget::OpenEnd(1),
            text: "here".to_owned(),
        }],
        settings_to_change: "None.".to_owned(),
    });
    flow
}

#[test]
fn items_are_built_in_then_mine_then_imported() {
    let w = world_with(
        "order",
        vec![press("Built A"), press("Built B")],
        &|folder| {
            put(
                folder,
                "Old mine.gflow",
                &press("Old mine"),
                ItemOrigin::Mine,
                START - 100,
            );
            put(
                folder,
                "New mine.gflow",
                &press("New mine"),
                ItemOrigin::Mine,
                START,
            );
            put(
                folder,
                "Imp.gflow",
                &press("Imp"),
                ItemOrigin::Imported,
                START - 50,
            );
            put(
                folder,
                "Later imp.gflow",
                &press("Later imp"),
                ItemOrigin::Imported,
                START + 10,
            );
        },
    );
    assert_eq!(
        w.names(),
        vec![
            "Built A",
            "Built B",
            "New mine",
            "Old mine",
            "Later imp",
            "Imp"
        ]
    );
    let origins: Vec<ItemOrigin> = w.lib.items().iter().map(|i| i.origin).collect();
    use ItemOrigin::{BuiltIn, Imported, Mine};
    assert_eq!(
        origins,
        vec![BuiltIn, BuiltIn, Mine, Mine, Imported, Imported]
    );
    assert_eq!(w.lib.items()[0].key, ItemKey::BuiltIn(0));
    assert_eq!(w.lib.items()[1].key, ItemKey::BuiltIn(1));

    // A renamed and a re-described item keep their places (their saved time).
    w.later(3600);
    let renamed = w
        .lib
        .rename(&key("Old mine.gflow"), "Aaa first by name")
        .unwrap();
    w.lib.describe(&key("Imp.gflow"), "Changed.").unwrap();
    assert_eq!(
        w.names(),
        vec![
            "Built A",
            "Built B",
            "New mine",
            "Aaa first by name",
            "Later imp",
            "Imp"
        ]
    );
    assert_eq!(
        w.lib.get(&renamed).unwrap().saved,
        Some(SavedAt(START - 100))
    );
}

#[test]
fn an_item_key_reads_back_from_its_one_text_form() {
    let built = ItemKey::BuiltIn(3);
    let file = key("Short toggles, long repeats.gflow");
    assert_eq!(built.text(), "builtIn:3");
    assert_eq!(file.text(), "file:Short toggles, long repeats.gflow");
    assert_eq!(ItemKey::parse("builtIn:3"), Some(built.clone()));
    assert_eq!(ItemKey::parse(&file.text()), Some(file.clone()));
    for not_a_key in [
        "plain:tempo",
        "Tempo",
        "builtIn:x",
        "builtIn:",
        "file:",
        "builtIn:-1",
    ] {
        assert_eq!(ItemKey::parse(not_a_key), None, "{not_a_key}");
    }
    assert_eq!(
        serde_json::to_value(&built).unwrap(),
        serde_json::json!("builtIn:3")
    );
    assert_eq!(
        serde_json::to_value(&file).unwrap(),
        serde_json::json!("file:Short toggles, long repeats.gflow")
    );
}

#[test]
fn a_file_with_no_saved_time_takes_its_modified_time_once() {
    let w = world_with("mtime", vec![], &|folder| {
        let path = put_exported(folder, "By hand.gflow", &press("By hand"));
        set_modified(&path, START - 1000);
        put(
            folder,
            "Newer.gflow",
            &press("Newer"),
            ItemOrigin::Imported,
            START - 500,
        );
    });
    assert_eq!(w.names(), vec!["Newer", "By hand"]);
    let by_hand = w.lib.get(&key("By hand.gflow")).unwrap();
    assert_eq!(
        by_hand.origin,
        ItemOrigin::Imported,
        "no <origin>: Imported (detail f)"
    );
    assert_eq!(by_hand.saved, Some(SavedAt(START - 1000)));

    set_modified(&w.folder().join("By hand.gflow"), START + 1000);
    w.lib.reload();
    assert_eq!(
        w.names(),
        vec!["Newer", "By hand"],
        "touching it does not move it"
    );
    // The next write of that file keeps the remembered time in it.
    w.lib
        .describe(&key("By hand.gflow"), "Now described.")
        .unwrap();
    let text = fs::read_to_string(w.folder().join("By hand.gflow")).unwrap();
    assert!(
        text.contains(&format!("<saved>{}</saved>", START - 1000)),
        "{text}"
    );
}

#[test]
fn a_built_in_has_no_file_and_cant_be_renamed_described_or_deleted() {
    let w = World::new("builtin", vec![press("Toggle on press")]);
    let built = ItemKey::BuiltIn(0);
    assert_eq!(w.lib.rename(&built, "Mine now"), Err(StoreError::ReadOnly));
    assert_eq!(w.lib.describe(&built, "x"), Err(StoreError::ReadOnly));
    assert_eq!(w.lib.delete(&built), Err(StoreError::ReadOnly));
    assert_eq!(
        StoreError::ReadOnly.to_string(),
        "Built-in items are read-only."
    );
    assert_eq!(w.lib.path_of(&built), None);
    assert!(w.files().is_empty(), "no file appears: {:?}", w.files());
    assert_eq!(w.names(), vec!["Toggle on press"]);
}

#[test]
fn saving_to_mine_writes_one_gflow_file_and_answers_its_key() {
    let w = World::new("save", vec![]);
    let got = w
        .lib
        .save_to_mine(press("Short / long"), NameClash::Ask)
        .unwrap();
    // `library::file_name`: the `/` Windows refuses becomes a space, the spaces close up.
    assert_eq!(got, key("Short long.gflow"));
    assert_eq!(w.files(), vec!["Short long.gflow"]);
    let text = fs::read_to_string(w.lib.path_of(&got).unwrap()).unwrap();
    assert!(text.contains("<origin>mine</origin>"), "{text}");
    assert!(text.contains(&format!("<saved>{START}</saved>")), "{text}");
    let item = w.lib.get(&got).unwrap();
    assert_eq!(item.origin, ItemOrigin::Mine);
    assert_eq!(item.flow.name, "Short / long");
    assert_eq!(w.names(), vec!["Short / long"]);
    assert_eq!(w.changes(), 1);

    let mut unnamed = press("x");
    unnamed.name = "  ".to_owned();
    assert_eq!(
        w.lib.save_to_mine(unnamed, NameClash::Ask),
        Err(StoreError::NoName)
    );
    let unknown = flow("Gizmo", vec![kind("a", "future-gizmo", &[])], &[]);
    assert_eq!(
        w.lib.save_to_mine(unknown, NameClash::Ask),
        Err(StoreError::Broken(FlowFault::UnknownAction(
            "future-gizmo".to_owned()
        )))
    );
    assert_eq!(w.files().len(), 1);
}

#[test]
fn a_name_mine_holds_is_asked_then_replaced_in_place_or_kept_as_2() {
    let w = world_with("clash", vec![press("Gear")], &|folder| {
        put(
            folder,
            "Toggle.gflow",
            &press("Toggle"),
            ItemOrigin::Mine,
            START - 100,
        );
        put(
            folder,
            "Other.gflow",
            &press("Other"),
            ItemOrigin::Mine,
            START - 10,
        );
        put(
            folder,
            "Imp.gflow",
            &press("Imp"),
            ItemOrigin::Imported,
            START - 10,
        );
    });
    assert!(w.lib.mine_has(" toggle "));
    assert!(!w.lib.mine_has("Imp"));
    assert_eq!(
        w.lib.save_to_mine(press("toggle"), NameClash::Ask),
        Err(StoreError::NameTaken("toggle".to_owned()))
    );
    assert_eq!(
        StoreError::NameTaken("Toggle".to_owned()).to_string(),
        "A flow called Toggle is already in Mine."
    );

    let mut new_boxes = press("Toggle");
    new_boxes.boxes[1] = vjoy("b2", 7, Some((220, 0)));
    w.later(60);
    let replaced = w.lib.save_to_mine(new_boxes, NameClash::Replace).unwrap();
    assert_eq!(replaced, key("Toggle.gflow"));
    assert_eq!(
        w.lib.get(&replaced).unwrap().saved,
        Some(SavedAt(START - 100))
    );
    assert_eq!(
        w.names(),
        vec!["Gear", "Other", "Toggle", "Imp"],
        "its place stays"
    );
    let text = fs::read_to_string(w.folder().join("Toggle.gflow")).unwrap();
    assert!(
        text.contains("<value>7</value>"),
        "the file holds the new boxes"
    );

    let second = w
        .lib
        .save_to_mine(press("Toggle"), NameClash::KeepBoth)
        .unwrap();
    w.later(1);
    let third = w
        .lib
        .save_to_mine(press("Toggle"), NameClash::KeepBoth)
        .unwrap();
    assert_eq!(w.lib.get(&second).unwrap().flow.name, "Toggle (2)");
    assert_eq!(w.lib.get(&third).unwrap().flow.name, "Toggle (3)");
    assert_eq!(w.names()[1], "Toggle (3)", "a new item goes on top of Mine");

    // An Imported or a built-in name is not a clash (16 S183).
    let imp = w.lib.save_to_mine(press("Imp"), NameClash::Ask).unwrap();
    let gear = w.lib.save_to_mine(press("Gear"), NameClash::Ask).unwrap();
    assert_eq!(w.lib.get(&imp).unwrap().origin, ItemOrigin::Mine);
    assert_eq!(w.lib.get(&gear).unwrap().flow.name, "Gear");
}

#[test]
fn duplicate_to_mine_names_copy_then_copy_2() {
    let long = "L".repeat(40);
    let w = world_with("duplicate", vec![with_texts(press("Built"))], &|folder| {
        put(
            folder,
            "Imp.gflow",
            &press("Imp"),
            ItemOrigin::Imported,
            START - 10,
        );
        put(
            folder,
            "Mine one.gflow",
            &press("Mine one"),
            ItemOrigin::Mine,
            START - 10,
        );
        put(
            folder,
            "Long.gflow",
            &press(&"L".repeat(40)),
            ItemOrigin::Mine,
            START - 20,
        );
    });
    let built = w.lib.items()[0].flow.clone();
    let mut copies = Vec::new();
    for (source, expected) in [
        (ItemKey::BuiltIn(0), "Built (copy)"),
        (ItemKey::BuiltIn(0), "Built (copy 2)"),
        (key("Imp.gflow"), "Imp (copy)"),
        (key("Mine one.gflow"), "Mine one (copy)"),
        (key("Long.gflow"), &format!("{} (copy)", &long[..33])),
    ] {
        w.later(10);
        let copy = w.lib.duplicate_to_mine(&source).unwrap();
        let item = w.lib.get(&copy).unwrap();
        assert_eq!(item.flow.name, expected);
        assert!(item.flow.name.chars().count() <= 40);
        assert_eq!(item.origin, ItemOrigin::Mine);
        assert_eq!(item.flow.texts, None, "a built-in's texts are not copied");
        assert_eq!(w.lib.items()[1].key, copy, "each copy is first in Mine");
        copies.push(item);
    }
    assert_eq!(copies[0].flow.description, built.description);
    assert_eq!(copies[0].flow.level, built.level);
    assert_eq!(copies[0].flow.boxes, built.boxes);
    assert_eq!(copies[0].flow.open_ends, built.open_ends);
    assert_eq!(
        w.lib.items()[0].flow.texts,
        built.texts,
        "the built-in keeps them"
    );
}

#[test]
fn rename_takes_one_line_of_40_and_keeps_the_group() {
    let w = world_with("rename", vec![], &|folder| {
        put(
            folder,
            "Imp.gflow",
            &press("Imp"),
            ItemOrigin::Imported,
            START - 10,
        );
    });
    let got = w.lib.rename(&key("Imp.gflow"), " Two\nlines ").unwrap();
    assert_eq!(got, key("Two lines.gflow"));
    let item = w.lib.get(&got).unwrap();
    assert_eq!(item.flow.name, "Two lines");
    assert_eq!(item.origin, ItemOrigin::Imported);
    assert_eq!(item.saved, Some(SavedAt(START - 10)));
    assert_eq!(
        w.files(),
        vec!["Two lines.gflow"],
        "the file is renamed too"
    );

    let long = "N".repeat(45);
    let got = w.lib.rename(&got, &long).unwrap();
    assert_eq!(w.lib.get(&got).unwrap().flow.name, "N".repeat(40));
    assert_eq!(w.lib.rename(&got, " \n "), Err(StoreError::NoName));
    assert_eq!(w.lib.rename(&key("Imp.gflow"), "x"), Err(StoreError::Gone));
}

#[test]
fn rename_refuses_a_name_its_group_already_holds() {
    let w = world_with("rename-clash", vec![press("Built")], &|folder| {
        put(folder, "A.gflow", &press("A"), ItemOrigin::Mine, START - 10);
        put(folder, "B.gflow", &press("B"), ItemOrigin::Mine, START - 20);
        put(
            folder,
            "C.gflow",
            &press("C"),
            ItemOrigin::Imported,
            START - 10,
        );
        put(
            folder,
            "D.gflow",
            &press("D"),
            ItemOrigin::Imported,
            START - 20,
        );
    });
    assert_eq!(
        w.lib.rename(&key("B.gflow"), "a"),
        Err(StoreError::NameTaken("a".to_owned()))
    );
    assert_eq!(
        w.lib.rename(&key("D.gflow"), "C"),
        Err(StoreError::NameInImported("C".to_owned()))
    );
    assert_eq!(
        StoreError::NameInImported("C".to_owned()).to_string(),
        "A flow called C is already in Imported."
    );
    assert_eq!(
        w.names(),
        vec!["Built", "A", "B", "C", "D"],
        "nothing changed"
    );
    // Another group's name, a built-in's, or its own name in other letters is no clash.
    assert!(w.lib.rename(&key("B.gflow"), "C").is_ok());
    assert!(w.lib.rename(&key("D.gflow"), "Built").is_ok());
    assert_eq!(w.lib.rename(&key("A.gflow"), "a"), Ok(key("A.gflow")));
    assert_eq!(w.lib.get(&key("A.gflow")).unwrap().flow.name, "a");
}

#[test]
fn delete_removes_the_file() {
    let w = world_with("delete", vec![], &|folder| {
        put(
            folder,
            "Gone soon.gflow",
            &press("Gone soon"),
            ItemOrigin::Mine,
            START,
        );
        put(
            folder,
            "Stays.gflow",
            &press("Stays"),
            ItemOrigin::Mine,
            START,
        );
    });
    w.lib.delete(&key("Gone soon.gflow")).unwrap();
    assert_eq!(w.files(), vec!["Stays.gflow"]);
    assert_eq!(w.names(), vec!["Stays"]);
    assert_eq!(w.changes(), 1);
    assert_eq!(w.lib.delete(&key("Gone soon.gflow")), Err(StoreError::Gone));
    assert_eq!(
        StoreError::Gone.to_string(),
        "That's no longer in the Action Library."
    );
}

#[test]
fn a_file_deleted_by_hand_is_no_longer_in_the_library() {
    let w = world_with("by-hand-delete", vec![], &|folder| {
        put(folder, "X.gflow", &press("X"), ItemOrigin::Mine, START);
    });
    fs::remove_file(w.folder().join("X.gflow")).unwrap();
    assert_eq!(w.lib.describe(&key("X.gflow"), "y"), Err(StoreError::Gone));
    assert!(w.files().is_empty(), "nothing is written back");
    assert!(w.names().is_empty());
}

/// Files to import, written in their own folder.
fn outside(w: &World, files: &[(&str, String)]) -> Vec<PathBuf> {
    let dir = w.dir.path().join("downloads");
    fs::create_dir_all(&dir).unwrap();
    files
        .iter()
        .map(|(name, text)| {
            let path = dir.join(name);
            fs::write(&path, text).unwrap();
            path
        })
        .collect()
}

fn exported(flow: &SavedFlow) -> String {
    write_gflow(flow, FileUse::Export, "2.0.7")
}

#[test]
fn import_adds_to_imported_with_the_next_free_name_and_never_asks() {
    let w = world_with("import-names", vec![], &|folder| {
        put(
            folder,
            "Toggle.gflow",
            &press("Toggle"),
            ItemOrigin::Mine,
            START - 10,
        );
    });
    let paths = outside(&w, &[("Toggle.gflow", exported(&press("Toggle")))]);
    let report = w.lib.import_files(&paths);
    assert!(report.refused.is_empty());
    assert_eq!(report.added.len(), 1);
    let item = w.lib.get(&report.added[0]).unwrap();
    assert_eq!(item.flow.name, "Toggle (2)");
    assert_eq!(item.origin, ItemOrigin::Imported);
    assert_eq!(item.saved, Some(SavedAt(START)), "the clock's time now");

    let again = w.lib.import_files(&paths);
    assert_eq!(w.lib.get(&again.added[0]).unwrap().flow.name, "Toggle (3)");
    // Two at once take two names.
    let twice = w.lib.import_files(&[paths[0].clone(), paths[0].clone()]);
    let names: Vec<String> = twice
        .added
        .iter()
        .map(|k| w.lib.get(k).unwrap().flow.name)
        .collect();
    assert_eq!(names, vec!["Toggle (4)", "Toggle (5)"]);
}

#[test]
fn import_names_each_file_it_refuses_and_adds_the_rest() {
    let w = World::new("import-refused", vec![]);
    let newer = exported(&press("New")).replace("format=\"1\"", "format=\"2\"");
    let mut with_texts_and_time = exported(&with_texts(press("Good")));
    with_texts_and_time = with_texts_and_time.replace(
        "<level>simple</level>",
        "<level>simple</level><origin>mine</origin><saved>5</saved>",
    );
    let paths = outside(
        &w,
        &[
            ("broken.gflow", "{ broken".to_owned()),
            ("newer.gflow", newer),
            ("good.gflow", with_texts_and_time),
        ],
    );
    let report = w.lib.import_files(&paths);
    let sentences: Vec<&str> = report.refused.iter().map(|r| r.sentence.as_str()).collect();
    assert_eq!(
        sentences,
        vec![
            "broken.gflow can't be imported: it is damaged.",
            "newer.gflow can't be imported: it was made by a newer version of the program.",
        ]
    );
    assert_eq!(report.refused[0].file, "broken.gflow");
    assert_eq!(report.added.len(), 1);
    let item = w.lib.get(&report.added[0]).unwrap();
    assert_eq!(
        item.origin,
        ItemOrigin::Imported,
        "an <origin> in the chosen file is not kept"
    );
    assert_eq!(item.saved, Some(SavedAt(START)), "nor its <saved>");
    assert_eq!(item.flow.texts, None);
    assert_eq!(w.changes(), 1);
}

#[test]
fn only_gflow_files_can_be_added() {
    let w = World::new("import-kind", vec![]);
    // Not there at all: a file that were opened would answer why it can't be read.
    let paths = [w.dir.path().join("x.gmap"), w.dir.path().join("x.zip")];
    let report = w.lib.import_files(&paths);
    assert!(report.added.is_empty());
    let sentences: Vec<&str> = report.refused.iter().map(|r| r.sentence.as_str()).collect();
    assert_eq!(
        sentences,
        vec![
            "Only .gflow files can be added here.",
            "Only .gflow files can be added here."
        ]
    );
    assert_eq!(w.changes(), 0);
}

#[test]
fn export_writes_the_flow_and_works_on_a_built_in() {
    let w = World::new("export", vec![with_texts(press("Built"))]);
    let path = w.dir.path().join("out").join("Built.gflow");
    assert_eq!(w.lib.export(&ItemKey::BuiltIn(0), &path), Ok(path.clone()));
    let text = fs::read_to_string(&path).unwrap();
    let (back, facts) = crate::action_library::read_gflow(&text).unwrap();
    let mut expected = press("Built");
    expected.texts = None;
    assert_eq!(back, expected);
    assert_eq!(facts.origin, None);
    assert!(!text.contains("<texts") && !text.contains("<saved"));
    assert!(w.files().is_empty(), "nothing is added to the folder");

    let mine = w.lib.save_to_mine(press("Mine"), NameClash::Ask).unwrap();
    let out = w.dir.path().join("mine-export.gflow");
    w.lib.export(&mine, &out).unwrap();
    assert!(!fs::read_to_string(&out).unwrap().contains("<origin"));
}

#[test]
fn a_file_put_there_by_hand_shows_after_reload() {
    let w = World::new("reload", vec![]);
    put(
        &w.folder(),
        "By hand.gflow",
        &press("By hand"),
        ItemOrigin::Mine,
        START,
    );
    assert!(w.names().is_empty(), "not read before focus");
    assert!(w.lib.reload());
    assert_eq!(w.names(), vec!["By hand"]);
    assert_eq!(w.changes(), 1);
    assert!(!w.lib.reload());
    assert_eq!(w.changes(), 1);
}

#[test]
fn an_unreadable_file_is_left_out_noted_once_and_kept() {
    let w = world_with("unreadable", vec![], &|folder| {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("Broken.gflow"), "{ broken").unwrap();
        put(
            folder,
            "Fine.gflow",
            &press("Fine"),
            ItemOrigin::Mine,
            START,
        );
    });
    assert_eq!(w.names(), vec!["Fine"]);
    let skipped = w.lib.skipped();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].file, "Broken.gflow");
    assert!(matches!(skipped[0].reason, FlowFileError::Damaged(_)));
    let notes = w.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("Action Library: Broken.gflow can't be read: it is damaged")
            && notes[0].ends_with("; it is left out of the list."),
        "{}",
        notes[0]
    );
    for _ in 0..3 {
        assert!(!w.lib.reload());
    }
    assert_eq!(w.notes().len(), 1, "focus after focus logs nothing new");
    assert_eq!(
        fs::read(w.folder().join("Broken.gflow")).unwrap(),
        b"{ broken"
    );

    fs::write(w.folder().join("Broken.gflow"), "<profile version=\"17\"/>").unwrap();
    w.lib.reload();
    let notes = w.notes();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert_eq!(
        notes[1],
        "Action Library: Broken.gflow can't be read: it isn't a flow file; it is left out of the list."
    );
}

#[test]
fn the_same_item_is_never_in_mine_and_imported() {
    let w = World::new("one-group", vec![press("Built")]);
    let paths = outside(&w, &[("T.gflow", exported(&press("T")))]);
    let imported = w.lib.import_files(&paths).added[0].clone();
    let mine = w.lib.save_to_mine(press("T"), NameClash::Ask).unwrap();
    let copy = w.lib.duplicate_to_mine(&imported).unwrap();
    let renamed = w.lib.rename(&imported, "T renamed").unwrap();
    w.lib.duplicate_to_mine(&ItemKey::BuiltIn(0)).unwrap();
    w.lib.reload();
    let items = w.lib.items();
    let mut keys: Vec<&ItemKey> = items.iter().map(|i| &i.key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), items.len(), "every key once");
    let origin = |k: &ItemKey| items.iter().find(|i| &i.key == k).unwrap().origin;
    assert_eq!(origin(&renamed), ItemOrigin::Imported);
    assert_eq!(origin(&mine), ItemOrigin::Mine);
    assert_eq!(origin(&copy), ItemOrigin::Mine);
    assert_eq!(items.len(), 5);
    assert_eq!(
        items
            .iter()
            .filter(|i| i.flow.level == FlowLevel::Simple)
            .count(),
        5
    );
}

#[test]
fn duplicate_and_export_of_a_file_deleted_by_hand_say_its_no_longer_there() {
    let w = World::new("gone-dup-export", vec![]);
    let key = w
        .lib
        .save_to_mine(press("Gone three"), NameClash::Ask)
        .unwrap();
    fs::remove_file(w.lib.path_of(&key).unwrap()).unwrap();
    // No reload: the docked panel never reads again on focus.
    assert_eq!(w.lib.duplicate_to_mine(&key), Err(StoreError::Gone));
    assert_eq!(
        StoreError::Gone.to_string(),
        "That's no longer in the Action Library."
    );
    assert!(w.files().is_empty(), "no copy is made from memory");
    assert!(w.names().is_empty());
    let out = w.dir.path().join("out.gflow");
    assert_eq!(w.lib.export(&key, &out), Err(StoreError::Gone));
    assert!(!out.exists(), "nothing is written from memory");
}

#[test]
fn duplicate_and_export_read_the_file_as_it_is_now() {
    let w = World::new("read-now", vec![]);
    let key = w.lib.save_to_mine(press("Now"), NameClash::Ask).unwrap();
    let path = w.lib.path_of(&key).unwrap();
    let mut edited = press("Now");
    edited.description = "edited by hand".to_owned();
    fs::write(
        &path,
        write_gflow(
            &edited,
            FileUse::Folder(ItemOrigin::Mine, SavedAt(START)),
            "2.0.7",
        ),
    )
    .unwrap();
    // No reload: the list still holds the old description.
    let out = w.dir.path().join("now.gflow");
    w.lib.export(&key, &out).unwrap();
    assert!(fs::read_to_string(&out).unwrap().contains("edited by hand"));
    let copy = w.lib.duplicate_to_mine(&key).unwrap();
    assert_eq!(w.lib.get(&copy).unwrap().flow.description, "edited by hand");
}

#[test]
fn duplicate_and_export_of_a_file_no_longer_readable_say_its_no_longer_there() {
    let w = World::new("gone-damaged", vec![]);
    let key = w.lib.save_to_mine(press("Spoilt"), NameClash::Ask).unwrap();
    let path = w.lib.path_of(&key).unwrap();
    fs::write(&path, "not a flow").unwrap();
    assert_eq!(w.lib.duplicate_to_mine(&key), Err(StoreError::Gone));
    let out = w.dir.path().join("spoilt.gflow");
    assert_eq!(w.lib.export(&key, &out), Err(StoreError::Gone));
    assert!(!out.exists());
    assert!(w.names().is_empty(), "the re-read leaves it out");
    assert_eq!(w.lib.skipped().len(), 1, "{:?}", w.lib.skipped());
    assert!(path.is_file(), "the file itself is kept");
}

#[test]
fn a_flow_whose_stick_isnt_a_device_id_is_refused_before_anything_is_written() {
    // Review s2 finding 5: Save must never answer Ok for a file its reader then refuses.
    let w = World::new("odd-stick", vec![]);
    let mut f = press("Odd stick");
    f.stick = Some("not-a-device-id".to_owned());
    let saved = w.lib.save_to_mine(f, NameClash::Ask);
    assert_eq!(saved, Err(StoreError::Broken(FlowFault::Stick)));
    assert_eq!(
        saved.unwrap_err().to_string(),
        "That flow can't be saved: its stick id isn't a device id."
    );
    assert!(w.files().is_empty(), "nothing is written");
    assert!(w.lib.skipped().is_empty());
}

#[test]
fn a_folder_file_with_a_bad_osc_target_port_is_kept_and_listed_as_damaged() {
    // The lead: "A bad OSC target port refuses the file, which is kept and listed as Damaged".
    let w = world_with("bad-port", vec![], &|folder| {
        let mut f = press("Ported");
        f.boxes.push(super::support::element(
            r#"<action id="b4" type="send-osc"><property type="string"><name>target</name><value>t1</value></property></action>"#,
        ));
        f.osc_targets = vec![crate::action_library::FlowOscTarget {
            id: "t1".to_owned(),
            name: "Mixer".to_owned(),
            host: "10.0.0.9".to_owned(),
            port: 9000,
        }];
        let path = put(folder, "Ported.gflow", &f, ItemOrigin::Mine, START);
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("port=\"9000\"", "port=\"70000\"");
        fs::write(&path, text).unwrap();
    });
    assert!(w.names().is_empty(), "{:?}", w.names());
    let skipped = w.lib.skipped();
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert_eq!(
        skipped[0].reason,
        FlowFileError::Damaged("an OSC target's port isn't a port number".to_owned())
    );
    assert!(
        w.folder().join("Ported.gflow").is_file(),
        "the file is kept"
    );
}
