// SPDX-License-Identifier: GPL-3.0-only

//! The program's error type: one variant per class of the old program's error module, plus
//! core's own.
//!
//! D-14-ERRORS-LOG-WHEN-MADE: making an error writes its text to the
//! "system" log at ERROR when the error is made. The eight variants that stand for an old
//! class hold an [`ErrorText`], which can only be made by [`ErrorText::made`] (logs unless the
//! thread is [`Quiet`]) or [`ErrorText::unlogged`] (Rust-only plumbing with a
//! reason, marked `// UNLOGGED:`). So an error cannot exist without its log line, and nobody
//! else writes it. The other variants are Rust-only or the old silent `VJoyBusyError`.

use std::cell::Cell;
use std::io;
use std::marker::PhantomData;

thread_local! {
    /// How many [`Quiet`] guards this thread holds.
    static QUIET: Cell<u32> = const { Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// The error lines this thread logged (tests read them; the process logger is shared).
    pub(crate) static LOGGED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The quiet guard: `GremlinError`s made on this thread while it lives are not logged
/// (for callers that catch them and say why themselves). Not `Send`: it is dropped on the
/// thread that entered it.
#[must_use]
pub struct Quiet {
    _thread_bound: PhantomData<*const ()>,
}

impl Quiet {
    pub fn enter() -> Self {
        QUIET.with(|q| q.set(q.get() + 1));
        Quiet {
            _thread_bound: PhantomData,
        }
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        QUIET.with(|q| q.set(q.get().saturating_sub(1)));
    }
}

/// The one place an error line is written.
fn log_made(value: &str) {
    if QUIET.with(Cell::get) == 0 {
        ::log::error!(target: "system", "{value}");
        #[cfg(test)]
        LOGGED.with(|l| l.borrow_mut().push(format!("ERROR: {value}")));
    }
}

/// The text of a `GremlinError` that is logged when it is made.
/// The field is private: the only ways to get one are [`ErrorText::made`] (logs unless quiet)
/// and [`ErrorText::unlogged`] (Rust-only plumbing; its line or the line above says why with
/// `// UNLOGGED: <why>`). There is no `From<String>`, `From<&str>` or `Default`: each would
/// make a text without its log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorText(String);

impl ErrorText {
    /// Writes `value` at ERROR on the "system" log unless this
    /// thread is [`Quiet`].
    pub fn made(value: impl Into<String>) -> Self {
        let value = value.into();
        log_made(&value);
        Self(value)
    }

    /// A text that is never logged at this point (a Rust-only wrapper that is not an old
    /// `GremlinError`). The call line or the line above carries `// UNLOGGED: <why>`.
    pub fn unlogged(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl std::fmt::Display for ErrorText {
    /// The raw text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::ops::Deref for ErrorText {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for ErrorText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for ErrorText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for ErrorText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for ErrorText {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

/// An error of the program (`GremlinError` and its subclasses).
#[derive(Debug, thiserror::Error)]
pub enum GremlinError {
    /// `GremlinError` itself.
    #[error("{0}")]
    Gremlin(ErrorText),
    /// `ProfileError`.
    #[error("{0}")]
    Profile(ErrorText),
    /// `KeyboardError`.
    #[error("{0}")]
    Keyboard(ErrorText),
    /// `MouseError`.
    #[error("{0}")]
    Mouse(ErrorText),
    /// `MissingImplementationError`.
    #[error("{0}")]
    MissingImplementation(ErrorText),
    /// `VJoyError`.
    #[error("{0}")]
    VJoy(ErrorText),
    /// `VJoyBusyError`: another program holds the device; expected, retried, logged once. Making
    /// one never logs.
    #[error("{0}")]
    VJoyBusy(String),
    /// `VJoyConcurrencyError`.
    #[error("{0}")]
    VJoyConcurrency(ErrorText),
    /// `PluginError`.
    #[error("{0}")]
    Plugin(ErrorText),
    /// A bounded wait ran out.
    #[error("{0}")]
    Timeout(String),
    /// A call or event was refused: the thread is not running, is stopping, or its queue is full.
    #[error("{0}")]
    NotRunning(String),
    /// The operating system refused a new thread. The text is the `RuntimeError` text of
    /// `threading.Thread.start()`; the
    /// thread's name and the OS error stay in the fields for `source()` and the debug text.
    #[error("can't start new thread")]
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
    /// ONE-TIME (OT-8): a file in the layout before the Binding Flow Editor (16 S303-S305): its
    /// text is always [`OLD_LAYOUT_SENTENCE`]. Making one never logs: the caller says it, once
    /// or every time as 16 S305 asks.
    #[error("{0}")]
    OldLayout(String),
}

/// What a file with bytes that aren't UTF-8 says when it is read anyway, each bad byte replaced
/// (the lead's F8 words, 2026-12-24): one sentence for every reader that does it (a profile with
/// no encoding declaration, a recovery copy, a History file).
pub const CHARACTERS_REPLACED_SENTENCE: &str =
    "Some characters in this file couldn't be read and were replaced.";

/// The question before a profile that was opened with replaced characters is written (04 S110,
/// D-04-ENCODING-SAVE): the window's question and the control API's `refused` answer.
pub const CHARACTERS_REPLACED_SAVE_QUESTION: &str = "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?";

/// ONE-TIME (OT-8): what an old-layout file says (04 S25, 16 S304, S305).
pub const OLD_LAYOUT_SENTENCE: &str = "This file uses the old layout. Update it to open it.";

/// What a file nested deeper than the reader's depth limit says (`profile_xml::MAX_DEPTH`; F7:
/// refused, never a stack overflow), from the reader and the window's plain sentence alike.
pub const NESTED_TOO_DEEPLY_SENTENCE: &str = "This file is nested too deeply to read.";

/// ONE-TIME (OT-8): what a file in the new layout that says version 14, 15 or 16 says, from
/// the reader and the converter alike (16 S279: old files are found by their shape). Such a
/// file is not converted and nothing in it changes.
pub fn already_new_layout_sentence(version: u32) -> String {
    format!("This file says version {version} but is already in the new layout.")
}

impl GremlinError {
    /// `GremlinError(value)`: logs when made (unless [`Quiet`]).
    pub fn gremlin(value: impl Into<String>) -> Self {
        Self::Gremlin(ErrorText::made(value))
    }

    /// `ProfileError(value)`.
    pub fn profile(value: impl Into<String>) -> Self {
        Self::Profile(ErrorText::made(value))
    }

    /// `KeyboardError(value)`.
    pub fn keyboard(value: impl Into<String>) -> Self {
        Self::Keyboard(ErrorText::made(value))
    }

    /// `MouseError(value)`.
    pub fn mouse(value: impl Into<String>) -> Self {
        Self::Mouse(ErrorText::made(value))
    }

    /// `MissingImplementationError(value)`.
    pub fn missing_implementation(value: impl Into<String>) -> Self {
        Self::MissingImplementation(ErrorText::made(value))
    }

    /// `VJoyError(value)`.
    pub fn vjoy(value: impl Into<String>) -> Self {
        Self::VJoy(ErrorText::made(value))
    }

    /// `VJoyConcurrencyError(value)`.
    pub fn vjoy_concurrency(value: impl Into<String>) -> Self {
        Self::VJoyConcurrency(ErrorText::made(value))
    }

    /// `PluginError(value)`.
    pub fn plugin(value: impl Into<String>) -> Self {
        Self::Plugin(ErrorText::made(value))
    }

    /// ONE-TIME (OT-8): a file in the old layout ([`OLD_LAYOUT_SENTENCE`]).
    pub fn old_layout() -> Self {
        Self::OldLayout(OLD_LAYOUT_SENTENCE.to_owned())
    }

    /// ONE-TIME (OT-8): true for [`GremlinError::OldLayout`].
    pub fn is_old_layout(&self) -> bool {
        matches!(self, Self::OldLayout(_))
    }

    /// True for the vJoy errors (`VJoyError` and its subclasses).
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
            GremlinError::profile("bad profile").to_string(),
            "bad profile"
        );
    }

    #[test]
    fn vjoy_family() {
        assert!(GremlinError::VJoyBusy("held".into()).is_vjoy());
        assert!(!GremlinError::mouse("m").is_vjoy());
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

    /// A failed thread start reads with `RuntimeError: can't start new thread`
    /// when the operating system refuses a new thread.
    #[test]
    fn thread_start_reads_as_pythons_runtime_error() {
        use std::error::Error;
        let error = GremlinError::ThreadStart {
            name: "gremlin: Reset Devices".into(),
            source: io::Error::new(io::ErrorKind::OutOfMemory, "no memory"),
        };
        assert_eq!(error.to_string(), "can't start new thread");
        assert!(error.source().is_some());
    }

    /// 16 S304, S305: an old-layout file always says the one sentence. Old code: no such error.
    #[test]
    fn the_old_layout_error_says_the_sentence() {
        let error = GremlinError::old_layout();
        assert_eq!(
            error.to_string(),
            "This file uses the old layout. Update it to open it."
        );
        assert!(error.is_old_layout());
        assert!(!error.is_vjoy());
        assert!(!GremlinError::profile("bad profile").is_old_layout());
    }

    /// 16 S279: the one sentence for a new-layout file that says version 14-16, shared by the
    /// reader and the converter. Old code: no such sentence.
    #[test]
    fn a_new_layout_file_that_says_an_old_version_has_one_sentence() {
        assert_eq!(
            already_new_layout_sentence(16),
            "This file says version 16 but is already in the new layout."
        );
        assert_eq!(
            already_new_layout_sentence(14),
            "This file says version 14 but is already in the new layout."
        );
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

    /// The lead's F8 words: the one sentence every reader that replaces bad bytes says. Old
    /// code: no such sentence.
    #[test]
    fn replaced_characters_have_one_sentence() {
        assert_eq!(
            CHARACTERS_REPLACED_SENTENCE,
            "Some characters in this file couldn't be read and were replaced."
        );
    }
}

#[cfg(test)]
mod logging_tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// The error lines this thread logged since the last call.
    fn lines() -> Vec<String> {
        crate::log::tests::test_log();
        LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()))
    }

    fn made_all(text: &str) -> Vec<GremlinError> {
        vec![
            GremlinError::gremlin(text),
            GremlinError::profile(text),
            GremlinError::keyboard(text),
            GremlinError::mouse(text),
            GremlinError::missing_implementation(text),
            GremlinError::vjoy(text),
            GremlinError::vjoy_concurrency(text),
            GremlinError::plugin(text),
        ]
    }

    #[test]
    fn a_made_error_logs_one_line() {
        let _ = lines();
        let error = GremlinError::profile("made-unique-1");
        assert_eq!(lines(), ["ERROR: made-unique-1"]);
        assert_eq!(error.to_string(), "made-unique-1");
        // The system log got it too, once.
        let system: Vec<String> = crate::log::tests::test_log()
            .lines()
            .into_iter()
            .filter(|l| l.ends_with("ERROR made-unique-1"))
            .collect();
        assert_eq!(system.len(), 1, "{system:?}");
    }

    #[test]
    fn each_python_variant_logs_when_made() {
        let _ = lines();
        let made = made_all("made-unique-2");
        assert_eq!(made.len(), 8);
        assert_eq!(lines().len(), 8);
        for error in &made {
            assert_eq!(error.to_string(), "made-unique-2");
        }
    }

    #[test]
    fn a_quiet_thread_logs_nothing_and_nesting_restores() {
        let _ = lines();
        {
            let _outer = Quiet::enter();
            {
                let _inner = Quiet::enter();
                let _ = GremlinError::gremlin("quiet-unique-1");
            }
            let _ = GremlinError::gremlin("quiet-unique-2");
            assert!(lines().is_empty());
        }
        let _ = GremlinError::gremlin("quiet-unique-3");
        assert_eq!(lines(), ["ERROR: quiet-unique-3"]);
    }

    #[test]
    fn quiet_is_per_thread() {
        let _ = lines();
        let _quiet = Quiet::enter();
        let (sent, got) = std::sync::mpsc::channel();
        let thread = crate::threads::start(
            "quiet-other-thread",
            move || {
                let _ = GremlinError::gremlin("other-thread-unique");
                sent.send(lines()).unwrap();
            },
            None,
        )
        .unwrap();
        assert_eq!(
            got.recv_timeout(std::time::Duration::from_secs(10))
                .unwrap(),
            ["ERROR: other-thread-unique"]
        );
        assert!(thread.wait(std::time::Duration::from_secs(10)));
        assert!(lines().is_empty());
    }

    #[test]
    fn silent_variants_and_unlogged_texts_do_not_log() {
        let _ = lines();
        let _ = GremlinError::VJoyBusy("busy".into());
        let _ = GremlinError::Timeout("slow".into());
        let _ = GremlinError::NotRunning("stopped".into());
        let _ = GremlinError::LoggerInstalled;
        let _ = GremlinError::old_layout();
        let _ = GremlinError::Io {
            context: "c".into(),
            source: io::Error::new(io::ErrorKind::NotFound, "missing"),
        };
        // UNLOGGED: this test makes the text on purpose to prove it writes no line.
        let text = ErrorText::unlogged("plumbing");
        let _ = GremlinError::Gremlin(text.clone());
        assert!(lines().is_empty());
        assert_eq!(text.as_str(), "plumbing");
        assert_eq!(text.into_string(), "plumbing");
    }

    #[test]
    fn the_text_shows_raw_and_compares_with_strings() {
        // UNLOGGED: this test makes the text on purpose to prove how it reads.
        let text = ErrorText::unlogged("raw");
        assert_eq!(text.to_string(), "raw");
        assert_eq!(&*text, "raw");
        assert!(text == "raw");
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// Every crate's `src` and `tests` Rust files, with their text.
    fn all_sources() -> Vec<(PathBuf, String)> {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&crates).unwrap() {
            let krate = entry.unwrap().path();
            rust_files(&krate.join("src"), &mut files);
            rust_files(&krate.join("tests"), &mut files);
        }
        files
            .into_iter()
            .filter(|p| !p.ends_with("core/src/error.rs"))
            .map(|p| {
                let text = std::fs::read_to_string(&p).unwrap();
                (p, text)
            })
            .collect()
    }

    /// An `ErrorText` is made only here: by `made` (logs) or `unlogged` (with its reason).
    #[test]
    fn an_error_text_cannot_be_made_without_its_log_decision() {
        let sources = all_sources();
        assert!(
            sources.len() > 100,
            "the scan found {} files",
            sources.len()
        );
        let mut offenders = Vec::new();
        for (path, text) in &sources {
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                let place = format!("{}:{}", path.display(), i + 1);
                if code.contains("ErrorText(") {
                    offenders.push(format!("{place}: builds the field directly"));
                }
                if code.contains("for ErrorText")
                    && (code.contains("impl From<")
                        || code.contains("impl Default")
                        || code.contains("impl std::str::FromStr")
                        || code.contains("impl FromStr"))
                {
                    offenders.push(format!("{place}: a conversion that skips the log"));
                }
                if code.contains("ErrorText::unlogged(") {
                    // The reason may sit a few lines up (a wrapped call chain).
                    let said = line.contains("// UNLOGGED:")
                        || lines[i.saturating_sub(4)..i]
                            .iter()
                            .any(|l| l.contains("// UNLOGGED:"));
                    if !said {
                        offenders.push(format!("{place}: unlogged without `// UNLOGGED:`"));
                    }
                }
            }
        }
        assert!(offenders.is_empty(), "{offenders:#?}");
    }
}

#[cfg(test)]
mod parity_tests;
