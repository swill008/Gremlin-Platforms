// SPDX-License-Identifier: GPL-3.0-only

//! Stage J0 contract for the hybrid's facades (D-RUST-J-HANDOVER;
//! claude/plans/rust-port-j0-contract.md section 4): which Python exception a facade raises
//! for a Rust owner's error, so every facade maps errors the same way. Qt-free and
//! Python-free (tested without either); the `pyext` side builds the exception from this
//! name through the one `python::with_gil`.
//!
//! Direction rules: a facade function (Python calling a Rust owner) raises the mapped
//! exception, as the Python owner raised. A Rust slot or notice handler called from QML or
//! the hub never raises into Python: it logs `ERROR: <slot> raised: <Type>: <text>` and
//! returns its fallback (RUST-H8-SLOT-RAISE).

use gremlin_core::error::GremlinError;

#[cfg(feature = "pyext")]
pub mod activity_log; // J1-F: gremlin.activity_log over core::activity_log
#[cfg(feature = "pyext")]
pub mod config; // J1-F: gremlin.config.Configuration over core::config::Config
#[cfg(feature = "pyext")]
pub mod device_aliases; // J1-D1: gremlin.device_aliases over core::device_aliases
#[cfg(feature = "pyext")]
pub mod device_forget; // J1-D1: gremlin.device_forget over core::device_forget
#[cfg(feature = "pyext")]
pub mod history; // J1-F2: gremlin.history over core::history
#[cfg(feature = "pyext")]
mod hooks; // J1-D1: what the three facades below share
#[cfg(feature = "pyext")]
pub mod log_file; // J1-F: the Python log handlers' file writer
#[cfg(feature = "pyext")]
pub mod logical_store; // J1-E: gremlin.logical_device_file over core::logical_store::LogicalFile
#[cfg(feature = "pyext")]
pub mod notices; // J1-B: the hybrid's bridge to the Rust notice hub
#[cfg(feature = "pyext")]
pub mod osc_files; // J1-E: gremlin.osc_device_file over core::osc_files::OscFiles
#[cfg(feature = "pyext")]
pub mod pairing; // J1-D1: gremlin.pairing over core::pairing
#[cfg(feature = "pyext")]
mod py_bridge; // J1-E: what the store facades share

/// The Python exception a facade raises for `error`: (module, class name).
// TEMP (TMP-23): removed at J3 (the switch); the Rust-error to Python-exception mapping (facades only)
pub fn python_exception(error: &GremlinError) -> (&'static str, &'static str) {
    const OWN: &str = "gremlin.error";
    const BUILTIN: &str = "builtins";
    match error {
        GremlinError::Gremlin(_) => (OWN, "GremlinError"),
        GremlinError::Profile(_) => (OWN, "ProfileError"),
        GremlinError::Keyboard(_) => (OWN, "KeyboardError"),
        GremlinError::Mouse(_) => (OWN, "MouseError"),
        GremlinError::MissingImplementation(_) => (OWN, "MissingImplementationError"),
        GremlinError::VJoy(_) => (OWN, "VJoyError"),
        GremlinError::VJoyBusy(_) => (OWN, "VJoyBusyError"),
        GremlinError::VJoyConcurrency(_) => (OWN, "VJoyConcurrencyError"),
        GremlinError::Plugin(_) => (OWN, "PluginError"),
        GremlinError::Timeout(_) => (BUILTIN, "TimeoutError"),
        GremlinError::Io { .. } => (BUILTIN, "OSError"),
        GremlinError::NotRunning(_)
        | GremlinError::ThreadStart { .. }
        | GremlinError::LoggerInstalled => (BUILTIN, "RuntimeError"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gremlin_errors_keep_their_python_class() {
        let cases = [
            (GremlinError::Profile("x".into()), "ProfileError"),
            (GremlinError::VJoyBusy("x".into()), "VJoyBusyError"),
            (
                GremlinError::MissingImplementation("x".into()),
                "MissingImplementationError",
            ),
        ];
        for (error, class) in cases {
            assert_eq!(python_exception(&error), ("gremlin.error", class));
        }
        assert_eq!(
            python_exception(&GremlinError::Timeout("x".into())),
            ("builtins", "TimeoutError")
        );
        assert_eq!(
            python_exception(&GremlinError::LoggerInstalled),
            ("builtins", "RuntimeError")
        );
    }
}
