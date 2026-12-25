// SPDX-License-Identifier: GPL-3.0-only

// Included into `module_model.rs` (`include!`), so the cxx-qt bridge sees its private names.
// Owns `DriverInputModel` (DialogConfigureModule.qml): Configure Module's input list, its driver
// events and Undo.

/// Rust state behind `DriverInputModel`.
pub struct DriverInputModelRust {
    id: u64,
    input: Input,
    gate: Gate<(usize, Notice)>,
}

impl Default for DriverInputModelRust {
    fn default() -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
            input: Input::new(),
            gate: Gate::default(),
        }
    }
}

impl cxx_qt::Initialize for qobject::DriverInputModel {
    fn initialize(self: Pin<&mut Self>) {
        let id = self.id;
        qobject::register_input(&self, id);
        LIVE_INPUT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
    }
}

/// A joystick event as the program sends it (JSON).
fn joy_of(spec: &Value) -> JoyEvent {
    JoyEvent {
        synthetic: spec["synthetic"].as_bool().unwrap_or(false),
        event_type: match spec["type"].as_str().unwrap_or("") {
            "axis" => JoyType::Axis,
            "hat" => JoyType::Hat,
            "button" => JoyType::Button,
            _ => JoyType::Other,
        },
        value: match &spec["value"] {
            Value::Null => JoyValue::None,
            Value::Number(n) => JoyValue::Num(n.as_f64().unwrap_or(0.0)),
            Value::Array(a) if a.len() == 2 => {
                JoyValue::Pair(a[0].as_i64().unwrap_or(1), a[1].as_i64().unwrap_or(1))
            }
            Value::String(t) => JoyValue::Text(t.clone()),
            // Something float() and the hat check can't read: not at rest, not a number.
            _ => JoyValue::Text("?".into()),
        },
        is_pressed: spec["is_pressed"].as_bool(),
        identifier: spec["identifier"].as_i64(),
    }
}

