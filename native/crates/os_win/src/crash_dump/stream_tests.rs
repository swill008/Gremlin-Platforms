// SPDX-License-Identifier: GPL-3.0-only

//! 01 S234 and 13 S156: a dump holds the handle list and the memory-region list. Each test
//! fails on the old code because the old flags wrote neither stream (the crash test compiles
//! on the old code; the others use `write_dump_now` and `on_request_name`, which it lacks).

use super::tests::{run_child, temp_folder};
use super::*;

/// The `MINIDUMP_STREAM_TYPE` of the handle list (`HandleDataStream`).
const HANDLE_DATA_STREAM: u32 = 12;
/// The `MINIDUMP_STREAM_TYPE` of the memory-region list (`MemoryInfoListStream`).
const MEMORY_INFO_LIST_STREAM: u32 = 16;

/// The stream types in a minidump's directory: header `MDMP`, version, stream count and the
/// directory's offset, then one (type, size, offset) entry of three `u32` each.
fn stream_types(bytes: &[u8]) -> Vec<u32> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(&bytes[..4], b"MDMP", "a minidump file");
    let count = word(8) as usize;
    let directory = word(12) as usize;
    (0..count).map(|i| word(directory + i * 12)).collect()
}

fn assert_lists(bytes: &[u8]) {
    let types = stream_types(bytes);
    assert!(
        types.contains(&HANDLE_DATA_STREAM),
        "no handle list: {types:?}"
    );
    assert!(
        types.contains(&MEMORY_INFO_LIST_STREAM),
        "no memory-region list: {types:?}"
    );
}

#[test]
fn a_crash_dump_holds_the_handle_list_and_the_memory_region_list() {
    let folder = temp_folder("streams_crash");
    assert_eq!(run_child(&folder), Some(0xC000_0005_u32 as i32));
    let log = std::fs::read_to_string(folder.join(CRASH_LOG)).unwrap();
    let dump = log
        .lines()
        .next()
        .unwrap()
        .rsplit("minidump ")
        .next()
        .unwrap();
    assert_lists(&std::fs::read(folder.join(dump)).unwrap());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_dump_on_request_holds_both_lists_and_answers_its_size() {
    let folder = temp_folder("streams_now");
    let path = folder.join(on_request_name(&Stamp::now(), 1));
    let size = write_dump_now(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(size, bytes.len() as u64);
    assert_lists(&bytes);
    // A name that exists is never overwritten.
    assert!(write_dump_now(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap().len(), bytes.len());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_on_request_name_follows_the_crash_name_with_a_program_prefix() {
    let stamp = Stamp {
        year: 2026,
        month: 12,
        day: 2,
        hour: 9,
        minute: 5,
        second: 7,
    };
    assert_eq!(on_request_name(&stamp, 1), "program-20261202-090507.dmp");
    assert_eq!(on_request_name(&stamp, 2), "program-20261202-090507-2.dmp");
}
