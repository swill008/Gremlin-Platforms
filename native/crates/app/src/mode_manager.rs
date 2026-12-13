// SPDX-License-Identifier: GPL-3.0-only

//! The mode manager of the stopped program (04 S44, S46, S52; MODE-LOCK, 2026-12-13).
//! Python: `gremlin/mode_manager.py`'s module-level last-mode store (`_pending_last`,
//! `_stored_last_modes`, `flush_last_modes`, `_rewrite_stored_name`, `resolve_start_mode`) and
//! the toolbar mode a stopped program keeps; the Run's own mode stack is `Wiring`'s.
//!
//! - The mode shown while stopped (the toolbar's pick; it persists while stopped) and the one
//!   a Run starts in ([`ModeManager::resolve_start_mode`]: a named start-up mode, else Last
//!   Active: the mode the profile was last on while running, when it still exists, else the top
//!   row of the mode list).
//! - The stored last mode per profile (setting `last-mode-per-profile`, one entry per file,
//!   matched with `same_path`): kept in memory while a Run goes ([`ModeManager::note_mode`]:
//!   only a mode that is not temporary) and saved at Run stop and quit ([`ModeManager::flush`]), and an hour after the last change at
//!   the latest (S55, the safety net).
//! - A rename or delete of a mode, which only happens while stopped (modes are not edited
//!   while a Run is going, 04 S49, D-04-NO-PROFILE-EDITS-RUNNING), rewrites the stored last mode
//!   ([`ModeManager::rename_stored`], [`ModeManager::drop_stored`]); the window's mode follows
//!   ([`ModeManager::follow_editor`]).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use gremlin_core::clock::{self, Clock};
use gremlin_core::config::{Config, Value as Setting};
use gremlin_core::profile_model::LAST_ACTIVE;
use gremlin_core::references::path_key;
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use serde_json::Value;

use crate::profile_host::ProfileHost;

const SECTION: &str = "global";
const GROUP: &str = "internal";
const NAME: &str = "last-mode-per-profile";

/// How long a changed last mode may wait in memory before it is saved anyway
/// (`deferred_write.schedule("last-mode", .., 3_600_000, hold=True)`, S55): the Run's end or
/// quit saves it; an hour is only a safety net.
const SAFETY_FLUSH: Duration = Duration::from_secs(3600);

/// `util.same_path(a, b)`: the same file however written; an empty path is none.
fn same_path(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && path_key(a) == path_key(b)
}

/// How the window's mode follows a rename or delete (the Backend rule `follow_editor`).
type Follow = Arc<dyn Fn(&str, &str) + Send + Sync>;

#[derive(Default)]
struct State {
    /// The mode the program shows while stopped (and the one a Run starts in).
    stopped_mode: String,
    /// Last modes changed since the last flush, by profile file (`_pending_last`).
    pending: Vec<(String, String)>,
    /// The hour's safety flush, moved later by each change (`deferred_write` key "last-mode").
    flush_timer: Option<TimerHandle>,
}

/// The program's mode manager while stopped, and the stored last mode per profile.
pub(crate) struct ModeManager {
    config: Arc<Config>,
    state: Mutex<State>,
    follow: Mutex<Option<Follow>>,
    clock: Arc<dyn Clock>,
    me: Weak<ModeManager>,
}

static PROGRAM: OnceLock<Arc<ModeManager>> = OnceLock::new();

/// The program's one mode manager (made by whichever asks first).
pub(crate) fn program(config: &Arc<Config>) -> Arc<ModeManager> {
    Arc::clone(PROGRAM.get_or_init(|| ModeManager::new(Arc::clone(config))))
}

impl ModeManager {
    pub(crate) fn new(config: Arc<Config>) -> Arc<Self> {
        Self::with_clock(config, clock::program())
    }

