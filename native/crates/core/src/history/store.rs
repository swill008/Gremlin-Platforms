// SPDX-License-Identifier: GPL-3.0-only

//! Reading, kept pictures, the size and age limits (prune), and Clear History.

use super::*;

impl History {
    // ---- reading -----------------------------------------------------------------

    /// The file's entries, oldest first, from the read cache: only what was appended
    /// since is read and parsed; a file rewritten (clean-up) or replaced is read again
    /// (`_lines`, GL-041). A file system with no `area_stat` is read whole.
    pub(super) fn lines(&self, area: &str) -> Vec<Entry> {
        let Some(now) = self.files.area_stat(area) else {
            return self.lines_fresh(area);
        };
        // By the file's full name, as the old program's `_read` (the folder can change).
        let key = self.files.area_file(area);
        let mut reads = lock(&self.reads);
        let known = reads.get(&key).map(|k| (k.stat, k.offset, k.tail.clone()));
        if let Some((stat, _, _)) = &known {
            if *stat == now {
                return reads
                    .get(&key)
                    .map(|k| k.entries.clone())
                    .unwrap_or_default();
            }
        }
        let (mut start, mut found) = (0usize, Vec::new());
        // The same file, grown or not shrunk.
        if let Some((_, offset, _)) = &known {
            if now.1 as usize >= *offset {
                start = *offset;
                found = reads
                    .get(&key)
                    .map(|k| k.entries.clone())
                    .unwrap_or_default();
            }
        }
        let from = start.saturating_sub(TAIL);
        let Some(mut data) = self.files.read_area_from(area, from) else {
            reads.remove(&key);
            lock(&self.replaced).remove(area);
            return Vec::new();
        };
        if start > 0 {
            // Still the same text up to where it was read last time?
            let head = start - from;
            let same = known
                .as_ref()
                .is_some_and(|(_, _, tail)| data.len() >= head && data[..head] == tail[..]);
            if same {
                data.drain(..head);
            } else {
                start = 0;
                found = Vec::new();
                let Some(all) = self.files.read_area_from(area, 0) else {
                    reads.remove(&key);
                    return Vec::new();
                };
                data = all;
            }
        }
        // Whole lines only: a line still being written (or cut by a crash) is read
        // again, with what comes after it, next time.
        let whole = data.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.parsed.fetch_add(whole as u64, Ordering::Relaxed);
        found.extend(self.parse_read(area, &data[..whole], start == 0));
        let offset = start + whole;
        let mut tail = data[whole.saturating_sub(TAIL)..whole].to_vec();
        if start > 0 && tail.len() < TAIL {
            if let Some((_, _, old)) = &known {
                let mut joined = old.clone();
                joined.extend_from_slice(&tail);
                tail = joined;
            }
        }
        let keep_from = tail.len().saturating_sub(TAIL);
        let tail = tail[keep_from..].to_vec();
        let entries = found.clone();
        reads.insert(
            key,
            Read {
                stat: now,
                offset,
                tail,
                entries,
            },
        );
        found
    }

    /// The file read whole, into new objects the caller may change (`fresh`).
    pub(super) fn lines_fresh(&self, area: &str) -> Vec<Entry> {
        match self.files.read_area(area) {
            Some(data) => self.parse_read(area, &data, true),
            None => {
                lock(&self.replaced).remove(area);
                Vec::new()
            }
        }
    }

    /// `history_parse` of whole lines read from an area file, noting whether a byte that isn't
    /// UTF-8 had to be replaced (H2; one log line when a file first reads so). `from_start`: the
    /// file is read from its beginning, so a clean read clears the note.
    fn parse_read(&self, area: &str, data: &[u8], from_start: bool) -> Vec<Entry> {
        let text = String::from_utf8_lossy(data);
        let mut marks = lock(&self.replaced);
        if matches!(text, std::borrow::Cow::Owned(_)) {
            if marks.insert(area.to_owned()) {
                log::warn!(
                    "History: {}: {}",
                    self.files.area_file(area),
                    crate::error::CHARACTERS_REPLACED_SENTENCE
                );
            }
        } else if from_start {
            marks.remove(area);
        }
        drop(marks);
        history_parse(&text)
    }

