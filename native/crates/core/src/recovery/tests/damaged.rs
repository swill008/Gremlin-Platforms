// SPDX-License-Identifier: GPL-3.0-only

//! The damaged-file study's recovery copy faults (findings/q3b-damaged-files.md R1, R2), each
//! from its smallest file (testdata/q3b_r*.json), on the real files.
use super::*;
use std::sync::atomic::AtomicUsize;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const R0: &[u8] = include_bytes!("../testdata/q3b_r0_good_copy.json");
const R1: &[u8] = include_bytes!("../testdata/q3b_r1_copy_with_bom.json");
const R2: &[u8] = include_bytes!("../testdata/q3b_r2_copy_latin1_byte.json");

/// The profile the study's copies are of.
const SEED: &str = "C:\\Users\\q3b\\Documents\\Gremlin\\profiles\\seed.xml";

/// A recovery folder of its own and a keeper on the real files there.
fn on_disk() -> (PathBuf, ProfileRecovery) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("gremlin_recovery_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let keeper = ProfileRecovery::new(dir.clone(), Box::new(StdFs), Arc::new(clock()), CWD)
        .with_offset(UtcOffset::UTC);
    (dir, keeper)
}

/// The crash's copy of SEED holds exactly `data`.
fn crashed_with(keeper: &ProfileRecovery, data: &[u8]) -> PathBuf {
    let file = keeper.file_for(Some(SEED));
    std::fs::write(&file, data).unwrap();
    file
}

