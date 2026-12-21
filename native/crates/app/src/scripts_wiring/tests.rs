// SPDX-License-Identifier: GPL-3.0-only

//! The Scripts page's program side over fakes: the list follows the open profile, and the
//! page's rows are shown again after every change. No interpreter (a counting loader) and no
//! Qt.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gremlin_core::event::InputType;
use gremlin_core::logical_rows::{Ident, LogicalRow};
use gremlin_core::notices::{Notice, Origin};
use gremlin_core::osc_rows::OscRow;
use gremlin_core::script_list::Declared;
use gremlin_ui::scripts_window::{Res, ScriptsError};

use super::*;
use crate::profile_host::tests::world;

const EMPTY: &str = include_str!("../../../../../test/golden_files/profile/empty.xml");
const WAIT: Duration = Duration::from_secs(20);

/// A loader that declares nothing and counts its starts.
#[derive(Default)]
struct CountingLoader(AtomicUsize);

impl ScriptLoader for CountingLoader {
    fn declare(&self, _: &Path) -> Result<Vec<Declared>, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
}

struct NoLogical;

impl LogicalRefs for NoLogical {
    fn inputs_of_type(&self, _: &[InputType]) -> Vec<LogicalRow> {
        Vec::new()
    }
    fn create(&self, _: InputType) -> Result<LogicalRow, String> {
        Err("no Logical Device here".to_owned())
    }
    fn identifier_of_uid(&self, _: &str) -> Option<Ident> {
        None
    }
    fn uid_of(&self, _: InputType, _: i64) -> Option<String> {
        None
    }
    fn exists(&self, _: Ident) -> bool {
        false
    }
    fn label_of(&self, _: Ident) -> Result<String, String> {
        Err("no such control".to_owned())
    }
    fn resolve_reference(
        &self,
        _: Option<&str>,
        _: InputType,
        _: i64,
    ) -> (Option<Ident>, Option<String>) {
        (None, None)
    }
}

struct NoOsc;

impl OscRefs for NoOsc {
    fn rows(&self) -> Vec<OscRow> {
        Vec::new()
    }
    fn by_uid(&self, _: &str) -> Option<OscRow> {
        None
    }
}

struct NoIdentifiers;

impl IdentifierObjects for NoIdentifiers {
    fn create(&self, _: usize, _: InputType, _: i64) -> Res<usize> {
        Err(ScriptsError::Internal("no Qt here".to_owned()))
    }
    fn fields(&self, _: usize) -> Res<(InputType, i64)> {
        Err(ScriptsError::Internal("no Qt here".to_owned()))
    }
}

fn list_over(host: &Arc<ProfileHost>, loader: Arc<CountingLoader>) -> ScriptList {
    let layout: Arc<dyn KeyLayout + Send + Sync> = Arc::new(gremlin_scripting::NullKeyLayout);
    make_list(ListParts {
        profile: Arc::clone(host) as _,
        loader,
        logical: Arc::new(NoLogical),
        osc: Arc::new(NoOsc),
        keys: Arc::new(Mutex::new(KeyTables::new())),
        key_layout: layout,
    })
    .0
}

fn follow_over(
    host: &Arc<ProfileHost>,
    list: &ScriptList,
    refreshed: &Arc<AtomicUsize>,
) -> ProfileFollow {
    let serial_of = Arc::clone(host);
    let counted = Arc::clone(refreshed);
    ProfileFollow {
        serial: Arc::new(move || serial_of.serial()),
        reload: Arc::new({
            let list = list.clone();
            move || list.reload()
        }),
        refresh: Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }),
    }
}

fn profile_with_script(folder: &Path, file: &str) -> std::path::PathBuf {
    let script = folder.join(file);
    std::fs::write(&script, "# a script\n").expect("the script file");
    let xml = EMPTY.replace(
        "<scripts/>",
        &format!(
            "<scripts><script id=\"00000000-0000-4000-8000-000000000001\">\
             <property type=\"path\"><name>path</name><value>{}</value></property>\
             <property type=\"string\"><name>name</name><value>{file}</value></property>\
             </script></scripts>",
            script.to_string_lossy()
        ),
    );
    let path = folder.join("with_script.xml");
    std::fs::write(&path, xml).expect("the profile file");
    path
}

fn changed(hub: &Arc<gremlin_core::notices::hub::Hub>) {
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
}

