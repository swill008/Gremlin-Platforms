// SPDX-License-Identifier: GPL-3.0-only

//! The file-only batch reads through the one decoder (04, new encoding statement; answer 13 a).

use super::*;

/// The lead's call under the answer 13 a: `DiskProfiles` (a headless run's batch) never writes
/// back a profile whose read replaced characters; it names it with the shared sentence and the
/// other file goes on. Fails on the old code: the file was saved with U+FFFD for the byte.
#[test]
fn a_disk_batch_never_writes_back_a_profile_whose_read_replaced_characters() {
    let dir = Dir::new();
    let (bad, good) = (dir.path("bad.xml"), dir.path("good.xml"));
    let bad_bytes: Vec<u8> = XML
        .replace("EmptyMode", "Empt@Mode")
        .bytes()
        .map(|b| if b == b'@' { 0xE9 } else { b })
        .collect();
    fs::write(&bad, &bad_bytes).unwrap();
    fs::write(&good, XML).unwrap();
    let mut change = |profile: &mut ProfileModel, _open: bool| {
        profile.add_mode("Added").unwrap();
        BatchAnswer::notes(Vec::new())
    };
    let result = DiskProfiles::default().batch(&[bad.clone(), good.clone()], "Copy", &mut change);
    assert_eq!(result.changed, vec![good.clone()]);
    assert_eq!(result.failed, vec![bad.clone()]);
    let said = format!(
        "bad.xml wasn't changed: {} It was left as it was.",
        crate::error::CHARACTERS_REPLACED_SENTENCE
    );
    assert!(result.warnings.contains(&said), "{:?}", result.warnings);
    assert_eq!(fs::read(&bad).unwrap(), bad_bytes, "the file is untouched");
}
