// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the steps of the macro (new, recorded, write, list, insert, remove, move, read).

use super::*;

impl MacroTag {
    /// A step the spec makes (Python `_new_step`): the element and the edits its
    /// assignments noted.
    pub(super) fn new_step(
        &self,
        handle: Handle,
        spec: &NewStep,
    ) -> Result<(Element, usize), EditorError> {
        let world = &*self.world;
        match spec {
            NewStep::Create { tag, fields } => {
                let (mut f, made_edits) = created(tag, world)?;
                let changed: StepFields = fields
                    .iter()
                    .filter(|(k, v)| f.get(*k).is_none_or(|now| !py_eq(now, v)))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let (noted, error) = set_fields(&mut f, &changed, world);
                if let Some(e) = error {
                    return Err(e);
                }
                Ok((step_element(tag, &f), noted + made_edits))
            }
            NewStep::Pause { duration } => {
                let mut f = StepFields::new();
                f.insert("duration".into(), num(*duration));
                Ok((step_element("pause", &f), 0))
            }
            NewStep::Recorded { token } => {
                let token = *token;
                let entry = self
                    .with_state(handle, |s| s.events.remove(&token))
                    .ok_or_else(|| EditorError::NotFound(token.to_string()))?;
                Ok((self.recorded_step(entry)?, 0))
            }
        }
    }

