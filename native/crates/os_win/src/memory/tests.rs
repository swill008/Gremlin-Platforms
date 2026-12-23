// SPDX-License-Identifier: GPL-3.0-only

//! Parsers and sums with fakes, plus reads of this test program's own memory (what the
//! sampler would read of the real program). Every test fails today because `memory` does not
//! exist; the real reads also fail on a wrong read (numbers of 0, a missing exe, a driver
//! list that changes).

use super::*;
use gremlin_core::trace_memory::HeapMemory;

fn row(name: &str, value: i64) -> (String, i64) {
    (name.to_string(), value)
}

// ---- graphics counters ----

#[test]
fn instance_names_give_the_process_and_the_adapter() {
    assert_eq!(
        gpu::parse_instance("pid_1234_luid_0x00000000_0x0000A1B2_phys_0"),
        Some((1234, (0, 0xA1B2)))
    );
    assert_eq!(
        gpu::parse_instance("pid_7_luid_0x00000001_0xFFFFFFFF_phys_1"),
        Some((7, (1, u32::MAX)))
    );
    for bad in [
        "",
        "_Total",
        "pid_x_luid_0x0_0x1",
        "pid_5_luid_1_2",
        "pid_5",
    ] {
        assert_eq!(gpu::parse_instance(bad), None, "{bad}");
    }
}

#[test]
fn only_this_process_counts_and_physical_adapters_add_up() {
    let dedicated = [
        row("pid_10_luid_0x00000000_0x0000AAAA_phys_0", 100),
        row("pid_10_luid_0x00000000_0x0000AAAA_phys_1", 50),
        row("pid_11_luid_0x00000000_0x0000AAAA_phys_0", 9_999),
        row("pid_10_luid_0x00000000_0x0000BBBB_phys_0", -5),
    ];
    let shared = [row("pid_10_luid_0x00000000_0x0000AAAA_phys_0", 7)];
    let usage = gpu::own_usage(10, &dedicated, &shared);
    assert_eq!(
        usage,
        vec![
            gpu::Usage {
                luid: (0, 0xAAAA),
                dedicated: 150,
                shared: 7
            },
            gpu::Usage {
                luid: (0, 0xBBBB),
                dedicated: 0,
                shared: 0
            },
        ]
    );
}

#[test]
fn cards_with_one_name_add_up_and_the_biggest_comes_first() {
    let usage = [
        gpu::Usage {
            luid: (0, 1),
            dedicated: 10,
            shared: 1,
        },
        gpu::Usage {
            luid: (0, 2),
            dedicated: 500,
            shared: 2,
        },
        gpu::Usage {
            luid: (0, 3),
            dedicated: 5,
            shared: 3,
        },
    ];
    let mut names = |luid: gpu::Luid| match luid.1 {
        2 => "NVIDIA GeForce RTX 4090".to_string(),
        _ => "AMD Radeon".to_string(),
    };
    let cards = gpu::per_card(&usage, &mut names);
    let shown: Vec<(&str, u64, u64)> = cards
        .iter()
        .map(|c| (c.card.as_str(), c.dedicated_bytes, c.shared_bytes))
        .collect();
    assert_eq!(
        shown,
        vec![("NVIDIA GeForce RTX 4090", 500, 2), ("AMD Radeon", 15, 4)]
    );
    assert_eq!(
        gpu::unknown_card_name((0, 0xA1B2)),
        "graphics card 0x00000000_0x0000A1B2"
    );
}

// ---- drivers ----

#[test]
fn driver_files_name_their_vendor_once_in_load_order() {
    assert_eq!(drivers::vendor_of("nvwgf2umx.dll"), Some("NVIDIA"));
    assert_eq!(drivers::vendor_of("ATIDXX64.DLL"), Some("AMD"));
    assert_eq!(drivers::vendor_of("igd10iumd64.dll"), Some("Intel"));
    assert_eq!(drivers::vendor_of("kernel32.dll"), None);
    assert_eq!(drivers::vendor_of("d3d11.dll"), None);
    let list = [
        "a.exe",
        "atidxx64.dll",
        "nvwgf2umx.dll",
        "amdxc64.dll",
        "nvd3dumx.dll",
    ];
    assert_eq!(drivers::vendors_of(list), vec!["AMD", "NVIDIA"]);
}

// ---- breakdown ----

fn region(alloc_base: usize, size: u64, kind: walk::Kind) -> walk::Region {
    walk::Region {
        alloc_base,
        size,
        kind,
    }
}

