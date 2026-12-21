// SPDX-License-Identifier: GPL-3.0-only

//! The module file reader takes the old program's JSON values.

use crate::modules::files::read_object;
use crate::modules::read_json_quiet;

#[test]
fn read_object_reads_python_only_values() {
    let dir = std::env::temp_dir().join(format!("gp-json-readers-mod-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("module.json");
    std::fs::write(
        &path,
        r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#,
    )
    .unwrap();
    assert!(read_object(&path).is_some());
    assert!(read_json_quiet(&path).contains_key("a"));
    let _ = std::fs::remove_dir_all(&dir);
}
