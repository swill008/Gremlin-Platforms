// SPDX-License-Identifier: GPL-3.0-only

//! Which Python exception class name an error maps to (the J0 contract,
//! claude/plans/rust-port-j0-contract.md section 4). The Rust program's screen backends and
//! the control API use the class name as the prefix of an error's text, as the Python
//! program's messages read.

use gremlin_core::error::GremlinError;

/// The Python exception class for `error`: (module, class name).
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
            (GremlinError::profile("x"), "ProfileError"),
            (GremlinError::VJoyBusy("x".into()), "VJoyBusyError"),
            (
                GremlinError::missing_implementation("x"),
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