#[test]
fn the_tally_adds_up_to_the_committed_total_and_lists_the_largest_files() {
    let mut tally = walk::Tally::default();
    let mut asked: Vec<usize> = Vec::new();
    let mut name_of = |base: usize| {
        asked.push(base);
        match base {
            0x1000 => Some("gremlin_platforms.exe".to_string()),
            0x2000 => Some("Qt6Quick.dll".to_string()),
            _ => None,
        }
    };
    tally.add(&region(0x10, 300, walk::Kind::Private), &mut name_of);
    tally.add(&region(0x1000, 120, walk::Kind::Image), &mut name_of);
    tally.add(&region(0x1000, 80, walk::Kind::Image), &mut name_of);
    tally.add(&region(0x2000, 150, walk::Kind::Image), &mut name_of);
    tally.add(&region(0x3000, 40, walk::Kind::Mapped), &mut name_of);
    let heaps = vec![HeapMemory {
        process_heap: true,
        committed_bytes: 9,
        allocated_bytes: 5,
    }];
    let b = tally.finish(1.5, 1, heaps);
    assert_eq!(
        (
            b.private_bytes,
            b.mapped_bytes,
            b.image_bytes,
            b.committed_bytes,
            b.regions
        ),
        (300, 40, 350, 690, 5)
    );
    assert_eq!(
        b.committed_bytes,
        b.private_bytes + b.mapped_bytes + b.image_bytes
    );
    // One file only (top 1): the exe's two regions add up to 200, more than Qt6Quick's 150.
    assert_eq!(b.files.len(), 1);
    assert_eq!(
        (b.files[0].file.as_str(), b.files[0].committed_bytes),
        ("gremlin_platforms.exe", 200)
    );
    assert_eq!(b.heaps.len(), 1);
    // Each allocation was asked once, private regions never.
    asked.sort_unstable();
    assert_eq!(asked, vec![0x1000, 0x2000, 0x3000]);
}

#[test]
fn nt_paths_end_in_their_file_name() {
    assert_eq!(
        walk::file_name_of("\\Device\\HarddiskVolume3\\Apps\\Qt6Quick.dll"),
        "Qt6Quick.dll"
    );
    assert_eq!(walk::file_name_of("plain.dll"), "plain.dll");
}

// ---- process numbers ----

#[test]
fn cpu_seconds_and_age_come_from_100_ns_ticks() {
    assert!((cpu_seconds_of(15_000_000, 5_000_000) - 2.0).abs() < 1e-9);
    assert!((uptime_seconds(1_000, 1_000 + 30_000_000) - 3.0).abs() < 1e-9);
    assert_eq!(uptime_seconds(0, 5), 0.0);
    assert_eq!(uptime_seconds(10, 5), 0.0);
}

// ---- this program's own memory (S215, S217) ----

#[test]
fn the_process_read_has_real_numbers_that_follow_an_allocation() {
    let reader = WindowsMemory::new();
    let before = reader.process().expect("process read");
    assert!(before.private_bytes > 0 && before.private_ram_bytes > 0);
    assert!(before.working_set_bytes >= before.private_ram_bytes);
    assert!(before.threads >= 1 && before.handles > 0 && before.cpu_count >= 1);
    assert!(before.cpu_seconds >= 0.0 && before.uptime_s >= 0.0);

    // 64 MiB written to, so it is committed and in RAM; other tests may free memory at the
    // same time, so only half of it is required.
    let block = vec![1u8; 64 * 1024 * 1024];
    let held = std::hint::black_box(&block);
    assert_eq!(held[block.len() - 1], 1);
    let after = reader.process().expect("process read");
    assert!(
        after.private_bytes >= before.private_bytes + 32 * 1024 * 1024,
        "{} -> {}",
        before.private_bytes,
        after.private_bytes
    );
    drop(block);
}

#[test]
fn the_breakdown_adds_up_and_lists_this_program_and_its_heaps() {
    let reader = WindowsMemory::new();
    let b = reader.breakdown(100_000).expect("breakdown");
    assert!(b.private_bytes > 0 && b.image_bytes > 0 && b.regions > 0);
    assert_eq!(
        b.committed_bytes,
        b.private_bytes + b.mapped_bytes + b.image_bytes
    );
    let exe = std::env::current_exe().expect("exe");
    let exe_name = exe
        .file_name()
        .expect("name")
        .to_string_lossy()
        .to_lowercase();
    assert!(
        b.files.iter().any(|f| f.file.to_lowercase() == exe_name),
        "{exe_name} not in the files list"
    );
    assert!(b
        .files
        .windows(2)
        .all(|w| w[0].committed_bytes >= w[1].committed_bytes));
    assert_eq!(b.heaps.iter().filter(|h| h.process_heap).count(), 1);
    assert_eq!(reader.breakdown(3).expect("breakdown").files.len(), 3);
}

#[test]
fn reading_never_loads_a_graphics_driver_and_screens_have_names() {
    let reader = WindowsMemory::new();
    let before = drivers::loaded();
    let first = reader.process().expect("process read");
    let second = reader.process().expect("process read");
    let _ = reader.breakdown(10);
    let screens = reader.screen_cards();
    assert_eq!(before, drivers::loaded());
    assert_eq!(first.drivers, before);
    assert_eq!(second.drivers, before);
    assert!(screens.iter().all(|s| !s.screen.is_empty()));
    // The graphics counters either work (cards have names) or the reason is kept.
    if reader.graphics_unavailable().is_none() {
        assert!(first.graphics.iter().all(|c| !c.card.is_empty()));
    }
}

// ---- process creation time (01 S230) ----

#[test]
fn file_time_converts_to_system_time() {
    // Fails today: `system_time_of` and `process_created` do not exist.
    assert_eq!(system_time_of(0), None);
    assert_eq!(system_time_of(UNIX_EPOCH_TICKS - 1), None);
    assert_eq!(
        system_time_of(UNIX_EPOCH_TICKS),
        Some(std::time::UNIX_EPOCH)
    );
    assert_eq!(
        system_time_of(UNIX_EPOCH_TICKS + 10_000_000),
        Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1))
    );
}

#[test]
fn own_process_was_created_before_now() {
    // Fails today: `process_created` does not exist.
    let created = process_created().expect("creation time is readable");
    assert!(created <= gremlin_core::clock::Clock::now(&gremlin_core::clock::SystemClock));
}
