// SPDX-License-Identifier: GPL-3.0-only

//! Building the index on a program thread.

use super::*;

impl SearchIndex {
    // ---- building ----

    /// Rebuilds everything with the open profile from the [`IndexConfig::open`] holder:
    /// the open profile here, the files and sources on a program thread.
    pub fn build(&self) {
        crate::trace_response::timed("list.search_index", || {
            let open = self.open_rows_from_holder();
            self.start_build(open);
        });
    }

    /// [`build`](Self::build) with this profile shown as open (None: no open profile).
    pub fn build_with(&self, open_profile: Option<&ProfileModel>) {
        crate::trace_response::timed("list.search_index", || {
            let open = self.open_rows(open_profile);
            self.start_build(open);
        });
    }

    fn start_build(&self, open: OpenRows) {
        let _one = lock(&self.building);
        let (generation, sources, stop) = {
            let mut state = lock(&self.state);
            state.stop.set();
            state.generation += 1;
            state.state = "building";
            state.done = 0;
            state.total = 0;
            state.unreadable.clear();
            // The open part stays: the newest open rows win by ticket.
            state.parts.retain(|(k, _)| k == "open");
            state.stop = Arc::new(Event::new());
            self.idle.clear();
            Self::apply_open(&mut state, open);
            (
                state.generation,
                state.sources.clone(),
                Arc::clone(&state.stop),
            )
        };
        self.notify();
        let Some(me) = self.arc() else {
            self.finish(generation);
            return;
        };
        let run_stop = Arc::clone(&stop);
        let started = self.registry.start(
            "Search index",
            move || me.run(generation, &sources, &run_stop),
            Some(threads::stop_on(&stop)),
        );
        if let Err(error) = started {
            log::error!(target: "system", "{error}");
            self.finish(generation);
        }
    }

    /// Asks a running build to end.
    pub fn stop(&self) {
        lock(&self.state).stop.set();
    }

    fn run(&self, generation: u64, sources: &[(String, Lister)], stop: &Event) {
        let body = panic::catch_unwind(AssertUnwindSafe(|| {
            self.run_parts(generation, sources, stop);
        }));
        self.finish(generation);
        if let Err(payload) = body {
            panic::resume_unwind(payload);
        }
    }

    /// The build's `finally`: ready again, unless a newer build has started.
    fn finish(&self, generation: u64) {
        let ended = {
            let mut state = lock(&self.state);
            let ended = generation == state.generation;
            if ended {
                state.state = "ready";
            }
            ended
        };
        self.notify();
        if ended {
            // Idle only once the listeners have been told, so a `wait` that returns is not
            // followed by a late change notice. A newer build may have started meanwhile
            // (it clears `idle`): look again under the lock before setting it.
            let state = lock(&self.state);
            if generation == state.generation {
                self.idle.set();
            }
        }
    }

    fn run_parts(&self, generation: u64, sources: &[(String, Lister)], stop: &Event) {
        let folder = (self.folder)();
        let files = if folder.is_dir() {
            xml_files(&folder)
        } else {
            Vec::new()
        };
        {
            let mut state = lock(&self.state);
            if generation != state.generation {
                return;
            }
            state.total = files.len() + sources.len();
        }
        let mut last = self.clock.monotonic();
        for path in &files {
            if stop.is_set() {
                return;
            }
            let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
            let stamp = stamp_of(path);
            let (rows, problem) = self.read_file(path);
            {
                let mut state = lock(&self.state);
                if generation != state.generation {
                    continue;
                }
                if Self::take_file(&mut state, path, ticket, stamp, rows) {
                    state.note_problem(&py_path(path), problem);
                }
                state.done += 1;
                state.assemble();
            }
            if self.clock.monotonic().saturating_sub(last) >= NOTIFY_EVERY {
                last = self.clock.monotonic();
                self.notify();
            }
        }
        for (name, lister) in sources {
            if stop.is_set() {
                return;
            }
            let (rows, problem) = match call_lister(name, lister) {
                Ok(rows) => (rows, None),
                Err(why) => (Vec::new(), Some((name.clone(), why))),
            };
            let mut state = lock(&self.state);
            if generation != state.generation {
                continue;
            }
            state.set_part(format!("source:{name}"), rows);
            state.note_problem(name, problem);
            state.done += 1;
            state.assemble();
        }
    }
}
