// SPDX-License-Identifier: GPL-3.0-only

//! The list (refresh, open, select, pick, filters, search) and the quick writes of names
//! and descriptions (S7, S13).

use super::*;

impl qobject::DeviceLibraryModel {
    pub(super) fn refresh(self: Pin<&mut Self>) {
        if let Some(mut host) = QtHost::new(self) {
            gremlin_core::trace_response::timed("list.library", || ops::refresh_stale(&mut host));
        }
    }

    /// `_now` with its phases (see `device_library_ops::now`).
    fn now(
        self: Pin<&mut Self>,
        slot: &str,
        begin: impl FnOnce(&mut Ops, &dyn Backend) -> Result<ops::Now, Failure>,
    ) -> bool {
        match QtHost::new(self) {
            Some(mut host) => ops::now(&mut host, slot, begin),
            None => false,
        }
    }

    pub(super) fn toggle_open(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            st.lib.toggle_open(&key, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    pub(super) fn set_all_open(self: Pin<&mut Self>, on: bool) {
        self.step((), |st, be| {
            st.lib.set_all_open(on, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    pub(super) fn select(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            st.lib.select(&key, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    pub(super) fn pick(self: Pin<&mut Self>, key: &QString, how: &QString) {
        let (key, how) = (key.to_string(), how.to_string());
        self.step((), |st, be| {
            st.lib.pick(&key, &how, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    pub(super) fn device_target(&self, key: &QString) -> VariantMap {
        let key = key.to_string();
        self.read(VariantMap::default(), |st, _| {
            map_value(&st.lib.device_target(&key))
        })
    }

    pub(super) fn removal_plan(&self, key: &QString) -> VariantMap {
        let key = key.to_string();
        self.read(VariantMap::default(), |st, be| {
            map_value(&st.removal_plan(be, &key))
        })
    }

    pub(super) fn find_device(&self, name: &QString, guid: &QString) -> QString {
        let (name, guid) = (name.to_string(), guid.to_string());
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.find_device(&name, &guid).as_str())
        })
    }

    pub(super) fn newest_setup(&self, device_key: &QString) -> QString {
        let key = device_key.to_string();
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.newest_setup(&key).as_str())
        })
    }

    pub(super) fn set_filter(self: Pin<&mut Self>, name: &QString, on: bool) {
        let name = name.to_string();
        self.step((), |st, be| {
            if win::FILTERS.contains(&name.as_str()) {
                st.lib.set_filter(&name, on, &mut ops::BackendReads(be));
                st.out_changed();
            }
        });
    }

    pub(super) fn set_search(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        self.step((), |st, be| {
            st.lib.set_search(&text, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    // | Names and descriptions (S7, S13): quick writes, done at once

    pub(super) fn rename(self: Pin<&mut Self>, key: &QString, name: &QString) -> bool {
        let (key, name) = (key.to_string(), name.to_string());
        self.now("rename", |st, be| st.rename(be, &key, &name))
    }

    pub(super) fn reset_name(self: Pin<&mut Self>, key: &QString) -> bool {
        let key = key.to_string();
        self.now("reset_name", |st, be| st.reset_name(be, &key))
    }

    pub(super) fn describe(self: Pin<&mut Self>, key: &QString, text: &QString) -> bool {
        let (key, text) = (key.to_string(), text.to_string());
        self.now("describe", |st, be| {
            st.now(be, "describe", "describe", vec![json!(key), json!(text)])
        })
    }
}
