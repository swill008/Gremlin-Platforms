// SPDX-License-Identifier: GPL-3.0-only

//! Rust log records into Python's logging, so they reach system.log as a Python call from
//! the same place would. The mapping is Qt-free (tested here); the `log::Log` that
//! forwards (`PyLogger`) is behind the `pyext` feature with the Python module.
//!
//! Logger name: target `user` is Python's `user` logger; every other target (the default
//! is the module path, `system` is Python's own) goes to the `system` logger, which writes
//! `%(asctime)s %(levelname)10s %(message)s`. Levels: error 40, warn 30, info 20, debug 10;
//! trace has no Python level and is logged as debug.

use log::Level;

/// The Python logger name for a record's target.
pub fn logger_name(target: &str) -> &'static str {
    if target == "user" {
        "user"
    } else {
        "system"
    }
}

/// The Python numeric level (`logging.ERROR` ...) for a Rust level.
pub fn python_level(level: Level) -> u32 {
    match level {
        Level::Error => 40,
        Level::Warn => 30,
        Level::Info => 20,
        Level::Debug | Level::Trace => 10,
    }
}

// TEMP (TMP-22): removed at J3 (the switch); PyLogger, the Rust log into Python's logging
#[cfg(feature = "pyext")]
pub use forward::{emit, install};

#[cfg(feature = "pyext")]
#[allow(unsafe_code)] // two read-only CPython state checks, see SAFETY comments
mod forward {
    use super::{logger_name, python_level};
    use log::{Log, Metadata, Record};
    use pyo3::ffi;
    use pyo3::prelude::*;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};

    type Line = (&'static str, u32, String);

    /// Sends each record to Python's logging.
    ///
    /// A thread that already holds the GIL (a Rust function called from Python) logs
    /// at once, in order with Python's own lines. Any other thread must not wait for the
    /// GIL: Python may hold it while joining that very thread. Its record goes onto a
    /// queue (never blocks) and one forwarder thread takes the GIL and logs it.
    struct PyLogger {
        queue: Mutex<Sender<Line>>,
    }

    fn log_now(name: &str, level: u32, message: &str) {
        Python::attach(|py| {
            let logged = py
                .import("logging")
                .and_then(|m| m.call_method1("getLogger", (name,)))
                .and_then(|l| l.call_method1("log", (level, message)));
            if logged.is_err() {
                // Python's logging never raises into the caller; neither do we.
                let _ = PyErr::take(py);
            }
        });
    }

    fn interpreter_up() -> bool {
        // SAFETY: both only read interpreter state and are safe without the GIL.
        unsafe { ffi::Py_IsInitialized() != 0 && ffi::Py_IsFinalizing() == 0 }
    }

    impl Log for PyLogger {
        fn enabled(&self, _: &Metadata) -> bool {
            true
        }

        fn log(&self, record: &Record) {
            if !interpreter_up() {
                return;
            }
            let name = logger_name(record.target());
            let level = python_level(record.level());
            let message = record.args().to_string();
            // SAFETY: reads the calling thread's own GIL state.
            if unsafe { ffi::PyGILState_Check() } == 1 {
                log_now(name, level, &message);
                return;
            }
            if let Ok(queue) = self.queue.lock() {
                let _ = queue.send((name, level, message));
            }
        }

        fn flush(&self) {}
    }

    static LOGGER: OnceLock<PyLogger> = OnceLock::new();

    /// Installs the forwarder as the process's logger (once; a second call or another
    /// installed logger is left alone).
    pub fn install() {
        let logger = LOGGER.get_or_init(|| {
            let (tx, rx) = channel::<Line>();
            let _ = std::thread::Builder::new()
                .name("gremlin-ui-log".into())
                .spawn(move || {
                    while let Ok((name, level, message)) = rx.recv() {
                        // At shutdown the rest is dropped (Python's handlers are gone).
                        if !interpreter_up() {
                            continue;
                        }
                        log_now(name, level, &message);
                    }
                });
            PyLogger {
                queue: Mutex::new(tx),
            }
        });
        if log::set_logger(logger).is_ok() {
            log::set_max_level(log::LevelFilter::Trace);
        }
    }

    /// Test seam (`gremlin_ui.emit_log`): one record through the `log` macros, from this
    /// thread or from a short-lived other thread that is joined while the GIL is held.
    pub fn emit(target: &str, level: &str, message: &str, from_thread: bool) {
        let level = match level {
            "error" => log::Level::Error,
            "warn" => log::Level::Warn,
            "info" => log::Level::Info,
            "debug" => log::Level::Debug,
            _ => log::Level::Trace,
        };
        let (target, message) = (target.to_owned(), message.to_owned());
        let send = move || log::log!(target: &target, level, "{message}");
        if from_thread {
            let _ = std::thread::spawn(send).join();
        } else {
            send();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_match_python() {
        assert_eq!(python_level(Level::Error), 40);
        assert_eq!(python_level(Level::Warn), 30);
        assert_eq!(python_level(Level::Info), 20);
        assert_eq!(python_level(Level::Debug), 10);
        assert_eq!(python_level(Level::Trace), 10);
    }

    #[test]
    fn user_target_is_the_user_logger_the_rest_system() {
        assert_eq!(logger_name("user"), "user");
        assert_eq!(logger_name("system"), "system");
        assert_eq!(logger_name("gremlin_ui::drivers_window"), "system");
    }
}
