// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's scripts as the Scripts page shows them (the program's side of
//! the script manager and `Script`): each script's file, name, whether it is
//! still starting, why it could not load, and its variables with their values.
//!
//! The scripts themselves are the profile's (`<script>` elements, edited through
//! [`ProfileModel`]: add, remove, rename, the order). This owner holds what a script file
//! declares ([`Declared`], read by a [`ScriptLoader`]: the scripting crate in the program) and
//! the values of its variables, and writes the `<variable>` elements back into the profile
//! after every change, as `Script.to_xml` wrote them.
//!
//! A script starts on its own thread, as the old program's top-level code does (the page shows the
//! script as starting and does not wait); when it has started (or failed) the "started" hooks
//! run on that thread. A script that is starting, or failed, is written as it was saved.
//!
//! Lock order: this owner's state, then the profile (through [`ScriptProfile`]). Nothing here
//! is called from inside the profile's lock; a profile loaded or created calls
//! [`ScriptList::reload`] afterwards.

mod error;
pub mod variable;

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::error::GremlinError;
use crate::event::InputType;
use crate::keys::{Key, KeyLayout, KeyTables};
use crate::profile_model::{note_outside_edit, ProfileModel, ScriptInfo};
use crate::profile_xml::Element;
use crate::sync::lock;
use crate::threads;

pub use error::ScriptError;
pub use variable::{
    Class, Ctx, Data, Declared, KeyFromCode, LogicalRefs, OscRefs, Shape, Value, Var,
};

#[cfg(test)]
mod tests;

/// One variable of a script, as the page knows it.
pub type Handle = u64;

/// Reads what a script file declares: runs its top-level code (with the host's time limit)
/// and lists the variables it defines, in the order it defined them.
pub trait ScriptLoader: Send + Sync {
    /// # Errors
    /// The text the page shows as the load error (`describe_load_error`).
    fn declare(&self, path: &Path) -> Result<Vec<Declared>, String>;
}

/// The open profile, as the owner reaches it.
pub trait ScriptProfile: Send + Sync {
    /// Calls `f` once with the open profile (`None` when none is open).
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>));
}

/// `keyboard.key_from_code` over the program's key tables and the Windows key layout.
pub struct TableKeys {
    tables: Arc<Mutex<KeyTables>>,
    layout: Arc<dyn KeyLayout + Send + Sync>,
}

impl TableKeys {
    pub fn new(tables: Arc<Mutex<KeyTables>>, layout: Arc<dyn KeyLayout + Send + Sync>) -> Self {
        Self { tables, layout }
    }
}

impl KeyFromCode for TableKeys {
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Result<Key, GremlinError> {
        lock(&self.tables).key_from_code(&*self.layout, scan_code, is_extended)
    }
}

/// One script of the profile as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptView {
    pub path: String,
    pub name: String,
    /// `shown_load_error`: empty while starting.
    pub load_error: String,
    pub starting: bool,
    /// `shown_variables`: none while starting.
    pub variables: Vec<Handle>,
}

struct Entry {
    id: String,
    /// Which start this entry is waiting for (a replaced start is dropped).
    token: u64,
    starting: bool,
    load_error: String,
    /// The `<variable>` elements as the profile had them, written back while the script is
    /// starting or failed.
    saved: Vec<Element>,
    vars: Vec<(Handle, Var)>,
}

#[derive(Default)]
struct State {
    entries: Vec<Entry>,
    next_handle: u64,
    next_token: u64,
}

struct Shared {
    profile: Arc<dyn ScriptProfile>,
    loader: Arc<dyn ScriptLoader>,
    logical: Arc<dyn LogicalRefs>,
    osc: Arc<dyn OscRefs>,
    keys: Arc<dyn KeyFromCode>,
    state: Mutex<State>,
    ended: Condvar,
    started: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
}

/// The scripts of the open profile.
#[derive(Clone)]
pub struct ScriptList(Arc<Shared>);

fn index_error() -> ScriptError {
    ScriptError::OutOfRange("no script or variable at that place".to_owned())
}