impl qobject::DriverInputModel {
    fn rules<R>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Input, &dyn ModulesBackend) -> R,
    ) -> Option<R> {
        let be = backend()?;
        self.as_mut().rust_mut().gate.hold();
        let out = {
            let mut st = self.as_mut().rust_mut();
            f(&mut st.input, be.as_ref())
        };
        let waiting = self.as_mut().rust_mut().gate.release();
        let effects = self.as_mut().rust_mut().input.take_effects();
        // Record and replay: each notice at the point among the effects where it came,
        // where a nested handler ran.
        for step in interleave(effects, waiting) {
            match step {
                Step::Effect(effect) => self.as_mut().run(vec![effect]),
                Step::Notice(note) => self.as_mut().handle_notice(note),
            }
        }
        Some(out)
    }

    fn run(mut self: Pin<&mut Self>, effects: Vec<din::Effect>) {
        for effect in effects {
            match effect {
                din::Effect::BeginReset => self.as_mut().begin_reset_model(),
                din::Effect::EndReset => self.as_mut().end_reset_model(),
                din::Effect::Changed => self.as_mut().changed(),
                din::Effect::UserEdited => self.as_mut().user_edited(),
                din::Effect::UndoChanged => self.as_mut().undo_changed(),
                din::Effect::RowActivated(row) => self.as_mut().row_activated(row as i32),
                din::Effect::DataChanged { first, last, roles } => {
                    let a = self.index(first as i32, 0, &QModelIndex::default());
                    let b = self.index(last as i32, 0, &QModelIndex::default());
                    self.as_mut().data_changed(&a, &b, &roles_list(&roles));
                }
                din::Effect::RowInserted(at) => {
                    // The row is in already: Qt hears of it as one insert at the end.
                    self.as_mut()
                        .begin_insert_rows(&QModelIndex::default(), at as i32, at as i32);
                    self.as_mut().end_insert_rows();
                }
            }
        }
    }

    fn take_notice(mut self: Pin<&mut Self>, note: Notice) {
        let at = self.input.effect_count();
        if let Some((_, note)) = self.as_mut().rust_mut().gate.arrive((at, note)) {
            self.handle_notice(note);
        }
    }

    fn gremlin_notice(self: Pin<&mut Self>, kind: &QString, a: &QString, b: &QString, n: f64) {
        self.take_notice(Notice {
            kind: kind.to_string(),
            a: a.to_string(),
            b: b.to_string(),
            n,
        });
    }

    fn handle_notice(self: Pin<&mut Self>, note: Notice) {
        match note.kind.as_str() {
            "devices" => self.device_list_changed(),
            "joy" => {
                if let Ok(spec) = serde_json::from_str::<Value>(&note.a) {
                    self.on_joy(&spec);
                }
            }
            "key" => {
                if let Ok(spec) = serde_json::from_str::<Value>(&note.a) {
                    self.on_key(&spec);
                }
            }
            _ => {}
        }
    }

    /// Merges a device that was plugged in while the setup is open.
    fn device_list_changed(mut self: Pin<&mut Self>) {
        let action = self.as_mut().rules(|m, be| {
            let name = m.device_name.clone();
            m.device_list_changed(&|g| be.device_connected(g, &name))
        });
        if let Some(DeviceListAction::Merge { guid, device_name }) = action {
            // Plugged in while the setup is open: the live list joins the work on screen.
            self.rules(|m, be| {
                let mut claim = Claim::read(&be.open_module(&device_name, &guid));
                if dni::joins(m) {
                    dni::overlay(&mut claim, &be.waiting_names(&guid, &device_name));
                }
                if let Some(info) = be.device_info(&guid, &device_name) {
                    m.merge_live(&info, &claim);
                }
            });
        }
    }

    /// A joystick event: marks the pressed input on this setup's device.
    fn on_joy(mut self: Pin<&mut Self>, spec: &Value) {
        if self.input.rows.is_empty() {
            return;
        }
        let event = joy_of(spec);
        if event.synthetic {
            return;
        }
        let Some(be) = backend() else { return };
        let event_guid = spec["device_guid"].as_str().unwrap_or("").to_string();
        let (guid, name) = (self.input.guid.clone(), self.input.device_name.clone());
        let Some(now) = be.same_device(&event_guid, &guid, &name) else {
            return;
        };
        self.as_mut().rust_mut().input.guid = now;
        if let Some((kind, hid)) = din::joy_press(&event) {
            self.rules(|m, _| m.mark_pressed(kind, hid));
        }
    }

    /// A keyboard event: marks the pressed key on a keyboard setup.
    fn on_key(self: Pin<&mut Self>, spec: &Value) {
        if !self.input.is_keyboard() {
            return;
        }
        if spec["synthetic"].as_bool().unwrap_or(false) {
            return;
        }
        if spec["is_pressed"].as_bool() == Some(false) {
            return;
        }
        let Some(be) = backend() else { return };
        if be.typing_in_a_text_box() {
            return;
        }
        let ident = match spec["identifier"].as_array() {
            Some(pair) if pair.len() >= 2 => {
                match (
                    pair[0].as_i64(),
                    pair[1].as_bool().or(pair[1].as_i64().map(|v| v != 0)),
                ) {
                    (Some(scan), Some(ext)) => Some((scan, ext)),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some((scan, ext)) = ident else { return };
        let label = be
            .key_from_code(scan, ext)
            .map_or_else(|| format!("Key {scan}"), |k| k.name);
        self.rules(|m, _| m.key_pressed(scan, ext, &label));
    }

    /// `loadDevice`.
    fn load(self: Pin<&mut Self>, guid: &str, device_name: &str) {
        self.rules(|m, be| {
            m.begin_load(guid, device_name);
            let doc = if device_name.is_empty() {
                None
            } else {
                Some(be.open_module(device_name, guid))
            };
            let mut claim = doc.as_ref().map(Claim::read).unwrap_or_default();
            // LG19: a name waiting with the one owner shows over the file's.
            if doc.is_some() && dni::joins(m) {
                dni::overlay(&mut claim, &be.waiting_names(guid, device_name));
            }
            if doc.is_none() {
                plog(
                    be,
                    "open module",
                    &[
                        ("name", str_repr(device_name)),
                        ("guid", str_repr(guid)),
                        ("buttons", "[]".into()),
                        ("axes", "[]".into()),
                        ("hats", "[]".into()),
                        ("friendly", "[]".into()),
                    ],
                );
            }
            let info = if guid.is_empty() {
                None
            } else {
                be.device_info(guid, device_name)
            };
            if m.is_keyboard() {
                let listed = be.keyboard_listed();
                let saved: Vec<i64> = claim.keys.iter().map(|k| i64::from(*k)).collect();
                let order = be.set_order(&saved);
                let rows =
                    din::keyboard_rows(&claim, &listed, &order, &|s, e| be.key_from_code(s, e));
                m.set_rows(rows);
                return;
            }
            if m.is_osc() {
                let rows = din::osc_rows(&be.osc_items(), &claim);
                m.set_rows(rows);
                return;
            }
            m.load_device(info.as_ref(), &claim, &|g, n| be.device_connected(g, n));
        });
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.input.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        let Some(r) = self.input.rows.get(row) else {
            return QVariant::default();
        };
        let Some(name) = usize::try_from(role - USER_ROLE - 1)
            .ok()
            .and_then(|i| din::ROLES.get(i))
        else {
            return QVariant::default();
        };
        variant_of(&r.value(name))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        role_hash(&din::ROLES)
    }

    fn get_can_undo(&self) -> bool {
        self.input.can_undo()
    }

    fn get_can_redo(&self) -> bool {
        self.input.can_redo()
    }

    fn get_not_connected(&self) -> bool {
        self.input.shows_not_connected()
    }

    fn get_list_complete(&self) -> bool {
        self.input.list_complete
    }

    fn get_is_osc(&self) -> bool {
        self.input.is_osc()
    }

    fn load_device(self: Pin<&mut Self>, guid: &QString, device_name: &QString) {
        self.load(&guid.to_string(), &device_name.to_string());
    }

    fn undo(self: Pin<&mut Self>) {
        self.rules(|m, be| {
            m.undo();
            dni::hand_over(m, &dni::BackendNames(be));
        });
    }

    fn redo(self: Pin<&mut Self>) {
        self.rules(|m, be| {
            m.redo();
            dni::hand_over(m, &dni::BackendNames(be));
        });
    }

    fn set_claimed(self: Pin<&mut Self>, index: i32, claimed: bool) {
        self.rules(|m, _| m.set_claimed(i64::from(index), claimed));
    }

    fn set_all_claimed(self: Pin<&mut Self>, claimed: bool) {
        self.rules(|m, _| m.set_all_claimed(claimed));
    }

    fn set_friendly(self: Pin<&mut Self>, index: i32, name: &QString) {
        let name = name.to_string();
        self.rules(|m, be| {
            m.set_friendly(i64::from(index), &name);
            dni::hand_over(m, &dni::BackendNames(be));
        });
    }

    fn mark_pressed(self: Pin<&mut Self>, kind: &QString, hw_id: i32) {
        let kind = kind.to_string();
        self.rules(|m, _| m.mark_pressed(&kind, i64::from(hw_id)));
    }

    fn save_blocked_reason(&self) -> QString {
        qs(self.input.save_blocked_reason())
    }

    fn last_saved_path(&self) -> QString {
        qs(&self.input.last_saved_path)
    }

    fn save_claim_image(
        self: Pin<&mut Self>,
        device_name: &QString,
        direction: &QString,
        image: &QString,
    ) -> bool {
        self.save_claim(device_name, direction, image, false)
    }

    fn save_claim_plain(self: Pin<&mut Self>, device_name: &QString, direction: &QString) -> bool {
        self.save_claim(device_name, direction, &QString::default(), false)
    }

    /// `saveClaim`.
    fn save_claim(
        mut self: Pin<&mut Self>,
        device_name: &QString,
        direction: &QString,
        image: &QString,
        remove_image: bool,
    ) -> bool {
        let Some(be) = backend() else { return false };
        let be = be.as_ref();
        let (device_name, direction) = (device_name.to_string(), direction.to_string());
        if !self.input.save_blocked_reason().is_empty() {
            plog(
                be,
                "save claim refused",
                &[
                    ("name", str_repr(&device_name)),
                    ("reason", str_repr(self.input.save_blocked_reason())),
                ],
            );
            return false;
        }
        let name = if device_name.is_empty() {
            self.input.device_name.clone()
        } else {
            device_name.clone()
        };
        let guid = self.input.guid.clone();
        let path = match be.claim_path(&name, &guid) {
            Ok(path) => path,
            Err(error) => {
                plog(
                    be,
                    "save claim failed",
                    &[("name", str_repr(&name)), ("error", error)],
                );
                return false;
            }
        };
        let photo = gremlin_core::pytext::strip(&image.to_string()).to_string();
        let mut input = self.input.save_input();
        // LG19: the names the one owner holds for this device are written with this Save.
        let joined = dni::joins(&self.input);
        if joined {
            input = dni::with_waiting(input, &be.waiting_names(&guid, &self.input.device_name));
        }
        let edited: Vec<Value> = input.edited.iter().map(|(k, _)| json!(k)).collect();
        plog(
            be,
            "save claim",
            &[
                ("name", str_repr(&name)),
                ("guid", str_repr(&guid)),
                ("direction", str_repr(&direction)),
                ("path", str_repr(&path)),
                ("buttons", ints_repr(&input.buttons)),
                ("axes", ints_repr(&input.axes)),
                ("hats", ints_repr(&input.hats)),
                ("names_edited", value_repr(&Value::Array(edited))),
            ],
        );
        let args = json!({
            "name": name,
            "guid": guid,
            "direction": direction,
            "path": path,
            "photo": photo,
            "remove_image": remove_image,
            "keyboard": self.input.is_keyboard(),
            "input": save_input_json(&input),
        });
        let Some((written, size)) = be.write_claim(&args) else {
            return false;
        };
        if let Some(field) = din::claim_mismatch(&written, &input) {
            let wrote = match field {
                "buttons" => &input.buttons,
                "axes" => &input.axes,
                _ => &input.hats,
            };
            let read = written
                .get("claim")
                .filter(|c| c.is_object())
                .and_then(|c| c.get(field))
                .cloned()
                .unwrap_or(Value::Null);
            plog(
                be,
                "save claim mismatch",
                &[
                    ("path", str_repr(&path)),
                    ("field", str_repr(field)),
                    ("wrote", ints_repr(wrote)),
                    ("read", value_repr(&read)),
                ],
            );
            return false;
        }
        if joined {
            be.names_written(&guid, &self.input.device_name);
        }
        be.config_changed();
        plog(
            be,
            "save claim ok",
            &[("path", str_repr(&path)), ("bytes", size.to_string())],
        );
        self.as_mut().rust_mut().input.last_saved_path = path;
        true
    }
}
