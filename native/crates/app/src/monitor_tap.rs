// SPDX-License-Identifier: GPL-3.0-only

//! The Input Monitor's tap in the program's input path (J3-MONITOR-TAP; Python
//! `EventHandler.process_event`: `input_monitor.record(event, callbacks, paused)` while it is
//! on, and `input_monitor.callback_text`): each binding the wiring matched is named by its
//! actions, Map to vJoy / Map to Xbox with where they send (`dest_label(action, short=True)`,
//! read when recorded: the output module's claims then).

use std::sync::Arc;

use gremlin_core::dest_text::{self, DestFacts};
use gremlin_core::event::Event;
use gremlin_core::input_monitor::{callback_text, ActionLabel, Callback, InputMonitor};
use gremlin_core::modules::{Kind, OutputModule};
use gremlin_core::wiring::{MonitorAction, MonitorBinding, MonitorTap};
use serde_json::{json, Map, Value};

/// The tap over the program's Input Monitor and output module.
pub(crate) struct EngineMonitorTap {
    monitor: Arc<InputMonitor>,
    output: OutputModule,
}

impl EngineMonitorTap {
    pub(crate) fn new(monitor: Arc<InputMonitor>, output: OutputModule) -> Self {
        Self { monitor, output }
    }
}

impl EngineMonitorTap {
    /// Each binding named by its actions, with where Map to vJoy / Xbox send now.
    fn named(&self, callbacks: &[MonitorBinding]) -> Vec<Callback> {
        let facts = Dest(&self.output);
        callbacks
            .iter()
            .map(|cb| match cb {
                MonitorBinding::Script => Callback::Script,
                MonitorBinding::Actions(actions) => {
                    Callback::Binding(actions.iter().map(|a| label(a, &facts)).collect())
                }
            })
            .collect()
    }
}

/// `output.vjoy_module_name` / `vjoy_claim` as `dest_label` reads them.
pub(crate) struct Dest<'a>(pub(crate) &'a OutputModule);

impl DestFacts for Dest<'_> {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        u32::try_from(vjoy_id).map_or_else(|_| String::new(), |id| self.0.vjoy_module_name(id))
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        let Ok(id) = u32::try_from(vjoy_id) else {
            return Value::Object(Map::new());
        };
        if self.0.vjoy_module_name(id).is_empty() {
            return Value::Object(Map::new());
        }
        let claim = self.0.vjoy_claim(id);
        json!({
            "buttons": claim.ids(Kind::Button).into_iter().collect::<Vec<_>>(),
            "axes": claim.ids(Kind::Axis).into_iter().collect::<Vec<_>>(),
            "hats": claim.ids(Kind::Hat).into_iter().collect::<Vec<_>>(),
            "keys": claim.keys,
        })
    }

    fn gremlin_error(&self, text: &str) {
        ::log::error!(target: "system", "{text}");
    }
}

/// `callback_text`'s parts for one action: its name and, for Map to vJoy / Xbox, where it
/// sends ("" when that can't be read, as `dest_label`'s `except (TypeError, ValueError)`).
fn label(action: &MonitorAction, facts: &dyn DestFacts) -> ActionLabel {
    let dest = match (&action.vjoy, &action.xbox) {
        (Some((device, input_type, id)), _) => {
            dest_text::vjoy_dest_short(facts, *device, *input_type, *id).unwrap_or_default()
        }
        (None, Some((pad, target))) => dest_text::xbox_dest_short(facts, *pad, target),
        _ => String::new(),
    };
    ActionLabel {
        name: gremlin_core::health::action_name(&action.tag),
        dest,
    }
}

impl MonitorTap for EngineMonitorTap {
    fn enabled(&self) -> bool {
        self.monitor.enabled()
    }

    fn record(&self, event: &Event, callbacks: &[MonitorBinding], paused: bool) {
        self.monitor.record(event, &self.named(callbacks), paused);
    }

    fn callback_texts(&self, callbacks: &[MonitorBinding]) -> Vec<String> {
        self.named(callbacks).iter().map(callback_text).collect()
    }
}
