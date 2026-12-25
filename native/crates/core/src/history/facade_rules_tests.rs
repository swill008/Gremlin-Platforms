// SPDX-License-Identifier: GPL-3.0-only

//! The clean-up and Clear History file-text rules.
use super::*;

const NOW: f64 = 1_765_000_000.25;

fn line(id: &str, at: f64, extra: &str) -> String {
    format!("{{\"id\": \"{id}\", \"at\": {at:?}, \"area\": \"settings\"{extra}}}\n")
}

#[test]
fn prune_area_drops_old_entries_keeps_cleared_and_names_kept_files() {
    let text = [
        line("old", NOW - 100.0 * 86_400.0, ""),
        line("cleared", 1.0, ", \"kind\": \"cleared\""),
        line("new", NOW - 1.0, ", \"after\": {\"keptFile\": \"a.png\"}"),
    ]
    .concat();
    let oldest = NOW - 90.0 * 86_400.0;
    match prune_area(&text, oldest, Limit::Int(20 * 1024 * 1024)) {
        PruneStep::Write(new, needed) => {
            assert_eq!(
                String::from_utf8(new).unwrap(),
                [
                    line("cleared", 1.0, ", \"kind\": \"cleared\""),
                    line("new", NOW - 1.0, ", \"after\": {\"keptFile\": \"a.png\"}")
                ]
                .concat()
            );
            assert_eq!(needed, HashSet::from(["a.png".to_string()]));
        }
        other => panic!("{other:?}"),
    }
    let kept = line("new", NOW - 1.0, "");
    assert!(matches!(
        prune_area(&kept, oldest, Limit::Int(20 * 1024 * 1024)),
        PruneStep::Same(_)
    ));
}

#[test]
fn prune_area_fits_a_float_limit_oldest_first() {
    let text: String = (0..4)
        .map(|i| {
            line(
                &format!("e{i}"),
                NOW + f64::from(i),
                &format!(", \"pad\": \"{}\"", "x".repeat(100)),
            )
        })
        .collect();
    let each = text.len() / 4;
    let limit = Limit::Float(each as f64 * 2.5);
    match prune_area(&text, 0.0, limit) {
        PruneStep::Write(new, _) => assert_eq!(
            new.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count(),
            2
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_lone_surrogate_fails_where_python_encodes() {
    let text = format!(r#"{{"id": "r", "at": {NOW:?}, "title": "lone \ud800"}}"#) + "\n";
    match prune_area(&text, 0.0, Limit::Int(1 << 20)) {
        PruneStep::Fail(e) => {
            assert_eq!((e.start, e.end), (48, 49));
            assert_eq!(
                e.text(),
                r"'utf-8' codec can't encode character '\ud800' in position 48: surrogates not allowed"
            );
        }
        other => panic!("{other:?}"),
    }
    let two = concat!(
        r#"{"id": "r", "kind": "cleared", "t": "\udc00\udc01"}"#,
        "\n"
    );
    let e = clear_area(two).unwrap_err();
    assert_eq!(e.end - e.start, 2);
    assert!(e.text().contains("characters in position"));
}

#[test]
fn clear_area_keeps_only_cleared_entries() {
    let text = [
        line("a", 1.0, ""),
        line("c", 2.0, ", \"kind\": \"cleared\""),
    ]
    .concat();
    assert_eq!(
        clear_area(&text).unwrap(),
        Some(line("c", 2.0, ", \"kind\": \"cleared\""))
    );
    assert_eq!(clear_area(&line("a", 1.0, "")).unwrap(), None);
    assert_eq!(clear_area("").unwrap(), None);
}

#[test]
fn kept_names_and_whole_copies() {
    let data = b"picture";
    let name = format!("{}.png", hex::encode(Sha1::digest(data)));
    assert!(named_by_content(&name) && kept_copy_whole(&name, data));
    assert!(!kept_copy_whole(&name, b"changed"));
    assert!(!named_by_content("plain.png") && kept_copy_whole("plain.png", b""));
    assert!(is_kept_copy_name(&name) && !is_kept_copy_name("own notes.txt"));
    assert!(!is_kept_copy_name(&format!(
        "{}.toolongextension",
        "f".repeat(40)
    )));
}
