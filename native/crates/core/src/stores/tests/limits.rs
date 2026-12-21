// SPDX-License-Identifier: GPL-3.0-only

//! The reader's hard limits (08 S136-S138): a zip with too many parts is refused before any is
//! read, and a member that is bigger than its header says is refused, not read into memory.

use super::*;

fn head() -> Vec<u8> {
    br#"{"format": "gremlin-device", "version": 1}"#.to_vec()
}

fn le(at: &mut [u8], pos: usize, value: u32) {
    at[pos..pos + 4].copy_from_slice(&value.to_le_bytes());
}

fn u16_at(data: &[u8], pos: usize) -> usize {
    usize::from(u16::from_le_bytes([data[pos], data[pos + 1]]))
}

/// The zip with the size `name` declares (in both its headers) changed to `size`.
fn lie_about(mut zip: Vec<u8>, name: &str, size: u32) -> Vec<u8> {
    let mut at = 0;
    let mut done = false;
    while at + 46 <= zip.len() {
        if zip[at..at + 4] == *b"PK\x01\x02" {
            let len = u16_at(&zip, at + 28);
            if &zip[at + 46..at + 46 + len] == name.as_bytes() {
                let local =
                    u32::from_le_bytes([zip[at + 42], zip[at + 43], zip[at + 44], zip[at + 45]])
                        as usize;
                le(&mut zip, at + 24, size);
                le(&mut zip, local + 22, size);
                done = true;
            }
        }
        at += 1;
    }
    assert!(done, "{name} not found");
    zip
}

#[test]
fn a_zip_with_too_many_parts_is_refused_before_any_is_read() {
    let mut members = vec![("gmap.json".to_owned(), head())];
    members.extend((0..PACK_MAX_ENTRIES).map(|i| (format!("f{i}"), Vec::new())));
    let zip = PackMembers { members }.write().unwrap();
    assert_eq!(
        read_pack_problem(&zip).as_deref(),
        Some("This file has too many parts to read.")
    );
    let why = PackMembers::read(&zip).unwrap_err().to_string();
    assert!(why.contains("too many parts"), "{why}");
    let why = crate::search_index::pack_wires(&zip).unwrap_err();
    assert!(why.contains("too many parts"), "{why}");
    // As many as the limit allows is read.
    let ok = PackMembers {
        members: std::iter::once(("gmap.json".to_owned(), head()))
            .chain((1..PACK_MAX_ENTRIES).map(|i| (format!("f{i}"), Vec::new())))
            .collect(),
    }
    .write()
    .unwrap();
    assert_eq!(read_pack_problem(&ok), None);
}

#[test]
fn a_member_bigger_than_its_header_says_is_refused_by_every_reader() {
    let zip = PackMembers {
        members: vec![
            ("gmap.json".to_owned(), head()),
            ("sounds/big.wav".to_owned(), vec![0; 3 * 1024 * 1024]),
        ],
    }
    .write()
    .unwrap();
    assert_eq!(read_pack_problem(&zip), None);
    let lying = lie_about(zip, "sounds/big.wav", 10);
    assert!(read_pack_problem(&lying).is_some());
    assert!(PackMembers::read(&lying).is_err());
}
