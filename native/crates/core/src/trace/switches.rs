// SPDX-License-Identifier: GPL-3.0-only

//! What the tracer traces: ticks per control and device, the switchable rows (HidHide,
//! Screen Saver, Window, Timing, Response Times, OSC) and the category list.

use super::*;

impl Tracer {
    // --- ticks ---

    pub fn ticked(&self, device: DeviceKey, kind: Kind, index: u32) -> bool {
        self.state().ticked(device, kind, index)
    }

    pub fn device_ticks(&self, device: DeviceKey) -> Ticks {
        self.state().ticks.get(&device).cloned().unwrap_or_default()
    }

    pub fn set_tick(&self, device: DeviceKey, kind: Kind, index: u32, on: bool) {
        {
            let mut s = self.state();
            let row = s.ticks.entry(device).or_default();
            if on {
                row.set_mut(kind).insert(index);
            } else {
                row.set_mut(kind).remove(&index);
                row.all = false;
            }
        }
        self.persist();
    }

    /// A device tick: all its controls on, or every tick of it off.
    pub fn set_device(&self, device: DeviceKey, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.ticks.entry(device).or_default().all = true;
            } else {
                s.ticks.remove(&device);
            }
        }
        self.persist();
    }

    pub fn ticked_devices(&self) -> Vec<DeviceKey> {
        let mut out: Vec<DeviceKey> = self
            .state()
            .ticks
            .iter()
            .filter(|(_, row)| row.any())
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }

    pub fn oos_ticked(&self, device: DeviceKey) -> bool {
        self.state().oos.contains(&device)
    }

    pub fn set_oos(&self, device: DeviceKey, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.oos.insert(device);
            } else {
                s.oos.remove(&device);
            }
        }
        self.persist();
    }

    /// The ticks as the saved JSON (`debug/trace/ticks`): device UUID to
    /// `{"axis": [...], "button": [...], "hat": [...], "all": bool}`, only devices with a tick.
    pub fn ticks_json(&self) -> String {
        let s = self.state();
        let mut map = serde_json::Map::new();
        let mut ids: Vec<&DeviceKey> = s.ticks.keys().collect();
        ids.sort_unstable();
        for id in ids {
            let row = &s.ticks[id];
            if row.any() {
                map.insert(
                    uuid_text(*id),
                    json!({
                        "axis": row.axis, "button": row.button, "hat": row.hat, "all": row.all,
                    }),
                );
            }
        }
        python_json_dumps_sorted(&Json::Object(map))
    }

    /// The out-of-step devices as the saved JSON (`debug/trace/out-of-step`).
    pub fn oos_json(&self) -> String {
        let s = self.state();
        let mut ids: Vec<&DeviceKey> = s.oos.iter().collect();
        ids.sort_unstable();
        python_json_dumps_sorted(&Json::Array(
            ids.into_iter().map(|id| json!(uuid_text(*id))).collect(),
        ))
    }

    /// Reads the saved ticks (bad entries are skipped, like Python).
    pub fn load_ticks_json(&self, text: &str) {
        let mut ticks = HashMap::new();
        if let Ok(Json::Object(data)) = crate::pyjson::parse(text) {
            for (dev, row) in data {
                let (Some(id), Some(row)) = (parse_uuid(&dev), row.as_object()) else {
                    continue;
                };
                let mut entry = Ticks::default();
                for kind in [Kind::Axis, Kind::Button, Kind::Hat] {
                    if let Some(items) = row.get(kind.key()).and_then(Json::as_array) {
                        entry.set_mut(kind).extend(
                            items
                                .iter()
                                .filter_map(Json::as_u64)
                                .filter_map(|i| u32::try_from(i).ok()),
                        );
                    }
                }
                entry.all = row.get("all").and_then(Json::as_bool).unwrap_or(false);
                ticks.insert(id, entry);
            }
        }
        self.state().ticks = ticks;
    }

    /// Reads the saved out-of-step devices.
    pub fn load_oos_json(&self, text: &str) {
        let mut oos = HashSet::new();
        if let Ok(Json::Array(rows)) = crate::pyjson::parse(text) {
            oos.extend(rows.iter().filter_map(Json::as_str).filter_map(parse_uuid));
        }
        self.state().oos = oos;
    }

    // --- the switchable rows ---

    pub fn hidhide_ticked(&self) -> bool {
        self.state().hidhide_on
    }

    pub fn set_hidhide(&self, on: bool) {
        self.state().hidhide_on = on;
        self.persist();
    }

    pub fn screen_saver_ticked(&self) -> bool {
        self.state().screen_saver_on
    }

    pub fn set_screen_saver(&self, on: bool) {
        self.state().screen_saver_on = on;
        self.persist();
    }

    pub fn window_ticked(&self) -> bool {
        self.state().window_on
    }

    /// Ticks or unticks the Window row; on_change hooks run.
    pub fn set_window(&self, on: bool) {
        self.state().window_on = on;
        self.persist();
        self.run_hooks();
    }

    pub fn timing_ticked(&self) -> bool {
        self.state().timing_on
    }

    /// Ticks or unticks the Timing row; on_change hooks run.
    pub fn set_timing(&self, on: bool) {
        self.state().timing_on = on;
        self.persist();
        self.timing_sync();
        self.run_hooks();
    }

    /// The ticked Response Times parts, in order.
    pub fn response_ticked(&self) -> Vec<ResponsePart> {
        self.state().response_parts.iter().copied().collect()
    }

    pub fn set_response(&self, part: ResponsePart, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.response_parts.insert(part);
            } else {
                s.response_parts.remove(&part);
            }
        }
        self.response_sync();
        self.persist();
    }

    /// The Response Times row's tick: every part on, or all off.
    pub fn set_response_all(&self, on: bool) {
        self.state().response_parts = if on {
            ResponsePart::ALL.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        self.response_sync();
        self.persist();
    }

    /// Tells the Response Times row what to measure: the ticked parts while Tracing is on,
    /// else nothing.
    pub(super) fn response_sync(&self) {
        let s = self.state();
        let parts = s.response_parts.iter().copied();
        self.inner
            .response
            .watch(parts.take(if self.enabled() { usize::MAX } else { 0 }));
    }

    /// The Response Times state (steps and freezes), see `trace_response`.
    pub(crate) fn response(&self) -> &Response {
        &self.inner.response
    }

    /// One RESPONSE line (a freeze), see [`Tracer::response_group`].
    pub fn response_line(&self, part: Option<ResponsePart>, text: &str, warning: bool) {
        self.response_group(part, &[text.to_owned()], warning);
    }

    /// A step's lines (the step, then its parts), written while Tracing is on and the step's
    /// part is ticked (a freeze, `None`: any part).
    pub fn response_group(&self, part: Option<ResponsePart>, texts: &[String], warning: bool) {
        self.response_entry(part, texts, &[], warning);
    }

    /// An entry with places in the code after it (a freeze's samples): they go to
    /// trace.log only; the Trace tab says that they are there, one line instead of dozens.
    pub(crate) fn response_entry(
        &self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) {
        if !self.enabled() {
            return;
        }
        self.state().response_texts(part, texts, places, warning);
    }

    /// Runs `f` while this thread holds the state, as a stuck window thread might.
    #[cfg(test)]
    pub(crate) fn with_state_held<R>(&self, f: impl FnOnce() -> R) -> R {
        let _held = self.state();
        f()
    }

    /// [`Self::response_entry`] for a thread that must never wait on the window thread (the beat
    /// poster, 01 S205): the state is only tried. False: it was busy, nothing is written, try
    /// again later. True: written, or nothing to write (Tracing off, part not ticked).
    pub(crate) fn try_response_entry(
        &self,
        part: Option<ResponsePart>,
        texts: &[String],
        places: &[String],
        warning: bool,
    ) -> bool {
        if !self.enabled() {
            return true;
        }
        let mut s = match self.inner.state.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return false,
        };
        s.response_texts(part, texts, places, warning);
        true
    }

    /// The ticked OSC areas, in order.
    pub fn osc_ticked(&self) -> Vec<OscArea> {
        self.state().osc_areas.iter().copied().collect()
    }

    pub fn set_osc(&self, area: OscArea, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.osc_areas.insert(area);
            } else {
                s.osc_areas.remove(&area);
            }
        }
        self.persist();
    }

    /// The OSC row's tick: every area on, or all off.
    pub fn set_osc_all(&self, on: bool) {
        self.state().osc_areas = if on {
            OscArea::ALL.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        self.persist();
    }

    /// Tracing is on and the OSC area is ticked.
    pub fn osc_on(&self, area: OscArea) -> bool {
        self.enabled() && self.state().osc_on(area)
    }

    /// Tracing is on, the OSC Inputs area is ticked and `device` is the OSC device
    /// (`trace.osc_input_on`).
    pub fn osc_input_on(&self, device: DeviceKey) -> bool {
        self.enabled() && {
            let s = self.state();
            s.osc_device == device && s.osc_on(OscArea::Inputs)
        }
    }

    /// Tracing is on and the Screen Saver Mode row is ticked.
    pub fn screen_saver_on(&self) -> bool {
        self.enabled() && self.state().screen_saver_on
    }

    pub fn window_on(&self) -> bool {
        self.enabled() && self.state().window_on
    }

    pub fn timing_on(&self) -> bool {
        self.enabled() && self.state().timing_on
    }

    /// The rows in the Trace tab's order (`hidhide`, `screen-saver-mode`, `window`,
    /// `timing`, `osc`, `osc/<area>`, `response-times`, then `response-times/<part>`), each with whether it is ticked.
    pub fn categories(&self) -> Vec<Category> {
        let s = self.state();
        let mut out = vec![
            Category {
                name: "hidhide".into(),
                ticked: s.hidhide_on,
            },
            Category {
                name: "screen-saver-mode".into(),
                ticked: s.screen_saver_on,
            },
            Category {
                name: "window".into(),
                ticked: s.window_on,
            },
            Category {
                name: "timing".into(),
                ticked: s.timing_on,
            },
            Category {
                name: "osc".into(),
                ticked: s.osc_areas.len() == OscArea::ALL.len(),
            },
        ];
        out.extend(OscArea::ALL.iter().map(|a| Category {
            name: format!("osc/{}", a.key()),
            ticked: s.osc_areas.contains(a),
        }));
        out.push(Category {
            name: "response-times".into(),
            ticked: s.response_parts.len() == ResponsePart::ALL.len(),
        });
        out.extend(ResponsePart::ALL.iter().map(|p| Category {
            name: format!("response-times/{}", p.key()),
            ticked: s.response_parts.contains(p),
        }));
        out
    }

    /// Switches one row by its [`categories`](Self::categories) name; false: no such row.
    pub fn set_category(&self, name: &str, on: bool) -> bool {
        match name {
            "hidhide" => self.set_hidhide(on),
            "screen-saver-mode" => self.set_screen_saver(on),
            "window" => self.set_window(on),
            "timing" => self.set_timing(on),
            "response-times" => self.set_response_all(on),
            "osc" => self.set_osc_all(on),
            other if other.starts_with("response-times/") => {
                match other
                    .strip_prefix("response-times/")
                    .and_then(ResponsePart::from_key)
                {
                    Some(part) => self.set_response(part, on),
                    None => return false,
                }
            }
            other => match other.strip_prefix("osc/").and_then(OscArea::from_key) {
                Some(area) => self.set_osc(area, on),
                None => return false,
            },
        }
        true
    }
}
