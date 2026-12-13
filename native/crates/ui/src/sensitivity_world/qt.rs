// SPDX-License-Identifier: GPL-3.0-only

//! The window's Qt side over the real objects on the off-screen application (the platform is
//! asserted first): a `SensitivityWindowModel` made by QML calls `created` with its address,
//! its placeholder editor is a Qt object, the page the QML gives it is followed and asked, a
//! curve editor object is made, wired and coloured, and the record goes when the model is
//! destroyed. One test, run in its own process: Qt allows one application per process and
//! every call from the thread that made it.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::clock::VirtualClock;
use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_ui_shim::app_ffi::app_shim;

use super::side::SensitivityQt;
use super::tests::FakeWorld;
use crate::action_editor_backend::{self as backend, EditorWorld, RustEditorBackend};
use crate::action_editor_host::PyError;
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::fake::FakePort;
use crate::profile_qml_model::qml_check;
use crate::sensitivity_backend::{self, SensitivityBackend};

/// The program's editor world, nothing of it used here.
struct World;

impl EditorWorld for World {
    fn device_name(&self, guid: &str) -> String {
        guid.to_owned()
    }
    fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String {
        format!("{} {ident}", kind.name())
    }
    fn action_priorities(&self) -> Value {
        Value::Array(Vec::new())
    }
    fn actions_for(&self, _behavior: InputType) -> Vec<(String, String)> {
        Vec::new()
    }
    fn plugin_file(&self, relative: &str) -> String {
        format!("core_plugins:{relative}")
    }
    fn qml_file(&self, relative: &str) -> String {
        format!("qml:{relative}")
    }
    fn create_env(&self, _behavior: InputType) -> CreateEnv {
        CreateEnv::default()
    }
    fn start_new(&self, _m: &mut ProfileModel, _tag: &str, _action: &str, _item: &ItemRef) {}
    fn action_feedback(&self, _model: &ProfileModel, _action: &Element) -> Vec<Value> {
        Vec::new()
    }
    fn trace(&self, _control: &str, _text: &str) {}
    fn trace_on(&self) -> bool {
        false
    }
    fn later(&self, _name: &str, _arg: i64) {}
    fn binding_redrawn(&self, _at: &BindingAt) {}
    fn editor_objects(&self, _at: &BindingAt, _nodes: &[usize]) -> Vec<u64> {
        Vec::new()
    }
}

/// The backend the model calls: the Qt calls are `SensitivityQt`'s, everything else reads as
/// nothing; each call is noted, and when the page is set the probes run.
struct Router {
    qt: Arc<SensitivityQt>,
    /// The Backend (bare: its signals only) the window follows.
    owner: usize,
    log: Mutex<Vec<String>>,
}

impl Router {
    fn note(&self, text: String) {
        self.log.lock().unwrap().push(text);
    }

    /// What the page and the editors do once the model has its page.
    fn probes(&self, handle: u64) {
        let page = self.qt.page(handle);
        // The page is a Response Curve editor here: it has the `deviceName`-less property set
        // and none of the page's slots, so nothing is held and nothing is found.
        self.note(format!("page.address!=0: {}", page.address() != 0));
        self.note(format!(
            "page.item_info: {:?}",
            page.item_info("parent:axis:1")
        ));
        // A detached editor's Qt object, coloured and wired.
        let backend = backend::installed().expect("the editor backend");
        let curve = crate::action_editors::curve::Curve::new(
            crate::action_editors::curve::Kind::PiecewiseLinear,
            &[(-1.0, -1.0), (1.0, 1.0)],
        )
        .unwrap();
        let editor = backend.open_detached("probe".into(), curve, [-1.0, 0.0, 0.0, 1.0]);
        let object = self.qt.editor_object(handle, editor, "#3e65ff");
        self.note(format!("editor object made: {}", object != 0));
        if object != 0 {
            // Its edit reaches the model's `onCurveEdited` (which has no Advanced curve in
            // that slot here and says nothing).
            crate::action_editor_models::emit(object, "edited");
            self.note("edited emitted".to_owned());
        }
        self.qt.drop_editor_object(handle, editor);
        backend.close_editor(editor);
        // The Run's activity, start and stop each refresh the model (Python: the Backend's
        // `activityChanged` and the Run control's `runStarted` / `runStopped`).
        let refreshes = || {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|l| l.starts_with("running ["))
                .count()
        };
        let owner = self.owner;
        for (signal, args) in [
            ("activityChanged", Vec::new()),
            ("runStartHandled", vec!["True".to_owned(), String::new()]),
            ("runStopHandled", Vec::new()),
        ] {
            let before = refreshes();
            crate::backend_model::emit_bare(owner, signal, &args);
            self.note(format!("{signal} refreshed: {}", refreshes() - before));
        }
    }
}

