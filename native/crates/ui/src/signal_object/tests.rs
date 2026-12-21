// SPDX-License-Identifier: GPL-3.0-only

//! The `signal` object on the off-screen application (the platform is set inside Qt and
//! asserted first): the hub's 28 notices come out as the Qt signals of the old program's names with
//! its arguments, QML's emits of the same 28 reach the hub once each, and neither direction
//! echoes. One test, run in its own process: Qt allows one application per process and every
//! call from the thread that made it.

use std::sync::{Arc, Mutex};

use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_ui_shim::app_ffi::app_shim;

use super::{address, arguments_of, install, notice_of};
use crate::profile_qml_model::qml_check;

/// A hub that calls its subscribers at once on the sending thread and keeps every notice
/// sent to it, in order.
#[derive(Default)]
struct DirectHub {
    subs: Mutex<Vec<(u64, Topic, Handler)>>,
    next: Mutex<u64>,
    sent: Mutex<Vec<(Notice, Origin)>>,
}

impl DirectHub {
    fn take_sent(&self) -> Vec<Notice> {
        std::mem::take(&mut *self.sent.lock().unwrap())
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    }
}

impl NoticeHub for DirectHub {
    fn subscribe(&self, topic: Topic, _delivery: Delivery, handler: Handler) -> SubscriptionId {
        let mut next = self.next.lock().unwrap();
        *next += 1;
        self.subs.lock().unwrap().push((*next, topic, handler));
        SubscriptionId(*next)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.subs.lock().unwrap().retain(|(i, ..)| *i != id.0);
    }

    fn send(&self, notice: Notice, origin: Origin) {
        self.sent.lock().unwrap().push((notice.clone(), origin));
        let handlers: Vec<Handler> = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, t, _)| *t == notice.topic())
            .map(|(.., h)| h.clone())
            .collect();
        for h in handlers {
            h(&notice);
        }
    }
}

/// The old program signal's text for a topic with the sample arguments (7, "x", "y"), the form
/// the QML handlers write: `name(args)`.
fn line(topic: Topic) -> String {
    let notice = notice_of(topic, 7, "x", "y");
    let args = match &notice {
        Notice::Plain(_) => String::new(),
        Notice::InputItemChanged(n) | Notice::SetInputIndex(n) => n.to_string(),
        other => {
            let (_, a, b) = arguments_of(other);
            if b.is_empty() {
                a
            } else {
                format!("{a},{b}")
            }
        }
    };
    format!("{}({args})", topic.name())
}

/// QML that listens to all 28 signals (each handler writes `name(args)`), emits all 28 with
/// the sample arguments, and answers what it heard.
fn qml_all() -> String {
    let mut handlers = String::new();
    let mut calls = String::new();
    for topic in Topic::ALL {
        let name = topic.name();
        let handler = format!("on{}{}", name[..1].to_uppercase(), &name[1..]);
        let (params, call, shown) = match notice_of(topic, 7, "x", "y") {
            Notice::Plain(_) => ("", String::new(), "\"\"".to_owned()),
            Notice::InputItemChanged(_) | Notice::SetInputIndex(_) => {
                ("n", "7".to_owned(), "n".to_owned())
            }
            Notice::ModeDeleted(_) | Notice::OpenOscModuleSetupAt(_) | Notice::GoToBinding(_) => {
                ("a", "\"x\"".to_owned(), "a".to_owned())
            }
            _ => (
                "a, b",
                "\"x\", \"y\"".to_owned(),
                "a + \",\" + b".to_owned(),
            ),
        };
        handlers.push_str(&format!(
            "        function {handler}({params}) {{ root.heard.push(\"{name}(\" + {shown} + \")\") }}\n"
        ));
        calls.push_str(&format!("        signal.{name}({call})\n"));
    }
    format!(
        r#"
import QtQml

QtObject {{
    id: root
    property var heard: []
    property string result: ""
    property var listener: Connections {{
        target: signal
{handlers}    }}
    Component.onCompleted: {{
{calls}        result = root.heard.join(" ")
    }}
}}
"#
    )
}

/// QML that listens to all 28 signals like [`qml_all`] but emits only `configChanged`.
fn qml_trigger() -> String {
    let all = qml_all();
    let start = all
        .find("    Component.onCompleted")
        .expect("the completion block");
    let (head, _) = all.split_at(start);
    format!(
        "{head}    Component.onCompleted: {{\n        signal.configChanged()\n        \
         result = root.heard.join(\" \")\n    }}\n}}\n"
    )
}

/// QML whose `modesChanged` handler emits `profileChanged` (a listener emitting from inside
/// a signal).
const QML_NESTED: &str = r#"
import QtQml

