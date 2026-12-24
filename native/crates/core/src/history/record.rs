// SPDX-License-Identifier: GPL-3.0-only

//! Making and queueing entries: construction, `record`, and the grouped entries one
//! action makes (begin, end, undo a run).

use super::*;

impl History {
    pub fn new(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
    ) -> History {
        History::build(files, host, clock, Weak::new())
    }

    /// A store with a writer thread (started when something is queued, ended when
    /// idle, stopped by [`History::close`]).
    pub fn shared(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
    ) -> Arc<History> {
        Arc::new_cyclic(|me| History::build(files, host, clock, me.clone()))
    }

    pub(super) fn build(
        files: Box<dyn HistoryFiles>,
        host: Arc<dyn HistoryHost>,
        clock: Arc<dyn Clock>,
        me: Weak<History>,
    ) -> History {
        History {
            files,
            host,
            clock,
            queue: Mutex::new(Queue::default()),
            not_empty: Condvar::new(),
            all_done: Condvar::new(),
            me,
            writer: Mutex::new(None),
            stop: Arc::new(Event::new()),
            reads: Mutex::new(HashMap::new()),
            replaced: Mutex::new(HashSet::new()),
            handle: Mutex::new(Handle::default()),
            handle_free: Condvar::new(),
            writer_thread: Mutex::new(None),
            write: Mutex::new(()),
            group: Mutex::new(None),
            run_marks: Mutex::new(HashMap::new()),
            closing: AtomicBool::new(false),
            cleanup: Mutex::new(Cleanup::Host),
            parsed: AtomicU64::new(0),
            kept_now: Mutex::new(HashSet::new()),
            seq: AtomicU64::new(0),
            written: Mutex::new(Vec::new()),
            cleared: Mutex::new(Vec::new()),
            apply_now: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn now(&self) -> f64 {
        self.clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }

    /// A 32-hex id (the old program's `uuid4().hex` shape): unique per entry.
    pub(super) fn new_id(&self) -> String {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        let mut h = Sha1::new();
        h.update(self.now().to_bits().to_le_bytes());
        h.update(n.to_le_bytes());
        h.update(format!("{:?}", std::thread::current().id()));
        h.update((self as *const History as usize).to_le_bytes());
        let mut id = hex::encode(h.finalize());
        id.truncate(32);
        id
    }

    // ---- recording -----------------------------------------------------------

    pub(super) fn make(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> Entry {
        let mut e = Entry::new();
        e.insert("id".into(), self.new_id().into());
        e.insert(
            "at".into(),
            serde_json::Number::from_f64(self.now()).map_or(Value::Null, Value::Number),
        );
        let area = if is_area(area) { area } else { "settings" };
        e.insert("area".into(), area.into());
        e.insert("kind".into(), kind.into());
        let mut title = title.to_string();
        let who = current_by();
        if let Some(who) = &who {
            let mark = by_mark(who);
            if !title.ends_with(&mark) {
                title = format!("{title} {mark}");
            }
        }
        e.insert("title".into(), title.into());
        e.insert("subject".into(), subject);
        e.insert("before".into(), before);
        e.insert("after".into(), after);
        if let Some(who) = who {
            e.insert("by".into(), who.into());
        }
        e
    }

    /// Queues one entry; returns its id (`history.record`).
    pub fn record(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> String {
        let entry = self.make(area, title, subject, before, after, kind);
        let id = str_of(&entry, "id").to_string();
        let Some(item) = self.held(Item::Entry(entry)) else {
            return id;
        };
        self.enqueue(item);
        id
    }

    /// Writes an entry at once: for work `later` runs (`history.write_now`).
    pub fn write_now(
        &self,
        area: &str,
        title: &str,
        subject: Value,
        before: Value,
        after: Value,
        kind: &str,
    ) -> String {
        let entry = self.make(area, title, subject, before, after, kind);
        let id = str_of(&entry, "id").to_string();
        let captured = CAPTURE.with(|c| {
            if let Some(held) = c.borrow_mut().as_mut() {
                held.push(entry.clone());
                true
            } else {
                false
            }
        });
        if !captured {
            self.append(&entry);
        }
        id
    }

    /// Runs `work` on the writer (the next `flush`), so the save stays quick.
    pub fn later(&self, work: impl FnOnce(&History) + Send + 'static) {
        let work: Box<dyn FnOnce(&History) + Send> = match current_by() {
            Some(who) => Box::new(move |h: &History| made_by(&who, || work(h))),
            None => Box::new(work),
        };
        let Some(item) = self.held(Item::Work(work)) else {
            return;
        };
        self.enqueue(item);
    }

    /// Queues `item` and wakes the writer; at quit it is written at once.
    pub(super) fn enqueue(&self, item: Item) {
        if self.closing.load(Ordering::SeqCst) {
            self.handle_item(item);
            return;
        }
        {
            let mut q = lock(&self.queue);
            q.items.push_back(item);
            q.unfinished += 1;
            q.pushed += 1;
        }
        self.not_empty.notify_all();
        self.wake_writer();
    }

    // ---- one action, one entry (10 S51, 08 S12a) ------------------------------------

    /// Opens a group named `title`; returns its token ("" when one is open:
    /// what this records joins that one, and `extra` is added to it).
    pub fn begin_group(&self, title: &str, area: &str, extra: Option<Entry>) -> String {
        let mut guard = lock(&self.group);
        if let Some(open) = guard.as_mut() {
            if let Some(extra) = extra {
                if open.thread == std::thread::current().id() {
                    let mut merged = extra;
                    for (k, v) in &open.extra {
                        merged.insert(k.clone(), v.clone());
                    }
                    open.extra = merged;
                }
            }
            return String::new();
        }
        let token = self.new_id();
        *guard = Some(Group {
            token: token.clone(),
            title: title.to_string(),
            area: area.to_string(),
            thread: std::thread::current().id(),
            items: Vec::new(),
            extra: extra.unwrap_or_default(),
        });
        token
    }

    /// Renames the open group `token` opened (its title is known only when the work is done).
    pub fn set_group_title(&self, token: &str, title: &str) {
        let mut guard = lock(&self.group);
        if let Some(g) = guard.as_mut() {
            if !token.is_empty() && g.token == token {
                g.title = title.to_string();
            }
        }
    }

    /// Notes inputs of the profile at `path` whose changes a group entry already holds, each
    /// with the actions the run left on it; [`Self::take_run_marks`] hands them to the save,
    /// which skips an input only while it still has those actions (an input edited again
    /// after the run is a change of its own).
    pub fn mark_run_inputs(&self, path: &str, marks: Vec<(RunKey, Value)>) {
        lock(&self.run_marks)
            .entry(path.to_string())
            .or_default()
            .extend(marks);
    }

    /// The inputs [`Self::mark_run_inputs`] noted for `path`, cleared by the call.
    pub fn take_run_marks(&self, path: &str) -> HashMap<RunKey, Value> {
        lock(&self.run_marks).remove(path).unwrap_or_default()
    }

    /// The group entry an Auto Mapping Tool run wrote: the one begun with `run` in its extra.
    /// Read first, as written so far, so an entry already there is answered at once even beside
    /// a writer held on another item; only a miss flushes the queue and reads again.
    /// [`StillWriting`] when that flush gave up (the writer held an item past the bound, S24), so
    /// whether the entry is there isn't known yet.
    pub fn run_entry(&self, run: &str) -> Result<Option<Entry>, StillWriting> {
        let of_run = |e: &Entry| e.get("run").and_then(Value::as_str) == Some(run);
        if let Some(found) = self.lines("profile").into_iter().find(of_run) {
            return Ok(Some(found));
        }
        if !self.flush() {
            return Err(StillWriting);
        }
        Ok(self.entries(Some("profile")).into_iter().find(of_run))
    }

    /// Whether the run's entry can still be taken back: it is in History, can be restored to
    /// before, and no Restore to before it has been made yet (here or in the History window).
    /// [`StillWriting`] as [`Self::run_entry`]: never "can't" while that isn't known, and never
    /// "can" while an earlier Restore may still be queued.
    pub fn can_undo_run(&self, run: &str) -> Result<bool, StillWriting> {
        let Some(entry) = self.run_entry(run)? else {
            return Ok(false);
        };
        // The run's entry may be read before the writer is done: a Restore of it still queued
        // can't be seen, so what is queued is written first; never "yes" while that isn't known.
        if !self.flush() {
            return Err(StillWriting);
        }
        let id = str_of(&entry, "id").to_string();
        if !self.describe(&entry).can_restore_before {
            return Ok(false);
        }
        Ok(!self
            .entries(None)
            .iter()
            .any(|e| str_of(e, "of") == id && str_of(e, "restore") == "before"))
    }

    /// Takes the run back: the entry's Restore to before this change (08 S97); [`StillWriting`]
    /// as [`Self::run_entry`].
    pub fn undo_run(&self, run: &str) -> Result<RestoreResult, StillWriting> {
        let cannot = || RestoreResult {
            ok: false,
            message: "This run can't be undone anymore.".into(),
            ask: false,
        };
        if !self.can_undo_run(run)? {
            return Ok(cannot());
        }
        Ok(match self.run_entry(run)? {
            Some(entry) => self.restore(str_of(&entry, "id"), "before", true),
            None => cannot(),
        })
    }

    /// The open group is no longer a restore's (a Restore that failed).
    pub fn drop_link(&self, token: &str) {
        let mut guard = lock(&self.group);
        if let Some(g) = guard.as_mut() {
            if !token.is_empty() && g.token == token {
                g.extra = Entry::new();
            }
        }
    }

    /// Ends the group `begin_group` opened; what it held is written as one entry.
    pub fn end_group(&self, token: &str) {
        let mine = {
            let guard = lock(&self.group);
            match guard.as_ref() {
                Some(g) if !token.is_empty() && g.token == token => {
                    g.thread == std::thread::current().id()
                }
                _ => return,
            }
        };
        if mine {
            self.host.save_settings_now();
        }
        let group = {
            let mut guard = lock(&self.group);
            match guard.as_ref() {
                Some(g) if g.token == token => guard.take(),
                _ => None,
            }
        };
        let Some(group) = group else { return };
        if !group.items.is_empty() || truthy(group.extra.get("of").unwrap_or(&Value::Null)) {
            self.later(move |h| h.write_group(group));
        }
    }

    /// Takes `item` into the open group when it is recorded on its thread;
    /// otherwise hands it back.
    pub(super) fn held(&self, item: Item) -> Option<Item> {
        let mut guard = lock(&self.group);
        match guard.as_mut() {
            Some(g) if g.thread == std::thread::current().id() => {
                g.items.push(item);
                None
            }
            _ => Some(item),
        }
    }

    pub(super) fn write_group(&self, group: Group) {
        let mut parts: Vec<Entry> = Vec::new();
        CAPTURE.with(|c| *c.borrow_mut() = Some(Vec::new()));
        for item in group.items {
            match item {
                Item::Work(work) => work(self),
                Item::Entry(e) => CAPTURE.with(|c| {
                    if let Some(p) = c.borrow_mut().as_mut() {
                        p.push(e);
                    }
                }),
            }
        }
        if let Some(found) = CAPTURE.with(|c| c.borrow_mut().take()) {
            parts = found;
        }
        let extra = group.extra;
        let merge = |mut entry: Entry| {
            for (k, v) in &extra {
                entry.insert(k.clone(), v.clone());
            }
            entry
        };
        if parts.is_empty() {
            if truthy(extra.get("of").unwrap_or(&Value::Null)) {
                let e = self.make(
                    &group.area,
                    &group.title,
                    Value::Object(Entry::new()),
                    Value::Null,
                    Value::Null,
                    RESTORE_KIND,
                );
                self.append(&merge(e));
            }
            return;
        }
        if parts.len() == 1 {
            let mut entry = parts.remove(0);
            if !group.title.is_empty() {
                entry.insert("title".into(), group.title.into());
            }
            self.append(&merge(entry));
            return;
        }
        let e = self.group_entry(&group.area, &group.title, &parts);
        self.append(&merge(e));
    }

    /// One entry for several: before/after list each part's side.
    pub fn group_entry(&self, area: &str, title: &str, parts: &[Entry]) -> Entry {
        let side = |which: &str| -> Value {
            Value::Array(
                parts
                    .iter()
                    .map(|p| {
                        let mut m = Entry::new();
                        for key in ["area", "kind", "title", "subject"] {
                            m.insert(key.into(), p.get(key).cloned().unwrap_or(Value::Null));
                        }
                        m.insert("side".into(), p.get(which).cloned().unwrap_or(Value::Null));
                        Value::Object(m)
                    })
                    .collect(),
            )
        };
        let mut subject = Entry::new();
        subject.insert(
            "parts".into(),
            Value::Array(
                parts
                    .iter()
                    .map(|p| Value::String(py_or_empty(p.get("title"))))
                    .collect(),
            ),
        );
        let mut devices: Vec<Value> = Vec::new();
        for part in parts {
            if let Some(list) = obj(part.get("subject")).and_then(|s| s.get("devices")) {
                for dev in list.as_array().into_iter().flatten() {
                    if dev.is_object() && !devices.iter().any(|d| py_eq(d, dev)) {
                        devices.push(dev.clone());
                    }
                }
            }
        }
        if !devices.is_empty() {
            subject.insert("devices".into(), Value::Array(devices));
        }
        self.make(
            area,
            title,
            Value::Object(subject),
            side("before"),
            side("after"),
            GROUP_KIND,
        )
    }
}
