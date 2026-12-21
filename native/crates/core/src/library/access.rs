// SPDX-License-Identifier: GPL-3.0-only

//! The Library's construction, its change wrapper and reading and writing the list.

use super::*;

impl Library {
    /// A library over `fs`; times in the local zone, keys from the clock.
    pub fn new(fs: Box<dyn LibraryFs>, env: Box<dyn LibraryEnv>, clock: Arc<dyn Clock>) -> Library {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let seed_clock = Arc::clone(&clock);
        Library {
            fs: RecordingFs::new(fs),
            env,
            clock,
            offset: UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC),
            new_key: Box::new(move |prefix| {
                let nanos = seed_clock
                    .now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos());
                let n = N.fetch_add(1, Ordering::SeqCst);
                let mut h = Sha1::new();
                h.update(nanos.to_le_bytes());
                h.update(n.to_le_bytes());
                h.update(std::process::id().to_le_bytes());
                let mut hex = hex::encode(h.finalize());
                hex.truncate(8);
                format!("{prefix}-{hex}")
            }),
            lock: Mutex::new(()),
            needed: Mutex::new(HashSet::new()),
        }
    }

    /// The autosaves a change made on the way remove none of `keys` until this is dropped
    /// (changes run one at a time).
    pub fn holding(&self, keys: impl IntoIterator<Item = String>) -> Holding<'_> {
        *lock(&self.needed) = keys.into_iter().collect();
        Holding(self)
    }

    /// Where each change's History entry goes (`history.record`); none: no entries.
    pub fn with_recorder(self, recorder: Arc<dyn LibraryRecorder>) -> Library {
        self.fs.set_recorder(Some(recorder));
        self
    }

    /// `with _action(title, quiet):` `f`'s changes are one History entry, named by `title`
    /// or by the titles of its result (`_name_action`). Nested: part of the outer one.
    pub(super) fn changing(
        &self,
        title: &str,
        quiet: bool,
        f: impl FnOnce() -> LibResult,
    ) -> LibResult {
        let _action = self.fs.action(title, quiet);
        let out = f();
        self.fs.name(&out.titles);
        out
    }

    /// `f`'s changes to the Library are ONE History entry. `f` answers "" when it went; any
    /// other answer (an error text) puts the list and every file it touched back as they were
    /// (an autosave taken for an action that then failed, older autosaves it pruned too) and
    /// writes no History entry.
    pub fn changing_together(&self, f: impl FnOnce() -> String) -> String {
        let _action = self.fs.action("", false);
        self.fs.undoable();
        let answer = f();
        if !answer.is_empty() {
            self.fs.take_back();
        }
        answer
    }

    /// Tests: the zone times are written in.
    pub fn with_offset(mut self, offset: UtcOffset) -> Library {
        self.offset = offset;
        self
    }

    /// Tests: times written in UTC, so a golden made on another zone's PC reads the same.
    pub fn with_utc(self) -> Library {
        self.with_offset(UtcOffset::UTC)
    }

    /// Tests: where new keys come from (`prefix` is "set" or "dev").
    pub fn with_keys(mut self, keys: impl Fn(&str) -> String + Send + Sync + 'static) -> Library {
        self.new_key = Box::new(keys);
        self
    }

    pub(super) fn local_now(&self) -> PrimitiveDateTime {
        let t = OffsetDateTime::from(self.clock.now()).to_offset(self.offset);
        PrimitiveDateTime::new(t.date(), t.time())
    }

    /// `_iso`: now as "YYYY-MM-DDTHH:MM:SS".
    pub fn iso(&self) -> String {
        self.local_now()
            .format(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]"
            ))
            .unwrap_or_default()
    }

    pub(super) fn stamp(&self) -> String {
        self.local_now()
            .format(format_description!(
                "[year]-[month]-[day] [hour][minute][second]"
            ))
            .unwrap_or_default()
    }

    // ---- reading and writing the list ----

    /// `_load`: the list, an empty one when there is none; `Damaged` when it
    /// can't be read.
    pub(super) fn load(&self) -> Result<Map<String, Value>, Fail> {
        let bytes = match self.fs.read(LIST_NAME) {
            Ok(Some(b)) => b,
            Ok(None) => return Ok(empty_doc()),
            Err(e) => return Err(Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}"))),
        };
        let text = String::from_utf8(bytes)
            .map_err(|e| Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}")))?;
        let file = LibraryFile::read(&text)
            .map_err(|e| Fail::Damaged(format!("{LIST_NAME} couldn't be read: {e}")))?;
        if file.doc.get("devices").is_some_and(|d| !d.is_array()) {
            return Err(Fail::Damaged(format!("{LIST_NAME} isn't a library list.")));
        }
        let mut base = empty_doc();
        for (k, v) in file.doc {
            base.insert(k, v);
        }
        if !base.get("settings").is_some_and(Value::is_object) {
            base.insert("settings".into(), empty_doc()["settings"].clone());
        }
        Ok(base)
    }

    /// `_load` as `_keep` calls it before reading any profile: "" when the list
    /// reads, else the answer's error.
    pub fn list_error(&self) -> String {
        let _guard = lock(&self.lock);
        match self.load() {
            Ok(_) => String::new(),
            Err(e) => format!("The Device Library list can't be read: {}", fail_text(&e)),
        }
    }

    /// `_read`: the list, an empty one when it can't be read (logged).
    pub(super) fn read(&self) -> Map<String, Value> {
        self.load().unwrap_or_else(|f| {
            log::warn!("Device Library: {}", fail_text(&f));
            empty_doc()
        })
    }

    pub(super) fn save(&self, doc: &Map<String, Value>) -> Result<(), Fail> {
        // `_save`'s `with _action():` part of the change open now.
        let _action = self.fs.action("", false);
        let text = LibraryFile { doc: doc.clone() }.write();
        self.fs
            .write(LIST_NAME, text.as_bytes())
            .map_err(|e| Fail::Io(e.to_string()))
    }

    /// `_editing`: the list to change under the lock, written when `f`
    /// answers Ok.
    pub(super) fn editing<T>(
        &self,
        f: impl FnOnce(&mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = lock(&self.lock);
        self.editing_unlocked(f)
    }

    pub(super) fn gone() -> LibResult {
        LibResult::bad(GONE)
    }
}