    /// The lead's H2 words, "the F8 warning on read": the shared sentence
    /// ([`crate::error::CHARACTERS_REPLACED_SENTENCE`]) when a History file was last read with a
    /// byte that isn't UTF-8 replaced, for the History window to show; None when none was.
    pub fn read_warning(&self) -> Option<&'static str> {
        (!lock(&self.replaced).is_empty()).then_some(crate::error::CHARACTERS_REPLACED_SENTENCE)
    }

    /// Every entry (of one area, or all), newest first. An id two entries have is given anew to
    /// each later one (H1, [`fresh_repeated_ids`]), across all the areas, so every listing and
    /// every lookup by id agree.
    pub fn entries(&self, area: Option<&str>) -> Vec<Entry> {
        self.settle();
        let mut found: Vec<Entry> = Vec::new();
        let mut areas: Vec<(&str, Vec<Entry>)> =
            AREAS.iter().map(|(a, _)| (*a, self.lines(a))).collect();
        fresh_repeated_ids(&mut areas);
        for (a, lines) in areas {
            if area.is_none_or(|want| want == a) {
                found.extend(lines);
            }
        }
        if let Some(other) = area.filter(|a| !is_area(a)) {
            found.extend(self.lines(other));
        }
        found.sort_by(|a, b| at_of(b).total_cmp(&at_of(a)));
        found
    }

    pub fn entry(&self, entry_id: &str) -> Option<Entry> {
        self.entries(None)
            .into_iter()
            .find(|e| str_of(e, "id") == entry_id)
    }

    // ---- pictures ----------------------------------------------------------------

    /// Keeps a copy of a file's content (once per content); returns its name,
    /// "" when it can't be written (`history.keep_file`).
    pub fn keep_file(&self, content: &[u8], file_name: &str) -> String {
        let name = history_picture_name(content, file_name);
        self.files.make_files_folder();
        let have = self
            .files
            .kept_read(&name)
            .is_some_and(|d| whole(&name, &d));
        if !have && self.files.kept_write(&name, content).is_err() {
            return String::new();
        }
        lock(&self.kept_now).insert(name.clone());
        name
    }

    // ---- limits ------------------------------------------------------------------

    /// The session's clean-up, once (`_prune_once`); a failure is a log line.
    pub(super) fn prune_once(&self) {
        let cleanup = std::mem::replace(&mut *lock(&self.cleanup), Cleanup::Done);
        let result = match cleanup {
            Cleanup::Host => {
                let (days, megabytes) = self.host.limits().unwrap_or((KEEP_DAYS, MAX_MEGABYTES));
                let oldest = self.now() - (i128::from(days) * 86_400) as f64;
                self.prune_with(oldest, Limit::Int(i128::from(megabytes) * 1024 * 1024))
            }
            Cleanup::Given(oldest, limit) => self.prune_with(oldest, limit),
            Cleanup::Done => Ok(()),
        };
        if let Err(e) = result {
            log::error!("History: pruning failed: {}", e.text());
        }
    }

    /// What the writer's first start does: `Some((oldest, limit))` cleans up with them,
    /// `None` not at all (the session's clean-up is done, or not wanted).
    #[cfg(test)]
    pub fn set_session_cleanup(&self, cleanup: Option<(f64, Limit)>) {
        *lock(&self.cleanup) = match cleanup {
            Some((oldest, limit)) => Cleanup::Given(oldest, limit),
            None => Cleanup::Done,
        };
    }

    /// Drops entries older than the day limit, then the oldest until each file
    /// is under its size limit; then the kept files no entry needs.
    pub fn prune(&self) {
        let (days, megabytes) = self.host.limits().unwrap_or((KEEP_DAYS, MAX_MEGABYTES));
        let oldest = self.now() - (i128::from(days) * 86_400) as f64;
        if let Err(e) = self.prune_with(oldest, Limit::Int(i128::from(megabytes) * 1024 * 1024)) {
            log::error!("History: pruning failed: {}", e.text());
        }
    }

    /// `history.prune()` with its limits worked out: stops at the first file it can't
    /// write, as the old program's raised (no kept file is removed then).
    pub fn prune_with(&self, oldest: f64, limit: Limit) -> Result<(), PruneError> {
        let mut needed: HashSet<String> = lock(&self.kept_now).clone();
        let _w = lock(&self.write);
        // The lines the clean-up couldn't read are kept (H3), and the kept files they name too.
        let mut unread: Vec<String> = Vec::new();
        for (area, _) in AREAS {
            let Some(data) = self.files.read_area(area) else {
                continue;
            };
            let (step, lines) = prune_area_keeping(&data, oldest, limit);
            match lines.len() {
                0 => {}
                1 => log::warn!(
                    "History: 1 line in {} couldn't be read; it was kept.",
                    self.files.area_file(area)
                ),
                n => log::warn!(
                    "History: {n} lines in {} couldn't be read; they were kept.",
                    self.files.area_file(area)
                ),
            }
            unread.extend(lines);
            match step {
                PruneStep::Same(refs) => needed.extend(refs),
                PruneStep::Write(text, refs) => {
                    self.files.write_area(area, &text).map_err(PruneError::Os)?;
                    needed.extend(refs);
                }
                PruneStep::Fail(error) => return Err(PruneError::Unwritable(error)),
            }
        }
        for (name, _) in self.files.kept_list() {
            if !needed.contains(&name) && !unread.iter().any(|line| line.contains(&name)) {
                let _ = self.files.kept_remove(&name);
            }
        }
        Ok(())
    }

    // ---- Clear History (08 S12b) ---------------------------------------------------

    /// What Clear History would delete: (entries, bytes).
    pub fn summary(&self) -> (u64, u64) {
        self.settle();
        let mut count = 0;
        let mut size = 0;
        for (area, _) in AREAS {
            if self.files.read_area(area).is_none() {
                continue;
            }
            size += self.files.area_size(area);
            count += self.lines(area).iter().filter(|e| !is_cleared(e)).count() as u64;
        }
        size += self
            .files
            .kept_list()
            .iter()
            .filter(|(n, _)| is_kept_name(n))
            .map(|(_, s)| *s)
            .sum::<u64>();
        (count, size)
    }

    /// Deletes every entry and kept copy, then records one "History cleared"
    /// entry. Refused while a profile runs. Returns (ok, error, entries, bytes).
    pub fn clear_all(&self) -> (bool, String, u64, u64) {
        match self.clear_all_now(self.host.profile_running()) {
            Ok(result) => result,
            Err(e) => {
                log::error!("History: Clear History failed: {}", e.text());
                (false, e.plain(), 0, 0)
            }
        }
    }

    /// `clear_all()` with whether a profile runs known: waits for the writer as long as it
    /// takes, deletes History's own files only, keeps the earlier "History
    /// cleared" entries, then records one. An entry that can't be encoded stops it there.
    pub fn clear_all_now(&self, running: bool) -> Result<(bool, String, u64, u64), Unwritable> {
        if running {
            return Ok((false, REFUSED_RUNNING.to_string(), 0, 0));
        }
        let (entries, bytes) = self.summary();
        let mut errors: Vec<String> = Vec::new();
        {
            let taken = loop {
                if let Some(taken) = self.take_handle(SETTLE) {
                    break taken;
                }
            };
            let _w = lock(&self.write);
            let mut cleared = || -> Result<(), Unwritable> {
                for (area, _) in AREAS {
                    let Some(data) = self.files.read_area(area) else {
                        continue;
                    };
                    let file = format!("{area}.jsonl");
                    let result = match clear_area(&String::from_utf8_lossy(&data))? {
                        Some(text) => self.files.write_area(area, text.as_bytes()),
                        None => self.files.remove_area(area),
                    };
                    if let Err(e) = result {
                        errors.push(format!("{file}: {e}"));
                    }
                }
                let kept: Vec<String> = self
                    .files
                    .kept_list()
                    .into_iter()
                    .map(|(name, _)| name)
                    .filter(|name| is_kept_name(name))
                    .collect();
                // `iterdir()` order: the folder's own, as `read_dir` gives it.
                for name in kept {
                    if let Err(e) = self.files.kept_remove(&name) {
                        errors.push(format!("{name}: {e}"));
                    }
                }
                Ok(())
            };
            let result = cleared();
            if result.is_ok() {
                lock(&self.kept_now).clear();
            }
            self.release_handle(taken);
            result?;
        }
        lock(&self.reads).clear();
        if !errors.is_empty() {
            let shown: Vec<String> = errors.iter().map(|e| crate::py_repr::str_repr(e)).collect();
            log::warn!(
                "History: not all of it could be cleared: [{}]",
                shown.join(", ")
            );
        }
        let mut subject = Entry::new();
        subject.insert("entries".into(), entries.into());
        subject.insert("bytes".into(), bytes.into());
        let e = self.make(
            "history",
            "History cleared",
            Value::Object(subject),
            Value::Null,
            Value::Null,
            CLEARED_KIND,
        );
        self.append(&e);
        for l in lock(&self.cleared).iter() {
            l();
        }
        Ok(if errors.is_empty() {
            (true, String::new(), entries, bytes)
        } else {
            (
                false,
                format!("Some of History couldn't be deleted: {}", errors.join("; ")),
                entries,
                bytes,
            )
        })
    }
}