#[test]
fn a_loaded_profile_starts_its_scripts_and_a_new_one_drops_them() {
    let w = world("scripts-wiring-load", 0);
    let loader = Arc::new(CountingLoader::default());
    let list = list_over(&w.host, Arc::clone(&loader));
    let refreshed = Arc::new(AtomicUsize::new(0));
    let _ = follow_profile(&*w.hub, follow_over(&w.host, &list, &refreshed));

    let path = profile_with_script(&w.dir.0, "one.py");
    w.host.load(&path).expect("the profile loads");
    changed(&w.hub);
    assert!(list.wait_started(WAIT));
    assert_eq!(
        loader.0.load(Ordering::SeqCst),
        1,
        "the script started once"
    );
    assert_eq!(list.script_count(), 1);
    assert_eq!(list.script(0).expect("the row").name, "one.py");
    assert_eq!(refreshed.load(Ordering::SeqCst), 1);

    w.host.open_new();
    changed(&w.hub);
    assert_eq!(list.script_count(), 0);
    assert!(list.script(0).is_none());
    assert_eq!(refreshed.load(Ordering::SeqCst), 2);
}

#[test]
fn a_change_that_opens_no_other_profile_only_shows_the_rows_again() {
    let w = world("scripts-wiring-same", 0);
    let loader = Arc::new(CountingLoader::default());
    let list = list_over(&w.host, Arc::clone(&loader));
    let refreshed = Arc::new(AtomicUsize::new(0));
    let _ = follow_profile(&*w.hub, follow_over(&w.host, &list, &refreshed));
    let path = profile_with_script(&w.dir.0, "two.py");
    w.host.load(&path).expect("the profile loads");
    changed(&w.hub);
    assert!(list.wait_started(WAIT));
    for _ in 0..3 {
        changed(&w.hub);
    }
    assert!(list.wait_started(WAIT));
    assert_eq!(
        loader.0.load(Ordering::SeqCst),
        1,
        "an edit of the same profile starts nothing again"
    );
    assert_eq!(refreshed.load(Ordering::SeqCst), 4);
}

#[test]
fn another_profile_opened_starts_the_scripts_again() {
    let w = world("scripts-wiring-restore", 0);
    let loader = Arc::new(CountingLoader::default());
    let list = list_over(&w.host, Arc::clone(&loader));
    let refreshed = Arc::new(AtomicUsize::new(0));
    let _ = follow_profile(&*w.hub, follow_over(&w.host, &list, &refreshed));
    let path = profile_with_script(&w.dir.0, "three.py");
    let serial = w.host.serial();
    w.host.load(&path).expect("the profile loads");
    assert_ne!(w.host.serial(), serial, "another profile is open");
    changed(&w.hub);
    assert!(list.wait_started(WAIT));
    w.host.open_new();
    w.host.load(&path).expect("the profile loads again");
    changed(&w.hub);
    assert!(list.wait_started(WAIT));
    assert_eq!(
        loader.0.load(Ordering::SeqCst),
        2,
        "started again for the other profile"
    );
}

#[test]
fn the_backend_is_made_over_the_list() {
    let w = world("scripts-wiring-backend", 0);
    let loader = Arc::new(CountingLoader::default());
    let layout: Arc<dyn KeyLayout + Send + Sync> = Arc::new(gremlin_scripting::NullKeyLayout);
    let (list, keys) = make_list(ListParts {
        profile: Arc::clone(&w.host) as _,
        loader,
        logical: Arc::new(NoLogical),
        osc: Arc::new(NoOsc),
        keys: Arc::new(Mutex::new(KeyTables::new())),
        key_layout: layout,
    });
    let backend = backend_over(
        &list,
        keys,
        Arc::new(InstalledFacts),
        Arc::new(NoIdentifiers),
    );
    // The backend's list is this list: a script added through it is the list's.
    use gremlin_ui::scripts_window::ScriptsBackend;
    assert_eq!(backend.script_count(), 0);
}

#[test]
fn the_targets_are_the_file_owner_s_id_and_name_pairs() {
    let doc = |id: &str, name: &str| -> Doc {
        let mut doc = Doc::new();
        doc.insert("id".to_owned(), serde_json::json!(id));
        doc.insert("name".to_owned(), serde_json::json!(name));
        doc
    };
    let rows = vec![doc("a1", "Lights"), doc("b2", "Sound")];
    let targets = owner_targets(Arc::new(move || Ok(rows.clone())));
    assert_eq!(
        targets(),
        vec![
            ("a1".to_owned(), "Lights".to_owned()),
            ("b2".to_owned(), "Sound".to_owned())
        ]
    );
}

#[test]
fn a_file_the_owner_cannot_read_gives_no_targets() {
    let targets = owner_targets(Arc::new(|| {
        Err(gremlin_core::osc_files::OscError::Hook(
            "no file".to_owned(),
        ))
    }));
    assert!(targets().is_empty());
}
