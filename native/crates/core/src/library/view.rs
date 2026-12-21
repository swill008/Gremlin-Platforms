// SPDX-License-Identifier: GPL-3.0-only

//! The rows of the Library: devices joined with the sticks (S6).

use super::*;

impl Library {
    // ---- the rows ----

    /// `devices()`: every device (S6, S9).
    pub fn devices(&self) -> Vec<DeviceRow> {
        let _guard = lock(&self.lock);
        self.view(&self.read())
    }

    /// `device(key)`.
    pub fn device(&self, key: &str) -> Option<DeviceRow> {
        self.devices().into_iter().find(|r| r.key == key)
    }

    /// `find_device`: by id, else by name.
    pub fn find_device(&self, name: &str, guid: &str) -> Option<DeviceRow> {
        let rows = self.devices();
        let want = stored_guid_key(guid);
        if !want.is_empty() {
            if let Some(r) = rows.iter().find(|r| stored_guid_key(&r.guid) == want) {
                return Some(r.clone());
            }
        }
        let named = collapsed(name);
        rows.into_iter().find(|r| {
            if !want.is_empty() && !r.guid.is_empty() && stored_guid_key(&r.guid) != want {
                return false;
            }
            !named.is_empty() && collapsed(&r.name) == named
        })
    }

    /// `_view`: the list's records joined with the sticks set up here and the
    /// ones plugged in now.
    pub(super) fn view(&self, doc: &Map<String, Value>) -> Vec<DeviceRow> {
        struct Build {
            row: DeviceRow,
            rec: Option<usize>,
        }
        let mut records: Vec<&Value> = Vec::new();
        for (index, rec) in devices_of(doc).iter().enumerate() {
            if readable_record(rec) {
                records.push(rec);
            } else {
                log::warn!(
                    "Device Library: device row {} of {LIST_NAME} can't be read and is left out.",
                    index + 1
                );
            }
        }
        let owned: Vec<Value> = records.iter().map(|r| (*r).clone()).collect();
        let mut rows: Vec<Build> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();

        let row_for = |rows: &mut Vec<Build>,
                       by_key: &mut HashMap<String, usize>,
                       rec: Option<usize>,
                       name: &str,
                       guid: &str|
         -> usize {
            let rec_val = rec.map(|i| &owned[i]);
            let key = rec_val
                .map(|r| st(r, "key"))
                .unwrap_or_else(|| library_device_key(name, guid));
            let at = if let Some(&i) = by_key.get(&key) {
                i
            } else {
                let row = DeviceRow {
                    key: key.clone(),
                    name: st_or(rec_val, "name", name),
                    description: st_or(rec_val, "description", ""),
                    state: String::new(),
                    guid: st_or(rec_val, "guid", guid),
                    module: String::new(),
                    built_in: false,
                    own_name: {
                        let own = st_or(rec_val, "ownName", "");
                        if own.is_empty() {
                            st_or(rec_val, "name", name)
                        } else {
                            own
                        }
                    },
                    renamed: false,
                    seen: st_or(rec_val, "seen", ""),
                    setups: Vec::new(),
                    active: None,
                };
                rows.push(Build { row, rec });
                by_key.insert(key, rows.len() - 1);
                rows.len() - 1
            };
            if !guid.is_empty() && rows[at].row.guid.is_empty() {
                rows[at].row.guid = guid.to_owned();
            }
            at
        };

        for m in self.env.set_up() {
            let i = row_for(
                &mut rows,
                &mut by_key,
                match_record(&owned, &m.name, &m.guid),
                &m.name,
                &stored_guid_key(&m.guid),
            );
            let row = &mut rows[i].row;
            row.module = m.slug.clone();
            row.own_name = m.name.clone();
            row.name = self.env.alias(&row.guid, &m.name);
            row.built_in = row.built_in || m.built_in;
            row.state = if row.built_in {
                "builtin".to_owned()
            } else if row.state.is_empty() {
                "not_connected".to_owned()
            } else {
                row.state.clone()
            };
        }
        for (name, guid) in self.env.connected() {
            let want = stored_guid_key(&guid);
            let found = rows
                .iter()
                .position(|b| stored_guid_key(&b.row.guid) == want);
            let i = found.unwrap_or_else(|| {
                row_for(
                    &mut rows,
                    &mut by_key,
                    match_record(&owned, "", &guid),
                    &name,
                    &want,
                )
            });
            let row = &mut rows[i].row;
            if row.module.is_empty() {
                row.own_name = name.clone();
                row.name = self.env.alias(&guid, &name);
            }
            row.state = "connected".to_owned();
            row.seen = "now".to_owned();
        }
        for (ri, rec) in owned.iter().enumerate() {
            let i = row_for(
                &mut rows,
                &mut by_key,
                Some(ri),
                &st(rec, "name"),
                &st(rec, "guid"),
            );
            let row = &mut rows[i].row;
            if self.env.is_built_in_guid(&row.guid) {
                row.built_in = true;
                row.state = "builtin".to_owned();
            }
            if row.state.is_empty() {
                row.state = if st(rec, "kind") == "deleted" {
                    "deleted".to_owned()
                } else {
                    "not_connected".to_owned()
                };
            }
        }
        // _add_empty_built_ins: always listed, display only.
        let listed: HashSet<String> = rows
            .iter()
            .filter(|b| b.row.built_in)
            .map(|b| self.env.device_kind(&b.row.guid, &b.row.own_name))
            .collect();
        for input in self.env.internal_inputs() {
            if listed.contains(&input.kind) {
                continue;
            }
            let text = format!("{{{}}}", input.guid.to_uppercase());
            let i = row_for(&mut rows, &mut by_key, None, &input.name, &text);
            let row = &mut rows[i].row;
            row.name = self.env.alias(&text, &input.name);
            row.built_in = true;
            row.state = "builtin".to_owned();
        }
        let seen_map = doc.get("seen").and_then(Value::as_object);
        let mut out = Vec::new();
        for b in rows {
            let mut row = b.row;
            let alias = self.env.alias(&row.guid, "");
            row.renamed = !row.guid.is_empty() && !alias.is_empty() && alias != row.own_name;
            let noted = if row.guid.is_empty() {
                String::new()
            } else {
                seen_map
                    .and_then(|m| m.get(&stored_guid_key(&row.guid)))
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .unwrap_or_default()
            };
            if row.seen != "now" && noted > row.seen {
                row.seen = noted;
            }
            let held: Vec<Value> = match b.rec.map(|i| &owned[i]) {
                Some(rec) => match rec.get("setups") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(a)) => a.clone(),
                    Some(_) => {
                        log::warn!(
                            "Device Library: the configurations of {} can't be read and are left out.",
                            row.name
                        );
                        Vec::new()
                    }
                },
                None => Vec::new(),
            };
            let mut ok_setups: Vec<Value> = Vec::new();
            for setup in held {
                if readable_setup(&setup) {
                    ok_setups.push(setup);
                } else {
                    let label = setup.get("key").and_then(Value::as_str).unwrap_or("");
                    log::warn!(
                        "Device Library: configuration {} of {} can't be read and is left out.",
                        if label.is_empty() { "(no key)" } else { label },
                        row.name
                    );
                }
            }
            row.setups = newest_first(&ok_setups)
                .into_iter()
                .map(|s| setup_out(&self.fs, &row.key, s))
                .collect();
            let active = b.rec.and_then(|i| active_of(&owned[i]));
            row.active = active.filter(|a| row.setups.iter().any(|s| s.key == a.setup));
            out.push(row);
        }
        out.sort_by_key(|a| (a.built_in, collapsed(&a.name)));
        out
    }
}
