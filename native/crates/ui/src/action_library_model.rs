// SPDX-License-Identifier: GPL-3.0-only

//! `ActionLibrary`: the Action Library window's Qt object (16 S151-S175; contract B 3.6;
//! `ActionLibrary { remember: true }` in `qml/WindowActionLibrary.qml`, `import Gremlin.Backend`).
//! A thin shell: every rule and every word is [`LibraryWindow`]'s, the program is the installed
//! [`crate::backends::action_library::ActionLibraryEnv`].
//!
//! While the object lives it follows the store's change notice and the Run (16 S170, S175,
//! S199), each handed to this thread through `qt_thread().queue` and never waited for.
//! `Topic::ActionLibraryChanged` is not one of the signal hub's topics (`Topic::ALL`), so it is
//! passed on here as the element's own signal `libraryChanged` (LIBHOST's note). Without an
//! installed env every property is empty and every call answers "".

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, list_json, READ = get_list_json, NOTIFY = changed)]
        #[qproperty(QString, details_json, READ = get_details_json, NOTIFY = changed)]
        #[qproperty(QString, refusal, READ = get_refusal, NOTIFY = changed)]
        #[qproperty(QString, selected, READ = get_selected, NOTIFY = changed)]
        #[qproperty(QString, folder, READ = get_folder, NOTIFY = changed)]
        #[qproperty(bool, running, READ = get_running, NOTIFY = changed)]
        #[qproperty(bool, remember, READ = get_remember, WRITE = set_remember, NOTIFY = changed)]
        type ActionLibrary = super::ActionLibraryRust;

        fn get_list_json(self: &ActionLibrary) -> QString;
        fn get_details_json(self: &ActionLibrary) -> QString;
        fn get_refusal(self: &ActionLibrary) -> QString;
        fn get_selected(self: &ActionLibrary) -> QString;
        fn get_folder(self: &ActionLibrary) -> QString;
        fn get_running(self: &ActionLibrary) -> bool;
        fn get_remember(self: &ActionLibrary) -> bool;
        fn set_remember(self: Pin<&mut ActionLibrary>, value: bool);

        /// The list, the details, the selection or the Run changed.
        #[qsignal]
        fn changed(self: Pin<&mut ActionLibrary>);
        /// The store's list changed (`Topic::ActionLibraryChanged`, 16 S170): a save, a
        /// duplicate, a rename, a delete, an import, or a read of the folder that found a change.
        #[qsignal]
        fn library_changed(self: Pin<&mut ActionLibrary>);

        #[qinvokable]
        fn start_fits(self: Pin<&mut ActionLibrary>, control_input: &QString);
        #[qinvokable]
        fn select(self: Pin<&mut ActionLibrary>, row: &QString) -> QString;
        #[qinvokable]
        fn set_find(self: Pin<&mut ActionLibrary>, find: &QString) -> QString;
        #[qinvokable]
        fn filter(
            self: Pin<&mut ActionLibrary>,
            show: &QString,
            level: &QString,
            fits: &QString,
        ) -> QString;
        #[qinvokable]
        fn toggle_group(self: Pin<&mut ActionLibrary>, group: &QString);
        #[qinvokable]
        fn menu_json(self: &ActionLibrary, row: &QString, place: &QString) -> QString;
        #[qinvokable]
        fn reload(self: Pin<&mut ActionLibrary>) -> bool;
        #[qinvokable]
        fn duplicate(self: Pin<&mut ActionLibrary>, row: &QString) -> QString;
        #[qinvokable]
        fn rename(self: Pin<&mut ActionLibrary>, row: &QString, name: &QString) -> QString;
        #[qinvokable]
        fn describe(self: Pin<&mut ActionLibrary>, row: &QString, description: &QString)
            -> QString;
        #[qinvokable]
        fn delete_question(self: Pin<&mut ActionLibrary>, row: &QString) -> QString;
        #[qinvokable]
        fn delete_row(self: Pin<&mut ActionLibrary>, row: &QString) -> QString;
        #[qinvokable]
        fn show_in_folder(self: Pin<&mut ActionLibrary>, row: &QString) -> QString;
        /// C's shared FlowFileBoxes (16 S184-S187): the paths as a JSON list; answers
        /// `action_library_files::import_json`'s JSON, the last added row selected (S185).
        #[qinvokable]
        fn import_flows(self: Pin<&mut ActionLibrary>, paths_json: &QString) -> QString;
        /// `{path}` or `{refused}` (`action_library_files::export_json`).
        #[qinvokable]
        fn export_flow(self: &ActionLibrary, key: &QString, path: &QString) -> QString;
        /// The Save box's `<name>.gflow`.
        #[qinvokable]
        fn export_name(self: &ActionLibrary, key: &QString) -> QString;
    }

    impl cxx_qt::Initialize for ActionLibrary {}
    impl cxx_qt::Threading for ActionLibrary {}
}

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, SubscriptionId, Topic};
use serde_json::{json, Value};

