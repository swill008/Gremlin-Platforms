// SPDX-License-Identifier: GPL-3.0-only

//! OSC's file owner over documents in memory, for the backend tests (Server section,
//! Companion check, Feedback, OSC page): reads give what was set, writes keep what they got
//! (the owner's own cleaning is the golden file's), and either can be made to fail.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::osc_files::{OscError, OscResult};
use gremlin_core::owners::{Doc, FileOwner, OscFilesOwner};
use gremlin_core::sync::lock;
use serde_json::Value;

/// A JSON object as a document (anything else reads as empty).
pub fn doc(value: &Value) -> Doc {
    value.as_object().cloned().unwrap_or_default()
}

/// Every document of the file.
pub struct Files {
    pub server: Mutex<Doc>,
    pub targets: Mutex<Vec<Doc>>,
    pub feedback: Mutex<Vec<Doc>>,
    pub inputs: Mutex<Vec<Doc>>,
    pub write_fails: Mutex<bool>,
    /// The text of the failed write, as the store's error carries it.
    pub write_text: Mutex<String>,
    pub read_fails: Mutex<Option<OscError>>,
    /// Ids `new_id` gives, front first (then "id").
    pub ids: Mutex<Vec<String>>,
    /// Every write: (kind, who).
    pub writes: Mutex<Vec<(String, String)>>,
}

fn docs(value: &Value) -> Vec<Doc> {
    value
        .as_array()
        .map(|a| a.iter().map(doc).collect())
        .unwrap_or_default()
}

impl Files {
    /// From `{server, targets, feedback, inputs}` (any may be missing).
    pub fn from(value: &Value) -> Arc<Self> {
        Arc::new(Self {
            server: Mutex::new(doc(&value["server"])),
            targets: Mutex::new(docs(&value["targets"])),
            feedback: Mutex::new(docs(&value["feedback"])),
            inputs: Mutex::new(docs(&value["inputs"])),
            write_fails: Mutex::new(false),
            write_text: Mutex::new("disk full".to_owned()),
            read_fails: Mutex::new(None),
            ids: Mutex::new(Vec::new()),
            writes: Mutex::new(Vec::new()),
        })
    }

    fn read_failure(&self) -> OscResult<()> {
        let fails = lock(&self.read_fails).clone();
        match fails {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn write_failure(&self, kind: &str, who: &str) -> OscResult<()> {
        if *lock(&self.write_fails) {
            // The store's error, through the owner's own rule for what text a failed write
            // gives: an error with no Windows code reads as its own words.
            let text = lock(&self.write_text).clone();
            let failed = gremlin_core::error::GremlinError::Io {
                context: "OSC/module.json couldn't be written".to_owned(),
                source: std::io::Error::other(text),
            };
            return Err(OscError::Hook(gremlin_core::os_errors::plain_error_reason(
                &failed,
            )));
        }
        lock(&self.writes).push((kind.to_owned(), who.to_owned()));
        Ok(())
    }
}

impl FileOwner for Files {
    fn owner_name(&self) -> &'static str {
        "osc_files"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl OscFilesOwner for Files {
    fn read_server(&self) -> OscResult<Doc> {
        self.read_failure()?;
        Ok(lock(&self.server).clone())
    }
    fn read_targets(&self) -> OscResult<Vec<Doc>> {
        self.read_failure()?;
        Ok(lock(&self.targets).clone())
    }
    fn read_feedback(&self) -> OscResult<Vec<Doc>> {
        self.read_failure()?;
        Ok(lock(&self.feedback).clone())
    }
    fn read_inputs(&self) -> OscResult<Vec<Doc>> {
        self.read_failure()?;
        Ok(lock(&self.inputs).clone())
    }
    fn write_server(&self, settings: &Doc, who: &str) -> OscResult<bool> {
        self.write_failure("server", who)?;
        let mut server = lock(&self.server);
        for (key, value) in settings {
            server.insert(key.clone(), value.clone());
        }
        Ok(true)
    }
    fn write_targets(&self, targets: &[Doc], who: &str) -> OscResult<bool> {
        self.write_failure("targets", who)?;
        *lock(&self.targets) = targets.to_vec();
        Ok(true)
    }
    fn write_feedback(&self, rows: &[Doc], who: &str) -> OscResult<bool> {
        self.write_failure("feedback", who)?;
        *lock(&self.feedback) = rows.to_vec();
        Ok(true)
    }
    fn save_if_dirty(&self, _who: &str) -> OscResult<bool> {
        Ok(true)
    }
    fn new_id(&self) -> OscResult<String> {
        let mut ids = lock(&self.ids);
        Ok(if ids.is_empty() {
            "id".to_owned()
        } else {
            ids.remove(0)
        })
    }
}
