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
