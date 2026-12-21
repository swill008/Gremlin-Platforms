// SPDX-License-Identifier: GPL-3.0-only

//! Tests: Move... shows a folder problem in plain words (question 22 a).

use super::*;
use crate::library::move_error::MoveError;

/// A folder that can't be made says so in plain words naming the target, never Windows'
/// `[WinError ...]` text. Fails on the old code: the text was Windows' own.
#[test]
fn a_move_that_cant_make_its_folder_says_why_in_plain_words() {
    let f = fx();
    let dir = Dir::new();
    let blocker = dir.0.join("taken");
    std::fs::write(&blocker, b"a file").unwrap();
    let target = blocker.join("Library");
    let root = LibraryRoot::new(dir.0.join("from"));
    let Err(MoveError::Disk(text)) = f.lib.move_to(&root, &target, &|_: &Path| Ok(())) else {
        panic!("the folder can't be made inside a file");
    };
    assert!(
        text.starts_with(&format!(
            "The Device Library couldn't be moved to {}: ",
            target.display()
        )) && text.ends_with('.'),
        "{text}"
    );
    assert!(
        !text.contains("WinError") && !text.contains("Errno"),
        "{text}"
    );
}
