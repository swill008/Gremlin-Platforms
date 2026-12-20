// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3, `qt_base`): the `signal` QML context property, `gremlin.signal.signal`
//! (`gremlin/signal.py`'s `Signal`, 28 Qt signals) as a QObject over the program's notice hub.
//!
//! - hub to Qt: [`install`] subscribes every topic ([`Delivery::Auto`], so on the main
//!   thread, as the Python signal's slots ran) and each notice is emitted as the Qt signal of
//!   the same name with the same arguments (`signal_object.cpp`, `GremlinSignal::emitNotice`);
//! - Qt to hub: QML emits signals too (`signal.openOscPage()` ...). Every emit, QML's or the
//!   hub's, passes the signal's first slot, which calls [`signal_forward`]: the notice goes to
//!   the hub once, and the listeners of the QObject hear QML's own emit once;
//! - no echo: the hub's notice emitted on the object is not sent back to the hub (the C++
//!   side marks it), and QML's notice the hub hands back to this object's subscriber is not
//!   emitted again ([`FORWARDING`], the subscriber runs inside the hub's `send` on the
//!   main thread because the sender is QML's).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::sync::{Arc, Mutex, RwLock};

use gremlin_core::notices::{Delivery, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::sync::lock;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_signal.h");

        /// The program's one `signal` object (a `QObject*`); 0 off the main thread.
        #[cxx_name = "gremlin_ui_signal_object"]
        fn signal_object() -> usize;
        /// Emits the Qt signal `name`; false without the object or for an unknown name.
        #[cxx_name = "gremlin_ui_signal_emit"]
        fn signal_emit(name: &QString, number: i32, a: &QString, b: &QString) -> bool;
    }

    extern "Rust" {
        /// A Qt signal of the object was emitted (the first slot of each).
        #[cxx_name = "gremlin_ui_signal_forward"]
        fn signal_forward(name: &QString, number: i32, a: &QString, b: &QString);
    }
}

use cxx_qt_lib::QString;

/// The hub the object forwards to and its subscriptions.
struct Joined {
    hub: Arc<dyn NoticeHub>,
    subscriptions: Vec<SubscriptionId>,
}

static JOINED: RwLock<Option<Joined>> = RwLock::new(None);
/// Serialises [`install`] (two installs must not both unsubscribe and subscribe).
static INSTALL: Mutex<()> = Mutex::new(());

thread_local! {
    /// The topic QML's notice is going through the hub with: the object's own subscriber
    /// skips that one (the QObject's listeners have heard QML's emit).
    static FORWARDING: Cell<Option<Topic>> = const { Cell::new(None) };
}

/// A notice from the arguments of a signal (the ones its Python signal takes; the others are
/// ignored). `inputItemChanged` and `setInputIndex` take `number`; the text signals `a`, and
/// `b` for the second.
pub fn notice_of(topic: Topic, number: i32, a: &str, b: &str) -> Notice {
    match topic {
        Topic::InputItemChanged => Notice::InputItemChanged(number),
        Topic::SetInputIndex => Notice::SetInputIndex(number),
        Topic::ModeRenamed => Notice::ModeRenamed {
            old: a.to_owned(),
            new: b.to_owned(),
        },
        Topic::ModeDeleted => Notice::ModeDeleted(a.to_owned()),
        Topic::OpenOscModuleSetupAt => Notice::OpenOscModuleSetupAt(a.to_owned()),
        Topic::GoToBinding => Notice::GoToBinding(a.to_owned()),
        Topic::ShowError => Notice::ShowError {
            message: a.to_owned(),
            details: b.to_owned(),
        },
        Topic::ShowNotification => Notice::ShowNotification {
            title: a.to_owned(),
            text: b.to_owned(),
        },
        plain => Notice::Plain(plain),
    }
}

/// The signal's arguments for a notice: `(number, a, b)`.
pub fn arguments_of(notice: &Notice) -> (i32, String, String) {
    match notice {
        // A program event (13 S62) is never a Qt signal (the object follows `Topic::ALL`).
        Notice::Plain(_) | Notice::Event { .. } => (0, String::new(), String::new()),
        Notice::InputItemChanged(n) | Notice::SetInputIndex(n) => {
            (*n, String::new(), String::new())
        }
        Notice::ModeDeleted(a) | Notice::OpenOscModuleSetupAt(a) | Notice::GoToBinding(a) => {
            (0, a.clone(), String::new())
        }
        Notice::ModeRenamed { old: a, new: b }
        | Notice::ShowError {
            message: a,
            details: b,
        }
        | Notice::ShowNotification { title: a, text: b } => (0, a.clone(), b.clone()),
    }
}

/// The hub's notice reached the object's subscriber: emitted as the Qt signal.
fn to_qt(notice: &Notice) {
    let topic = notice.topic();
    if FORWARDING.with(|f| f.get()) == Some(topic) {
        // QML's own emit, handed back by the hub: the listeners have heard it.
        FORWARDING.with(|f| f.set(None));
        return;
    }
    let (number, a, b) = arguments_of(notice);
    let name = QString::from(topic.python_name());
    if !ffi::signal_emit(
        &name,
        number,
        &QString::from(a.as_str()),
        &QString::from(b.as_str()),
    ) {
        // No object yet: nobody in QML can be listening.
        log::debug!(target: "system", "signal object: {} not emitted (no object)", topic.python_name());
    }
}

/// A Qt signal of the object was emitted: the notice goes to the hub once.
fn signal_forward(name: &QString, number: i32, a: &QString, b: &QString) {
    let name = name.to_string();
    let Some(topic) = Topic::from_python_name(&name) else {
        log::error!(target: "system", "signal object: no topic {name:?}");
        return;
    };
    let Some(hub) = lock_joined(|joined| joined.map(|j| Arc::clone(&j.hub))) else {
        return;
    };
    let notice = notice_of(topic, number, &a.to_string(), &b.to_string());
    let previous = FORWARDING.with(|f| f.replace(Some(topic)));
    hub.send(notice, Origin::Rust);
    FORWARDING.with(|f| f.set(previous));
}

fn lock_joined<T>(f: impl FnOnce(Option<&Joined>) -> T) -> T {
    let guard = JOINED.read().unwrap_or_else(|e| e.into_inner());
    f(guard.as_ref())
}

/// Joins the object to `hub`: every topic's notice is emitted on it, and its emits go to the
/// hub. Installing again replaces the first join.
pub fn install(hub: &Arc<dyn NoticeHub>) {
    let _one = lock(&INSTALL);
    let before = JOINED.write().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(before) = before {
        for id in before.subscriptions {
            before.hub.unsubscribe(id);
        }
    }
    let subscriptions = Topic::ALL
        .into_iter()
        .map(|topic| {
            hub.subscribe(
                topic,
                Delivery::Auto,
                Arc::new(|notice: &Notice| to_qt(notice)),
            )
        })
        .collect();
    *JOINED.write().unwrap_or_else(|e| e.into_inner()) = Some(Joined {
        hub: Arc::clone(hub),
        subscriptions,
    });
}

/// The `QObject*` of the program's `signal` object, made on first call (main thread; 0
/// elsewhere).
pub fn address() -> usize {
    ffi::signal_object()
}

#[cfg(test)]
mod tests;