impl SensitivityBackend for Router {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        self.note(format!("{name} {}", json!(args)));
        if let Some(answer) = self.qt.call(handle, name, &args) {
            let answer = answer?;
            if name == "set_layout" {
                self.probes(handle);
            }
            return Ok(answer);
        }
        Ok(match name {
            "item_present" | "pane_holds" | "button_test" => json!(false),
            "read" => json!({"parsed": false, "item": false}),
            _ => Value::Null,
        })
    }
}

const QML: &str = r#"
import QtQml
import Gremlin.Backend 1.0

QtObject {
    id: root
    property var window: SensitivityWindowModel { id: win; layout: stand }
    property string result: "placeholder=" + (win.placeholderEditor !== null)
        + " running=" + win.running + " layout=" + (win.layout === stand)
        + " axes=" + win.axes.length + " unsaved=" + win.unsaved
        + " device=" + (typeof win.openDevice === "function" && typeof win.selectAxis === "function")
}
"#;

const NAME: &str =
    "sensitivity_world::qt::the_window_s_qt_side_works_on_the_real_objects_off_screen";
const CHILD: &str = "GREMLIN_SENSITIVITY_WORLD_CHILD";

/// Runs this test alone in a child copy of the test program (bounded: 2 min).
fn in_own_process() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn the_window_s_qt_side_works_on_the_real_objects_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_sensitivity_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    cxx_qt::init_qml_module!("Gremlin.Backend");

    let port = Arc::new(FakePort::new(None));
    backend::install(Arc::new(RustEditorBackend::new(port, Arc::new(World))));
    let world = Arc::new(FakeWorld::default());
    let owner = crate::backend_model::bare_address();
    assert_ne!(owner, 0);
    world.set_owner(owner);
    let qt = SensitivityQt::new_real(world, Arc::new(VirtualClock::starting_now()));
    let gone = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&gone);
    qt.on_gone(Arc::new(move |handle| sink.lock().unwrap().push(handle)));
    let router = Arc::new(Router {
        qt: Arc::clone(&qt),
        owner,
        log: Mutex::default(),
    });
    sensitivity_backend::install(router.clone());

    // The page: a Response Curve editor object stands in (any QObject the window can follow).
    let installed = backend::installed().unwrap();
    let curve = crate::action_editors::curve::Curve::new(
        crate::action_editors::curve::Kind::PiecewiseLinear,
        &[(-1.0, -1.0), (1.0, 1.0)],
    )
    .unwrap();
    let stand_handle = installed.open_detached("stand".into(), curve, [-1.0, 0.0, 0.0, 1.0]);
    let stand = crate::action_editor_models::new_editor("response-curve", stand_handle, 0);
    assert_ne!(stand, 0);

    let result = qml_check(QML, &[("stand", stand)]);
    let log = router.log.lock().unwrap().clone();
    assert_eq!(
        // The whole-device names (to-do 159): on the old model `axes` was undefined (the
        // binding raised) and `openDevice` / `selectAxis` did not exist.
        result,
        "placeholder=true running=false layout=true axes=0 unsaved=false device=true",
        "{log:?}"
    );
    assert!(log[0].starts_with("created ["), "{log:?}");
    assert!(log.iter().any(|l| l.starts_with("set_layout [")), "{log:?}");
    assert!(log.contains(&"page.address!=0: true".to_owned()), "{log:?}");
    assert!(log.contains(&"page.item_info: \"\"".to_owned()), "{log:?}");
    assert!(
        log.contains(&"editor object made: true".to_owned()),
        "{log:?}"
    );
    assert!(log.contains(&"edited emitted".to_owned()), "{log:?}");
    for signal in ["activityChanged", "runStartHandled", "runStopHandled"] {
        assert!(
            log.contains(&format!("{signal} refreshed: 1")),
            "{signal} refreshes the model once: {log:?}"
        );
    }
    // The QML engine is gone, and its model with it: the record is forgotten.
    assert_eq!(gone.lock().unwrap().len(), 1, "{log:?}");
    assert!(qt
        .call(
            gone.lock().unwrap()[0],
            "timer",
            &[json!("poll"), json!("active")]
        )
        .unwrap()
        .unwrap()
        .is_null());
    backend::uninstall();
    sensitivity_backend::install(Arc::new(NoBackend));
}

/// The backend slot emptied again.
struct NoBackend;

impl SensitivityBackend for NoBackend {
    fn call(&self, _handle: u64, _name: &str, _args: Vec<Value>) -> Result<Value, PyError> {
        Ok(Value::Null)
    }
}
