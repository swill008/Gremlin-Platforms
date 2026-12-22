// SPDX-License-Identifier: GPL-3.0-only

//! The "GPU Process Memory" counters as numbers: which instance belongs to this process, and
//! the sum per card. Plain functions over text and numbers (tested with fakes).
//!
//! An instance is named like `pid_1234_luid_0x00000000_0x0000A1B2_phys_0`: the process, the
//! adapter's id (high part, low part) and the physical adapter number.

use std::collections::BTreeMap;

use gremlin_core::trace_memory::CardMemory;

/// A graphics adapter's id: the high and the low part, as Windows prints them.
pub(super) type Luid = (u32, u32);

/// One adapter's graphics memory in this process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Usage {
    pub luid: Luid,
    pub dedicated: u64,
    pub shared: u64,
}

/// The process and adapter an instance name stands for; `None` for any other name.
pub(super) fn parse_instance(name: &str) -> Option<(u32, Luid)> {
    let mut parts = name.split('_');
    if parts.next()? != "pid" {
        return None;
    }
    let pid = parts.next()?.parse().ok()?;
    if parts.next()? != "luid" {
        return None;
    }
    let high = hex(parts.next()?)?;
    let low = hex(parts.next()?)?;
    Some((pid, (high, low)))
}

fn hex(text: &str) -> Option<u32> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    u32::from_str_radix(digits, 16).ok()
}

/// The dedicated and shared bytes of one process per adapter (a physical adapter number is
/// added up with its siblings). Negative counter values count as 0.
pub(super) fn own_usage(
    pid: u32,
    dedicated: &[(String, i64)],
    shared: &[(String, i64)],
) -> Vec<Usage> {
    let mut sums: BTreeMap<Luid, (u64, u64)> = BTreeMap::new();
    let mut add = |rows: &[(String, i64)], dedicated_side: bool| {
        for (name, value) in rows {
            let Some((row_pid, luid)) = parse_instance(name) else {
                continue;
            };
            if row_pid != pid {
                continue;
            }
            let entry = sums.entry(luid).or_default();
            let bytes = u64::try_from(*value).unwrap_or(0);
            if dedicated_side {
                entry.0 = entry.0.saturating_add(bytes);
            } else {
                entry.1 = entry.1.saturating_add(bytes);
            }
        }
    };
    add(dedicated, true);
    add(shared, false);
    sums.into_iter()
        .map(|(luid, (dedicated, shared))| Usage {
            luid,
            dedicated,
            shared,
        })
        .collect()
}

/// The text for an adapter Windows has no name for.
pub(super) fn unknown_card_name(luid: Luid) -> String {
    format!("graphics card 0x{:08X}_0x{:08X}", luid.0, luid.1)
}

/// The usage per card name (two adapters with one name are added up), the most dedicated
/// memory first, then by name.
pub(super) fn per_card(
    usage: &[Usage],
    name_of: &mut dyn FnMut(Luid) -> String,
) -> Vec<CardMemory> {
    let mut by_name: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for u in usage {
        let entry = by_name.entry(name_of(u.luid)).or_default();
        entry.0 = entry.0.saturating_add(u.dedicated);
        entry.1 = entry.1.saturating_add(u.shared);
    }
    let mut cards: Vec<CardMemory> = by_name
        .into_iter()
        .map(|(card, (dedicated_bytes, shared_bytes))| CardMemory {
            card,
            dedicated_bytes,
            shared_bytes,
        })
        .collect();
    cards.sort_by(|a, b| {
        b.dedicated_bytes
            .cmp(&a.dedicated_bytes)
            .then_with(|| a.card.cmp(&b.card))
    });
    cards
}
