// SPDX-License-Identifier: GPL-3.0-only

//! QML-TYPES guard: every type the QML files make or name is a type the Rust program has.
//! A missing one failed at a click (`DialogDeviceMappingEditor.qml: DeviceNames is not a
//! type`, found in the first program build); here it fails a test. No Qt needed: it
//! reads the QML files and this crate's sources.
//!
//! 1. Every `ModelFactory.create("Name", ...)` has `factory_register("Name", ...)` (or is one
//!    of `profile_qml_model`'s `FACTORY_MADE`) AND is registered with QML under that name
//!    (`qmlRegisterUncreatableType<Name>` in `program_types.cpp`, or `reg<Name>` in
//!    `profile_qml.cpp`): the factory makes the object, QML needs the type for
//!    `property Name x:`.
//! 2. Every capitalised type of a `property Type name` line is a QML file of the program, a
//!    QML / Qt Quick type that has no Rust source, or a type some source here declares.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "testdata") {
                files(&path, ext, out);
            }
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

fn text_of(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every `ModelFactory.create("Name"` of the QML files.
fn factory_names(qml: &[PathBuf]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text_of(qml).lines() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("ModelFactory.create(\"") {
            rest = &rest[at + "ModelFactory.create(\"".len()..];
            if let Some(end) = rest.find('"') {
                out.insert(rest[..end].to_owned());
            }
        }
    }
    out
}

/// Every capitalised type of a `property Type name` line.
fn property_types(qml: &[PathBuf]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text_of(qml).lines() {
        let line = line.trim_start();
        if line.starts_with("//") {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        for pair in words.windows(2) {
            if pair[0] == "property" {
                let kind = pair[1].trim_end_matches('<');
                if kind.chars().next().is_some_and(char::is_uppercase)
                    && kind.chars().all(|c| c.is_alphanumeric() || c == '_')
                {
                    out.insert(kind.to_owned());
                }
            }
        }
    }
    out
}

/// QML and Qt Quick types the program's QML names that no Rust source makes.
const BUILT_IN: [&str; 9] = [
    "ButtonGroup",
    "Component",
    "Connections",
    "Item",
    "ListView",
    "QtObject",
    "Timer",
    "ToolTip",
    "Window",
];

#[test]
fn every_model_factory_type_the_qml_makes_is_made_and_registered() {
    let root = repo();
    let (mut qml, mut rust, mut cpp) = (Vec::new(), Vec::new(), Vec::new());
    files(&root.join("qml"), "qml", &mut qml);
    files(&root.join("native/crates/ui/src"), "rs", &mut rust);
    files(&root.join("native/crates/ui/src"), "cpp", &mut cpp);
    assert!(
        !qml.is_empty(),
        "no QML files found under {}",
        root.display()
    );
    // `FACTORY_MADE`: the names `profile_qml_model` puts in the factory's list in a loop.
    let profile = fs::read_to_string(root.join("native/crates/ui/src/profile_qml_model.rs"))
        .unwrap_or_default();
    let (rust, cpp) = (text_of(&rust), text_of(&cpp));
    let names = factory_names(&qml);
    assert!(
        names.contains("DeviceNames"),
        "the scan finds no ModelFactory names"
    );
    let mut problems = Vec::new();
    for name in &names {
        let made = rust.contains(&format!("factory_register(\"{name}\""))
            || profile.contains(&format!("\"{name}\","));
        let registered = cpp.contains(&format!("qmlRegisterUncreatableType<{name}>"))
            || cpp.contains(&format!("reg<{name}>(\"{name}\""));
        if !made {
            problems.push(format!("{name}: ModelFactory cannot make it"));
        }
        if !registered {
            problems.push(format!("{name}: QML has no type of that name"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_type_a_qml_property_names_exists() {
    let root = repo();
    let (mut qml, mut rust, mut cpp) = (Vec::new(), Vec::new(), Vec::new());
    files(&root.join("qml"), "qml", &mut qml);
    files(&root.join("native/crates/ui/src"), "rs", &mut rust);
    files(&root.join("native/crates/ui/src"), "cpp", &mut cpp);
    let sources = format!("{}\n{}", text_of(&rust), text_of(&cpp));
    let stems: BTreeSet<String> = qml
        .iter()
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    let mut missing = Vec::new();
    for kind in property_types(&qml) {
        let declared =
            sources.contains(&format!("type {kind} = ")) || sources.contains(&format!("<{kind}>"));
        if !declared && !stems.contains(&kind) && !BUILT_IN.contains(&kind.as_str()) {
            missing.push(kind);
        }
    }
    assert!(
        missing.is_empty(),
        "QML properties of types the Rust program does not have: {missing:?}"
    );
}
