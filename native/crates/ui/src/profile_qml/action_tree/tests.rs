// SPDX-License-Identifier: GPL-3.0-only

//! The binding tree's lock, signals and races. The tree's answers themselves are golden
//! tested against the old program in `gremlin_core::action_tree::tests`.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::{is_draft_outdated, CommitAt, ItemRef};
use gremlin_core::profile_model::{InputKey, LoadContext, ProfileModel};
use gremlin_core::threads;

use super::super::fake::{self, FakePort};
use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
/// Button 2's root: [Smart Toggle, Chain, Condition, Macro].
const ROOT: &str = "95f173a3-cffd-5664-9e84-408fa5254307";

fn key() -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, 2, "Default")
}

fn at() -> BindingAt {
    BindingAt {
        item: ItemRef::Input(key()),
        root: ROOT.to_owned(),
    }
}

fn ids(tree: &ActionTree) -> Vec<String> {
    tree.nodes().iter().map(|n| n.action.clone()).collect()
}

#[test]
fn a_move_redraws_the_binding_and_a_refused_one_changes_nothing() {
    let port = FakePort::with_file("actions_all.xml");
    let mut tree = BindingTree::new(&port, at());
    let before = ids(tree.tree());
    // The Chain (2) after the Condition (3).
    assert_eq!(
        tree.move_action(&port, 2, 3, None).unwrap(),
        [Out::Signal("rootActionChanged")]
    );
    let after = ids(tree.tree());
    assert_eq!(after[2], before[3]);
    assert_eq!(after[3], before[2]);
    // Into its own child: refused before anything changes, no signal.
    let xml = port.xml();
    assert!(tree.move_action(&port, 0, 1, None).unwrap().is_empty());
    assert_eq!(port.xml(), xml);
    // While the profile runs: refused.
    *port.locked.lock().unwrap() = true;
    assert!(tree.move_action(&port, 3, 2, None).unwrap().is_empty());
    assert!(tree.remove_action(&port, 1).unwrap().is_empty());
    assert_eq!(port.xml(), xml);
    *port.locked.lock().unwrap() = false;
    // The root has no parent to leave.
    let err = tree.remove_action(&port, 0).unwrap_err();
    assert!(matches!(err, SlotError::Refused(_)), "{err}");
    assert_eq!(err.detail(), "No action with sequence index None exists");
    assert_eq!(tree.sync_data(&port), [Out::Signal("rootActionChanged")]);
    assert!(tree.is_last_in_container(0).is_err());
}

/// Runs `f` on a program thread; `join` waits for its answer (bounded).
fn spawn<R: Send + 'static>(
    name: &str,
    f: impl FnOnce() -> R + Send + 'static,
) -> impl FnOnce() -> R {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = threads::start(
        name,
        move || {
            let _ = tx.send(f());
        },
        None,
    )
    .unwrap();
    move || {
        let answer = rx
            .recv_timeout(Duration::from_secs(30))
            .expect("the thread answered within 30 s");
        assert!(handle.wait(Duration::from_secs(5)));
        answer
    }
}

/// Every action id the saved text lists is in its library, and the binding's tree has
/// `count` actions.
fn whole(text: &str, count: usize) {
    let model = ProfileModel::load(text, None, &LoadContext::default()).expect("the copy loads");
    let tree = ActionTree::build(&model, ROOT);
    assert_eq!(tree.nodes().len(), count, "the copy holds the whole tree");
    for node in tree.nodes() {
        assert!(model.action(&node.action).is_some());
    }
}

/// The Run takes its copy of the profile (`xml_text`, as `profile_snapshot`) while the
/// editor moves actions: each copy is the profile before or after one whole move.
#[test]
fn a_run_copy_taken_during_moves_is_whole() {
    let port = Arc::new(FakePort::with_file("actions_all.xml"));
    let count = BindingTree::new(&*port, at()).tree().nodes().len();
    let editor_port = Arc::clone(&port);
    let editor = spawn("action tree edits", move || {
        let mut tree = BindingTree::new(&*editor_port, at());
        let mut moved = 0;
        for round in 0..300i64 {
            let n = i64::try_from(tree.tree().nodes().len()).unwrap();
            let (s, t) = (1 + round % (n - 1), 1 + (round * 7 + 3) % (n - 1));
            if tree.can_move(&*editor_port, s, t, None) {
                tree.move_action(&*editor_port, s, t, None).unwrap();
                moved += 1;
            }
        }
        moved
    });
    let mut copies = 0;
    for _ in 0..200 {
        let mut text = String::new();
        port.with_profile(&mut |m| text = m.xml_text());
        whole(&text, count);
        copies += 1;
    }
    assert!(editor() > 50);
    assert_eq!(copies, 200);
    whole(&port.xml(), count);
}

/// Undo puts the input back while an editor's pane commits its copy: the input ends as
/// the commit wrote it or as Undo put it back, whole; a commit that comes after the Undo
/// changed the input is refused as outdated (05 Q8), never half written.
#[test]
fn undo_during_an_editor_commit_leaves_one_whole_input() {
    for round in 0..20 {
        let port = Arc::new(FakePort::new(Some(fake::load("actions_all.xml"))));
        let count = BindingTree::new(&*port, at()).tree().nodes().len();
        let snapshot = with_open(&*port, |m| m.input_snapshot(&key())).unwrap();
        let draft = with_open(&*port, |m| m.open_draft(Some(&key()), None, None, false))
            .unwrap()
            .unwrap();
        let draft_root = with_open(&*port, |m| m.draft(draft).unwrap().roots()[0].clone()).unwrap();
        let undo_port = Arc::clone(&port);
        let undo_snapshot = snapshot.clone();
        let undo = spawn("undo", move || {
            for _ in 0..(round % 4) {
                with_open(&*undo_port, |m| {
                    m.put_input(&key(), undo_snapshot.as_ref(), false)
                })
                .unwrap()
                .unwrap();
            }
        });
        let mut tree = BindingTree::new(
            &*port,
            BindingAt {
                item: ItemRef::Draft(draft),
                root: draft_root,
            },
        );
        tree.move_action(&*port, 1, 3, None).unwrap();
        let committed = with_open(&*port, |m| m.commit(draft, &key(), CommitAt::Own)).unwrap();
        undo();
        if let Err(e) = &committed {
            assert!(is_draft_outdated(e), "round {round}: {e}");
        }
        let text = port.xml();
        let model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
        let root = model.input(&key()).unwrap().bindings[0].root_action.clone();
        let tree = ActionTree::build(&model, &root);
        assert_eq!(tree.nodes().len(), count, "round {round}");
        for node in tree.nodes() {
            assert!(model.action(&node.action).is_some(), "round {round}");
        }
    }
}