QtObject {
    id: root
    property var heard: []
    property string result: ""
    property var listener: Connections {
        target: signal
        function onModesChanged() { root.heard.push("modes"); signal.profileChanged() }
        function onProfileChanged() { root.heard.push("profile") }
    }
    Component.onCompleted: {
        signal.modesChanged()
        result = root.heard.join(" ")
    }
}
"#;

const NAME: &str = "signal_object::tests::the_hub_and_the_qt_signals_follow_each_other_once";
const CHILD: &str = "GREMLIN_SIGNAL_OBJECT_CHILD";

/// Runs this test alone in a child copy of the test program (QMLPROFILE-QT-TESTS): the wait
/// is bounded (2 min); a child still running then is stopped.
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
fn the_notice_arguments_round_trip() {
    for topic in Topic::ALL {
        let notice = notice_of(topic, 7, "x", "y");
        assert_eq!(notice.topic(), topic);
        let (number, a, b) = arguments_of(&notice);
        assert_eq!(notice_of(topic, number, &a, &b).topic(), topic);
        // Every argument a topic takes survives the trip.
        assert_eq!(notice_of(topic, number, &a, &b), notice, "{topic:?}");
    }
}

#[test]
fn the_hub_and_the_qt_signals_follow_each_other_once() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_signal_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let hub = Arc::new(DirectHub::default());
    let as_hub: Arc<dyn NoticeHub> = hub.clone();
    install(&as_hub);
    install(&as_hub); // a second join replaces the first: still one subscriber per topic
    assert_eq!(hub.subs.lock().unwrap().len(), Topic::ALL.len());
    let object = address();
    assert_ne!(object, 0);
    assert_eq!(address(), object, "one object");

    // The hub to Qt: QML emits `configChanged`; the hub's subscriber for it (a Rust owner's)
    // sends the other 26 notices. Each comes out as its Qt signal with its arguments, in
    // order; the hub got 28 notices, none twice (no echo into the hub, and none handed back to the object).
    let expected: Vec<String> = Topic::ALL.into_iter().map(line).collect();
    let others: Vec<Notice> = Topic::ALL
        .into_iter()
        .filter(|t| *t != Topic::ConfigChanged)
        .map(|t| notice_of(t, 7, "x", "y"))
        .collect();
    let chain = {
        let hub = hub.clone();
        let others = others.clone();
        hub.clone().subscribe(
            Topic::ConfigChanged,
            Delivery::Auto,
            Arc::new(move |_: &Notice| {
                for notice in &others {
                    hub.send(notice.clone(), Origin::Rust);
                }
            }),
        )
    };
    let heard = qml_check(&qml_trigger(), &[("signal", object)]);
    // QML's own handlers run before the object's other slots (the hub's forwarder), so
    // QML's `configChanged` is heard first, then the notices the hub's subscriber sent.
    let mut order = vec!["configChanged()".to_owned()];
    order.extend(expected.iter().filter(|l| *l != "configChanged()").cloned());
    assert_eq!(heard, order.join(" "), "the hub's notices as Qt signals");
    let mut sent = vec![Notice::Plain(Topic::ConfigChanged)];
    sent.extend(others);
    assert_eq!(hub.take_sent(), sent, "each notice reached the hub once");
    hub.unsubscribe(chain);

    // QML to the hub: its 28 emits reach the hub once each, in order, and its own listeners
    // hear each once (the hub does not hand them back to the object).
    let all: Vec<Notice> = Topic::ALL
        .into_iter()
        .map(|t| notice_of(t, 7, "x", "y"))
        .collect();
    let result = qml_check(&qml_all(), &[("signal", object)]);
    assert_eq!(result, expected.join(" "), "QML's listeners hear each once");
    assert_eq!(hub.take_sent(), all, "QML's emits reach the hub once");

    // A listener emitting from inside a signal: both reach the hub, once each.
    let nested = qml_check(QML_NESTED, &[("signal", object)]);
    assert_eq!(nested, "modes profile");
    // QML's handlers run before the forwarder (as with the old program's `signal`), so the inner
    // emit reaches the hub first.
    assert_eq!(
        hub.take_sent(),
        vec![
            Notice::Plain(Topic::ProfileChanged),
            Notice::Plain(Topic::ModesChanged)
        ]
    );

    // The crate's Qt resources (`resources.qrc`): the icon font QML loads by
    // `qrc:///BootstrapIcons` (`Main.qml`, `ScriptManager.qml`) is in them.
    cxx_qt::init_crate!(gremlin_ui);
    let font = qml_check(
        r#"
import QtQuick

QtObject {
    id: root
    property var loader: FontLoader { source: "qrc:///BootstrapIcons" }
    property string result: loader.status + ":" + loader.name
}
"#,
        &[],
    );
    // FontLoader.Ready is 1; the family `BootstrapIcons.qml` names.
    assert_eq!(font, "1:bootstrap-icons", "qrc:///BootstrapIcons loads");
}
