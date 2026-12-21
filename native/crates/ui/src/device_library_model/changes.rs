// SPDX-License-Identifier: GPL-3.0-only

//! Changes, one at a time: save, copy, swap, output, Undo and Redo, export, import, file
//! views and delete.

use super::convert::{json_list, paths};
use super::*;

impl qobject::DeviceLibraryModel {
    /// S75: a device's settings saved as a configuration, or an autosaved one kept under the
    /// name and description typed.
    pub(super) fn save_configuration(
        self: Pin<&mut Self>,
        key: &QString,
        profile_path: &QString,
        name: &QString,
        description: &QString,
    ) -> i32 {
        let (key, profile) = (key.to_string(), profile_path.to_string());
        let (name, description) = (name.to_string(), description.to_string());
        let profile = if profile.is_empty() {
            Value::Null
        } else {
            json!(win::to_local_path(&profile).0)
        };
        self.start(
            "save",
            move |st, _| {
                let autosaved = st
                    .lib
                    .setup(&key)
                    .is_some_and(|(_, setup)| win::is_autosave(&setup));
                if autosaved {
                    return call("keep", vec![json!(key), json!(name), json!(description)]);
                }
                let (stick, guid) = st.lib.target(&key);
                call(
                    "save_configuration",
                    vec![
                        json!(stick),
                        json!(guid),
                        profile,
                        json!(name),
                        json!(description),
                    ],
                )
            },
            Vec::new(),
            |_| String::new(),
        )
    }

    pub(super) fn copy(
        self: Pin<&mut Self>,
        source_key: &QString,
        target_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
        modes: &QList<QVariant>,
        choices: &VariantMap,
    ) -> i32 {
        let (source, target) = (source_key.to_string(), target_key.to_string());
        let (parts, modes, chosen) = (json_list(parts), json_list(modes), paths(profiles));
        let choices = json_map(choices);
        let (s2, t2) = (source.clone(), target.clone());
        self.start(
            "copy",
            move |st, _| {
                let (name, guid) = st.lib.target(&target);
                call(
                    "copy",
                    vec![
                        json!(source),
                        json!(name),
                        json!(guid),
                        parts,
                        chosen,
                        modes,
                        choices,
                    ],
                )
            },
            Vec::new(),
            move |st| format!("Copied {} to {}", st.lib.shown(&s2), st.lib.shown(&t2)),
        )
    }

    pub(super) fn plan_copy(
        self: Pin<&mut Self>,
        source_key: &QString,
        target_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
        modes: &QList<QVariant>,
        choices: &VariantMap,
    ) -> i32 {
        let (source, target) = (source_key.to_string(), target_key.to_string());
        let (parts, modes, chosen) = (json_list(parts), json_list(modes), paths(profiles));
        let choices = json_map(choices);
        self.step(0, |st, _| {
            let (name, guid) = st.lib.target(&target);
            ticket(st.plan(
                "planCopy",
                "plan_copy",
                vec![
                    json!(source),
                    json!(name),
                    json!(guid),
                    parts,
                    chosen,
                    modes,
                    choices,
                ],
            ))
        })
    }

    pub(super) fn swap(
        self: Pin<&mut Self>,
        first_key: &QString,
        second_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let (first, second) = (first_key.to_string(), second_key.to_string());
        let (parts, chosen) = (json_list(parts), paths(profiles));
        let (f2, s2) = (first.clone(), second.clone());
        self.start(
            "swap",
            move |st, _| {
                let (a, b) = (st.lib.target(&first), st.lib.target(&second));
                call(
                    "swap",
                    vec![json!([a.0, a.1]), json!([b.0, b.1]), parts, chosen],
                )
            },
            Vec::new(),
            move |st| format!("Swapped {} with {}", st.lib.shown(&f2), st.lib.shown(&s2)),
        )
    }

    pub(super) fn plan_swap(
        self: Pin<&mut Self>,
        first_key: &QString,
        second_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let (first, second) = (first_key.to_string(), second_key.to_string());
        let (parts, chosen) = (json_list(parts), paths(profiles));
        self.step(0, |st, _| {
            let (a, b) = (st.lib.target(&first), st.lib.target(&second));
            ticket(st.plan(
                "planSwap",
                "plan_swap",
                vec![json!([a.0, a.1]), json!([b.0, b.1]), parts, chosen],
            ))
        })
    }

    pub(super) fn plan_output(
        self: Pin<&mut Self>,
        key: &QString,
        moves: &VariantMap,
        swap_other: bool,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let key = key.to_string();
        let Some(clean) = moves_json("planOutput", moves) else {
            return 0;
        };
        let chosen = paths(profiles);
        self.step(0, |st, _| {
            let (name, guid) = st.lib.target(&key);
            ticket(st.plan(
                "planOutput",
                "plan_output",
                vec![json!(name), json!(guid), clean, json!(swap_other), chosen],
            ))
        })
    }

