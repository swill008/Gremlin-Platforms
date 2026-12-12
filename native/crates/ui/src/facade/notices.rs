// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-24): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! J1 group B: the hybrid's bridge between Python's `gremlin.signal` and the Rust notice hub
//! (D-RUST-J-HANDOVER; claude/plans/rust-port-j0-contract.md section 4 point 7). Feature
//! `pyext`; deleted at the switch (J3).
//!
//! - One [`Hub`] per process over Qt's main thread ([`QtMainThread`]), made by
//!   `notice_open(signal)`; Rust code in this module reaches it through [`hub`].
//! - Python to Rust: `gremlin/signal.py` connects one forwarder per signal, first of all its
//!   slots and with `Qt::DirectConnection`, so every emit (Python's or QML's, on any thread)
//!   reaches `notice_send` once, on the sending thread, and goes to the hub with
//!   [`Origin::Python`]: Rust subscribers only, each by its own [`Delivery`].
//! - Rust to Python: the bridge (one [`Hub::subscribe_bridge`] per topic, `Auto`, so on the
//!   main thread) calls `signal.<name>.emit(...)`; Python's slots run as they always did.
//!   That emit reaches the forwarder too; it is the echo and is dropped (the forwarder
//!   is the emit's first slot, so the first `notice_send` of that topic on this thread
//!   during the emit is it).
//!
//! Nothing here raises into Python: a bad call is logged and does nothing (RUST-H8-SLOT-RAISE).

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{
    Delivery, Handler, MainThread, Notice, NoticeHub, Origin, SubscriptionId, Topic,
};
use gremlin_core::sync::lock;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::main_thread_qt::QtMainThread;
use crate::python::with_gil;

static HUB: OnceLock<Arc<Hub>> = OnceLock::new();
/// Python's `signal` object, once the bridge is made.
static BRIDGED: OnceLock<Py<PyAny>> = OnceLock::new();

thread_local! {
    /// The topic the bridge is emitting on this thread right now, until its echo is seen.
    static ECHO: Cell<Option<Topic>> = const { Cell::new(None) };
}

/// The process's notice hub (made on first use).
pub fn hub() -> Arc<Hub> {
    Arc::clone(HUB.get_or_init(|| Arc::new(Hub::new(Arc::new(QtMainThread)))))
}

/// A notice from a Python signal's name and arguments; `None` (logged) when they don't fit.
fn notice_from_python(name: &str, args: &Bound<'_, PyTuple>) -> Option<Notice> {
    let Some(topic) = Topic::from_python_name(name) else {
        log::debug!("notice_send: no topic {name:?}");
        return None;
    };
    let text = |index: usize| -> PyResult<String> { args.get_item(index)?.extract() };
    let number = |index: usize| -> PyResult<i32> { args.get_item(index)?.extract() };
    let pair = || -> PyResult<(String, String)> { Ok((text(0)?, text(1)?)) };
    let made: PyResult<Notice> = match topic {
        Topic::InputItemChanged => number(0).map(Notice::InputItemChanged),
        Topic::SetInputIndex => number(0).map(Notice::SetInputIndex),
        Topic::ModeRenamed => pair().map(|(old, new)| Notice::ModeRenamed { old, new }),
        Topic::ModeDeleted => text(0).map(Notice::ModeDeleted),
        Topic::OpenOscModuleSetupAt => text(0).map(Notice::OpenOscModuleSetupAt),
        Topic::ShowError => pair().map(|(message, details)| Notice::ShowError { message, details }),
        Topic::ShowNotification => {
            pair().map(|(title, text)| Notice::ShowNotification { title, text })
        }
        plain => Ok(Notice::Plain(plain)),
    };
    match made {
        Ok(notice) => Some(notice),
        Err(error) => {
            log::error!("notice_send raised: {name}: {error}");
            None
        }
    }
}

/// The Python signal's arguments for `notice`.
fn python_args<'py>(py: Python<'py>, notice: &Notice) -> PyResult<Bound<'py, PyTuple>> {
    match notice {
        Notice::Plain(_) => Ok(PyTuple::empty(py)),
        Notice::InputItemChanged(value) | Notice::SetInputIndex(value) => {
            PyTuple::new(py, [*value])
        }
        Notice::ModeDeleted(text) | Notice::OpenOscModuleSetupAt(text) => {
            PyTuple::new(py, [text.as_str()])
        }
        Notice::ModeRenamed { old: a, new: b }
        | Notice::ShowError {
            message: a,
            details: b,
        }
        | Notice::ShowNotification { title: a, text: b } => {
            PyTuple::new(py, [a.as_str(), b.as_str()])
        }
    }
}

/// The bridge's handler: emits `notice` on Python's `signal` (on the main thread).
fn emit_on_python(signal: &Py<PyAny>, notice: &Notice) {
    let topic = notice.topic();
    let name = topic.python_name();
    with_gil(|py| {
        let previous = ECHO.with(|echo| echo.replace(Some(topic)));
        let result = python_args(py, notice).and_then(|args| {
            signal
                .bind(py)
                .getattr(name)?
                .call_method1("emit", args)
                .map(drop)
        });
        ECHO.with(|echo| echo.set(previous));
        if let Err(error) = result {
            log::error!("notice {name} forward to Python raised: {error}");
        }
    });
}

