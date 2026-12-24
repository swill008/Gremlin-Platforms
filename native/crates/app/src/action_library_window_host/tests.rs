// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window over the test-mode program (contract B 5.3), on real folders in a
//! temporary home: the program's store, a file put in its folder by hand, Show and Level kept in
//! the real settings, Show in Folder through the port. Nothing here touches the user's folders
//! or opens File Explorer.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::action_library::{
    read_gflow, write_gflow, FileUse, ItemOrigin, NameClash, SavedAt, SavedFlow,
};
use gremlin_ui::action_library_window::LibraryWindow;
use gremlin_ui::backends::action_library::{self, ActionLibraryEnv};
use serde_json::Value;

use super::{folder_url, ProgramActionLibraryEnv};
use crate::program_screens::tests::{world, World};
use crate::xbox_wiring::Desktop;

/// The golden flow (`test/golden_files/flows/short_long_press.gflow`).
const GOLDEN: &str = include_str!("../../../../../test/golden_files/flows/short_long_press.gflow");

fn flow(name: &str) -> SavedFlow {
    let mut flow = read_gflow(GOLDEN).unwrap().0;
    flow.name = name.to_owned();
    flow
}

/// A Mine file as the store writes it, put in `folder` with `std::fs` (a file put there by hand).
fn put_file(folder: &Path, name: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let text = write_gflow(
        &flow(name),
        FileUse::Folder(ItemOrigin::Mine, SavedAt(1_766_577_600)),
        "1.2.3",
    );
    std::fs::write(folder.join(format!("{name}.gflow")), text).unwrap();
}

/// The desktop port: what would have been opened.
#[derive(Default)]
struct Opened(Mutex<Vec<String>>);

impl Desktop for Opened {
    fn open_url(&self, url: &str) {
        self.0.lock().unwrap().push(url.to_owned());
    }

    fn open_joy_cpl(&self) -> Result<(), String> {
        Ok(())
    }
}

fn env_of(
    w: &World,
    library: &crate::library_wiring::ProgramLibrary,
) -> (Arc<dyn ActionLibraryEnv>, Arc<Opened>) {
    let opened = Arc::new(Opened::default());
    let env = ProgramActionLibraryEnv::new(
        Arc::clone(&library.action_library),
        &w.config,
        &w.notices,
        Arc::clone(&opened) as Arc<dyn Desktop>,
    );
    (Arc::new(env), opened)
}

fn list(window: &LibraryWindow) -> Value {
    serde_json::from_str(&window.list_json()).unwrap()
}

/// The names in the list's group `key`.
fn names(list: &Value, key: &str) -> Vec<String> {
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["key"] == key)
        .flat_map(|g| g["rows"].as_array().unwrap().clone())
        .map(|r| r["name"].as_str().unwrap().to_owned())
        .collect()
}

/// 16 S170, contract B 5.3: the installed env's store is the program's one store, over
/// `<data>\action library` beside the Device Library. Fails on the old code: no window host.
#[test]
fn the_window_reads_the_programs_library() {
    let w = world("alw-reads");
    let library = w.install();
    super::install(&library, &w.config, &w.notices, true);
    let env = action_library::env().expect("installed");
    assert!(Arc::ptr_eq(&env.store(), &library.action_library));
    assert_eq!(env.store().folder(), w.folders.action_library_dir());
    library
        .action_library
        .save_to_mine(flow("Saved one"), NameClash::Ask)
        .unwrap();
    let window = LibraryWindow::new(env, true);
    assert_eq!(names(&list(&window), "mine"), ["Saved one"]);
    action_library::uninstall();
    w.finish();
}

/// 16 S170: a `.gflow` put in the folder with `std::fs` shows once the window reads the folder
/// again (on focus), and not before. Fails on the old code: no window host.
#[test]
fn a_file_put_there_by_hand_shows_after_focus() {
    let w = world("alw-by-hand");
    let library = w.install();
    let (env, _) = env_of(&w, &library);
    let mut window = LibraryWindow::new(env, true);
    put_file(&w.folders.action_library_dir(), "By hand");
    assert!(
        names(&list(&window), "imported").is_empty() && names(&list(&window), "mine").is_empty()
    );
    assert!(window.reload());
    let now = list(&window);
    let all = [names(&now, "mine"), names(&now, "imported")].concat();
    assert_eq!(all, ["By hand"]);
    w.finish();
}

/// 01 S262, 16 S155: Show and Level are kept in the program's settings and a new window starts
/// with them; Find starts empty and Fits at any control. Fails on the old code: no window host.
#[test]
fn show_and_level_survive_a_new_window() {
    let w = world("alw-memory");
    let library = w.install();
    // The program registers its settings at start-up (`tool-rows` among them); the test world
    // does not, so it is done here as the program does.
    gremlin_core::settings_registry::register_all(&w.config, &w.folders).unwrap();
    let (env, _) = env_of(&w, &library);
    let mut first = LibraryWindow::new(env, true);
    assert_eq!(
        first.set_filter(Some("toggle"), Some("flows"), Some("simple"), Some("axis")),
        ""
    );
    drop(first);
    let (env, _) = env_of(&w, &library);
    let second = list(&LibraryWindow::new(env, true));
    assert_eq!(
        (
            &second["show"],
            &second["level"],
            &second["find"],
            &second["fits"]
        ),
        (
            &Value::from("flows"),
            &Value::from("simple"),
            &Value::from(""),
            &Value::from("any")
        )
    );
    w.finish();
}

/// 16 S171 (B-Q5 a): Show in Folder opens the Action Library folder through the desktop port
/// (quiet in test mode), never File Explorer itself. Fails on the old code: no window host.
#[test]
fn show_in_folder_goes_to_the_port_not_explorer() {
    let w = world("alw-folder");
    let library = w.install();
    let key = library
        .action_library
        .save_to_mine(flow("In a folder"), NameClash::Ask)
        .unwrap();
    let (env, opened) = env_of(&w, &library);
    let mut window = LibraryWindow::new(env, true);
    assert_eq!(window.show_in_folder(&key.text()), "");
    assert_eq!(
        *opened.0.lock().unwrap(),
        [folder_url(&w.folders.action_library_dir())]
    );
    w.finish();
}

/// The address the shell opens for a folder.
#[test]
fn a_folder_is_opened_by_its_file_address() {
    assert_eq!(
        folder_url(Path::new(r"E:\home\action library")),
        "file:///E:/home/action library"
    );
}
