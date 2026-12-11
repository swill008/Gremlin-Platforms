// SPDX-License-Identifier: GPL-3.0-only

//! The program's error type: one variant per Python `gremlin.error` class, plus core's own.

use std::io;

/// An error of the program (Python `gremlin.error.GremlinError` and its subclasses).
#[derive(Debug, thiserror::Error)]
pub enum GremlinError {
    /// `GremlinError` itself.
    #[error("{0}")]
    Gremlin(String),
    /// `ProfileError`.
    #[error("{0}")]
    Profile(String),
    /// `KeyboardError`.
    #[error("{0}")]
    Keyboard(String),
    /// `MouseError`.
    #[error("{0}")]
    Mouse(String),
    /// `MissingImplementationError`.
    #[error("{0}")]
    MissingImplementation(String),
    /// `VJoyError`.
    #[error("{0}")]
    VJoy(String),
    /// `VJoyBusyError`: another program holds the device; expected, retried, logged once.
    #[error("{0}")]
    VJoyBusy(String),
    /// `VJoyConcurrencyError`.
    #[error("{0}")]
    VJoyConcurrency(String),
    /// `PluginError`.
    #[error("{0}")]
    Plugin(String),
    /// A bounded wait ran out.
    #[error("{0}")]
    Timeout(String),
    /// A call or event was refused: the thread is not running, is stopping, or its queue is full.
    #[error("{0}")]
    NotRunning(String),
    /// The operating system refused a new thread.
    #[error("Could not start thread {name}: {source}")]
    ThreadStart {
        name: String,
        #[source]
        source: io::Error,
    },
    /// A file could not be read or written.
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    /// The process already has a logger.
    #[error("A logger is already installed")]
    LoggerInstalled,
}

impl GremlinError {
    /// True for the vJoy errors (`VJoyError` and its subclasses in Python).
    pub fn is_vjoy(&self) -> bool {
        matches!(
            self,
            Self::VJoy(_) | Self::VJoyBusy(_) | Self::VJoyConcurrency(_)
        )
    }
}

/// Result with [`GremlinError`].
pub type Result<T> = std::result::Result<T, GremlinError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_is_the_text() {
        assert_eq!(
            GremlinError::Profile("bad profile".into()).to_string(),
            "bad profile"
        );
    }

    #[test]
    fn vjoy_family() {
        assert!(GremlinError::VJoyBusy("held".into()).is_vjoy());
        assert!(!GremlinError::Mouse("m".into()).is_vjoy());
    }

    #[test]
    fn timeout_and_not_running_show_their_text() {
        assert_eq!(GremlinError::Timeout("slow".into()).to_string(), "slow");
        assert_eq!(
            GremlinError::NotRunning("stopped".into()).to_string(),
            "stopped"
        );
        assert!(!GremlinError::Timeout("slow".into()).is_vjoy());
        assert!(!GremlinError::NotRunning("stopped".into()).is_vjoy());
    }

    #[test]
    fn io_keeps_its_source() {
        use std::error::Error;
        let error = GremlinError::Io {
            context: "Could not open x.log".into(),
            source: io::Error::new(io::ErrorKind::NotFound, "missing"),
        };
        assert_eq!(error.to_string(), "Could not open x.log: missing");
        assert!(error.source().is_some());
    }
}
