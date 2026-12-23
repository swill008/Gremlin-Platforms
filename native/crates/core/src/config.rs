// SPDX-License-Identifier: GPL-3.0-only

//! The settings: a registry of options with types and
//! defaults, read and written as `configuration.json`, and the start-up purge of options nobody
//! registered. The file keeps the Python program's meaning: `section -> group -> name ->
//! {data_type, expose, properties, value}`, scalar values as `str()` text (`"42"`, `"True"`,
//! `"1e-05"`), lists and dicts as JSON. Layout is the same as the Python program's file (sorted
//! keys, four-space indent, ASCII escapes) except that lines end with LF.
//!
//! What the layers above hand in: [`Config::use_hooks`] gives the activity trace,
//! the names Options shows (History titles) and the [`History`] the changed settings are
//! recorded in; [`Config::defer_saves`] turns on the deferred save (one write about a second
//! after the last change, on the core [`Clock`]; [`Config::flush`] runs a waiting write on quit
//! and before a re-read). Without it a change only sets [`Config::is_dirty`] and the caller writes
//! with [`Config::save_if_dirty`]. The two notices the user is told once (a damaged file, a
//! failed write) are handed over by [`Config::take_notices`]; why the last save failed stays
//! readable from any thread until a save works ([`Config::last_save_failure`], the doctor's
//! write-back line). Saves wait on the settings' own [`Clock`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Map, Number, Value as Json};
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::clock::Clock;
use crate::error::{ErrorText, GremlinError, Result};
use crate::fingerprint::windows_lower;
use crate::history::History;
use crate::json_value::truthy;
use crate::profile_xml::py_bool;
use crate::py_repr::{float_repr, str_repr};
use crate::pyfloat::{python_float, python_int as parse_py_int};
use crate::pyjson::{self, json_float};
use crate::sync::lock;
use crate::threads::TimerHandle;

mod access;
mod auto_load;
mod calibration;
mod history_view;
mod hooks;
mod loading;
mod option_checks;
mod parse;
mod paths;
mod property_type;
mod registry;
mod saving;
mod value;
mod writing;

pub use auto_load::{get_profile, get_profile_with_regex};
pub use history_view::settings_history_title;
use history_view::*;
use option_checks::*;
use parse::*;
pub use paths::{normalise_path, same_program};
pub use property_type::{HatDirection, PropertyType};
pub use value::{ChangeFn, Entry, Notice, NoticeFn, TitleFn, TraceFn, Value, WriteFn, SAVE_DELAY};
use writing::*;

/// A setting's key: section, group, name.
pub type Key = (String, String, String);

#[derive(Default)]
struct Inner {
    data: BTreeMap<Key, Entry>,
    last_reload: Option<Duration>,
    dirty: bool,
    damaged_copy: String,
    write_failure_told: bool,
    /// Why the last save failed; cleared by the next save that works.
    last_save_failure: Option<String>,
    notices: Vec<Notice>,
    /// Where a notice raised after the start goes.
    on_notice: Option<NoticeFn>,
    trace: Option<TraceFn>,
    title: Option<TitleFn>,
    history: Option<Arc<History>>,
    /// The settings History compares: key text to the saved form.
    view: Option<BTreeMap<String, Json>>,
    /// The deferred save's delay; none: changes only set `dirty`.
    deferred: Option<Duration>,
    /// Called after every change, where the old `save()` was called. The
    /// watchdog's settings listener hangs on it.
    on_change: Option<ChangeFn>,
    /// More hooks, called after `on_change`: one owner each, kept for the run
    /// ([`Config::add_on_change`]).
    listeners: Vec<ChangeFn>,
    writer: Option<WriteFn>,
    /// A deferred write is waiting.
    pending: bool,
    timer: Option<TimerHandle>,
}

/// The settings, loaded from and saved to one file.
pub struct Config {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    inner: Arc<Mutex<Inner>>,
}

const RELOAD_SKIP: Duration = Duration::from_secs(1);
const VERSION_KEY: (&str, &str, &str) = ("global", "internal", "settings-version");

fn err(message: impl Into<String>) -> GremlinError {
    GremlinError::gremlin(message)
}

/// A refusal the old program has no `GremlinError` for (it indexes the value and gets a `TypeError` /
/// `IndexError`): the text is Rust-only, so nothing is logged when it is made.
fn plumbing(message: &str) -> GremlinError {
    // UNLOGGED: no GremlinError here; the old list indexing raised TypeError / IndexError.
    GremlinError::Gremlin(ErrorText::unlogged(message))
}

/// The key tuple as text: `('a', 'b', 'c')`.
fn key_repr(key: &Key) -> String {
    format!(
        "({}, {}, {})",
        str_repr(&key.0),
        str_repr(&key.1),
        str_repr(&key.2)
    )
}

/// What a caller (Options, the control API, plugins) is told for a setting that does not
/// exist: plain words, the key as `a/b/c` (questions 13 a / 22 a; the log gets this text too).
fn missing_text(key: &Key) -> String {
    format!("There is no setting \"{}\".", key_text(key))
}

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

#[cfg(test)]
mod listeners_tests;
#[cfg(test)]
mod plain_error_tests;
#[cfg(test)]
mod tests;