    pub(super) fn change_output(
        self: Pin<&mut Self>,
        key: &QString,
        moves: &VariantMap,
        swap_other: bool,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let key = key.to_string();
        let Some(clean) = moves_json("changeOutput", moves) else {
            return 0;
        };
        let chosen = paths(profiles);
        let k2 = key.clone();
        self.start(
            "output",
            move |st, _| {
                let (name, guid) = st.lib.target(&key);
                call(
                    "change_output",
                    vec![json!(name), json!(guid), clean, json!(swap_other), chosen],
                )
            },
            Vec::new(),
            move |st| format!("Changed the vJoy output of {}", st.lib.shown(&k2)),
        )
    }

    pub(super) fn undo(self: Pin<&mut Self>) -> i32 {
        self.step(0, |st, be| started("undo", st.undo(be, false)))
    }

    /// Undo after a yes to its question (10 S41, question 8 a).
    pub(super) fn undo_anyway(self: Pin<&mut Self>) -> i32 {
        self.step(0, |st, be| started("undo", st.undo_anyway(be)))
    }

    pub(super) fn redo(self: Pin<&mut Self>) -> i32 {
        self.step(0, |st, be| started("redo", st.undo(be, true)))
    }

    pub(super) fn export_setup(self: Pin<&mut Self>, key: &QString, url: &QString) -> i32 {
        let key = key.to_string();
        let Some(dest) = export_dest("exportSetup", url) else {
            return 0;
        };
        // Main thread: the owner reads the settings and the modules folder (item 7).
        self.start(
            "export",
            move |_, _| call("export_setup", vec![json!(key), json!(dest)]),
            Vec::new(),
            |_| String::new(),
        )
    }

    /// The local path of a ".gmap" device file (nothing else is read); `None` after telling
    /// QML (op `op`) when it is another kind of file.
    fn gmap_path(self: Pin<&mut Self>, op: &'static str, url: &QString) -> Option<String> {
        let (path, name) = win::to_local_path(&url.to_string());
        if win_suffix(&name) == win::SETUP_SUFFIX {
            return Some(path);
        }
        let error = format!("{name} isn't a device file (.gmap).");
        self.step((), |st, _| {
            st.out_result(op, json!({"ok": false, "error": error}))
        });
        None
    }

    /// S35, S39, S76: a ".gmap" device file becomes a configuration of one of the user's
    /// sticks (`stick_key`), or of a separate device (no key); the texts are the ones typed.
    pub(super) fn import_configuration(
        mut self: Pin<&mut Self>,
        url: &QString,
        stick_key: &QString,
        name: &QString,
        made_by: &QString,
        description: &QString,
    ) -> i32 {
        let (stick_key, name) = (stick_key.to_string(), name.to_string());
        let (made_by, description) = (made_by.to_string(), description.to_string());
        let Some(path) = self.as_mut().gmap_path("import", url) else {
            return 0;
        };
        if self
            .as_mut()
            .step(false, |st, _| st.refuse_missing_stick(&stick_key))
        {
            return 0;
        }
        self.start(
            "import",
            move |st, _| {
                let (stick, guid) = st.lib.target(&stick_key);
                call(
                    "import_configuration",
                    vec![
                        json!(path),
                        json!(stick),
                        json!(guid),
                        json!(name),
                        json!(made_by),
                        json!(description),
                    ],
                )
            },
            Vec::new(),
            |_| String::new(),
        )
    }

    pub(super) fn look_at_file(mut self: Pin<&mut Self>, url: &QString) -> i32 {
        let Some(path) = self.as_mut().gmap_path("lookAtFile", url) else {
            return 0;
        };
        self.step(0, |st, _| {
            ticket(st.read("lookAtFile", "look_at_file", vec![json!(path)]))
        })
    }

    pub(super) fn contents(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        self.step(0, |st, _| {
            ticket(st.read("contents", "contents", vec![json!(key)]))
        })
    }

    pub(super) fn map_doc(
        self: Pin<&mut Self>,
        key: &QString,
        mode: &QString,
        show: &QString,
    ) -> i32 {
        let args = vec![
            json!(key.to_string()),
            json!(mode.to_string()),
            json!(show.to_string()),
        ];
        self.step(0, |st, _| ticket(st.read("mapDoc", "map_doc", args)))
    }

    pub(super) fn compare(self: Pin<&mut Self>, left: &QString, right: &QString) -> i32 {
        let args = vec![json!(left.to_string()), json!(right.to_string())];
        self.step(0, |st, _| ticket(st.read("compare", "compare", args)))
    }

    pub(super) fn delete_item(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        let k2 = key.clone();
        self.start(
            "delete",
            move |_, _| call("delete", vec![json!(k2)]),
            vec![key],
            |_| String::new(),
        )
    }
}

/// `Path.suffix` of a name, lower case.
fn win_suffix(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => gremlin_core::pytext::lower(&name[i..]),
        _ => String::new(),
    }
}

/// `_moves(moves)` as `[[from, to], ...]` for the backend (Python's `{int: int}`); `None`
/// after logging how Python's slot raised.
fn moves_json(slot: &str, moves: &VariantMap) -> Option<Value> {
    match ops::moves(&json_map(moves)) {
        Ok(pairs) => Some(Value::Array(
            pairs.into_iter().map(|(a, b)| json!([a, b])).collect(),
        )),
        Err(f) => {
            raised(slot, &f);
            None
        }
    }
}
