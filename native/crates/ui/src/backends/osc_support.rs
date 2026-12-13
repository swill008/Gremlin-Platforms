// SPDX-License-Identifier: GPL-3.0-only

//! Fakes for the OSC backends' tests (J2-W2A): OSC's file over a document in memory and an
//! OSC manager over a host with nothing in it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use gremlin_core::osc::Value;
use gremlin_core::osc_files::{OscError, OscResult};
use gremlin_core::owners::{Doc, FileOwner, OscFilesOwner};
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_os_win::osc_manager::{OscHost, OscManager, OscRow};
use gremlin_os_win::osc_net::OscServerSettings;
use serde_json::{json, Value as Json};

/// OSC's file in memory: the server settings, the targets and what was written.
pub struct FakeOscFiles {
    pub server: Mutex<Doc>,
    pub targets: Mutex<Vec<Doc>>,
    pub writes: Mutex<Vec<(Doc, String)>>,
    pub fail: Mutex<Option<OscError>>,
}

fn doc(value: Json) -> Doc {
    match value {
        Json::Object(map) => map,
        _ => Doc::new(),
    }
}

impl FakeOscFiles {
    /// Server defaults as `read_server()` gives them (the keys the screens read) and the
    /// one default target.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            server: Mutex::new(doc(json!({
                "enabled": true, "host": "", "port": 8001, "output_enabled": true,
                "allow_senders": [],
            }))),
            targets: Mutex::new(vec![doc(json!({
                "id": "t0", "name": "Default", "host": "127.0.0.1", "port": 8000,
            }))]),
            writes: Mutex::default(),
            fail: Mutex::default(),
        })
    }

    fn failure(&self) -> OscResult<()> {
        let fail = lock(&self.fail).clone();
        match fail {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl FileOwner for FakeOscFiles {
    fn owner_name(&self) -> &'static str {
        "osc_files"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl OscFilesOwner for FakeOscFiles {
    fn read_server(&self) -> OscResult<Doc> {
        self.failure()?;
        Ok(lock(&self.server).clone())
    }
    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        self.failure()?;
        Ok(lock(&self.targets).clone())
    }
    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        Ok(Vec::new())
    }
    fn write_server(&self, settings: &Doc, who: &str) -> OscResult<bool> {
        self.failure()?;
        *lock(&self.server) = settings.clone();
        lock(&self.writes).push((settings.clone(), who.to_owned()));
        Ok(true)
    }
    fn write_targets(&self, _targets: &[Doc], _who: &str) -> OscResult<bool> {
        Ok(true)
    }
    fn write_feedback(&self, _rows: &[Doc], _who: &str) -> OscResult<bool> {
        Ok(true)
    }
    fn save_if_dirty(&self, _who: &str) -> OscResult<bool> {
        Ok(true)
    }
    fn new_id(&self) -> OscResult<String> {
        Ok("id".to_owned())
    }
}

/// An OSC host with no rows: the manager's settings are the ones in `settings`.
pub struct NoHost {
    pub settings: Mutex<OscServerSettings>,
}

impl OscHost for NoHost {
    fn settings(&self) -> OscServerSettings {
        lock(&self.settings).clone()
    }
    fn profile_uses_osc(&self) -> bool {
        false
    }
    fn matches(&self, _address: &str, _args: &[Value]) -> Vec<OscRow> {
        Vec::new()
    }
    fn answered_by(&self, _address: &str) -> Vec<OscRow> {
        Vec::new()
    }
    fn current_mode(&self) -> String {
        "Default".to_owned()
    }
    fn apply(&self, _row: &OscRow, _args: &[Value], _mode: &str, _address: &str) {}
}

/// A tracer in memory with every OSC row ticked.
pub fn tracer() -> Tracer {
    let tracer = Tracer::new(Arc::new(VirtualClock::starting_now()), None);
    tracer.set_enabled(true);
    tracer.set_osc_all(true);
    tracer
}

/// An OSC manager (not test mode) that binds 127.0.0.1 on a port the OS picks.
pub fn manager(tracer: &Tracer) -> OscManager {
    let host = Arc::new(NoHost {
        settings: Mutex::new(OscServerSettings {
            host: "127.0.0.1".to_owned(),
            port: 0,
            ..OscServerSettings::default()
        }),
    });
    OscManager::new(host, tracer.clone(), false)
}
