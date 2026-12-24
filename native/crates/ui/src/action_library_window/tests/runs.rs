// SPDX-License-Identifier: GPL-3.0-only

//! Each action's store call and its answer (16 S172-S175, S210; 13 S179; A 4).

use std::sync::atomic::Ordering;

use gremlin_core::action_library::{FlowLevel, ItemKey};
use serde_json::json;

use super::{fake, group, names, parsed, press, window};

/// 16 S172, 13 S179, A-Q11 a: Rename takes one line cut to 40 on Mine and Imported; a built-in
/// is read-only; a Plain action is part of the program; a name its group already holds is refused
/// with S183's sentence; no name is `bad_args`.
#[test]
fn rename_takes_one_line_of_40_and_a_builtin_is_read_only() {
    let env = fake();
    let key = env.mine(press("Old name", FlowLevel::Simple));
    env.mine(press("Taken", FlowLevel::Simple));
    let came = env.imported(&press("Came in", FlowLevel::Simple));
    let mut win = window(&env);
    assert_eq!(win.select(&key.text()), "");
    let long = format!("New\nname {}", "x".repeat(60));
    assert_eq!(win.rename(&key.text(), &long), "");
    let selected = parsed(&win.list_json())["selected"]
        .as_str()
        .unwrap()
        .to_owned();
    let item = env.store.get(&ItemKey::parse(&selected).unwrap()).unwrap();
    assert_eq!(item.flow.name.chars().count(), 40);
    assert!(
        item.flow.name.starts_with("New name xxx"),
        "{}",
        item.flow.name
    );
    assert!(!item.flow.name.contains('\n'));
    assert_eq!(win.refusal(), "");

    assert_eq!(win.rename("Came in", "Imported name"), "");
    assert!(
        env.store.get(&came).is_none(),
        "the key follows the file name"
    );
    assert_eq!(env.store.named("Imported name").len(), 1);

    assert_eq!(
        win.rename("builtIn:0", "Mine now"),
        "Built-in items are read-only."
    );
    assert_eq!(win.refusal(), "Built-in items are read-only.");
    assert_eq!(
        win.rename("Tempo", "Mine now"),
        "A Plain action is part of the program, so it can't be changed."
    );
    assert_eq!(
        win.rename(&selected, "taken"),
        "A flow called taken is already in Mine."
    );
    assert_eq!(
        parsed(&win.rename(&selected, "  ")),
        json!({"error": "A flow needs a name.", "code": "bad_args"})
    );
}

/// 16 S173 (detail 3.8 i): Duplicate to Mine adds "<name> (copy)", selects it and opens Mine;
/// "(copy 2)" next; a Plain action can't be duplicated.
#[test]
fn duplicate_selects_the_copy() {
    let env = fake();
    let mut win = window(&env);
    win.toggle_group("mine");
    assert_eq!(group(&parsed(&win.list_json()), "mine")["open"], false);
    let answer = parsed(&win.duplicate("Short / long press"));
    assert_eq!(answer["row"], "Short / long press (copy)");
    let key = answer["key"].as_str().unwrap().to_owned();
    assert!(key.starts_with("file:"), "{key}");
    let list = parsed(&win.list_json());
    assert_eq!(list["selected"], key);
    assert_eq!(group(&list, "mine")["open"], true);
    assert_eq!(names(group(&list, "mine")), ["Short / long press (copy)"]);
    let copy = env.store.get(&ItemKey::parse(&key).unwrap()).unwrap();
    let original = env.store.get(&ItemKey::BuiltIn(0)).unwrap();
    assert_eq!(copy.flow.description, original.flow.description);
    assert_eq!(copy.flow.level, original.flow.level);
    assert_eq!(copy.flow.boxes.len(), original.flow.boxes.len());
    let again = parsed(&win.duplicate("builtIn:0"));
    assert_eq!(again["row"], "Short / long press (copy 2)");
    assert_eq!(
        win.duplicate("Tempo"),
        "A Plain action can't be duplicated."
    );
}

