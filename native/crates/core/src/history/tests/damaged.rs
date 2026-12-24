// SPDX-License-Identifier: GPL-3.0-only

//! The damaged-file study's History faults (findings/q3b-damaged-files.md H1, H2, H3), each from
//! its smallest file (testdata/q3b_*.jsonl).
use super::*;

const H1: &[u8] = include_bytes!("../testdata/q3b_h1_two_entries_one_id.jsonl");

/// The area file `<area>.jsonl` in History's folder holds exactly `data`.
fn put(dir: &Path, area: &str, data: &[u8]) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("{area}.jsonl")), data).unwrap();
}

fn ids(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .map(|e| str_of(e, "id").to_string())
        .collect()
}

/// H1 (the lead: "the same fresh-id rule on read, so Restore always acts on the row it shows"):
/// two entries share one id; the first in the file keeps it, the other is given a fresh one, the
/// same on every read, and each row's Restore writes its own copy. Old code: both rows had the
/// id, and the older row's Restore wrote the newer row's copy (mode "Second").
#[test]
fn two_entries_with_one_id_each_restore_their_own_version() {
    let (h, host, dir, _) = setup(FakeHost::default());
    put(&dir, "profile", H1);
    let rows = h.entries(None);
    assert_eq!(rows.len(), 2);
    let (newer, older) = (
        str_of(&rows[0], "id").to_string(),
        str_of(&rows[1], "id").to_string(),
    );
    assert_eq!(
        older, "aaaa0000aaaa0000",
        "the first in the file keeps its id"
    );
    assert_ne!(newer, older);
    assert_eq!(newer.len(), 32);
    assert_eq!(
        ids(&h.entries(None)),
        ids(&rows),
        "the same ids on every read"
    );
    assert_eq!(ids(&h.entries(Some("profile"))), ids(&rows));
    for (id, mine, other) in [(&older, "First", "Second"), (&newer, "Second", "First")] {
        let r = h.restore(id, "after", true);
        assert!(r.ok, "{r:?}");
        let text = lock(&host.written).last().unwrap().1.clone();
        assert!(text.contains(mine) && !text.contains(other), "{id}: {text}");
    }
    // The file itself is not changed by the read.
    let file = std::fs::read(dir.join("profile.jsonl")).unwrap();
    assert!(file.starts_with(H1));
    let _ = std::fs::remove_dir_all(dir);
}
