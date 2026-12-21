// SPDX-License-Identifier: GPL-3.0-only

//! The Search index (Python `gremlin/search_index.py`; 01 S157-S164, D-01-SEARCH-INDEX):
//! one row per action in every profile in the profiles folder, the open profile (its
//! unsaved changes, in place of its file's rows) and the Device Library's configurations.
//! Rows come from [`crate::usages`], so each action's references say what it uses;
//! nothing here lists action types or device kinds.
//!
//! Built on a program thread ([`crate::threads`]); [`SearchIndex::rows`] is an immutable
//! snapshot, readable while it builds. The plug-in point for more places to search is
//! [`SearchIndex::register_source`].
//!
//! Threads. Every change to the parts and the snapshot happens under one lock, and the
//! snapshot is swapped whole, so a reader sees either the old rows or the new ones. A
//! build bumps the generation; anything an older build or a source refresh finds is
//! dropped when the generation has moved on. Beyond Python (which runs these on the Qt
//! main thread or never overlaps them), two writes of the same part are ordered by when
//! they started reading: the open profile's rows carry a ticket taken while the profile is
//! held, and each file read a ticket taken before the file is read, so a slower, older
//! read never replaces a newer one (two saves of one file close together, a debounced
//! rebuild racing an explicit one). A problem found by a read that lost is dropped too,
//! and a file's or source's problem replaces its earlier one rather than listing it twice.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::clock::{Clock, SystemClock};
use crate::device_class::DeviceKind;
use crate::device_pack::wires_problem;
use crate::device_zip::{truthy, GMAP_JSON};
use crate::event::InputType;
use crate::library::Library;
use crate::library_profiles::{DiskFiles, OpenProfile, OpenSlot, ProfileHistory, Profiles};
use crate::log::panic_text;
use crate::modules::guid_key;
use crate::os_errors::{os_error_text, OsStyle};
use crate::plugins::bindings::Link;
use crate::profile_model::{normalize_uuid, LoadContext, ProfileModel};
use crate::profile_xml::Profile;
use crate::py_repr::str_repr;
use crate::pyjson::{self, utf8_error_text};
use crate::references::{self as refs, IdKey, Reference, Target};
use crate::search_query::{display, value_str, Labels, QueryRow, TargetKey};
use crate::stores::PACK_MAX_UNPACKED;
use crate::sync::{lock, Event};
use crate::threads::{self, Registry, ThreadHandle, TimerHandle};
use crate::usages::{iter_usages, Ref, Unlinked, Usage, UsageFacts};

mod api;
mod build;
pub mod control_facts;
mod default_index;
mod file_rows;
mod files;
mod labels;
mod library_rows;
mod notify;
mod open_profile;
mod profile_rows;
mod rows;
mod state;
#[cfg(test)]
mod tests;
pub mod vjoy_feeds;

use default_index::*;
pub use default_index::{current_index, default_index, note_saved};
pub use files::py_path;
use files::*;
pub use labels::FactsLabels;
use labels::*;
use library_rows::*;
pub use library_rows::{library_rows, library_source, pack_wires, setup_profile, setup_uid};
pub use profile_rows::profile_rows;
use profile_rows::*;
pub use rows::SearchRow;
use state::*;
pub use state::{Callback, IndexConfig, Lister, Rows, Status};

/// The Bindings text's can't-send mark (`wiring.CANT_SEND`).
pub const CANT_SEND: &str = "\u{26a0}";
/// Progress notices while files are read, at most this often (`_NOTIFY_EVERY_S`).
pub const NOTIFY_EVERY: Duration = Duration::from_millis(250);
/// The open profile's rows are rebuilt this long after the last notice (`_follow_program`).
pub const FOLLOW_DELAY: Duration = Duration::from_millis(300);

/// The parts of a device folder file `_gmap_parts` reads (`device_library` constants).
const GMAP_MODULE: &str = "module.json";
const GMAP_WIRES: &str = "bindings/wires.json";
const GMAP_OUTPUTS: &str = "bindings/outputs/";

/// Roles that belong to the binding, not to one action (`_BINDING_ROLES`).
const BINDING_ROLES: [&str; 3] = ["reads-input", "runs-in-mode", "inherited"];

/// What the rows need of the program (the usages walk's facts), shareable with the
/// index's threads.
pub trait IndexFacts: UsageFacts + Send + Sync {}
impl<T: UsageFacts + Send + Sync> IndexFacts for T {}

/// Rows from every place Search looks; a thread-safe snapshot (`SearchIndex`).
pub struct SearchIndex {
    folder: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    facts: Arc<dyn IndexFacts>,
    ctx: LoadContext,
    clock: Arc<dyn Clock>,
    registry: &'static Registry,
    open: Option<Arc<dyn OpenProfile>>,
    state: Mutex<State>,
    callbacks: Mutex<Callbacks>,
    /// Builds start one at a time.
    building: Mutex<()>,
    idle: Event,
    tickets: AtomicU64,
    follow: Mutex<Option<TimerHandle>>,
    me: Weak<SearchIndex>,
}

impl Drop for SearchIndex {
    fn drop(&mut self) {
        let follow = lock(&self.follow).take();
        if let Some(timer) = follow {
            timer.cancel();
        }
        lock(&self.state).stop.set();
    }
}
