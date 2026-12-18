// SPDX-License-Identifier: GPL-3.0-only

//! J2-W1A: the Search window's Rust backend (01 S157-S170, S195), the [`SearchBackend`] over
//! the Search index, the settings, the binding edits and the notice hub. It replaces
//! `rust_install._SearchBackend`:
//!
//! - **rows and status**: the index's snapshot, each row with a handle ([`Snapshots`]), and
//!   where the index stands;
//! - **remembered state**: the window's state in the settings, as `window_placement` keeps it
//!   (`tool_row_state("search")`, over the settings owner);
//! - **device facts** for Open: plugged in or has a module, a device's name, the modes a mode inherits
//!   from (the open profile's);
//! - **fixing a binding**: Remove and Change target on the open profile, each one Undo step
//!   ([`Edits`]);
//! - **the index**: the open profile indexed again, the other sources read again when a
//!   window opens;
//! - **Listen**: the input listener and OSC, as the [`ListenPort`].
//!
//! The window's rules are `search_window.rs`; the index is `gremlin_core::search_index`. The
//! open profile ([`EditHost`]), the controls' and devices' names ([`SearchLabels`]), the
//! can-open check ([`OpenablePages`]), the clipboard and Listen are ports the app
//! implements (groups D and C); the settings are the app context's [`ConfigOwner`].

use std::sync::Arc;

use gremlin_core::config::Value as ConfigValue;
use gremlin_core::notices::{Delivery, Handler, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::search_index::SearchIndex;
use gremlin_core::search_query::Labels;
use serde_json::Value;

use crate::backends::binding_edits::{row_ref, EditHost, Edits};
use crate::backends::rows::{status_of, Snapshots};
use crate::backends::Clipboard;
use crate::search_window::{
    EditFailure, Heard, IndexStatus, SearchBackend, UndoOutcome, WindowRow,
};
use crate::window_placement::{self, Store};

/// The name the window's state is kept under (`search_model.STATE_NAME`).
pub const STATE_NAME: &str = "search";

/// The program's names for controls and devices, shareable between threads
/// (`references.input_label`, `search_query._device_name`).
pub trait SearchLabels: Labels + Send + Sync {}
impl<T: Labels + Send + Sync> SearchLabels for T {}

/// Whether Open can go to a device's page: it is plugged in, or it has a module here
/// (`DeviceControls::of` is Some; 03 S151, D-OFFLINE-EDIT).
pub trait OpenablePages: Send + Sync {
    fn can_open(&self, guid: &str, name: &str) -> bool;
}

/// The input listener and OSC for Listen (`InputListenerModel`, `OscRuntime`).
pub trait ListenPort: Send + Sync {
    /// Enables the input listener (a stick control, a key); true when OSC is listening too
    /// (its messages are then forwarded to [`SearchSink::osc`]). What the listener hears
    /// reaches [`SearchSink::listened`].
    fn start(&self) -> bool;
    /// The listener is disabled and, when `unhook_osc`, OSC is let go.
    fn stop(&self, unhook_osc: bool);
}

/// What the window's model hears (the Qt side: the `search_model` entry points, any thread).
pub trait SearchSink: Send + Sync {
    /// The index changed: every live window searches again.
    fn index_changed(&self);
    /// A profile, binding, action or mode notice: the open profile is read again once 300 ms
    /// pass without another.
    fn notice(&self);
    /// Listen caught a stick control or a key.
    fn listened(&self, inputs: Vec<Heard>);
    /// Listen caught an OSC message.
    fn osc(&self, address: &str);
}

/// The settings as `window_placement` reads and writes them (`global` / `internal`).
pub struct ConfigStore {
    config: Arc<dyn ConfigOwner>,
}

const SECTION: &str = "global";
const GROUP: &str = "internal";

impl ConfigStore {
    pub fn new(config: Arc<dyn ConfigOwner>) -> Self {
        Self { config }
    }
}

impl Store for ConfigStore {
    /// The settings are registered by the option registry (group F), once, at start-up.
    fn ensure(&self) {}

    fn get(&self, key: &str) -> Value {
        match self.config.value(SECTION, GROUP, key) {
            Ok(ConfigValue::Text(text) | ConfigValue::Path(text)) => Value::String(text),
            _ => Value::Null,
        }
    }

    fn set(&self, key: &str, value: Value) {
        let text = match value {
            Value::String(text) => text,
            other => other.to_string(),
        };
        if let Err(error) = self
            .config
            .set(SECTION, GROUP, key, ConfigValue::Text(text))
        {
            log::debug!(target: "system", "Search: could not save its state: {error}");
        }
    }
}

/// The Search window's backend.
pub struct RustSearchBackend {
    index: Arc<SearchIndex>,
    host: Arc<dyn EditHost>,
    edits: Edits,
    snapshots: Snapshots,
    labels: Arc<dyn SearchLabels>,
    store: ConfigStore,
    pages: Arc<dyn OpenablePages>,
    clipboard: Arc<dyn Clipboard>,
    listen: Arc<dyn ListenPort>,
}

impl RustSearchBackend {
    #[allow(
        clippy::too_many_arguments,
        reason = "one port per thing the program owns"
    )]
    pub fn new(
        index: Arc<SearchIndex>,
        host: Arc<dyn EditHost>,
        labels: Arc<dyn SearchLabels>,
        config: Arc<dyn ConfigOwner>,
        pages: Arc<dyn OpenablePages>,
        clipboard: Arc<dyn Clipboard>,
        listen: Arc<dyn ListenPort>,
    ) -> Self {
        Self {
            index,
            edits: Edits::new(Arc::clone(&host), "Search"),
            host,
            snapshots: Snapshots::new(),
            labels,
            store: ConfigStore::new(config),
            pages,
            clipboard,
            listen,
        }
    }

    /// An edit, then its Undo step (each edit made from Search is one step).
    fn edited(&self, done: Result<(), EditFailure>) -> Result<(), EditFailure> {
        self.edits.finish();
        done
    }
}

