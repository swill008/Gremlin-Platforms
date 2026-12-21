// SPDX-License-Identifier: GPL-3.0-only

//! The row menus' changes (S15, S44-S50) and the lists and settings they read.

use super::convert::{json_items, list_of, list_value};
use super::*;

impl qobject::DeviceLibraryModel {
    pub(super) fn begin_remove(self: Pin<&mut Self>, keys: &QList<QVariant>) {
        let keys = json_items(keys);
        self.step((), |st, be| {
            if let Err(f) = st.begin_remove(be, &keys) {
                raised("beginRemove", &f);
            }
        });
    }

    pub(super) fn begin_clear_setup(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            if let Err(f) = st.begin_clear_setup(be, &key) {
                raised("beginClearSetup", &f);
            }
        });
    }

    pub(super) fn end_remove(self: Pin<&mut Self>) {
        self.step((), |st, be| {
            if let Err(f) = st.end_remove(be) {
                raised("endRemove", &f);
            }
        });
    }

    pub(super) fn remove_device(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        self.step(0, |st, be| {
            let work = st.removing(call("remove_device", vec![json!(key)]), vec![key.clone()]);
            let ticket = st.start(
                be,
                "remove",
                work,
                true,
                true,
                std::slice::from_ref(&key),
                "",
            );
            removal_started("removeDevice", st, be, ticket)
        })
    }

    pub(super) fn delete_saved_setups(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        let k2 = key.clone();
        self.start(
            "deleteSetups",
            move |_, _| call("delete_saved_setups", vec![json!(k2)]),
            vec![key],
            |_| String::new(),
        )
    }

    pub(super) fn delete_many(self: Pin<&mut Self>, keys: &QList<QVariant>) -> i32 {
        let clean: Vec<String> = json_items(keys)
            .iter()
            .map(py_str)
            .filter(|k| !k.is_empty())
            .collect();
        self.step(0, |st, be| {
            let work = st.removing(call("delete_many", vec![json!(clean)]), clean.clone());
            let ticket = st.start(be, "deleteMany", work, true, true, &clean, "");
            removal_started("deleteMany", st, be, ticket)
        })
    }

    /// S81: what Make Active would do (and what was edited since the active one was saved).
    pub(super) fn plan_active(self: Pin<&mut Self>, key: &QString, choices: &VariantMap) -> i32 {
        let args = vec![json!(key.to_string()), json_map(choices)];
        self.step(0, |st, _| {
            ticket(st.plan("planActive", "plan_active", args))
        })
    }

    /// S81, S48: a configuration put on its stick, as Copy does (autosave first, Undo), and
    /// then the active one. `edits` is what to do with what was edited since: "new",
    /// "replace" or "drop".
    pub(super) fn make_active(
        self: Pin<&mut Self>,
        key: &QString,
        choices: &VariantMap,
        edits: &QString,
    ) -> i32 {
        let key = key.to_string();
        let (choices, edits) = (json_map(choices), edits.to_string());
        let (k2, k3) = (key.clone(), key.clone());
        self.start(
            "makeActive",
            move |_, _| call("make_active", vec![json!(k2), choices, json!(edits)]),
            vec![key],
            move |st| {
                let stick = st
                    .lib
                    .setup(&k3)
                    .and_then(|(dev, _)| {
                        win::get(dev, "name")
                            .filter(|n| truthy(Some(n)))
                            .map(py_str)
                    })
                    .unwrap_or_else(|| "its stick".to_owned());
                format!("Made {} active on {stick}", st.lib.shown(&k3))
            },
        )
    }

    /// S44 Export Current Setup...: a device file (.gmap) of the device's current settings.
    pub(super) fn export_current(self: Pin<&mut Self>, key: &QString, url: &QString) -> i32 {
        let key = key.to_string();
        let Some(dest) = export_dest("exportCurrent", url) else {
            return 0;
        };
        let k2 = key.clone();
        self.start(
            "exportCurrent",
            move |_, _| call("export_current", vec![json!(k2), json!(dest)]),
            vec![key],
            |_| String::new(),
        )
    }

    pub(super) fn tidy_preview(&self, months: i32) -> QList<QVariant> {
        self.read(QList::default(), |st, be| {
            list_value(&st.tidy_preview(be, i64::from(months)))
        })
    }

    pub(super) fn tidy(self: Pin<&mut Self>, keys: &QList<QVariant>) -> i32 {
        let keys: Vec<String> = json_items(keys).iter().map(py_str).collect();
        self.start(
            "tidy",
            move |_, _| call("tidy", vec![json!(keys)]),
            Vec::new(),
            |_| String::new(),
        )
    }

    pub(super) fn settings(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, be| map_value(&st.settings(be)))
    }

    pub(super) fn set_settings(self: Pin<&mut Self>, values: &VariantMap) -> i32 {
        let clean = match ops::clean_settings(&json_map(values)) {
            Ok(clean) => clean,
            Err(f) => {
                raised("setSettings", &f);
                return 0;
            }
        };
        // Main thread: the folder is a program setting (Configuration().set).
        self.start(
            "settings",
            move |_, _| Work::Settings(clean),
            Vec::new(),
            |_| String::new(),
        )
    }

    pub(super) fn connected_sticks(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| {
            list_value(&st.lib.connected_sticks())
        })
    }

    pub(super) fn copy_targets(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_value(&st.lib.copy_targets()))
    }

    pub(super) fn configurations_of(&self, device_key: &QString) -> QList<QVariant> {
        let key = device_key.to_string();
        self.read(QList::default(), |st, _| {
            list_value(&st.lib.configurations_of(&key))
        })
    }

    pub(super) fn own_sticks(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_value(&st.lib.own_sticks()))
    }

    pub(super) fn profiles_using(
        self: Pin<&mut Self>,
        guids: &QList<QVariant>,
        always_open: bool,
    ) -> i32 {
        let guids = json_items(guids);
        self.step(0, |st, be| {
            ticket(st.profiles_using(be, &guids, always_open))
        })
    }

    pub(super) fn profiles_using_saved(self: Pin<&mut Self>, guids: &QList<QVariant>) -> i32 {
        self.profiles_using(guids, false)
    }

    pub(super) fn also_move_text(&self, others: &QList<QVariant>) -> QString {
        QString::from(win::also_move_text(&json_items(others)).as_str())
    }

    pub(super) fn vjoy_numbers(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, be| {
            let ids: Vec<Value> = st.vjoy_numbers(be).into_iter().map(|n| json!(n)).collect();
            list_of(&ids)
        })
    }

    pub(super) fn set_split_ratio(&self, ratio: f64) {
        let Some(be) = self.backend.as_ref() else {
            return;
        };
        let value = win::clamp_split(ratio);
        if let Err(f) = be.call("save_split", vec![json!("deviceLibrary"), json!(value)]) {
            f.log("Device Library: divider not kept");
        }
    }

    pub(super) fn file_url(&self, path: &QString) -> QString {
        QString::from(win::file_url(&path.to_string()).as_str())
    }
}

/// `removeDevice` / `deleteMany`: a refused removal ends its History group.
fn removal_started(slot: &str, st: &mut Ops, be: &dyn Backend, value: Result<i64, Failure>) -> i32 {
    match value {
        Ok(0) => {
            if let Err(f) = st.end_remove(be) {
                raised(slot, &f);
            }
            0
        }
        other => started(slot, other),
    }
}
