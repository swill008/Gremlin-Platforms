// SPDX-License-Identifier: GPL-3.0-only

//! Pack bytes: writing Python's packs again gives its bytes.

use super::*;

const PACKS: &str =
    include_str!("../../../../../../test/golden_files/pack_backend_expected.json");

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// The date and time of a pack's first entry, as the zip header holds them.
fn first_stamp(pack: &[u8]) -> zip::DateTime {
    let time = u16::from_le_bytes([pack[10], pack[11]]);
    let date = u16::from_le_bytes([pack[12], pack[13]]);
    zip::DateTime::try_from_msdos(date, time).unwrap()
}

/// J2W8-PACK-SIZE and RUST-GTEMPLATE-WIRE: writing the members of the packs Python's
/// `ZipFile.writestr` made, with the stamp Python wrote, gives Python's bytes (the
/// C zlib deflate, header fields, `external_attr`, central directory).
#[test]
fn writing_a_pythons_pack_again_gives_its_bytes() {
    let golden: Value = serde_json::from_str(PACKS).unwrap();
    let packs = golden["packs"].as_object().unwrap();
    assert!(packs.len() >= 3);
    for (name, hex) in packs {
        let pack = unhex(hex.as_str().unwrap());
        let members = PackMembers::read(&pack).unwrap();
        let again = members.write_at(first_stamp(&pack)).unwrap();
        assert_eq!(again, pack, "pack {name}");
    }
}

/// `write` stamps the call time (the local time of now), not 1980.
#[test]
fn write_stamps_the_call_time() {
    let members = PackMembers {
        members: vec![("a.json".to_owned(), b"{}".to_vec())],
    };
    let now = zip::DateTime::default();
    let bytes = members.write().unwrap();
    let stamp = first_stamp(&bytes);
    assert_ne!(stamp, now);
    assert!(stamp.year() >= 2026);
}