use crate::action_library_files::{export_file_name, export_json, import_json};
use crate::action_library_window::menu::MenuPlace;
use crate::action_library_window::LibraryWindow;
use crate::backends::action_library::{self as env_mod, ActionLibraryEnv};

/// The notices the window follows: the store's change (16 S170) and the Run, which greys and
/// ungreys what puts an item into the profile (16 S175, S199).
pub(crate) const TOPICS: [Topic; 3] = [
    Topic::ActionLibraryChanged,
    Topic::RunStarted,
    Topic::RunStopped,
];

/// Rust state behind `ActionLibrary`: no rules without an installed env.
#[derive(Default)]
pub struct ActionLibraryRust {
    env: Option<Arc<dyn ActionLibraryEnv>>,
    rules: Option<LibraryWindow>,
    remember: bool,
    hub: Option<Arc<dyn NoticeHub>>,
    subscriptions: Vec<SubscriptionId>,
}

impl Drop for ActionLibraryRust {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.take() {
            for id in self.subscriptions.drain(..) {
                hub.unsubscribe(id);
            }
        }
    }
}

impl cxx_qt::Initialize for qobject::ActionLibrary {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(env) = env_mod::env() else {
            return;
        };
        let hub = env.hub();
        let mut subscriptions = Vec::new();
        for topic in TOPICS {
            let handle = self.qt_thread();
            subscriptions.push(hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice: &Notice| {
                    let notice = notice.clone();
                    let _ = handle.queue(move |model| model.notice(&notice));
                }),
            ));
        }
        let mut rust = self.as_mut().rust_mut();
        rust.rules = Some(LibraryWindow::new(Arc::clone(&env), false));
        rust.env = Some(env);
        rust.hub = Some(hub);
        rust.subscriptions = subscriptions;
    }
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

impl qobject::ActionLibrary {
    fn read<T: Default>(&self, f: impl FnOnce(&LibraryWindow) -> T) -> T {
        self.rules.as_ref().map(f).unwrap_or_default()
    }

    /// Runs a rule and tells the window.
    fn step(mut self: Pin<&mut Self>, f: impl FnOnce(&mut LibraryWindow) -> String) -> QString {
        let answer = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .map(f)
            .unwrap_or_default();
        self.changed();
        qs(&answer)
    }

    fn notice(mut self: Pin<&mut Self>, notice: &Notice) {
        if notice.topic() == Topic::ActionLibraryChanged {
            self.as_mut().library_changed();
        }
        self.changed();
    }

    fn get_list_json(&self) -> QString {
        qs(&self
            .rules
            .as_ref()
            .map_or_else(|| "{}".to_owned(), LibraryWindow::list_json))
    }

    fn get_details_json(&self) -> QString {
        qs(&self
            .rules
            .as_ref()
            .map_or_else(|| "{}".to_owned(), LibraryWindow::details_json))
    }

    fn get_refusal(&self) -> QString {
        qs(&self.read(|r| r.refusal().to_owned()))
    }

    fn get_selected(&self) -> QString {
        qs(&self.read(LibraryWindow::selected))
    }

    fn get_folder(&self) -> QString {
        qs(&self
            .env
            .as_ref()
            .map(|env| env.store().folder().display().to_string())
            .unwrap_or_default())
    }

    fn get_running(&self) -> bool {
        self.env.as_ref().is_some_and(|env| env.running())
    }

    fn get_remember(&self) -> bool {
        self.remember
    }

    /// The window sets `remember: true` (Show and Level as it was left, 01 S262); the panel's
    /// menu helper leaves it false. Set once, before the first call: the rules start again.
    fn set_remember(mut self: Pin<&mut Self>, value: bool) {
        if self.remember == value {
            return;
        }
        let mut rust = self.as_mut().rust_mut();
        rust.remember = value;
        if let Some(env) = rust.env.clone() {
            rust.rules = Some(LibraryWindow::new(env, value));
        }
        self.changed();
    }

    fn start_fits(self: Pin<&mut Self>, control_input: &QString) {
        let control_input = control_input.to_string();
        self.step(|r| {
            r.start_fits(&control_input);
            String::new()
        });
    }

