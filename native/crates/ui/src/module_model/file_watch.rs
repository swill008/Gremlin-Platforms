// SPDX-License-Identifier: GPL-3.0-only

// Included into `module_model.rs` (`include!`), so the cxx-qt bridge sees its private names.
// Owns two small objects: `CardSizes` (OptionStatusCards.qml: reset every card's size) and
// `ModuleFileWatch` (DialogDeviceMappingEditor.qml: tells the dialog when a module's files change).

/// Rust state behind `CardSizes` (none).
#[derive(Default)]
pub struct CardSizesRust;

impl qobject::CardSizes {
    /// `reset_all_card_sizes`.
    fn reset_all(&self) {
        let Some(be) = backend() else { return };
        for effect in mw::reset_all_card_sizes(be.status()) {
            if effect == Effect::ConfigChanged {
                be.config_changed();
            }
        }
    }
}

// ---- ModuleFileWatch ---------------------------------------------------------------------------

/// Rust state behind `ModuleFileWatch`: path -> ((mtime_ns, size), parts).
#[derive(Default)]
pub struct ModuleFileWatchRust {
    id: u64,
    seen: BTreeMap<String, ((i64, i64), String)>,
}

impl cxx_qt::Initialize for qobject::ModuleFileWatch {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        self.as_mut().rust_mut().id = id;
        qobject::register_watch(&self, id);
        LIVE_WATCH
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
    }
}

impl qobject::ModuleFileWatch {
    fn take_notice(self: Pin<&mut Self>, note: Notice) {
        if note.kind == "files" {
            self.changed();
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

    fn map_parts(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let (name, guid) = (device_name.to_string(), guid.to_string());
        if name.is_empty() {
            return QString::default();
        }
        let Some(be) = backend() else {
            return QString::default();
        };
        let (path, stamp) = be.module_stamp(&name, &guid);
        let Some(stamp) = stamp else {
            self.as_mut().rust_mut().seen.remove(&path);
            return QString::default();
        };
        if let Some((seen, parts)) = self.seen.get(&path) {
            if *seen == stamp {
                return qs(parts);
            }
        }
        let doc = be.read_doc(&name, &guid);
        let parts = mw::map_parts(doc.as_ref());
        self.as_mut()
            .rust_mut()
            .seen
            .insert(path, (stamp, parts.clone()));
        qs(&parts)
    }

    fn device_id_for(&self, device_name: &QString, guid: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        backend().map_or_else(QString::default, |be| {
            match be.store_call("id_key", &[&name, &guid.to_string()]) {
                Value::String(s) => qs(&s),
                _ => QString::default(),
            }
        })
    }
}
