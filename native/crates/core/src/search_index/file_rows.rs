// SPDX-License-Identifier: GPL-3.0-only

//! The rows of the profile files: saves, re-reads and the first read.

use super::*;

impl SearchIndex {
    /// A profile file was written: its rows are read again on a program thread (returned,
    /// so a caller may wait for it). A file outside the folder is not searched: None.
    pub fn file_saved(&self, path: &Path) -> Option<ThreadHandle> {
        let folder = (self.folder)();
        if !is_inside(&path.to_string_lossy(), &folder.to_string_lossy()) {
            return None;
        }
        let me = self.arc()?;
        let path = path.to_path_buf();
        match self
            .registry
            .start("Search index re-read", move || me.reread(&path), None)
        {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    fn reread(&self, path: &Path) {
        let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
        let stamp = stamp_of(path);
        let (rows, problem) = if path.is_file() {
            self.read_file(path)
        } else {
            (Vec::new(), None)
        };
        let shown = py_path(path);
        {
            let mut state = lock(&self.state);
            if !Self::take_file(&mut state, path, ticket, stamp, rows) {
                return;
            }
            state.note_problem(&shown, problem);
            state.assemble();
        }
        self.notify();
    }

    /// Sets a file's part unless a newer read of it is already shown.
    pub(super) fn take_file(
        state: &mut State,
        path: &Path,
        ticket: u64,
        stamp: Option<FileStamp>,
        rows: Vec<Arc<SearchRow>>,
    ) -> bool {
        let key = refs::path_key(&py_path(path));
        if state.file_tickets.get(&key).is_some_and(|t| *t > ticket) {
            return false;
        }
        state.file_tickets.insert(key.clone(), ticket);
        if path.is_file() {
            state
                .file_stamps
                .insert(key.clone(), (path.to_path_buf(), stamp));
        } else {
            state.file_stamps.remove(&key);
        }
        state.set_part(format!("file:{key}"), rows);
        true
    }

    /// The registered sources read again, and the profiles folder checked for files that are
    /// new, changed or gone since they were read (only those are read again; the check looks
    /// at each file's length and time, not its contents), on a program thread (returned, so a
    /// caller may wait for it): a Search or Health window opening sees setups saved and
    /// profiles copied in since the index was built. None while a build runs (it reads them
    /// itself).
    pub fn refresh_sources(&self) -> Option<ThreadHandle> {
        let (generation, sources) = {
            let state = lock(&self.state);
            if state.state == "building" {
                return None;
            }
            (state.generation, state.sources.clone())
        };
        let me = self.arc()?;
        match self.registry.start(
            "Search index sources",
            move || {
                me.read_new_files(generation);
                me.read_sources(generation, &sources);
            },
            None,
        ) {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    /// The profiles folder alone checked, as [`Self::refresh_sources`] does, on a program
    /// thread: an open Search window becoming active again. The listeners are told only when a
    /// file was new, changed or gone.
    pub fn refresh_files(&self) -> Option<ThreadHandle> {
        let generation = {
            let state = lock(&self.state);
            if state.state == "building" {
                return None;
            }
            state.generation
        };
        let me = self.arc()?;
        match self.registry.start(
            "Search index files",
            move || me.read_new_files(generation),
            None,
        ) {
            Ok(handle) => Some(handle),
            Err(error) => {
                log::error!(target: "system", "{error}");
                None
            }
        }
    }

    /// The profiles folder against what was read: files with no stamp or another one are
    /// read again, files that were read and are gone are dropped.
    fn read_new_files(&self, generation: u64) {
        let folder = (self.folder)();
        let found: Vec<(PathBuf, Option<FileStamp>)> = if folder.is_dir() {
            xml_files(&folder)
                .into_iter()
                .map(|p| {
                    let stamp = stamp_of(&p);
                    (p, stamp)
                })
                .collect()
        } else {
            Vec::new()
        };
        let stale: Vec<PathBuf> = {
            let state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            let mut stale: Vec<PathBuf> = found
                .iter()
                .filter(|(p, stamp)| {
                    state
                        .file_stamps
                        .get(&refs::path_key(&py_path(p)))
                        .is_none_or(|(_, seen)| seen != stamp)
                })
                .map(|(p, _)| p.clone())
                .collect();
            stale.extend(
                state
                    .file_stamps
                    .values()
                    .filter(|(p, _)| !found.iter().any(|(f, _)| f == p))
                    .map(|(p, _)| p.clone()),
            );
            stale
        };
        for path in stale {
            self.reread(&path);
        }
    }

    fn read_sources(&self, generation: u64, sources: &[(String, Lister)]) {
        for (name, lister) in sources {
            let Ok(rows) = call_lister(name, lister) else {
                continue;
            };
            let mut state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            state.set_part(format!("source:{name}"), rows);
            state.assemble();
        }
        self.notify();
    }

    /// `_file`: a profile file's rows, or why it can't be read.
    pub(super) fn read_file(&self, path: &Path) -> (Vec<Arc<SearchRow>>, Option<(String, String)>) {
        let shown = py_path(path);
        let mut reader = Profiles::new(
            Arc::new(DiskFiles {
                folder: PathBuf::new(),
                recent: Vec::new(),
            }),
            Arc::new(OpenSlot::new(None)),
            Arc::new(NoHistory),
        );
        reader.ctx = self.ctx.clone();
        match reader.read_profile(&shown) {
            Ok(profile) => {
                let rows = stamped(
                    profile_rows(
                        profile.document(),
                        &*self.facts,
                        "profile",
                        &stem(&shown),
                        &shown,
                        "",
                    ),
                    stamp_ms_of(path),
                );
                (rows.into_iter().map(Arc::new).collect(), None)
            }
            Err(why) => (Vec::new(), Some((shown, why))),
        }
    }
}