    /// A manager whose hour's safety flush runs on `clock`.
    pub(crate) fn with_clock(config: Arc<Config>, clock: Arc<dyn Clock>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            config,
            state: Mutex::new(State::default()),
            follow: Mutex::new(None),
            clock,
            me: me.clone(),
        })
    }

    /// The saved last modes, by profile file (the setting as it stands).
    #[cfg(test)]
    pub(crate) fn saved(&self) -> serde_json::Map<String, Value> {
        match self.config.value(SECTION, GROUP, NAME) {
            Ok(Setting::Json(Value::Object(map))) => map,
            _ => serde_json::Map::new(),
        }
    }

    /// Where the window's mode follow goes (set once the window exists).
    pub(crate) fn set_follow(&self, follow: Follow) {
        *lock(&self.follow) = Some(follow);
    }

    // ---- the stored last modes ------------------------------------------------------------

    /// `_stored_last_modes()`: the saved ones with the pending ones over them.
    fn stored(&self) -> BTreeMap<String, String> {
        let mut stored: BTreeMap<String, String> = self
            .config
            .value(SECTION, GROUP, NAME)
            .ok()
            .and_then(|v| match v {
                Setting::Json(Value::Object(map)) => Some(map),
                _ => None,
            })
            .map(|map| {
                map.into_iter()
                    .filter_map(|(k, v)| v.as_str().map(|m| (k, m.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        for (path, mode) in &lock(&self.state).pending {
            put(&mut stored, path, Some(mode));
        }
        stored
    }

    fn save(&self, stored: &BTreeMap<String, String>) {
        let map: serde_json::Map<String, Value> = stored
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        if let Err(error) = self
            .config
            .set(SECTION, GROUP, NAME, Setting::Json(Value::Object(map)))
        {
            log::warn!(target: "system", "The last mode of each profile was not saved: {error}");
        }
    }

    /// The mode the profile at `path` was last on while running.
    pub(crate) fn last_mode_of(&self, path: &str) -> Option<String> {
        last_of(&self.stored(), path)
    }

    /// `_store_last_mode()`: a Run is in `name` (a mode that is not temporary); kept in memory
    /// until [`flush`](Self::flush). A toolbar pick while stopped does not count (GL-149).
    pub(crate) fn note_mode(&self, path: &str, name: &str) {
        if path.is_empty() || name.is_empty() || self.last_mode_of(path).as_deref() == Some(name) {
            return;
        }
        let mut state = lock(&self.state);
        state.pending.retain(|(p, _)| !same_path(p, path));
        state.pending.push((path.to_owned(), name.to_owned()));
        // Saved at Run stop or quit; an hour is only a safety net (S55): each change moves it
        // later.
        let me = self.me.clone();
        let timer = self.clock.call_after(
            "last-mode",
            SAFETY_FLUSH,
            Box::new(move || {
                if let Some(modes) = me.upgrade() {
                    modes.flush();
                }
            }),
        );
        if let Some(old) = state.flush_timer.replace(timer) {
            old.cancel();
        }
    }

    /// `flush_last_modes()`: saves the last modes kept in memory (Run stop, quit).
    pub(crate) fn flush(&self) {
        let waiting = lock(&self.state).flush_timer.take();
        if let Some(timer) = waiting {
            timer.cancel();
        }
        if lock(&self.state).pending.is_empty() {
            return;
        }
        let stored = self.stored();
        lock(&self.state).pending.clear();
        self.save(&stored);
    }

    /// A rename of a mode of the profile at `path` (04 S44): its stored last mode follows.
    pub(crate) fn rename_stored(&self, path: &str, old: &str, new: &str) {
        self.rewrite(path, old, Some(new));
    }

    /// A delete of a mode of the profile at `path` (04 S46): its stored last mode is dropped.
    pub(crate) fn drop_stored(&self, path: &str, name: &str) {
        self.rewrite(path, name, None);
    }

    /// `_rewrite_stored_name`: only when the profile's stored last mode is `old`.
    fn rewrite(&self, path: &str, old: &str, new: Option<&str>) {
        if path.is_empty() {
            return;
        }
        let mut stored = self.stored();
        if last_of(&stored, path).as_deref() != Some(old) {
            return;
        }
        lock(&self.state).pending.clear();
        put(&mut stored, path, new);
        self.save(&stored);
    }

    // ---- the stopped mode ------------------------------------------------------------------

    /// `resolve_start_mode(profile)`: a named start-up mode is used as itself; anything else is
    /// Last Active: the mode the profile was last on when it still exists, else the top row of
    /// the mode list (04 S52, D-04-LAST-ACTIVE). `modes` are the profile's names.
    pub(crate) fn resolve_start_mode(
        &self,
        path: Option<&str>,
        startup: &str,
        modes: &[String],
        top_listed: &str,
    ) -> String {
        if startup != LAST_ACTIVE && modes.iter().any(|m| m == startup) {
            return startup.to_owned();
        }
        if let Some(last) = path.and_then(|p| self.last_mode_of(p)) {
            if modes.contains(&last) {
                return last;
            }
        }
        top_listed.to_owned()
    }

    /// `reset()` at a profile change: the mode of the open profile a Run starts in, which the
    /// stopped program then shows.
    pub(crate) fn reset(&self, profile: &ProfileHost) -> String {
        let path = profile.profile_path().map(|p| p.display().to_string());
        let (modes, startup, top) = profile.with_open(|m| {
            (
                m.mode_names(),
                m.settings().startup_mode.clone(),
                m.top_listed_mode(),
            )
        });
        let mode = self.resolve_start_mode(path.as_deref(), &startup, &modes, &top);
        lock(&self.state).stopped_mode.clone_from(&mode);
        mode
    }

    /// The mode shown while stopped ("" before the first [`reset`](Self::reset) or pick).
    pub(crate) fn stopped_mode(&self) -> String {
        lock(&self.state).stopped_mode.clone()
    }

    /// The toolbar's pick (or any mode change) while stopped; it persists.
    pub(crate) fn set_stopped_mode(&self, name: &str) {
        lock(&self.state).stopped_mode = name.to_owned();
    }

    // ---- the editor follow -----------------------------------------------------------------

    /// `profile._follow_editor(old, new)`: the mode shown follows a renamed or deleted mode
    /// (rename: the new name; delete: the profile's first mode) when it shows `old` and `new`
    /// is not empty; the window's mode follows through the Backend rule.
    pub(crate) fn follow_editor(&self, old: &str, new: &str) {
        {
            let mut state = lock(&self.state);
            if state.stopped_mode == old && !new.is_empty() {
                state.stopped_mode = new.to_owned();
            }
        }
        let follow = lock(&self.follow).clone();
        if let Some(follow) = follow {
            follow(old, new);
        }
    }
}

fn last_of(stored: &BTreeMap<String, String>, path: &str) -> Option<String> {
    stored
        .iter()
        .find(|(key, _)| same_path(key, path))
        .map(|(_, mode)| mode.clone())
}

/// `_put_last_mode`: one entry per file, other spellings of it go.
fn put(stored: &mut BTreeMap<String, String>, path: &str, mode: Option<&str>) {
    stored.retain(|key, _| !same_path(key, path));
    if let Some(mode) = mode.filter(|m| !m.is_empty()) {
        stored.insert(path.to_owned(), mode.to_owned());
    }
}

#[cfg(test)]
pub(crate) mod tests;