    fn select(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.select(&row))
    }

    fn set_find(self: Pin<&mut Self>, find: &QString) -> QString {
        let find = find.to_string();
        self.step(|r| r.set_filter(Some(&find), None, None, None))
    }

    /// Show, Level and Fits (16 S152); an empty word leaves that part as it is.
    fn filter(self: Pin<&mut Self>, show: &QString, level: &QString, fits: &QString) -> QString {
        let [show, level, fits] = [show, level, fits].map(QString::to_string);
        let given = |word: &str| (!word.is_empty()).then_some(word.to_owned());
        let (show, level, fits) = (given(&show), given(&level), given(&fits));
        self.step(|r| r.set_filter(None, show.as_deref(), level.as_deref(), fits.as_deref()))
    }

    fn toggle_group(self: Pin<&mut Self>, group: &QString) {
        let group = group.to_string();
        self.step(|r| {
            r.toggle_group(&group);
            String::new()
        });
    }

    /// The item menu of `row` in "window" or "panel" (16 S171).
    fn menu_json(&self, row: &QString, place: &QString) -> QString {
        let row = row.to_string();
        let place = MenuPlace::of_word(&place.to_string()).unwrap_or(MenuPlace::Window);
        qs(&self.read(|r| r.menu_json(&row, place)))
    }

    /// 16 S170: the window got focus, so the folder is read again.
    fn reload(mut self: Pin<&mut Self>) -> bool {
        let changed = self
            .as_mut()
            .rust_mut()
            .rules
            .as_mut()
            .is_some_and(LibraryWindow::reload);
        self.changed();
        changed
    }

    fn duplicate(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.duplicate(&row))
    }

    fn rename(self: Pin<&mut Self>, row: &QString, name: &QString) -> QString {
        let (row, name) = (row.to_string(), name.to_string());
        self.step(|r| r.rename(&row, &name))
    }

    fn describe(self: Pin<&mut Self>, row: &QString, description: &QString) -> QString {
        let (row, description) = (row.to_string(), description.to_string());
        self.step(|r| r.describe(&row, &description))
    }

    fn delete_question(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.delete_question(&row))
    }

    fn delete_row(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.delete(&row))
    }

    fn show_in_folder(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.show_in_folder(&row))
    }

    /// Import Flow… (16 S185-S187) through C's one answer shape; the last added row is selected
    /// and its group opened (S185, detail 3.8 i).
    fn import_flows(mut self: Pin<&mut Self>, paths_json: &QString) -> QString {
        let Some(env) = self.env.clone() else {
            return qs("{}");
        };
        let answer = match paths_of(&paths_json.to_string()) {
            Ok(paths) => import_json(&env.store(), &paths),
            Err(error) => error,
        };
        if let Some(key) = last_added(&answer) {
            if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
                rules.select(&key);
            }
        }
        self.changed();
        qs(&answer.to_string())
    }

    /// Export Flow… (16 S184): the item with this key text written to `path`.
    fn export_flow(&self, key: &QString, path: &QString) -> QString {
        let Some(env) = self.env.as_ref() else {
            return qs("{}");
        };
        let path = path.to_string();
        qs(&export_json(&env.store(), &key.to_string(), Path::new(&path)).to_string())
    }

    fn export_name(&self, key: &QString) -> QString {
        qs(&self
            .env
            .as_ref()
            .map(|env| export_file_name(&env.store(), &key.to_string()))
            .unwrap_or_default())
    }
}

/// The paths of `importFlows` (a JSON list of strings), or the API's `bad_args` in C's words.
fn paths_of(paths_json: &str) -> Result<Vec<PathBuf>, Value> {
    serde_json::from_str::<Vec<String>>(paths_json)
        .map(|paths| paths.into_iter().map(PathBuf::from).collect())
        .map_err(|_| json!({"error": "The files to import must be a list of paths.", "code": "bad_args"}))
}

/// The key of the last row an import added, if any.
fn last_added(answer: &Value) -> Option<String> {
    answer["added"]
        .as_array()?
        .last()?
        .get("key")?
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use gremlin_core::notices::Topic;

    /// 16 S170, S175: the window follows the store's change and the Run. Fails on the old code:
    /// no such element.
    #[test]
    fn the_window_follows_the_library_and_the_run() {
        for topic in [
            Topic::ActionLibraryChanged,
            Topic::RunStarted,
            Topic::RunStopped,
        ] {
            assert!(super::TOPICS.contains(&topic), "{topic:?}");
        }
    }

    /// 16 S185: Import Flow… takes a list of paths (the API's one path is a list of one) and
    /// selects the last row it added. Fails on the old code: no importFlows.
    #[test]
    fn import_takes_a_list_of_paths_and_names_the_last_added() {
        use std::path::PathBuf;
        assert_eq!(
            super::paths_of(r#"["E:\\a.gflow", "b.gflow"]"#).unwrap(),
            [PathBuf::from(r"E:\a.gflow"), PathBuf::from("b.gflow")]
        );
        let bad = super::paths_of("\"a.gflow\"").unwrap_err();
        assert_eq!(bad["code"], "bad_args");
        let answer = serde_json::json!({"added": [{"key": "file:A.gflow", "name": "A"},
                                                  {"key": "file:B.gflow", "name": "B"}],
                                        "refused": [], "message": ""});
        assert_eq!(super::last_added(&answer).as_deref(), Some("file:B.gflow"));
        assert_eq!(super::last_added(&serde_json::json!({"added": []})), None);
    }
}
