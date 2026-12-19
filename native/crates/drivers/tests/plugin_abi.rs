// SPDX-License-Identifier: GPL-3.0-only

//! The public header, the golden `plugin_abi.json` and the names the loader resolves agree.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;

use gremlin_drivers::plugin_dll::PluginFunctions;

fn abi_file(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugin_abi")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn golden() -> serde_json::Value {
    serde_json::from_str(&abi_file("plugin_abi.json")).unwrap()
}

#[test]
fn the_loader_resolves_exactly_the_golden_names() {
    let golden = golden();
    let mut golden_names: Vec<&str> = golden["functions"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut resolved: Vec<&str> = PluginFunctions::NAMES.to_vec();
    golden_names.sort_unstable();
    resolved.sort_unstable();
    assert_eq!(resolved, golden_names);
}

#[test]
fn the_header_declares_every_golden_function_and_the_version() {
    let golden = golden();
    let header = abi_file("gremlin_plugin.h");
    let version = golden["interface_version"].as_u64().unwrap();
    assert!(
        header.contains(&format!(
            "#define GREMLIN_PLUGIN_INTERFACE_VERSION {version}"
        )),
        "header version differs from plugin_abi.json ({version})"
    );
    for (name, entry) in golden["functions"].as_object().unwrap() {
        let restype = entry["restype"].as_str().unwrap();
        let args = entry["argtypes"].as_array().unwrap();
        let params = match args.as_slice() {
            [] => "void".to_owned(),
            [one] => one.as_str().unwrap().to_owned(),
            _ => panic!("{name}: the header test knows up to one argument"),
        };
        let declaration = header
            .lines()
            .find(|l| l.contains(&format!("{name}(")) && l.contains("GREMLIN_PLUGIN_EXPORT"))
            .unwrap_or_else(|| panic!("the header does not declare {name}"));
        let squashed = declaration.replace(' ', "");
        assert!(
            squashed.contains(&restype.replace(' ', "")),
            "{name}: return type {restype}"
        );
        let open = squashed.find('(').unwrap_or(0);
        assert!(
            squashed[open..].starts_with(&format!("({}", params.replace(' ', ""))),
            "{name}: argument {params}"
        );
    }
}
