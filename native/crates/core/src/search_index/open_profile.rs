// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's rows.

use super::*;

impl SearchIndex {
    /// The open profile's rows again (call where the profile is held; debounced by the
    /// caller or [`profile_notice`](Self::profile_notice)); None: no open profile.
    pub fn rebuild_open(&self, profile: Option<&ProfileModel>) {
        crate::trace_response::timed("list.search_open", || {
            let open = self.open_rows(profile);
            self.set_open(open);
        });
    }

    /// [`rebuild_open`](Self::rebuild_open) with the holder's open profile.
    pub fn rebuild_open_from_holder(&self) {
        crate::trace_response::timed("list.search_open", || {
            let open = self.open_rows_from_holder();
            self.set_open(open);
        });
    }

    fn set_open(&self, open: OpenRows) {
        {
            let mut state = lock(&self.state);
            Self::apply_open(&mut state, open);
        }
        self.notify();
    }

    pub(super) fn open_rows_from_holder(&self) -> OpenRows {
        let mut found = None;
        if let Some(holder) = &self.open {
            holder.with(&mut |profile| {
                found = Some(self.open_rows(profile.as_deref()));
            });
        }
        found.unwrap_or_else(|| self.open_rows(None))
    }

    pub(super) fn open_rows(&self, profile: Option<&ProfileModel>) -> OpenRows {
        let ticket = self.tickets.fetch_add(1, Ordering::SeqCst);
        let Some(profile) = profile else {
            return OpenRows {
                ticket,
                key: String::new(),
                rows: Vec::new(),
            };
        };
        let fpath = profile.fpath().map(|p| p.to_string_lossy().into_owned());
        let key = fpath.as_deref().map(refs::path_key).unwrap_or_default();
        let name = fpath.as_deref().map_or_else(|| "Untitled".to_owned(), stem);
        let rows = stamped(
            profile_rows(
                profile.document(),
                &*self.facts,
                "open",
                &name,
                fpath.as_deref().unwrap_or(""),
                "",
            ),
            fpath.as_deref().and_then(|p| stamp_ms_of(Path::new(p))),
        );
        OpenRows {
            ticket,
            key,
            rows: rows.into_iter().map(Arc::new).collect(),
        }
    }

    pub(super) fn apply_open(state: &mut State, open: OpenRows) {
        if open.ticket < state.open_ticket {
            return;
        }
        state.open_ticket = open.ticket;
        state.open_key = open.key;
        state.set_part("open".to_owned(), open.rows);
        state.assemble();
    }
}
