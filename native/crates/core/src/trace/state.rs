// SPDX-License-Identifier: GPL-3.0-only

//! The tracer's locked state: the ring of lines, the file, the tick checks and the rate limits.

use super::*;

impl State {
    pub(super) fn local(&self, t: SystemTime) -> OffsetDateTime {
        let utc = OffsetDateTime::from(t);
        match self.offset {
            Some(offset) => utc.to_offset(offset),
            None => UtcOffset::local_offset_at(utc).map_or(utc, |o| utc.to_offset(o)),
        }
    }

    /// `HH:MM:SS.mmm` in local time.
    pub(super) fn stamp(&self, t: SystemTime) -> String {
        let local = self.local(t);
        let ms = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() % 1000;
        format!(
            "{:02}:{:02}:{:02}.{ms:03}",
            local.hour(),
            local.minute(),
            local.second()
        )
    }

    pub(super) fn day(&self, t: SystemTime) -> String {
        let d = self.local(t).date();
        format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
    }

    pub(super) fn push_line(&mut self, line: Line) {
        if self.lines.len() == MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        self.version += 1;
        self.added += 1;
    }

    /// Appends one line: a date line first on a new day.
    pub(super) fn add(
        &mut self,
        point: &str,
        control: &str,
        detail: &str,
        warning: bool,
        t: Option<SystemTime>,
    ) {
        let t = t.unwrap_or_else(|| self.clock.now());
        let stamp = self.stamp(t);
        let day = self.day(t);
        // Only forward: a held line stamped before midnight writes none.
        if self
            .last_date
            .as_deref()
            .is_none_or(|last| day.as_str() > last)
        {
            let text = date_line(&day);
            self.push_line(Line {
                stamp: stamp.clone(),
                control: String::new(),
                point: EVENT.to_owned(),
                detail: text.clone(),
                warning: false,
            });
            self.write_file(&text);
            self.last_date = Some(day);
        }
        let shown = if control.is_empty() { "-" } else { control };
        self.write_file(&format!("{stamp}  {shown}  {point}  {detail}"));
        self.push_line(Line {
            stamp,
            control: control.to_owned(),
            point: point.to_owned(),
            detail: detail.to_owned(),
            warning,
        });
    }

    /// The lines of a RESPONSE entry (the caller holds the state). A freeze's entry (`part`
    /// none) is written while a part that starts the freeze detection is ticked.
    pub(super) fn response_texts(
        &mut self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) {
        if part.map_or_else(
            || self.response_parts.iter().any(|p| p.freezes()),
            |p| self.response_parts.contains(&p),
        ) {
            for text in texts {
                self.add(RESPONSE, "Response Times", text, warning, None);
            }
            if !places.is_empty() {
                let stamp = self.stamp(self.clock.now());
                for place in places {
                    self.write_file(&format!("{stamp}  Response Times  {RESPONSE}  {place}"));
                }
                self.push_line(Line {
                    stamp,
                    control: "Response Times".to_owned(),
                    point: RESPONSE.to_owned(),
                    detail: "    Where it was stuck is in trace.log and in Save Diagnostics."
                        .to_owned(),
                    warning,
                });
            }
        }
    }

    /// One RESPONSE line with its own control column (a window's name), written while `part` is
    /// ticked.
    pub(super) fn response_control_text(
        &mut self,
        part: ResponsePart,
        control: &str,
        detail: &str,
    ) {
        if self.response_parts.contains(&part) {
            self.add(RESPONSE, control, detail, false, None);
        }
    }

    pub(super) fn event(&mut self, text: &str) {
        self.add(EVENT, "", text, false, None);
    }

    // --- the file (rotating, one backup) ---