fn no_profile() -> ScriptError {
    ScriptError::NoSuchPart("no profile is open".to_owned())
}

fn saved_variables(script: &Element) -> Vec<Element> {
    script
        .elements()
        .filter(|e| e.tag == "variable")
        .cloned()
        .collect()
}

/// What a start that has not ended when a wait is over says.
const START_TIMEOUT: &str = "Its start didn't finish in time";

/// `describe_load_error` for a thread that could not start.
fn thread_failure() -> String {
    "The script couldn't start because Windows refused a new thread. Close other programs and try again.".to_owned()
}

impl ScriptList {
    pub fn new(
        profile: Arc<dyn ScriptProfile>,
        loader: Arc<dyn ScriptLoader>,
        logical: Arc<dyn LogicalRefs>,
        osc: Arc<dyn OscRefs>,
        keys: Arc<dyn KeyFromCode>,
    ) -> Self {
        Self(Arc::new(Shared {
            profile,
            loader,
            logical,
            osc,
            keys,
            state: Mutex::new(State::default()),
            ended: Condvar::new(),
            started: Mutex::new(Vec::new()),
        }))
    }

    /// Calls `f` with the open profile and the context the variables read; none when the
    /// port never called back.
    fn with_ctx<R>(&self, f: impl FnOnce(Option<&mut ProfileModel>, &Ctx<'_>) -> R) -> Option<R> {
        let shared = &self.0;
        let mut f = Some(f);
        let mut out = None;
        shared.profile.with_profile(&mut |model| {
            let (modes, first) = match &model {
                Some(m) => (m.mode_names(), m.first_mode()),
                None => (Vec::new(), "Default".to_owned()),
            };
            let ctx = Ctx {
                logical: &*shared.logical,
                osc: &*shared.osc,
                modes: &modes,
                first_mode: &first,
                keys: &*shared.keys,
            };
            if let Some(f) = f.take() {
                out = Some(f(model, &ctx));
            }
        });
        out
    }

    fn scripts_of(&self) -> Option<Vec<ScriptInfo>> {
        self.with_ctx(|model, _| model.map(|m| m.scripts()))
            .flatten()
    }

    // ---- the start ---------------------------------------------------------------------

    /// Makes the entry of a script and begins its start. `saved` is the profile's
    /// `<variable>` elements when the script is read from the profile (the file is then
    /// expected to exist), `None` for a script just added.
    fn begin(&self, st: &mut State, info: &ScriptInfo, saved: Option<Vec<Element>>) {
        let from_profile = saved.is_some();
        let token = st.next_token;
        st.next_token += 1;
        let mut entry = Entry {
            id: info.id.clone(),
            token,
            starting: false,
            load_error: String::new(),
            saved: saved.unwrap_or_default(),
            vars: Vec::new(),
        };
        let is_file = Path::new(&info.path).is_file();
        if !is_file {
            if from_profile {
                entry.load_error = "File not found".to_owned();
                log::warn!(
                    target: "system",
                    "Script '{}' ({}) could not be loaded: {}",
                    info.name,
                    info.path,
                    entry.load_error
                );
            }
            st.entries.push(entry);
            return;
        }
        entry.starting = true;
        st.entries.push(entry);
        let shared = Arc::clone(&self.0);
        let id = info.id.clone();
        let path = info.path.clone();
        let started = threads::start(
            &format!("script start {}", info.name),
            move || {
                let result = shared.loader.declare(Path::new(&path));
                ScriptList(shared).end_start(&id, token, result);
            },
            None,
        );
        if started.is_err() {
            if let Some(entry) = st.entries.last_mut() {
                entry.starting = false;
                entry.load_error = thread_failure();
                log::warn!(
                    target: "system",
                    "Script '{}' ({}) could not be loaded: {}",
                    info.name,
                    info.path,
                    entry.load_error
                );
            }
        }
    }

    /// `Script._end_start`: loaded with its saved settings, or failed; the settings go into
    /// the profile and the "started" hooks run.
    fn end_start(&self, id: &str, token: u64, result: Result<Vec<Declared>, String>) {
        {
            let mut st = lock(&self.0.state);
            let Some(at) = st
                .entries
                .iter()
                .position(|e| e.id == id && e.token == token && e.starting)
            else {
                return;
            };
            let _ = self.with_ctx(|model, ctx| {
                let info = model
                    .as_ref()
                    .and_then(|m| m.scripts().into_iter().find(|s| s.id == id));
                let mut handles = st.next_handle;
                let entry = &mut st.entries[at];
                entry.starting = false;
                let path = info.as_ref().map(|i| i.path.clone()).unwrap_or_default();
                let outcome =
                    result.and_then(|declared| build(entry, &path, declared, ctx, &mut handles));
                match outcome {
                    Ok(vars) => {
                        entry.vars = vars;
                        entry.load_error.clear();
                    }
                    Err(text) => {
                        entry.vars.clear();
                        if let Some(info) = &info {
                            log::warn!(
                                target: "system",
                                "Script '{}' ({}) could not be loaded: {text}",
                                info.name,
                                info.path
                            );
                        }
                        entry.load_error = text;
                    }
                }
                st.next_handle = handles;
                match model {
                    Some(m) => push_to_model(m, &st.entries[at], ctx),
                    None => note_outside_edit(),
                }
            });
        }
        self.0.ended.notify_all();
        let hooks: Vec<_> = lock(&self.0.started).clone();
        for hook in hooks {
            hook();
        }
    }

    /// The profile was loaded or made new: its scripts start again from what it saved.
    /// Call it after the profile's lock is let go.
    pub fn reload(&self) {
        crate::trace_response::timed("list.scripts", || self.reload_steps());
    }

    fn reload_steps(&self) {
        let mut st = lock(&self.0.state);
        let found = self.with_ctx(|model, _| {
            model.map(|m| {
                let infos = m.scripts();
                let mut out = Vec::new();
                for info in infos {
                    let saved = m
                        .document()
                        .scripts
                        .elements()
                        .find(|s| s.tag == "script" && s.attribute("id") == Some(info.id.as_str()))
                        .map(saved_variables)
                        .unwrap_or_default();
                    out.push((info, saved));
                }
                out
            })
        });
        st.entries.clear();
        self.0.ended.notify_all();
        for (info, saved) in found.flatten().unwrap_or_default() {
            self.begin(&mut st, &info, Some(saved));
        }
    }

    /// Entries for the scripts the profile has and this owner does not know yet; entries of
    /// scripts that are gone are dropped.
    fn sync_entries(&self, st: &mut State, infos: &[ScriptInfo]) {
        st.entries
            .retain(|e| infos.iter().any(|info| info.id == e.id));
        let missing: Vec<ScriptInfo> = infos
            .iter()
            .filter(|info| !st.entries.iter().any(|e| e.id == info.id))
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        let saved: Vec<Vec<Element>> = self
            .with_ctx(|model, _| {
                missing
                    .iter()
                    .map(|info| {
                        model
                            .as_ref()
                            .and_then(|m| {
                                m.document()
                                    .scripts
                                    .elements()
                                    .find(|s| {
                                        s.tag == "script"
                                            && s.attribute("id") == Some(info.id.as_str())
                                    })
                                    .map(saved_variables)
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (info, saved) in missing.iter().zip(saved) {
            self.begin(st, info, Some(saved));
        }
    }

    /// Waits until no script is starting (at most `timeout`); true when none is.
    pub fn wait_started(&self, timeout: Duration) -> bool {
        let st = lock(&self.0.state);
        let (st, _) = self
            .0
            .ended
            .wait_timeout_while(st, timeout, |st| st.entries.iter().any(|e| e.starting))
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        !st.entries.iter().any(|e| e.starting)
    }

    /// Waits (at most `timeout`) while the script `id` is starting; the guard comes back.
    fn wait_entry<'a>(
        &'a self,
        st: std::sync::MutexGuard<'a, State>,
        id: &str,
        timeout: Duration,
    ) -> std::sync::MutexGuard<'a, State> {
        self.0
            .ended
            .wait_timeout_while(st, timeout, |st| {
                st.entries.iter().any(|e| e.id == id && e.starting)
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .0
    }

    /// `Script.load_error` of the script with this id: "" when it loaded, the reason when it
    /// did not. It waits (at most `timeout`) for a start still going, as the old program's
    /// `_wait_started` does; a start that has not ended by then reads as failed. `None` when
    /// the profile has no such script.
    pub fn load_error(&self, id: &str, timeout: Duration) -> Option<String> {
        let mut st = lock(&self.0.state);
        let infos = self.scripts_of()?;
        self.sync_entries(&mut st, &infos);
        st.entries.iter().find(|e| e.id == id)?;
        let st = self.wait_entry(st, id, timeout);
        let entry = st.entries.iter().find(|e| e.id == id)?;
        Some(if entry.starting {
            START_TIMEOUT.to_owned()
        } else {
            entry.load_error.clone()
        })
    }

    /// `Script.retry()`: a script that could not be loaded is started again from the settings
    /// the profile has for it (its file may have been fixed), and the call waits for that
    /// start. True when the script is loaded now (also when it already was); false when it
    /// fails again or the profile has no such script.
    pub fn retry(&self, id: &str, timeout: Duration) -> bool {
        let mut st = lock(&self.0.state);
        let Some(infos) = self.scripts_of() else {
            return false;
        };
        self.sync_entries(&mut st, &infos);
        if !st.entries.iter().any(|e| e.id == id) {
            return false;
        }
        let mut st = self.wait_entry(st, id, timeout);
        let Some(at) = st.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        if st.entries[at].starting {
            return false;
        }
        if st.entries[at].load_error.is_empty() {
            return true;
        }
        let Some(info) = infos.iter().find(|info| info.id == id) else {
            return false;
        };
        let saved = std::mem::take(&mut st.entries[at].saved);
        st.entries.remove(at);
        self.begin(&mut st, info, Some(saved));
        let st = self.wait_entry(st, id, timeout);
        st.entries
            .iter()
            .find(|e| e.id == id)
            .is_some_and(|e| !e.starting && e.load_error.is_empty())
    }

    /// `Script._failed(error)` for a failure the Run met (`reload()`): the script keeps the
    /// settings its variables had (`_saved_variables`), has no variables and says why. The
    /// page shows it as it shows a start that failed.
    pub fn mark_failed(&self, id: &str, error: &str) {
        {
            let mut st = lock(&self.0.state);
            let Some(infos) = self.scripts_of() else {
                return;
            };
            self.sync_entries(&mut st, &infos);
            let Some(at) = st.entries.iter().position(|e| e.id == id) else {
                return;
            };
            let _ = self.with_ctx(|model, ctx| {
                let entry = &mut st.entries[at];
                if entry.starting {
                    return;
                }
                let kept: Vec<Element> = entry
                    .vars
                    .iter()
                    .flat_map(|(_, var)| var.to_xml(ctx))
                    .collect();
                if !kept.is_empty() || entry.load_error.is_empty() {
                    entry.saved = kept;
                }
                entry.vars.clear();
                entry.load_error = error.to_owned();
                if let Some(model) = model {
                    push_to_model(model, &st.entries[at], ctx);
                }
            });
        }
        self.0.ended.notify_all();
        let hooks: Vec<_> = lock(&self.0.started).clone();
        for hook in hooks {
            hook();
        }
    }

    /// Calls `hook` each time a script has finished starting (loaded or failed), on the
    /// thread that started it.
    pub fn on_started(&self, hook: Arc<dyn Fn() + Send + Sync>) {
        lock(&self.0.started).push(hook);
    }

    // ---- the list ----------------------------------------------------------------------

    /// `len(manager.scripts)`.
    pub fn script_count(&self) -> usize {
        self.scripts_of().map_or(0, |s| s.len())
    }

    /// The script in a row; `None` outside the list.
    pub fn script(&self, row: usize) -> Option<ScriptView> {
        // The list is read under the state's lock: an entry made by an add that finished
        // in between must not look like one whose script is gone.
        let mut st = lock(&self.0.state);
        let infos = self.scripts_of()?;
        let info = infos.get(row)?.clone();
        self.sync_entries(&mut st, &infos);
        let entry = st.entries.iter().find(|e| e.id == info.id)?;
        Some(ScriptView {
            path: info.path,
            name: info.name,
            load_error: if entry.starting {
                String::new()
            } else {
                entry.load_error.clone()
            },
            starting: entry.starting,
            variables: if entry.starting {
                Vec::new()
            } else {
                entry.vars.iter().map(|(h, _)| *h).collect()
            },
        })
    }

    /// `manager.add_script(path)`.
    ///
    /// # Errors
    /// No free default name.
    pub fn add_script(&self, path: &str) -> Result<(), ScriptError> {
        let mut st = lock(&self.0.state);
        let added = self
            .with_ctx(|model, _| {
                let model = model.ok_or_else(no_profile)?;
                // A Run is going: nothing is added and nothing is raised (04 S49, SMOKE4 F2);
                // `refuse_edit` wrote the one "Edit refused" line.
                if model.refuse_edit() {
                    return Ok(None);
                }
                let id = model
                    .add_script(path, Vec::new())
                    .map_err(|e| ScriptError::from(&e))?;
                Ok::<_, ScriptError>(model.scripts().into_iter().find(|s| s.id == id))
            })
            .ok_or_else(no_profile)??;
        if let Some(info) = added {
            self.begin(&mut st, &info, None);
        }
        Ok(())
    }

    /// `manager.index_of(path, name)`.
    ///
    /// # Errors
    /// No such script.
    pub fn index_of(&self, path: &str, name: &str) -> Result<i32, ScriptError> {
        self.with_ctx(|model, _| {
            let model = model.ok_or_else(no_profile)?;
            let at = model
                .script_position(path, name)
                .map_err(|e| ScriptError::from(&e))?;
            i32::try_from(at).map_err(|_| ScriptError::OutOfRange("index too large".to_owned()))
        })
        .ok_or_else(no_profile)?
    }

    /// `manager.remove_script(path, name)`: nothing for a script that is not there.
    pub fn remove_script(&self, path: &str, name: &str) -> Result<(), ScriptError> {
        let mut st = lock(&self.0.state);
        let removed = self
            .with_ctx(|model, _| {
                let model = model.ok_or_else(no_profile)?;
                Ok::<_, ScriptError>(model.remove_script(path, name))
            })
            .ok_or_else(no_profile)??;
        if let Some(id) = removed {
            st.entries.retain(|e| e.id != id);
            self.0.ended.notify_all();
        }
        Ok(())
    }

    /// `manager.rename_script(path, old_name, new_name)`: a name another script of the file
    /// has is refused silently; a script that is not there is the old program's `AttributeError`.
    pub fn rename_script(
        &self,
        path: &str,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), ScriptError> {
        let _st = lock(&self.0.state);
        self.with_ctx(|model, _| {
            let model = model.ok_or_else(no_profile)?;
            // A Run is going: nothing is renamed and nothing is raised (04 S49).
            if model.refuse_edit() {
                return Ok(());
            }
            // The old program raised an `AttributeError` out of `None.name = ..`
            // (PY-RENAME-SCRIPT-NOT-FOUND); the page now hears what `index_of` says.
            model
                .rename_script(path, old_name, new_name)
                .map_err(|e| ScriptError::from(&e))
        })
        .ok_or_else(no_profile)?
    }

    // ---- the variables -----------------------------------------------------------------

    fn locate(st: &State, handle: Handle) -> Option<(usize, usize)> {
        st.entries.iter().enumerate().find_map(|(e, entry)| {
            entry
                .vars
                .iter()
                .position(|(h, _)| *h == handle)
                .map(|v| (e, v))
        })
    }

    /// Reads a variable.
    fn read<R>(
        &self,
        handle: Handle,
        f: impl FnOnce(&Var, &Ctx<'_>) -> Result<R, ScriptError>,
    ) -> Result<R, ScriptError> {
        let st = lock(&self.0.state);
        let (e, v) = Self::locate(&st, handle).ok_or_else(index_error)?;
        let var = &st.entries[e].vars[v].1;
        self.with_ctx(|_, ctx| f(var, ctx)).ok_or_else(no_profile)?
    }

    /// Changes a variable and writes the script's variables into the profile.
    fn edit<R>(
        &self,
        handle: Handle,
        f: impl FnOnce(&mut Var, &Ctx<'_>) -> Result<R, ScriptError>,
    ) -> Result<R, ScriptError> {
        let mut st = lock(&self.0.state);
        let (e, v) = Self::locate(&st, handle).ok_or_else(index_error)?;
        self.with_ctx(|model, ctx| {
            // A script's settings are not edited while a Run is going (04 S49): the value
            // stays as it was, in the list and in the profile.
            if model.as_deref().is_some_and(ProfileModel::refuse_edit) {
                return Err(ScriptError::Refused(
                    crate::profile_model::EDIT_REFUSED_TEXT.to_owned(),
                ));
            }
            let result = f(&mut st.entries[e].vars[v].1, ctx)?;
            match model {
                Some(m) => push_to_model(m, &st.entries[e], ctx),
                None => return Err(no_profile()),
            }
            Ok(result)
        })
        .ok_or_else(no_profile)?
    }

    /// The model class a variable has.
    pub fn class(&self, handle: Handle) -> Option<Class> {
        let st = lock(&self.0.state);
        let (e, v) = Self::locate(&st, handle)?;
        Some(st.entries[e].vars[v].1.class())
    }

    /// `(description, name, xml_tag, is_optional)`.
    pub fn info(
        &self,
        handle: Handle,
    ) -> Result<(String, String, &'static str, bool), ScriptError> {
        self.read(handle, |v, _| {
            Ok((
                v.description.clone(),
                v.name.clone(),
                v.class().tag(),
                v.is_optional,
            ))
        })
    }

    pub fn is_valid(&self, handle: Handle) -> Result<bool, ScriptError> {
        self.read(handle, |v, ctx| Ok(v.is_valid(ctx)))
    }

    pub fn value(&self, handle: Handle) -> Result<Value, ScriptError> {
        self.read(handle, |v, _| v.value())
    }

    pub fn set_value(&self, handle: Handle, value: Value) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_value(value))
    }

    pub fn range(&self, handle: Handle) -> Result<(f64, f64), ScriptError> {
        self.read(handle, |v, _| v.range())
    }

    pub fn options(&self, handle: Handle) -> Result<Vec<String>, ScriptError> {
        self.read(handle, |v, _| v.options())
    }

    pub fn valid_types(&self, handle: Handle) -> Result<Vec<InputType>, ScriptError> {
        self.read(handle, |v, _| v.valid_types())
    }

    pub fn key(&self, handle: Handle) -> Result<Option<Key>, ScriptError> {
        self.read(handle, |v, _| v.key())
    }

    pub fn set_key(&self, handle: Handle, key: Key) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_key(key))
    }

    pub fn ld_label(&self, handle: Handle) -> Result<String, ScriptError> {
        self.read(handle, |v, ctx| v.ld_label(ctx))
    }

    pub fn ld_shown(&self, handle: Handle) -> Result<(InputType, i64), ScriptError> {
        self.read(handle, |v, ctx| v.ld_shown(ctx))
    }

    pub fn ld_set(&self, handle: Handle, kind: InputType, id: i64) -> Result<(), ScriptError> {
        self.edit(handle, |v, ctx| v.ld_set(kind, id, ctx))
    }

    pub fn osc_choices(&self, handle: Handle) -> Result<Vec<(String, String)>, ScriptError> {
        self.read(handle, |v, ctx| v.osc_choices(ctx))
    }

    pub fn osc_is_missing(&self, handle: Handle) -> Result<bool, ScriptError> {
        self.read(handle, |v, ctx| v.osc_is_missing(ctx))
    }

    pub fn osc_uid(&self, handle: Handle) -> Result<Option<String>, ScriptError> {
        self.read(handle, |v, _| v.osc_uid())
    }

    pub fn set_osc_uid(&self, handle: Handle, uid: &str) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_osc_uid(uid))
    }

    /// `(device guid, type, id)` of a physical input variable.
    pub fn physical(
        &self,
        handle: Handle,
    ) -> Result<(Option<String>, InputType, i64), ScriptError> {
        self.read(handle, |v, _| v.physical())
    }

    pub fn set_physical(
        &self,
        handle: Handle,
        guid: &str,
        kind: InputType,
        id: i64,
    ) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_physical(guid, kind, id))
    }

    pub fn virtual_type(&self, handle: Handle) -> Result<InputType, ScriptError> {
        self.read(handle, |v, _| v.virtual_type())
    }

    pub fn set_virtual_type(&self, handle: Handle, kind: InputType) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_virtual_type(kind))
    }

    pub fn virtual_input_id(&self, handle: Handle) -> Result<i64, ScriptError> {
        self.read(handle, |v, _| v.virtual_input_id())
    }

    pub fn set_virtual_input_id(&self, handle: Handle, id: i64) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_virtual_input_id(id))
    }

    pub fn vjoy_id(&self, handle: Handle) -> Result<i64, ScriptError> {
        self.read(handle, |v, _| v.vjoy_id())
    }

    pub fn set_vjoy_id(&self, handle: Handle, id: i64) -> Result<(), ScriptError> {
        self.edit(handle, |v, _| v.set_vjoy_id(id))
    }
}