    /// The step the recorder made of a queued event (Python `_recorded_step`).
    pub(super) fn recorded_step(&self, entry: Entry) -> Result<Element, EditorError> {
        let mut f = StepFields::new();
        let mut put = |k: &str, v: Value| {
            f.insert(k.to_owned(), v);
        };
        let tag = match entry {
            Entry::Osc(uid, kind, value) => {
                put("uid", json!(uid));
                if kind == "axis" {
                    put("input_type", json!("axis"));
                    put("value", num(value.as_f64().unwrap_or(0.0)));
                } else {
                    put("input_type", json!("button"));
                    put("value", json!(truthy(&value)));
                }
                "osc"
            }
            Entry::Event(event) => {
                let kind = event
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let pressed = event
                    .get("pressed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let guid = event
                    .get("guid")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let id = event.get("id").and_then(Value::as_i64).unwrap_or(0);
                match kind {
                    "key" => {
                        let scan = event.get("scan").and_then(Value::as_i64).unwrap_or(0);
                        let ext = event.get("ext").and_then(Value::as_bool).unwrap_or(false);
                        let scan = u32::try_from(scan)
                            .map_err(|_| EditorError::Keyboard("Invalid scan code".into()))?;
                        let name = self.world.key(scan, ext).map_err(EditorError::Keyboard)?;
                        put("key", json!([name, scan, ext]));
                        put("is_pressed", json!(pressed));
                        "key"
                    }
                    "mouse" => {
                        put(
                            "button",
                            event.get("button").cloned().unwrap_or(Value::Null),
                        );
                        put("is_pressed", json!(pressed));
                        "mouse-button"
                    }
                    other => {
                        put("device_guid", json!(py_uuid(guid).unwrap_or_default()));
                        put("input_type", json!(other));
                        put("input_id", json!(id));
                        put("axis_mode", json!("absolute"));
                        let value = match other {
                            "button" => json!(pressed),
                            _ => event.get("value").cloned().unwrap_or(Value::Null),
                        };
                        let value = if other == "hat" {
                            json!({ "hat": value })
                        } else {
                            value
                        };
                        put("value", value);
                        "joystick"
                    }
                }
            }
        };
        Ok(step_element(tag, &f))
    }

    /// `macro_write`: the macro's settings the editor changed (Python attribute names, in
    /// the order sent), the new steps it made (kept until `insert` puts them in the list),
    /// and the rule's edit count (`_pad`: at least `expected` edits are noted).
    pub fn write(
        &self,
        cx: &CallCx<'_>,
        fields: &StepFields,
        new: &[NewStep],
        expected: usize,
    ) -> Result<(), EditorError> {
        let handle = cx.record.handle;
        // The settings, in the order the editor sent them.
        let current =
            cx.with_action(|m, id| read_macro(m.action(id).ok_or_else(|| key_error(id))?))?;
        let mut noted = 0;
        let mut updates: Vec<(&'static str, &'static str, String)> = Vec::new();
        let mut failure: Option<EditorError> = None;
        for (name, value) in fields {
            let step = match name.as_str() {
                "repeat_mode" => {
                    let text = value.as_str().unwrap_or_default();
                    match ["Single", "Count", "Toggle", "Hold"]
                        .iter()
                        .find(|m| **m == text)
                    {
                        Some(mode) => {
                            if current.repeat_mode != *mode {
                                noted += 1;
                            }
                            ("repeat-mode", "string", (*mode).to_owned())
                        }
                        None => {
                            failure = Some(key_error(text));
                            break;
                        }
                    }
                }
                "count" => {
                    if value.as_i64() != Some(current.count) {
                        noted += 1;
                    }
                    ("repeat-count", "int", int_text(value))
                }
                "delay" => {
                    if value.as_f64() != Some(current.delay) {
                        noted += 1;
                    }
                    ("repeat-delay", "float", float_text(value))
                }
                "is_exclusive" => {
                    if truthy(value) != current.exclusive {
                        noted += 1;
                    }
                    ("is-exclusive", "bool", bool_text(value).to_owned())
                }
                "is_preemptive" => {
                    if truthy(value) != current.preemptive {
                        noted += 1;
                    }
                    ("is-preemptive", "bool", bool_text(value).to_owned())
                }
                other => {
                    failure = Some(EditorError::NoSuchPart(format!(
                        "no macro setting '{other}'"
                    )));
                    break;
                }
            };
            updates.push(step);
        }
        let mut made = Vec::new();
        if failure.is_none() {
            for spec in new {
                match self.new_step(handle, spec) {
                    Ok((element, edits)) => {
                        noted += edits;
                        made.push(element);
                    }
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                }
            }
        }
        let total = if failure.is_some() {
            noted
        } else {
            noted.max(expected)
        };
        let changed = !updates.is_empty();
        cx.with_action(|m, id| {
            let change: Option<Change<'_>> = changed.then(|| {
                Box::new(move |a: &mut Element| {
                    for (name, kind, text) in &updates {
                        set_property(a, name, kind, text);
                    }
                }) as Change<'_>
            });
            commit(m, id, total, change);
            Ok(())
        })?;
        self.with_state(handle, |s| {
            let pending = s.pending.get_or_insert_with(VecDeque::new);
            pending.extend(made);
        });
        match failure {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// `macro_steps`: a new key for every step in the list, with its kind's tag (the list
    /// model's step models).
    pub fn steps(&self, cx: &CallCx<'_>) -> Result<Vec<(u64, String)>, EditorError> {
        let handle = cx.record.handle;
        let tags: Vec<String> = cx.with_action(|m, id| {
            let a = m.action(id).ok_or_else(|| key_error(id))?;
            Ok(step_positions(a)
                .iter()
                .map(|p| match &a.children[*p] {
                    Node::Element(e) => step_fields(e, &*self.world).0,
                    Node::Text(_) => String::new(),
                })
                .collect())
        })?;
        let made = self.with_state(handle, |s| {
            s.slots.resize_with(tags.len(), Vec::new);
            s.slots.truncate(tags.len());
            let mut out = Vec::new();
            for (place, tag) in tags.iter().enumerate() {
                let key = self.next_key();
                s.slots[place].push(key);
                out.push((key, tag.clone()));
            }
            out
        });
        Ok(made)
    }

    /// `macro_insert`: the next new step `write` made goes into the list at `row` (Python
    /// `list.insert`); its key and tag.
    pub fn insert(&self, cx: &CallCx<'_>, row: i64) -> Result<(u64, String), EditorError> {
        let handle = cx.record.handle;
        let step = self.with_state(handle, |s| match s.pending.as_mut() {
            None => Err(key_error("pending")),
            Some(p) => p
                .pop_front()
                .ok_or_else(|| EditorError::OutOfRange("pop from empty list".into())),
        })?;
        let tag = step.attribute("type").unwrap_or_default().to_owned();
        let key = self.next_key();
        let at = cx.with_action(|m, id| {
            let mut place = 0;
            m.edit_action_unnoted(id, |a| {
                let positions = step_positions(a);
                place = insert_place(row, positions.len());
                let at = positions.get(place).copied().unwrap_or(a.children.len());
                a.children.insert(at, Node::Element(step));
            })
            .ok_or_else(|| key_error(id))?;
            Ok(place)
        })?;
        self.with_state(handle, |s| {
            let at = at.min(s.slots.len());
            s.slots.insert(at, vec![key]);
        });
        Ok((key, tag))
    }

    /// `macro_remove`: the step at `row` leaves the list (its step models still read and
    /// write it).
    pub fn remove(&self, cx: &CallCx<'_>, row: i64) -> Result<(), EditorError> {
        let handle = cx.record.handle;
        let removed = cx.with_action(|m, id| {
            let len = step_positions(m.action(id).ok_or_else(|| key_error(id))?).len();
            let place = index_of(row, len).ok_or_else(|| {
                EditorError::OutOfRange("list assignment index out of range".into())
            })?;
            let mut taken = None;
            m.edit_action_unnoted(id, |a| {
                let at = step_positions(a)[place];
                if let Node::Element(e) = a.children.remove(at) {
                    taken = Some(e);
                }
            });
            Ok((place, taken))
        })?;
        let (place, taken) = removed;
        self.with_state(handle, |s| {
            if place < s.slots.len() {
                let keys = s.slots.remove(place);
                if let Some(e) = taken {
                    for key in keys {
                        s.gone.insert(key, e.clone());
                    }
                }
            }
        });
        Ok(())
    }

    /// `macro_move`: the step at `source` moves to before `destination` (Qt's move rows).
    pub fn move_step(
        &self,
        cx: &CallCx<'_>,
        source: i64,
        destination: i64,
    ) -> Result<(), EditorError> {
        let handle = cx.record.handle;
        let (from, to) = cx.with_action(|m, id| {
            let len = step_positions(m.action(id).ok_or_else(|| key_error(id))?).len();
            let from = index_of(source, len)
                .ok_or_else(|| EditorError::OutOfRange("pop index out of range".into()))?;
            let target = if destination > source {
                destination - 1
            } else {
                destination
            };
            let to = insert_place(target, len - 1);
            m.edit_action_unnoted(id, |a| {
                let at = step_positions(a)[from];
                let step = a.children.remove(at);
                let positions = step_positions(a);
                let at = positions.get(to).copied().unwrap_or(a.children.len());
                a.children.insert(at, step);
            });
            Ok((from, to))
        })?;
        self.with_state(handle, |s| {
            if from < s.slots.len() {
                let slot = s.slots.remove(from);
                let to = to.min(s.slots.len());
                s.slots.insert(to, slot);
            }
        });
        Ok(())
    }

    /// Where a step key is now.
    pub(super) fn place_of(&self, handle: Handle, key: u64) -> Result<Place, EditorError> {
        self.with_state(handle, |s| {
            if let Some(place) = s.slots.iter().position(|keys| keys.contains(&key)) {
                Ok(Place::At(place))
            } else if s.gone.contains_key(&key) {
                Ok(Place::Gone)
            } else {
                Err(EditorError::NotFound(key.to_string()))
            }
        })
    }

    /// `step_read`: the step `key` names, as its tag and fields (a step kept as saved:
    /// "unreadable" and its problem).
    pub fn step_read(
        &self,
        cx: &CallCx<'_>,
        key: u64,
    ) -> Result<(String, StepFields), EditorError> {
        let handle = cx.record.handle;
        let world = &*self.world;
        let element = match self.place_of(handle, key)? {
            Place::At(place) => cx.with_action(|m, id| {
                let a = m.action(id).ok_or_else(|| key_error(id))?;
                step_at(a, place)
                    .cloned()
                    .ok_or_else(|| EditorError::NotFound(key.to_string()))
            })?,
            Place::Gone => self.with_state(handle, |s| s.gone[&key].clone()),
        };
        Ok(step_fields(&element, world))
    }

    /// `step_write`: the fields the editor changed on the step `key`, in order, and the
    /// rule's edit count (at least `expected` edits are noted).
    pub fn step_write(
        &self,
        cx: &CallCx<'_>,
        key: u64,
        new: &StepFields,
        expected: usize,
    ) -> Result<(), EditorError> {
        let handle = cx.record.handle;
        let world = &*self.world;
        let place = self.place_of(handle, key)?;
        let element = match &place {
            Place::At(p) => cx.with_action(|m, id| {
                let a = m.action(id).ok_or_else(|| key_error(id))?;
                step_at(a, *p)
                    .cloned()
                    .ok_or_else(|| EditorError::NotFound(key.to_string()))
            })?,
            Place::Gone => self.with_state(handle, |s| s.gone[&key].clone()),
        };
        let (tag, mut f) = step_fields(&element, world);
        let (noted, failure) = set_fields(&mut f, new, world);
        // A step kept as saved is held whole: only its tag's fields can be set.
        let written = (tag != "unreadable").then(|| step_element(&tag, &f));
        let total = if failure.is_some() {
            noted
        } else {
            noted.max(expected)
        };
        match (&place, written) {
            (Place::At(p), Some(written)) if noted > 0 => {
                let p = *p;
                cx.with_action(|m, id| {
                    commit(
                        m,
                        id,
                        total,
                        Some(Box::new(move |a: &mut Element| {
                            let at = step_positions(a)[p];
                            a.children[at] = Node::Element(written);
                        })),
                    );
                    Ok(())
                })?;
            }
            (Place::Gone, Some(written)) => {
                self.with_state(handle, |s| {
                    if let Some(e) = s.gone.get_mut(&key) {
                        *e = written;
                    }
                });
                cx.with_action(|m, id| {
                    commit(m, id, total, None);
                    Ok(())
                })?;
            }
            _ => {
                cx.with_action(|m, id| {
                    commit(m, id, total, None);
                    Ok(())
                })?;
            }
        }
        match failure {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}
