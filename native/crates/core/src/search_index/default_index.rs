// SPDX-License-Identifier: GPL-3.0-only

//! A source's rows, and the program's one index.

use super::*;

/// A source's rows; its error (or panic) logged as Python logs the exception.
pub(super) fn call_lister(name: &str, lister: &Lister) -> Result<Vec<Arc<SearchRow>>, String> {
    let result = match panic::catch_unwind(AssertUnwindSafe(|| lister())) {
        Ok(result) => result,
        Err(payload) => Err(panic_text(payload.as_ref())),
    };
    match result {
        Ok(rows) => Ok(rows.into_iter().map(Arc::new).collect()),
        Err(why) => {
            log::error!(target: "system", "Search: source {name} failed\n{why}");
            Err(if why.is_empty() {
                "Exception".to_owned()
            } else {
                why
            })
        }
    }
}

// ---- the program's one index ---------------------------------------------------------

static DEFAULT: Mutex<Option<Arc<SearchIndex>>> = Mutex::new(None);

/// The program's one index (`default_index`), made by `make` and built (with the open
/// profile from its holder) on the first call. The app sends its profile, binding,
/// action, mode and can't-send notices to [`SearchIndex::profile_notice`] (Python's
/// `_follow_program`), so the toolbar's Health count stays current from start-up.
pub fn default_index(make: impl FnOnce() -> Arc<SearchIndex>) -> Arc<SearchIndex> {
    let (index, made) = {
        let mut held = lock(&DEFAULT);
        match &*held {
            Some(index) => (Arc::clone(index), false),
            None => {
                let index = make();
                *held = Some(Arc::clone(&index));
                (index, true)
            }
        }
    };
    if made {
        index.build();
    }
    index
}

/// The program's index when one has been made.
pub fn current_index() -> Option<Arc<SearchIndex>> {
    lock(&DEFAULT).clone()
}

/// A profile file was saved (a profile save, `library_profiles` `save_profile`): the
/// index, when there is one, reads it again.
pub fn note_saved(path: &Path) {
    if let Some(index) = current_index() {
        index.file_saved(path);
    }
}

#[cfg(test)]
pub(super) fn forget_default() {
    *lock(&DEFAULT) = None;
}