    pub(super) fn open_file(&mut self) {
        if self.file.is_some() {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        let path = dir.join(FILE_NAME);
        if std::fs::create_dir_all(&dir).is_err() {
            log::error!(target: "system", "Could not open the trace file");
            return;
        }
        match open_append(&path) {
            Ok((file, size)) => {
                self.file = Some(FileState {
                    path,
                    file: Some(file),
                    size,
                });
            }
            Err(error) => {
                log::error!(target: "system", "Could not open the trace file: {error}");
            }
        }
    }

    /// trace.log's size limit in MB: the option `logs/trace-max-mb` (`global/logs/trace-max-mb`,
    /// 1 to 1000, LOGS-CORE registers it, 01 S248). Only a registered, in-range whole number
    /// counts: else the first choice. `exists` first, so no error is logged under this lock.
    pub(super) fn max_mb(&self) -> u32 {
        let (low, high) = MAX_MB_RANGE;
        let Some(config) = self.config.as_ref() else {
            return MAX_MB_CHOICES[0];
        };
        if !config.exists(LOG_SECTION, LOG_GROUP, LOG_TRACE_MAX_MB) {
            return MAX_MB_CHOICES[0];
        }
        match config.value(LOG_SECTION, LOG_GROUP, LOG_TRACE_MAX_MB) {
            Ok(Setting::Int(mb)) => u32::try_from(mb)
                .ok()
                .filter(|mb| (low..=high).contains(mb))
                .unwrap_or(MAX_MB_CHOICES[0]),
            _ => MAX_MB_CHOICES[0],
        }
    }

    pub(super) fn write_file(&mut self, text: &str) {
        let max = u64::from(self.max_mb()) * 1024 * 1024;
        let Some(state) = self.file.as_mut() else {
            return;
        };
        // The rotation check adds the line's length in characters (and its newline) to
        // the file's size; its text mode writes the newline as CR LF on Windows.
        let bytes = text.chars().count() as u64 + 1;
        let written = if cfg!(windows) {
            format!("{text}\r\n")
        } else {
            format!("{text}\n")
        };
        if state.file.is_none() {
            // Reopened (append) after a clear.
            if let Ok((file, size)) = open_append(&state.path) {
                state.file = Some(file);
                state.size = size;
            }
        }
        if max > 0 && state.file.is_some() && state.size + bytes >= max {
            state.file = None;
            let older = older_path(&state.path);
            let _ = std::fs::remove_file(&older);
            let _ = std::fs::rename(&state.path, &older);
            if let Ok((file, size)) = open_append(&state.path) {
                state.file = Some(file);
                state.size = size;
            }
        }
        if let Some(file) = state.file.as_mut() {
            if file.write_all(written.as_bytes()).is_ok() {
                state.size += written.len() as u64;
            }
        }
    }

    // --- tick checks ---

    pub(super) fn ticked(&self, device: DeviceKey, kind: Kind, index: u32) -> bool {
        self.ticks
            .get(&device)
            .is_some_and(|row| row.all || row.set(kind).contains(&index))
    }

    pub(super) fn osc_on(&self, area: OscArea) -> bool {
        self.osc_areas.contains(&area)
    }

    // --- axis and OSC rate limits ---

    pub(super) fn schedule_flush(&mut self) {
        if self.flush_timer.as_ref().is_some_and(TimerHandle::is_alive) {
            return;
        }
        let me = self.me.clone();
        self.flush_timer = Some(self.clock.call_after(
            "trace axis flush",
            AXIS_INTERVAL,
            Box::new(move || {
                if let Some(inner) = me.upgrade() {
                    inner.on_flush();
                }
            }),
        ));
    }

    pub(super) fn cancel_flush(&mut self) {
        if let Some(timer) = self.flush_timer.take() {
            timer.cancel();
        }
    }

    /// Writes pending axis values: when the stick has been still for an interval (or
    /// `still` is true) and the interval since the last line passed.
    pub(super) fn flush_pending(&mut self, still: bool) {
        let now = self.clock.monotonic();
        let interval = self.axis_interval;
        let keys: Vec<InputKey> = self.axis_pending.keys().copied().collect();
        for key in keys {
            let Some((control, _, detail, arrived, count)) = self.axis_pending.get(&key).cloned()
            else {
                continue;
            };
            let quiet = still || now.saturating_sub(arrived) >= AXIS_INTERVAL;
            let last = self.axis_last.get(&key).copied().unwrap_or_default();
            let mut text = if quiet {
                format!("{detail}  (last value; stick still)")
            } else if now.saturating_sub(last) >= interval {
                detail
            } else {
                continue;
            };
            if count > 1 {
                text.push_str(&format!("  ({} values between)", count - 1));
            }
            self.axis_pending.remove(&key);
            self.axis_last.insert(key, now);
            self.add(RAW, &control, &text, false, None);
        }
        let okeys: Vec<(String, String)> = self.osc_pending.keys().cloned().collect();
        for okey in okeys {
            let last = self.osc_last.get(&okey).copied().unwrap_or_default();
            if !(still || now.saturating_sub(last) >= interval) {
                continue;
            }
            let Some((control, point, mut detail, _, count)) = self.osc_pending.remove(&okey)
            else {
                continue;
            };
            if count > 1 {
                detail.push_str(&format!("  {}", between(count - 1)));
            }
            self.osc_last.insert(okey, now);
            self.add(&point, &control, &detail, false, None);
        }
    }

    /// The per-key rate: None when the line is held back
    /// (counted; the next line or the flush writes it), else the text to write.
    pub(super) fn rate_limited(
        &mut self,
        okey: (String, String),
        point: &str,
        control: &str,
        detail: &str,
    ) -> Option<String> {
        let now = self.clock.monotonic();
        let recent = self
            .osc_last
            .get(&okey)
            .is_some_and(|last| now.saturating_sub(*last) < self.axis_interval);
        if recent {
            let pending = self.osc_pending.get(&okey);
            if pending.is_none() && self.osc_pending.len() >= MAX_KEYS {
                return None;
            }
            let count = pending.map_or(1, |p| p.4 + 1);
            self.osc_pending.insert(
                okey,
                (
                    control.to_owned(),
                    point.to_owned(),
                    detail.to_owned(),
                    now,
                    count,
                ),
            );
            self.schedule_flush();
            return None;
        }
        let pending = self.osc_pending.remove(&okey);
        if self.osc_last.len() >= MAX_KEYS && !self.osc_last.contains_key(&okey) {
            self.osc_last.clear();
        }
        self.osc_last.insert(okey, now);
        let mut text = detail.to_owned();
        if let Some(p) = pending {
            text.push_str(&format!("  {}", between(p.4)));
        }
        Some(text)
    }

    pub(super) fn osc_reset(&mut self) {
        self.osc_last.clear();
        self.osc_pending.clear();
        self.osc_repeat.clear();
        self.log_counts.clear();
    }

    /// The providers of `sections`, cloned so they are called after the lock is let go.
    pub(super) fn providers_of(&self, sections: &[String]) -> Vec<(String, Option<Provider>)> {
        sections
            .iter()
            .map(|section| {
                let provider = self.providers.iter().find(|(s, _)| s == section);
                (section.clone(), provider.map(|(_, p)| p.clone()))
            })
            .collect()
    }

    /// `control` is the ticked current input's label (built by the caller with the lock
    /// free, see [`Tracer::input_label`]); none: the OSC input path.
    pub(super) fn input_add(
        &mut self,
        cur: InputKey,
        point: &str,
        key: &str,
        detail: &str,
        control: Option<String>,
    ) {
        if let Some(control) = control {
            self.add(point, &control, detail, false, None);
        } else if cur.0 == self.osc_device && self.osc_on(OscArea::Inputs) {
            let control = format!(
                "OSC {} {}",
                if cur.1 == Kind::Axis {
                    "Axis"
                } else {
                    "Button"
                },
                cur.2
            );
            let okey = ("osc-out".to_owned(), key.to_owned());
            if let Some(text) = self.rate_limited(okey, point, &control, detail) {
                self.add(point, &control, &text, false, None);
            }
        }
    }
}

pub(super) fn older_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    path.with_file_name(name)
}

pub(super) fn open_append(path: &Path) -> std::io::Result<(File, u64)> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let size = file.metadata().map_or(0, |m| m.len());
    Ok((file, size))
}
