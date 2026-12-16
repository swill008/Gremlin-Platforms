// SPDX-License-Identifier: GPL-3.0-only

//! The `InputListenerModel` object in a real QML engine on the off-screen application (the
//! platform is set inside Qt and asserted before anything else): its properties follow the
//! relay over a fake program, and what the listener hears reaches `listeningTerminated` on the
//! Qt thread as plain maps. One test in its own child process (Qt allows one application per
//! process).

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_ui_shim::app_ffi::app_shim;
use gremlin_ui_shim::window_tools_ffi as tools;

use super::*;
use crate::input_listener::relay::{Hear, ListenerSource, Wants};

const NAME: &str = "input_listener_model::tests::the_model_follows_the_relay_and_emits_off_screen";
const CHILD: &str = "GREMLIN_LISTENER_MODEL_CHILD";

#[derive(Default)]
struct Fake {
    sink: Mutex<Option<Arc<dyn Hear>>>,
}

impl ListenerSource for Fake {
    fn connect(&self, _wants: Wants, sink: Arc<dyn Hear>) -> Box<dyn Send> {
        *self.sink.lock().unwrap() = Some(sink);
        Box::new(())
    }
    fn mouse_hook_acquire(&self) {}
    fn mouse_hook_release(&self) {}
    fn mute_mouse(&self, _on: bool) {}
    fn hold_highlight(&self, _holder: &str) {}
    fn release_highlight(&self, _holder: &str, _delay: std::time::Duration) {}
    fn is_output_device(&self, _guid: &str) -> bool {
        false
    }
}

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

const QML: &str = r#"
import QtQuick
import QtQuick.Window
Window {
    id: w
    width: 50
    height: 50
    visible: true
    title: "waiting"
    Connections {
        target: model
        function onListeningTerminated(inputs) { w.title = JSON.stringify(inputs) }
    }
}
"#;

#[test]
fn the_model_follows_the_relay_and_emits_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    let args = vec!["gremlin_ui_listener_test.exe".to_owned()];
    assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let fake = Arc::new(Fake::default());
    relay::install(
        Arc::clone(&fake) as Arc<dyn ListenerSource>,
        Arc::new(SystemClock),
    );
    let address = qobject::new_input_listener_model() as usize;
    assert_ne!(address, 0);
    // SAFETY: the address is the live object `new_input_listener_model` just made, used on
    // this (the Qt) thread only.
    let mut model: Pin<&mut qobject::InputListenerModel> =
        unsafe { Pin::new_unchecked(&mut *(address as *mut qobject::InputListenerModel)) };
    let mut types = QStringList::default();
    types.append(QString::from("button"));
    model.as_mut().set_event_types(&types);
    assert_eq!(model.get_event_types().len(), 1);
    model.as_mut().set_multiple_inputs(false);
    assert!(!model.get_enabled());
    model.as_mut().set_enabled(true);
    assert!(model.get_enabled());

    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    app_shim::engine_set_context_object(engine, "model", address);
    let file = std::env::temp_dir().join(format!("gremlin-listener-{}.qml", std::process::id()));
    std::fs::write(&file, QML).unwrap();
    let mut errors = String::new();
    assert_eq!(
        app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors),
        1,
        "{errors}"
    );
    let window = app_shim::engine_root_window(engine);
    assert_ne!(window, 0);

    // A stick button pressed on the input thread ends listening; the signal comes on the Qt
    // thread, queued.
    let sink = fake.sink.lock().unwrap().clone().expect("connected");
    let sender = std::thread::spawn(move || {
        sink.joystick(&Event::new(
            InputType::JoystickButton,
            InputId::Index(7),
            "11111111-1111-1111-1111-111111111111",
            InputValue::Button(true),
        ));
    });
    sender.join().unwrap();
    let mut shown = String::new();
    for _ in 0..50 {
        tools::resize(window, 60, 60); // lets the queued call arrive
        shown = tools::windows_json();
        if shown.contains("deviceGuid") {
            break;
        }
    }
    assert!(
        shown.contains("eventType") || shown.contains("eventType"),
        "{shown}"
    );
    assert!(
        shown.contains("\\\"identifier\\\":[7]") || shown.contains("\"identifier\":[7]"),
        "{shown}"
    );
    let _ = std::fs::remove_file(&file);
}