/// 16 S174, 01 S140: Delete asks first, naming the item and its group; after the answer the
/// file is gone and the selection moves on (detail 3.8 g); nothing goes to History (the store
/// has no handle on it). It works while the profile is running (S175).
#[test]
fn delete_removes_the_file_after_the_answer() {
    let env = fake();
    let first = env.mine(press("First", FlowLevel::Simple));
    let second = env.mine(press("Second", FlowLevel::Simple));
    let came = env.imported(&press("Came in", FlowLevel::Simple));
    env.running.store(true, Ordering::SeqCst);
    let mut win = window(&env);
    assert_eq!(
        parsed(&win.delete_question(&second.text())),
        json!({
            "title": "Delete Second?",
            "text": "Second will be deleted from Mine.",
            "warning": "This can't be undone.",
            "yes": "Delete",
            "no": "Cancel",
        })
    );
    assert_eq!(
        parsed(&win.delete_question("Came in"))["text"],
        "Came in will be deleted from Imported."
    );
    assert_eq!(
        win.delete_question("builtIn:0"),
        "Built-in items are read-only."
    );
    let path = env.store.path_of(&second).unwrap();
    assert!(path.is_file(), "asking deletes nothing");

    assert_eq!(win.select(&second.text()), "");
    assert_eq!(win.delete(&second.text()), "");
    assert!(!path.exists());
    let list = parsed(&win.list_json());
    assert_eq!(names(group(&list, "mine")), ["First"]);
    assert_eq!(list["selected"], first.text(), "the next row of the group");
    assert_eq!(win.delete(&first.text()), "");
    assert_eq!(
        parsed(&win.list_json())["selected"],
        "",
        "the group is empty"
    );
    assert_eq!(win.delete("builtIn:0"), "Built-in items are read-only.");
    assert!(env.store.get(&came).is_some());
}

/// A 4: a file gone by hand is `not_found`; a name several rows share, in any groups, is
/// `bad_args` listing their keys (16 S210); a file that can't be written is `failed`.
#[test]
fn the_store_errors_map_to_codes() {
    let env = fake();
    let key = env.mine(press("Gone soon", FlowLevel::Simple));
    let mut win = window(&env);
    std::fs::remove_file(env.store.path_of(&key).unwrap()).unwrap();
    assert_eq!(
        parsed(&win.describe(&key.text(), "words")),
        json!({"error": "That's no longer in the Action Library.", "code": "not_found"})
    );
    // A built-in and a flow of Mine share a name: naming it is ambiguous too.
    let mine = env.mine(press("Short / long press", FlowLevel::Simple));
    let answer = parsed(&win.duplicate("short / LONG press"));
    assert_eq!(answer["code"], "bad_args");
    assert_eq!(
        answer["error"],
        format!(
            "2 items are called short / LONG press: builtIn:0, {}.",
            mine.text()
        )
    );
    // The Action Library folder is a file: no copy can be written there.
    let blocked = fake();
    let mut blocked_win = window(&blocked);
    let folder = blocked.folder();
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::write(&folder, b"not a folder").unwrap();
    let failed = parsed(&blocked_win.duplicate("builtIn:0"));
    assert_eq!(failed["code"], "failed", "{failed}");
    assert!(!failed["error"].as_str().unwrap().is_empty());
    assert_eq!(
        parsed(&win.describe("Short / long press (x)", "w")),
        json!({
            "error": "Nothing in the Action Library is called Short / long press (x).",
            "code": "not_found"
        })
    );
    // Show in Folder: the folder for an item of Mine; a built-in has no file.
    assert_eq!(win.show_in_folder(&mine.text()), "");
    assert_eq!(*env.shown.lock().unwrap(), [env.folder()]);
    assert_eq!(
        win.show_in_folder("builtIn:1"),
        "A built-in flow is part of the program, so it has no file."
    );
}

/// 16 S171, S172, S174 (contract B 4.1 "as rename"; the user's words, 2026-12-24): a Plain
/// action answers one sentence on Rename, Edit Description, Delete, its question and Show in
/// Folder, and nothing is shown or written.
#[test]
fn a_plain_action_is_part_of_the_program_on_rename_describe_delete_and_show_in_folder() {
    let env = fake();
    let mut win = window(&env);
    let sentence = "A Plain action is part of the program, so it can't be changed.";
    assert_eq!(win.rename("Tempo", "Mine now"), sentence);
    assert_eq!(win.describe("Tempo", "words"), sentence);
    assert_eq!(win.delete_question("plain:tempo"), sentence);
    assert_eq!(win.delete("Tempo"), sentence);
    assert_eq!(win.show_in_folder("Tempo"), sentence);
    assert!(env.shown.lock().unwrap().is_empty());
}
