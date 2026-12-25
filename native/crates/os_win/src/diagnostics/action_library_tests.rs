// SPDX-License-Identifier: GPL-3.0-only

//! 01 S212 (stage 2 part): Save Diagnostics' list of parts does not take the Action Library's
//! items (Mine, Imported). No part reads that folder today, so this is a guard: it fails only
//! when a later change adds the folder (or its `.gflow` files) to a part. It passes on the old
//! code by design.

use std::path::PathBuf;

use gremlin_core::doctor::Scope;
use serde_json::Value;

use super::*;

/// A data folder with the logs and settings the parts read, and the Action Library's folder
/// beside the Device Library's.
struct Source {
    dir: PathBuf,
}

impl Source {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "gremlin_action_library_diag_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["logs", "device library", "action library"] {
            std::fs::create_dir_all(dir.join(folder)).expect("folder");
        }
        std::fs::write(dir.join("logs").join("system.log"), "a line\n").expect("log");
        std::fs::write(dir.join("configuration.json"), "{}").expect("settings");
        std::fs::write(dir.join("device library").join("library.json"), "{}").expect("library");
        std::fs::write(
            dir.join("action library").join("Mine one.gflow"),
            "<gremlin-flow format=\"1\"><name>Mine one</name></gremlin-flow>",
        )
        .expect("flow");
        Self { dir }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl DiagSource for Source {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.dir.join("tester"))
    }
    fn devices(&self) -> Value {
        serde_json::json!({"devices": []})
    }
    fn versions(&self) -> Value {
        serde_json::json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        Ok("windows: 1".into())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(vec![])
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".into())
    }
    fn log_exception(&self, _text: &str) {}
    fn doctor_text(&self, _scope: Scope) -> Option<String> {
        None
    }
    fn window_count(&self) -> Option<usize> {
        Some(1)
    }
}

/// 01 S212: with every part ticked, no entry's name or text, no listed file and no binary entry
/// names the Action Library's folder or a `.gflow` file.
#[test]
fn no_part_of_save_diagnostics_takes_the_action_library() {
    let source = Source::new();
    let now = process_paths::unix_to_local(1_700_000_000, 0, &|_| Some(5 * 3600)).expect("now");
    let ids: Vec<&str> = PARTS.iter().map(|p| p.id).collect();
    let plan =
        collect_parts(&ids, &source, user_names("Zed", r"C:\Users\Zed"), &now).expect("collect");
    let holds = |text: &str| {
        let lower = text.to_lowercase();
        lower.contains("action library") || lower.contains(".gflow")
    };
    let list = entries(&plan, MAX_LOG_BYTES).expect("entries");
    assert!(
        list.iter().any(|(n, _)| n.starts_with("logs/")),
        "the parts were read"
    );
    for (name, text) in &list {
        assert!(!holds(name) && !holds(text), "{name}");
    }
    for (name, _) in binary_entries(&plan) {
        assert!(!holds(&name), "{name}");
    }
    for part in files_by_part(&plan) {
        for file in &part.files {
            assert!(!holds(&file.name), "{} in {}", file.name, part.id);
        }
    }
}