impl SearchBackend for RustSearchBackend {
    fn rows(&self) -> Vec<Arc<WindowRow>> {
        self.snapshots.rows(&self.index)
    }

    fn status(&self) -> Option<IndexStatus> {
        Some(status_of(&self.index))
    }

    fn labels(&self) -> &dyn Labels {
        &*self.labels as &dyn Labels
    }

    fn load_state(&self) -> Value {
        let text = window_placement::tool_row_state(&self.store, STATE_NAME);
        serde_json::from_str(&text)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
    }

    fn save_state(&self, state: &Value) {
        window_placement::save_tool_row_state(&self.store, STATE_NAME, &state.to_string());
    }

    fn set_clipboard(&self, text: &str) {
        self.clipboard.set_text(text);
    }

    fn can_open(&self, row: &WindowRow) -> bool {
        self.pages.can_open(&row.device_guid, &row.device_name)
    }

    fn device_name(&self, guid: &str) -> Option<String> {
        self.edits.device_name(guid)
    }

    /// The modes `mode` inherits from, nearest first (the hidden root is not a mode).
    fn parent_modes(&self, mode: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        self.host.with_profile(&mut |model, _| {
            let Some(model) = model else { return };
            let modes = &model.document().modes;
            let Some(start) = modes.iter().find(|m| m.name == mode) else {
                return;
            };
            let mut next = start.parent.clone();
            while let Some(name) = next {
                // A parent loop ends the walk (a loaded profile has none).
                if found.contains(&name) {
                    break;
                }
                next = modes
                    .iter()
                    .find(|m| m.name == name)
                    .and_then(|m| m.parent.clone());
                found.push(name);
            }
        });
        found
    }