/// `_take_module` and `_apply_saved`: the variables a script declares, with the values the
/// profile saved for them.
fn build(
    entry: &Entry,
    path: &str,
    declared: Vec<Declared>,
    ctx: &Ctx<'_>,
    handles: &mut u64,
) -> Result<Vec<(Handle, Var)>, String> {
    let mut vars: Vec<(Handle, Var)> = Vec::new();
    for d in &declared {
        let var = Var::declared(d, ctx)?;
        // A name made twice keeps its first place and the last one's data. the old program meant to
        // log it and raised an `AttributeError` for a missing `label` instead
        // (PY-SCRIPT-DUPLICATE-LABEL): the script loads, with the line logged.
        match vars.iter_mut().find(|(_, v)| v.name == d.name) {
            Some(slot) => {
                log::error!(
                    target: "system",
                    "Script: Duplicate label {} present in {path}",
                    d.name
                );
                slot.1 = var;
            }
            None => {
                vars.push((*handles, var));
                *handles += 1;
            }
        }
    }
    for saved in &entry.saved {
        let name = saved
            .elements()
            .filter(|e| e.tag == "property")
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("name"))
            .and_then(|p| p.child("value").and_then(Element::text))
            .ok_or_else(|| "A property named 'name' is missing.".to_owned())?;
        let Some((_, var)) = vars.iter_mut().find(|(_, v)| v.name == name) else {
            log::warn!(target: "system", "Script: Unknown variable '{name}' ignored");
            continue;
        };
        let tag = saved.attribute("type");
        let wanted = tag.and_then(Class::of_tag);
        match wanted {
            None => {
                return Err(format!(
                    "Unknown variable type: {}",
                    tag.unwrap_or("(none)")
                ));
            }
            Some(class) if class != var.class() => {
                return Err(format!(
                    "The profile saved '{name}' as {}, but the script now wants {}.",
                    class.words(),
                    var.class().words()
                ));
            }
            Some(_) => {}
        }
        var.from_xml(saved, ctx)?;
    }
    Ok(vars)
}

/// `Script.to_xml`'s variables, written into the profile: the saved ones while the script is
/// starting or failed, else each valid variable.
fn push_to_model(model: &mut ProfileModel, entry: &Entry, ctx: &Ctx<'_>) {
    let Some(info) = model.scripts().into_iter().find(|s| s.id == entry.id) else {
        return;
    };
    let elements: Vec<Element> = if entry.starting || !entry.load_error.is_empty() {
        entry.saved.clone()
    } else {
        let mut out = Vec::new();
        for (_, var) in &entry.vars {
            out.extend(var.to_xml(ctx));
        }
        out
    };
    let _ = model.set_script_variables(&info.path, &info.name, elements);
}