/// Makes the hub (if not made yet) and its bridge to Python's `signal` (once per process:
/// `gremlin.signal.signal` is a singleton; a later call changes nothing).
#[pyfunction]
fn notice_open(signal: Py<PyAny>) {
    let hub = hub();
    if BRIDGED.set(signal).is_err() {
        return;
    }
    let Some(signal) = BRIDGED.get() else {
        return;
    };
    for topic in Topic::ALL {
        let handler: Handler = Arc::new(move |notice: &Notice| emit_on_python(signal, notice));
        hub.subscribe_bridge(topic, handler);
    }
}

/// Python's forwarder: signal `name` was emitted with `args` on this thread. Sent to the hub
/// once with [`Origin::Python`], unless it is the echo of the bridge's own emit.
#[pyfunction]
fn notice_send(py: Python<'_>, name: &str, args: &Bound<'_, PyTuple>) {
    let Some(notice) = notice_from_python(name, args) else {
        return;
    };
    let topic = notice.topic();
    let echo = ECHO.with(|echo| {
        if echo.get() == Some(topic) {
            echo.set(None);
            true
        } else {
            false
        }
    });
    if echo || HUB.get().is_none() {
        return;
    }
    send(py, notice, Origin::Python);
}

/// Sends with the GIL let go; a panic stops here.
fn send(py: Python<'_>, notice: Notice, origin: Origin) {
    let name = notice.topic().python_name();
    py.detach(|| {
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| hub().send(notice, origin))) {
            log::error!(
                "notice {name} send raised: panic: {}",
                gremlin_core::log::panic_text(payload.as_ref())
            );
        }
    });
}

/// Program end: the hub sends nothing more and drops queued notices (Qt's posted calls
/// went with the application).
#[pyfunction]
fn notice_close() {
    if let Some(hub) = HUB.get() {
        hub.close();
    }
}

/// Test seam: what the test subscribers saw, as (label, signal name, arguments, on the main
/// thread).
type Seen = (String, String, Vec<String>, bool);
static TEST_SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

fn args_text(notice: &Notice) -> Vec<String> {
    match notice {
        Notice::Plain(_) => Vec::new(),
        Notice::InputItemChanged(value) | Notice::SetInputIndex(value) => vec![value.to_string()],
        Notice::ModeDeleted(text) | Notice::OpenOscModuleSetupAt(text) => vec![text.clone()],
        Notice::ModeRenamed { old: a, new: b }
        | Notice::ShowError {
            message: a,
            details: b,
        }
        | Notice::ShowNotification { title: a, text: b } => vec![a.clone(), b.clone()],
    }
}

/// Test seam: a Rust subscriber `label` of signal `name` (`delivery`: "auto", "direct" or
/// "queued") that records what it hears; its id, or 0 for an unknown name.
#[pyfunction]
fn notice_test_subscribe(name: &str, delivery: &str, label: String) -> u64 {
    let Some(topic) = Topic::from_python_name(name) else {
        return 0;
    };
    let delivery = match delivery {
        "direct" => Delivery::Direct,
        "queued" => Delivery::Queued,
        _ => Delivery::Auto,
    };
    let handler: Handler = Arc::new(move |notice: &Notice| {
        let row = (
            label.clone(),
            notice.topic().python_name().to_string(),
            args_text(notice),
            QtMainThread.is_main(),
        );
        lock(&TEST_SEEN).push(row);
    });
    hub().subscribe(topic, delivery, handler).0
}

/// Test seam: removes a test subscriber.
#[pyfunction]
fn notice_test_unsubscribe(id: u64) {
    hub().unsubscribe(SubscriptionId(id));
}

/// Test seam: takes what the test subscribers saw so far.
#[pyfunction]
fn notice_test_take() -> Vec<Seen> {
    std::mem::take(&mut *lock(&TEST_SEEN))
}

/// Test seam: a Rust owner sends signal `name` with `args` ([`Origin::Rust`]) from the
/// calling thread.
#[pyfunction]
fn notice_test_send(py: Python<'_>, name: &str, args: &Bound<'_, PyTuple>) -> bool {
    let Some(notice) = notice_from_python(name, args) else {
        return false;
    };
    send(py, notice, Origin::Rust);
    true
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(notice_open, m)?)?;
    m.add_function(wrap_pyfunction!(notice_send, m)?)?;
    m.add_function(wrap_pyfunction!(notice_close, m)?)?;
    m.add_function(wrap_pyfunction!(notice_test_subscribe, m)?)?;
    m.add_function(wrap_pyfunction!(notice_test_unsubscribe, m)?)?;
    m.add_function(wrap_pyfunction!(notice_test_take, m)?)?;
    m.add_function(wrap_pyfunction!(notice_test_send, m)?)?;
    Ok(())
}
