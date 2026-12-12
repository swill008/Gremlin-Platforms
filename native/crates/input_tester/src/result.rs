// SPDX-License-Identifier: GPL-3.0-only

//! `result.json`: the tester's one written file (Python `gremlin/input_tester/result.py`,
//! contract item 6).

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::compare::Verdict;

pub const RESULT_NAME: &str = "result.json";

/// The result.json content, without the time it was written.
pub fn result_data(verdict: &Verdict) -> Value {
    let rows: Vec<Value> = verdict
        .rows
        .iter()
        .map(|row| {
            json!({
                "kind": row.kind,
                "name": row.name,
                "expect": row.expect,
                "seen": row.seen,
                "verdict": row.verdict,
            })
        })
        .collect();
    json!({
        "version": 1,
        "verdict": verdict.verdict,
        "summary": verdict.summary,
        "rows": rows,
        "steam": {
            "running": verdict.steam_running,
            "on_list": verdict.steam_on_list,
        },
    })
}

/// Writes `<tester_dir>/result.json` atomically (temp file + replace). `written` is the
/// local time `YYYY-MM-DDTHH:MM:SS`.
pub fn write_result(
    tester_dir: &Path,
    verdict: &Verdict,
    written: &str,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(tester_dir)?;
    let mut data = match result_data(verdict) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    data.insert("written".to_owned(), Value::String(written.to_owned()));
    let text = serde_json::to_string_pretty(&Value::Object(data)).map_err(std::io::Error::other)?;
    let target = tester_dir.join(RESULT_NAME);
    let tmp = tester_dir.join(format!(".result-{}.tmp", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.flush()?;
        file.sync_all()?;
        std::fs::rename(&tmp, &target)
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Row, Verdict, PLAIN_LINE};

    fn row(name: &str, expect: Option<&str>, seen: bool, verdict: &'static str) -> Row {
        Row {
            kind: "stick",
            name: name.to_owned(),
            expect: expect.map(str::to_owned),
            seen,
            verdict,
            key: String::new(),
            section: "YOUR CONTROLLERS",
            windows_name: String::new(),
            in_gremlin: String::new(),
            ids: String::new(),
            used: true,
            device: None,
            feeds: String::new(),
        }
    }

    fn verdict() -> Verdict {
        Verdict {
            verdict: "fail",
            summary: "programs can see 1 stick that should be hidden".to_owned(),
            rows: vec![
                row("Stick ✓", Some("hidden"), true, "bad"),
                row("Pad", None, false, ""),
            ],
            steam_running: true,
            steam_on_list: false,
            steam_warning: "",
            context: PLAIN_LINE.to_owned(),
        }
    }

    #[test]
    fn data_has_the_python_shape_and_order() {
        let v = result_data(&verdict());
        let keys: Vec<&str> = v
            .as_object()
            .map(|m| m.keys().map(String::as_str).collect())
            .unwrap_or_default();
        assert_eq!(keys, ["version", "verdict", "summary", "rows", "steam"]);
        assert_eq!(v["rows"][1]["expect"], Value::Null);
        assert_eq!(v["steam"], json!({"running": true, "on_list": false}));
    }

    #[test]
    fn written_file_is_indented_utf8_with_the_time_last() {
        let dir = std::env::temp_dir().join(format!("tester-result-{}", std::process::id()));
        let path = write_result(&dir, &verdict(), "2026-12-11T09:05:07").unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(text.starts_with("{\n  \"version\": 1,\n  \"verdict\": \"fail\","));
        assert!(text.contains("\"name\": \"Stick ✓\""));
        assert!(text
            .trim_end()
            .ends_with("\"written\": \"2026-12-11T09:05:07\"\n}"));
        assert!(!text.ends_with('\n'));
        // No temp file is left behind.
        let leftovers = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(Result::ok).count())
            .unwrap_or(0);
        assert_eq!(leftovers, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