    fn describe(&self, row: &WindowRow) -> String {
        match self.snapshots.row(row.handle) {
            Ok(found) => self.edits.describe(&row_ref(&found)),
            Err(_) => {
                log::error!(target: "system", "Search: describe raised: LookupError: the row is gone");
                String::new()
            }
        }
    }

    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure> {
        let done = match self.snapshots.row(row.handle) {
            Ok(found) => self.edits.remove_binding(&row_ref(&found)),
            Err(_) => Err(self.edits.row_gone()),
        };
        self.edited(done)
    }

    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure> {
        let done = match self.snapshots.row(row.handle) {
            Ok(found) => self
                .edits
                .change_vjoy_target(&row_ref(&found), vjoy_id, kind, control),
            Err(_) => Err(self.edits.row_gone()),
        };
        self.edited(done)
    }

    fn can_undo(&self) -> bool {
        self.edits.can_undo()
    }

    fn undo(&self) -> UndoOutcome {
        self.edits.undo()
    }

    fn rebuild_open(&self) {
        self.host
            .with_profile(&mut |model, _| self.index.rebuild_open(model.as_deref()));
    }

    /// A window opens: the index may be older than it (the toolbar's Health count builds it at
    /// start-up), so the open profile and the Device Library's setups are read again.
    fn follow(&self) {
        self.rebuild_open();
        let _ = self.index.refresh_sources();
    }

    fn look_again(&self) {
        let _ = self.index.refresh_files();
    }

    fn listen_start(&self) -> bool {
        self.listen.start()
    }

    fn listen_stop(&self, unhook_osc: bool) {
        self.listen.stop(unhook_osc);
    }
}

/// Subscribes the window's model to the four notices Python connected (`profileChanged`,
/// `bindingsChanged`, `actionsChanged`, `modesChanged`: lambdas, called at once on the main
/// thread). Returns the subscriptions, for [`NoticeHub::unsubscribe`].
pub fn follow(hub: &dyn NoticeHub, sink: Arc<dyn SearchSink>) -> Vec<SubscriptionId> {
    [
        Topic::ProfileChanged,
        Topic::BindingsChanged,
        Topic::ActionsChanged,
        Topic::ModesChanged,
    ]
    .into_iter()
    .map(|topic| {
        let sink = Arc::clone(&sink);
        let handler: Handler = Arc::new(move |_| sink.notice());
        hub.subscribe(topic, Delivery::Auto, handler)
    })
    .collect()
}

/// Tells the window's model when the index changes (`index.add_listener(search_index_changed)`).
pub fn follow_index(index: &SearchIndex, sink: Arc<dyn SearchSink>) {
    index.add_listener(Arc::new(move || sink.index_changed()));
}

/// The Qt side of [`SearchSink`]: the model's entry points.
#[cfg(feature = "qt_base")]
pub struct QtSearchSink;

#[cfg(feature = "qt_base")]
impl SearchSink for QtSearchSink {
    fn index_changed(&self) {
        crate::search_model::index_changed();
    }

    fn notice(&self) {
        crate::search_model::notice();
    }

    fn listened(&self, inputs: Vec<Heard>) {
        crate::search_model::listened(inputs);
    }

    fn osc(&self, address: &str) {
        crate::search_model::osc(address.to_owned());
    }
}

/// Installs the Rust backend as the window's (replaces any earlier one), follows the index and
/// the hub for the model; the app calls it once at start-up, before any QML loads. The
/// returned sink is for the input listener and OSC (Listen's events).
#[cfg(feature = "qt_base")]
pub fn install(
    backend: RustSearchBackend,
    hub: &dyn NoticeHub,
) -> (Vec<SubscriptionId>, Arc<dyn SearchSink>) {
    let sink: Arc<dyn SearchSink> = Arc::new(QtSearchSink);
    follow_index(&backend.index, Arc::clone(&sink));
    crate::search_window::set_backend(Arc::new(backend));
    (follow(hub, Arc::clone(&sink)), sink)
}

#[cfg(test)]
mod tests;
