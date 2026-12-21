// SPDX-License-Identifier: GPL-3.0-only

//! Module tests: shared helpers for the parts below.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::modules::{ConnectedDevice, ID_FILE, MODULE_FILE};

const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

fn doc(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

fn write_module(folder: &Path, name: &str, module: Value, id: Option<&str>) {
    let dir = folder.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
    if let Some(id) = id {
        fs::write(
            dir.join(ID_FILE),
            json!({"format": 1, "id": id, "name": name}).to_string(),
        )
        .unwrap();
    }
}

fn temp_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-modules-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn stick() -> ConnectedDevice {
    ConnectedDevice {
        guid: STICK.to_owned(),
        name: "Test Stick".to_owned(),
    }
}

mod calibration;
mod claims;
mod folders;
mod json_reader;
mod notices;
mod output;
mod script;