/// R1 (the lead: "the recovery reader accepts a BOM"): the good copy with a BOM in front is
/// offered and restores whole, with no warning. Old code: no offer, and nothing said.
#[test]
fn a_copy_with_a_bom_is_offered_and_restores_whole() {
    let (dir, mut keeper) = on_disk();
    for (name, data) in [("R0", R0), ("R1", R1)] {
        crashed_with(&keeper, data);
        let offer = keeper.offer_for(Some(SEED)).expect(name);
        assert_eq!(offer.name, "seed.xml");
        assert_eq!(offer.saved_at, "2026-12-24T10:00:00");
        assert_eq!(offer.warning, None, "{name}");
        let restored = keeper.restore(Some(SEED), None, None).expect(name);
        assert!(restored.xml.contains("<mode>Caf\u{e9}</mode>"), "{name}");
        keeper.forget_session();
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// R1 (the lead: "With bad UTF-8, the copy is still OFFERED, with F8's warning"): the copy with
/// the mode name written as Latin-1 is offered with the shared sentence and restores whole, the
/// byte read as U+FFFD. Old code: no offer, and nothing said.
#[test]
fn a_copy_with_a_byte_that_isnt_utf8_is_offered_with_the_shared_warning() {
    let (dir, mut keeper) = on_disk();
    crashed_with(&keeper, R2);
    let offer = keeper.offer_for(Some(SEED)).expect("offered");
    assert_eq!(
        offer.warning.as_deref(),
        Some(crate::error::CHARACTERS_REPLACED_SENTENCE)
    );
    let restored = keeper.restore(Some(SEED), None, None).expect("restored");
    assert!(restored.xml.contains("<mode>Caf\u{fffd}</mode>"));
    assert!(restored.xml.contains("<mode>Default</mode>"));
    let _ = std::fs::remove_dir_all(dir);
}

const R3: &[u8] = include_bytes!("../testdata/q3b_r3_copy_cut_short.json");

fn logged(text: &str) -> bool {
    crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains(text))
}

/// Where R2 keeps an unreadable copy of SEED (the test clock: 2026-12-11 10:30:00 UTC).
fn kept_aside(dir: &Path, keeper: &ProfileRecovery) -> PathBuf {
    let key = keeper.file_for(Some(SEED));
    let stem = key.file_stem().unwrap().to_string_lossy().into_owned();
    dir.join(format!("{stem} (couldn't be read 2026-12-11 103000).json"))
}

/// R2 (the lead: "An unreadable copy is kept aside, renamed '<name> (couldn't be read <date
/// time>).json' in the same folder, and named in a log line and in the start's recovery dialog
/// ('A recovery copy couldn't be read and was kept as <file>.'). It is never written over."):
/// the copy cut in half is not offered, is kept aside when the offer is asked for, said once,
/// and the next keep writes a new copy beside it. Old code: no word, and the keep wrote over it.
#[test]
fn an_unreadable_copy_is_kept_aside_and_said() {
    crate::log::tests::test_log();
    let (dir, mut keeper) = on_disk();
    let file = crashed_with(&keeper, R3);
    assert!(keeper.offer_for(Some(SEED)).is_none());
    let aside = kept_aside(&dir, &keeper);
    assert_eq!(std::fs::read(&aside).unwrap(), R3);
    assert!(!file.exists());
    let said = format!(
        "A recovery copy couldn't be read and was kept as {}.",
        aside.display()
    );
    assert_eq!(keeper.take_set_aside(), std::slice::from_ref(&said));
    assert!(keeper.take_set_aside().is_empty(), "said once");
    assert!(logged(&said));
    keeper.tick(
        1,
        1,
        Some(SEED),
        || "<profile>new</profile>".into(),
        Some("<profile/>"),
    );
    assert!(std::fs::read_to_string(&file).unwrap().contains("new"));
    assert_eq!(std::fs::read(&aside).unwrap(), R3, "never written over");
    let _ = std::fs::remove_dir_all(dir);
}

/// R2 with no offer asked first: the keep itself keeps the unreadable copy aside before it
/// writes. And when that name is taken, nothing is renamed and nothing is written over.
#[test]
fn the_keep_never_writes_over_an_unreadable_copy() {
    let (dir, mut keeper) = on_disk();
    let file = crashed_with(&keeper, R3);
    keeper.tick(
        1,
        1,
        Some(SEED),
        || "<profile>new</profile>".into(),
        Some("<profile/>"),
    );
    let aside = kept_aside(&dir, &keeper);
    assert_eq!(std::fs::read(&aside).unwrap(), R3);
    assert!(std::fs::read_to_string(&file).unwrap().contains("new"));
    assert_eq!(keeper.take_set_aside().len(), 1);
    // The name taken: the copy stays where it is, unwritten.
    let (dir2, mut keeper2) = on_disk();
    let file2 = crashed_with(&keeper2, R3);
    let aside2 = kept_aside(&dir2, &keeper2);
    std::fs::write(&aside2, b"taken").unwrap();
    assert!(keeper2.offer_for(Some(SEED)).is_none());
    keeper2.tick(
        1,
        1,
        Some(SEED),
        || "<profile>new</profile>".into(),
        Some("<profile/>"),
    );
    assert_eq!(std::fs::read(&file2).unwrap(), R3);
    assert_eq!(std::fs::read(&aside2).unwrap(), b"taken");
    assert!(keeper2.take_set_aside().is_empty());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

/// R1, the keep (the lead: "The keep never writes over a copy that hasn't been offered or
/// deliberately set aside", with question 2 (a)): a crash's good copy that was never offered
/// is kept aside as "<name> (kept <date time>).json", said in the log and the dialog, before
/// the keep writes this session's copy; one that was offered (Not now) is replaced, as before.
/// Old code: the keep wrote over the copy nobody was shown.
#[test]
fn the_keep_never_writes_over_a_copy_that_was_never_offered() {
    let (dir, mut keeper) = on_disk();
    let file = crashed_with(&keeper, R0);
    keeper.tick(
        1,
        1,
        Some(SEED),
        || "<profile>new</profile>".into(),
        Some("<profile/>"),
    );
    let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
    let aside = dir.join(format!("{stem} (kept 2026-12-11 103000).json"));
    assert_eq!(std::fs::read(&aside).unwrap(), R0);
    assert!(std::fs::read_to_string(&file).unwrap().contains("new"));
    assert_eq!(
        keeper.take_set_aside(),
        [format!("A recovery copy was kept as {}.", aside.display())]
    );
    // Offered (and put off with Not now): this session's edits replace it, as 04 S94's keep does.
    let (dir2, mut keeper2) = on_disk();
    let file2 = crashed_with(&keeper2, R0);
    assert!(keeper2.offer_for(Some(SEED)).is_some());
    keeper2.tick(
        1,
        1,
        Some(SEED),
        || "<profile>new</profile>".into(),
        Some("<profile/>"),
    );
    assert!(std::fs::read_to_string(&file2).unwrap().contains("new"));
    assert_eq!(std::fs::read_dir(&dir2).unwrap().count(), 1);
    assert!(keeper2.take_set_aside().is_empty());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}