/// H1 (the lead: "the same fresh-id rule on read, so Restore always acts on the row it shows";
/// 08 S28, S38): in file order (the areas in [`AREAS`] order, each file oldest first) the first
/// entry with an id keeps it, and each later one is given a fresh id. The fresh id is made from
/// the id, the area and a number counted up until it is free, so every read gives the same one
/// and the window's row and its Restore find the same entry. Nothing is written back.
fn fresh_repeated_ids(areas: &mut [(&str, Vec<Entry>)]) {
    let mut taken: HashSet<String> = areas
        .iter()
        .flat_map(|(_, lines)| lines.iter().map(|e| str_of(e, "id").to_string()))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    for (area, lines) in areas.iter_mut() {
        for entry in lines.iter_mut() {
            let id = str_of(entry, "id").to_string();
            if id.is_empty() || seen.insert(id.clone()) {
                continue;
            }
            let mut n: u64 = 2;
            let fresh = loop {
                let mut h = Sha1::new();
                h.update(format!("{id}\n{area}\n{n}"));
                let mut made = hex::encode(h.finalize());
                made.truncate(32);
                if !taken.contains(&made) {
                    break made;
                }
                n += 1;
            };
            taken.insert(fresh.clone());
            seen.insert(fresh.clone());
            entry.insert("id".into(), fresh.into());
        }
    }
}
