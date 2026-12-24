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

const H3: &[u8] = include_bytes!("../testdata/q3b_h3_wrong_type_line.jsonl");

fn logged(text: &str) -> bool {
    crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains(text))
}

/// H3 (the lead: "KEEP the lines the clean-up couldn't read, as 08 S21 says (skipped, not
/// deleted), with one log line per file naming the count. Nothing deleted."): the entry whose
/// `at` is text is not listed, and when the clean-up writes the file again for another entry it
/// is written back byte for byte, in its place, with a line saying so; a line cut short at the
/// end (a crash) stays too. Old code: the clean-up deleted both, and nothing said so.
#[test]
fn the_clean_up_keeps_the_lines_it_couldnt_read_and_says_so() {
    crate::log::tests::test_log();
    let (h, _, dir, _) = setup(FakeHost::default());
    let cut = b"{\"id\": \"cut0\", \"at\": 17800";
    put(&dir, "profile", &[OLD_LINE, H3, cut].concat());
    assert_eq!(ids(&h.entries(None)), ["aaaa0000aaaa0000", "old0"]);
    h.prune_with(1000.0, Limit::Int(1 << 30)).unwrap();
    let file = std::fs::read(dir.join("profile.jsonl")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&file),
        String::from_utf8_lossy(&[H3, cut].concat())
    );
    let shown = h.files.area_file("profile");
    assert!(logged(&format!(
        "History: 2 lines in {shown} couldn't be read; they were kept."
    )));
    // Read again: the same entry is listed, and a clean-up with nothing to drop leaves it all.
    assert_eq!(ids(&h.entries(None)), ["aaaa0000aaaa0000"]);
    h.prune_with(1000.0, Limit::Int(1 << 30)).unwrap();
    assert_eq!(
        std::fs::read(dir.join("profile.jsonl")).unwrap(),
        [H3, cut].concat()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// H3, "Nothing deleted": a kept copy (a picture) that only a line the clean-up couldn't read
/// names stays, so the kept line still has it. Old code: the line went, and its picture with it.
#[test]
fn a_kept_copy_only_an_unread_line_names_stays() {
    let (first, host, dir, clock) = setup(FakeHost::default());
    let name = first.keep_file(b"a picture", "map.png");
    assert!(!name.is_empty());
    // The next session: nothing of this session holds the copy.
    let h = History::new(Box::new(FolderFiles::new(&dir)), host, clock);
    let unread = format!(
        "{{\"id\": \"bad0\", \"at\": \"1780000030\", \"area\": \"profile\", \"after\": {{\"keptFile\": \"{name}\"}}}}\n"
    );
    put(&dir, "profile", &[OLD_LINE, unread.as_bytes()].concat());
    h.prune_with(1000.0, Limit::Int(1 << 30)).unwrap();
    assert!(h.files.kept_list().iter().any(|(n, _)| *n == name));
    assert_eq!(
        std::fs::read(dir.join("profile.jsonl")).unwrap(),
        unread.as_bytes()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A whole-profile entry whose "after" side holds `text`, for the profile `profiles/seed.xml`.
fn whole_profile_entry(h: &History, text: &str) -> String {
    h.record(
        "profile",
        "Saved seed.xml",
        serde_json::json!({"profile": "profiles/seed.xml", "profileName": "seed.xml"}),
        Value::Null,
        serde_json::json!({"packed": crate::stores::history_pack_text(text)}),
        "save",
    )
}

/// Post-C batch 2 (Q3c's HP2 and HP3; the lead: "A whole-profile copy the program can't open is
/// not written. Restore refuses with the reason, instead of writing it and telling the user to
/// open it."): a kept profile cut short, and one marked version "17.0", are not written, and the
/// Restore says why in the words File › Load Profile uses. Old code: both were written as
/// "Written as ... Open it with File › Load Profile.", and neither opened.
#[test]
fn a_whole_profile_copy_the_program_cant_open_is_not_written() {
    let (h, host, dir, _) = setup(FakeHost::default());
    for (text, reason) in [
        (
            include_str!("../testdata/q3c_hp2_snapshot_cut_short.xml"),
            crate::profile_model::ProfileModel::load_python(
                include_str!("../testdata/q3c_hp2_snapshot_cut_short.xml"),
                None,
                &Default::default(),
            )
            .expect_err("the kept text doesn't open")
            .to_string(),
        ),
        // V3c (the lead): the reader's whole reason, as File › Load Profile gives it.
        (
            include_str!("../testdata/q3c_hp3_snapshot_version_17_0.xml"),
            "A setting isn't a number: '17.0' isn't a whole number".to_owned(),
        ),
    ] {
        let id = whole_profile_entry(&h, text);
        let r = h.restore(&id, "after", false);
        assert!(!r.ok, "{r:?}");
        assert_eq!(r.message, format!("It couldn't be restored: {reason}"));
        assert!(lock(&host.written).is_empty(), "nothing is written");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The control: a kept profile that opens is written, as before.
#[test]
fn a_whole_profile_copy_that_opens_is_written() {
    let (h, host, dir, _) = setup(FakeHost::default());
    let text = include_str!("../testdata/q3c_h_open_profile.xml");
    let id = whole_profile_entry(&h, text);
    let r = h.restore(&id, "after", false);
    assert!(r.ok, "{r:?}");
    assert!(r.message.starts_with("Written as "), "{}", r.message);
    assert_eq!(lock(&host.written).len(), 1);
    assert_eq!(lock(&host.written)[0].1, text);
    let _ = std::fs::remove_dir_all(dir);
}

/// V3b (rv4-N3; the lead: "one refusal sentence, not two stacked; keep the reader's own
/// reason"): Q3c's HP1 (a version 17 body marked 16, which the converter leaves alone by its
/// shape) is refused in one sentence, the reader's own reason after "It couldn't be restored:".
/// Old code: "It couldn't be restored: The profile can't be used: This file says ...".
#[test]
fn a_refused_whole_profile_copy_says_one_refusal_with_the_readers_own_reason() {
    let (h, host, dir, _) = setup(FakeHost::default());
    let id = whole_profile_entry(
        &h,
        include_str!("../testdata/q3c_hp1_snapshot_v17_marked_16.xml"),
    );
    let r = h.restore(&id, "after", false);
    assert!(!r.ok, "{r:?}");
    assert_eq!(
        r.message,
        "It couldn't be restored: This file says version 16 but is already in the new layout."
    );
    assert!(lock(&host.written).is_empty(), "nothing is written");
    let _ = std::fs::remove_dir_all(dir);
}

/// A profile that opens, with a Startup Mode that isn't a mode and a mode listed twice: Open
/// writes a line to the system log for each.
const OPENS_WITH_LINES: &str = "<profile version=\"17\"><inputs/><settings><startup-mode>\
V3b not a mode</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
<library/><modes><mode>Default</mode><mode>V3b twice</mode><mode>V3b twice</mode></modes>\
</profile>";

/// The system log's lines that hold `text` (the process log; only distinctive text).
fn log_lines_with(text: &str) -> usize {
    crate::log::tests::test_log()
        .lines()
        .iter()
        .filter(|l| l.contains(text))
        .count()
}

/// V3b (rv4-N7): the Restore's check reads the copy only to see whether it opens, so the
/// system log doesn't get Open's lines for it; the copy is written. The control: opening the
/// same text writes them. Old code: the Restore wrote "Startup Mode 'V3b not a mode' isn't a
/// mode of this profile; ..." and "The mode 'V3b twice' is listed more than once; ...".
#[test]
fn the_restore_check_writes_no_open_lines_to_the_log() {
    let _ = crate::log::tests::test_log();
    let (h, host, dir, _) = setup(FakeHost::default());
    let id = whole_profile_entry(&h, OPENS_WITH_LINES);
    let r = h.restore(&id, "after", false);
    assert!(r.ok, "{r:?}");
    assert_eq!(lock(&host.written).len(), 1);
    assert_eq!(log_lines_with("V3b not a mode"), 0);
    assert_eq!(log_lines_with("'V3b twice' is listed more than once"), 0);
    let opened = crate::profile_model::ProfileModel::load_python(
        OPENS_WITH_LINES,
        None,
        &Default::default(),
    )
    .unwrap();
    assert_eq!(
        opened.load_warnings().len(),
        2,
        "{:?}",
        opened.load_warnings()
    );
    assert_eq!(log_lines_with("V3b not a mode"), 1);
    assert_eq!(log_lines_with("'V3b twice' is listed more than once"), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// V3b (rv4-N8): a group whose whole-profile part is refused stops there; the parts before it
/// stay restored, and the message says what they did before the refusal. Old code: only the
/// refusal was said, and the settings part's "Settings restored." was dropped.
#[test]
fn a_group_stopped_by_a_refused_profile_part_still_says_what_the_earlier_parts_did() {
    let (h, host, dir, _) = setup(FakeHost::default());
    let token = h.begin_group("Saved two things", "profile", None);
    h.record(
        "settings",
        "Changed an option",
        serde_json::json!({"keys": ["a/b/c"]}),
        serde_json::json!({"a/b/c": 1}),
        serde_json::json!({"a/b/c": 2}),
        "save",
    );
    whole_profile_entry(
        &h,
        include_str!("../testdata/q3c_hp1_snapshot_v17_marked_16.xml"),
    );
    h.end_group(&token);
    let group = h.entries(None)[0].clone();
    assert_eq!(str_of(&group, "kind"), "group");
    let r = h.restore(str_of(&group, "id"), "after", false);
    assert!(!r.ok, "{r:?}");
    assert_eq!(
        r.message,
        "Settings restored. It couldn't be restored: This file says version 16 but is already \
         in the new layout."
    );
    assert!(
        lock(&host.calls).iter().any(|c| c == "set a/b/c=2"),
        "{:?}",
        lock(&host.calls)
    );
    assert!(lock(&host.written).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}
