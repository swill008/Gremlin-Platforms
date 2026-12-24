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

const H2: &[u8] = include_bytes!("../testdata/q3b_h2_latin1_byte_in_a_title.jsonl");

/// An entry the clean-up drops for its age (older than `oldest = 1000.0`).
const OLD_LINE: &[u8] =
    b"{\"id\": \"old0\", \"at\": 1.0, \"area\": \"profile\", \"title\": \"Old\"}\n";

/// H2 (the lead: "The clean-up rewrites a line it read with a replaced character byte for byte,
/// from the original bytes, never with U+FFFD"): the title's Latin-1 byte stays as it was when
/// the clean-up rewrites the file for another entry. Old code: the line was written again from
/// what was read, with U+FFFD in place of the byte (and in the program's own spacing).
#[test]
fn the_clean_up_writes_a_line_with_a_replaced_character_from_its_own_bytes() {
    let (h, _, dir, _) = setup(FakeHost::default());
    put(&dir, "profile", &[OLD_LINE, H2].concat());
    let rows = h.entries(None);
    assert_eq!(rows.len(), 2);
    assert_eq!(str_of(&rows[0], "title"), "Saved Caf\u{FFFD}.xml");
    h.prune_with(1000.0, Limit::Int(1 << 30)).unwrap();
    let file = std::fs::read(dir.join("profile.jsonl")).unwrap();
    assert_eq!(String::from_utf8_lossy(&file), String::from_utf8_lossy(H2));
    assert_eq!(file, H2, "the line is written byte for byte");
    // The snapshot trim never writes it again either: such a line stays whole.
    let rows = h.entries(None);
    assert_eq!(ids(&rows), ["aaaa0000aaaa0000"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// H2, the snapshot trim: a whole-profile entry past the newest [`SNAPSHOTS`] loses its copy at
/// the clean-up, but one read with a replaced character is never written again, so it stays
/// whole, byte for byte. Old code: its copy was cut and the line written with U+FFFD.
#[test]
fn a_line_with_a_replaced_character_is_never_trimmed() {
    let save = |n: usize| {
        let mut e = Entry::new();
        e.insert("id".into(), format!("e{n}").into());
        e.insert("at".into(), (1000.0 + n as f64).into());
        e.insert("area".into(), "profile".into());
        e.insert("kind".into(), "profile".into());
        e.insert("title".into(), "Saved P".into());
        e.insert("subject".into(), serde_json::json!({"profile": "P.xml"}));
        e.insert("after".into(), serde_json::json!({"packed": "x"}));
        history_line(&e).into_bytes()
    };
    // The oldest save, with a Latin-1 byte in its title.
    let mut data = save(0);
    let at = data.windows(7).position(|w| w == b"Saved P").unwrap();
    data.splice(at + 5..at + 6, [0xE9u8]);
    for n in 1..=SNAPSHOTS {
        data.extend(save(n));
    }
    assert!(matches!(
        prune_area(&data, 0.0, Limit::Int(1 << 30)),
        PruneStep::Same(_)
    ));
}

/// H2, the read (the lead: "the F8 warning on read"): a History file read with a replaced
/// character gives the shared sentence for the window to show; a clean one gives none. Old
/// code: nothing said it.
#[test]
fn a_file_read_with_a_replaced_character_gives_the_shared_warning() {
    let (h, _, dir, _) = setup(FakeHost::default());
    put(&dir, "profile", OLD_LINE);
    assert_eq!(h.entries(None).len(), 1);
    assert_eq!(h.read_warning(), None);
    put(&dir, "settings", H2);
    assert_eq!(h.entries(None).len(), 2);
    assert_eq!(
        h.read_warning(),
        Some(crate::error::CHARACTERS_REPLACED_SENTENCE)
    );
    // The file put right: no warning any more.
    put(&dir, "settings", OLD_LINE);
    assert_eq!(h.entries(None).len(), 2);
    assert_eq!(h.read_warning(), None);
    let _ = std::fs::remove_dir_all(dir);
}
