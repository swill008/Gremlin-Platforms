// SPDX-License-Identifier: GPL-3.0-only

//! The MEMORY line text (contract section 3.4): fields split by ` · `, MiB with one decimal,
//! the change since the line before in brackets, detail lines indented by two spaces.

use super::{
    decoded_bigger_than_shown, picture_decoded_bytes, processor_percent, screen_buffers_bytes,
    Breakdown, CensusRead, MemoryRow, ProcessMemory, ScreenCard, WindowMemory,
};
use crate::trace_timing::thousands;

const MIB: f64 = 1_048_576.0;

/// `bytes` in MiB, one decimal.
fn mib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / MIB)
}

/// The change in MiB, signed, one decimal ("+0.0" for no change).
fn mib_change(now: u64, before: u64) -> String {
    let change = (now as f64 - before as f64) / MIB;
    if change.abs() < 0.05 {
        "+0.0".to_owned()
    } else {
        format!("{change:+.1}")
    }
}

/// A count's change, signed, grouped ("+72", "-1,024", "+0").
fn count_change(now: u64, before: u64) -> String {
    let sign = if now < before { '-' } else { '+' };
    format!("{sign}{}", thousands(now.abs_diff(before)))
}

/// " (change)" when there is a line before, else nothing.
fn bracket(change: Option<String>) -> String {
    change.map_or_else(String::new, |c| format!(" ({c})"))
}

/// "1 picture", "3 pictures".
fn counted(n: u64, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{} {word}s", thousands(n))
    }
}

/// A Process line: `head` ("window opened: <label>", "sample, changed", ...) and the numbers,
/// each with its change since `before` (the line before; none: the first line, no brackets).
pub fn process_text(head: &str, before: Option<&ProcessMemory>, now: &ProcessMemory) -> String {
    let mut parts = vec![head.to_owned()];
    parts.push(format!(
        "private {} MiB{}",
        mib(now.private_bytes),
        bracket(before.map(|b| mib_change(now.private_bytes, b.private_bytes)))
    ));
    parts.push(format!(
        "RAM {} MiB{}",
        mib(now.private_ram_bytes),
        bracket(before.map(|b| mib_change(now.private_ram_bytes, b.private_ram_bytes)))
    ));
    let cards: Vec<String> = now
        .graphics
        .iter()
        .map(|card| {
            let was = before.map(|b| {
                b.graphics
                    .iter()
                    .find(|c| c.card == card.card)
                    .map_or((0, 0), |c| (c.dedicated_bytes, c.shared_bytes))
            });
            let mut text = format!(
                "{} {} MiB{}",
                card.card,
                mib(card.dedicated_bytes),
                bracket(was.map(|(d, _)| mib_change(card.dedicated_bytes, d)))
            );
            if card.shared_bytes > 0 || was.is_some_and(|(_, s)| s > 0) {
                text.push_str(&format!(
                    " + shared {} MiB{}",
                    mib(card.shared_bytes),
                    bracket(was.map(|(_, s)| mib_change(card.shared_bytes, s)))
                ));
            }
            text
        })
        .collect();
    parts.push(if cards.is_empty() {
        "graphics none".to_owned()
    } else {
        format!("graphics {}", cards.join(", "))
    });
    parts.push(format!(
        "threads {}{}",
        thousands(u64::from(now.threads)),
        bracket(before.map(|b| count_change(u64::from(now.threads), u64::from(b.threads))))
    ));
    parts.push(format!(
        "handles {}{}",
        thousands(u64::from(now.handles)),
        bracket(before.map(|b| count_change(u64::from(now.handles), u64::from(b.handles))))
    ));
    parts.push(if now.drivers.is_empty() {
        "drivers none".to_owned()
    } else {
        format!("drivers {}", now.drivers.join(", "))
    });
    if let Some(percent) = processor_percent(before, now) {
        parts.push(format!("processor {percent:.0} %"));
    }
    parts.join(" · ")
}

fn device_text(device: &str) -> &str {
    match device {
        "own" => "own graphics device",
        "shared" => "shared graphics device",
        "software" => "software drawing",
        "not drawn" => "not drawn",
        _ => "graphics device unknown",
    }
}

/// The window lines (S216): one per window, then its pictures, devices and data copies.
/// `cards` names each screen's card; `took_ms` is the whole walk's time.
pub fn window_rows(windows: &[WindowMemory], cards: &[ScreenCard], took_ms: f64) -> Vec<MemoryRow> {
    let mut rows = Vec::new();
    for w in windows {
        let mut parts = vec![device_text(&w.device).to_owned()];
        let mut place = w.api.clone();
        if !w.screen.is_empty() {
            place = format!("{place} on {}", w.screen).trim_start().to_owned();
            if let Some(card) = cards.iter().find(|c| c.screen == w.screen) {
                place.push_str(&format!(" ({})", card.card));
            }
        }
        if !place.is_empty() {
            parts.push(place);
        }
        if w.drawn[0] > 0 && w.drawn[1] > 0 {
            parts.push(format!("drawn {}x{} px", w.drawn[0], w.drawn[1]));
            parts.push(format!(
                "screen buffers about {} MiB (estimate)",
                mib(screen_buffers_bytes(w.drawn))
            ));
        }
        parts.push(counted(u64::from(w.items), "item"));
        parts.push(counted(u64::from(w.texts), "text"));
        if !w.types.is_empty() {
            let types: Vec<String> = w
                .types
                .iter()
                .map(|t| format!("{} {}", t.type_name, thousands(u64::from(t.count))))
                .collect();
            parts.push(format!("types {}", types.join(", ")));
        }
        if w.pictures.is_empty() {
            parts.push("no pictures".to_owned());
        } else {
            let decoded: u64 = w
                .pictures
                .iter()
                .map(|p| picture_decoded_bytes(p.decoded))
                .sum();
            let bigger = w
                .pictures
                .iter()
                .filter(|p| decoded_bigger_than_shown(p.decoded, p.shown))
                .count();
            parts.push(format!(
                "{}, decoded {} MiB, {bigger} decoded bigger than shown",
                counted(w.pictures.len() as u64, "picture"),
                mib(decoded)
            ));
        }
        parts.push(format!("walk {took_ms:.1} ms"));
        rows.push((w.title.clone(), parts.join(" · "), false));
        for p in &w.pictures {
            let mut text = format!(
                "  picture {} · decoded {}x{} ({} MiB) · shown {}x{}",
                p.file,
                p.decoded[0],
                p.decoded[1],
                mib(picture_decoded_bytes(p.decoded)),
                p.shown[0],
                p.shown[1]
            );
            if decoded_bigger_than_shown(p.decoded, p.shown) {
                text.push_str(" · decoded bigger than shown");
            }
            rows.push((w.title.clone(), text, false));
        }
        for d in &w.devices {
            rows.push((
                w.title.clone(),
                format!(
                    "  device {} · {} · {} · decoded {} MiB",
                    d.device,
                    counted(u64::from(d.items), "item"),
                    counted(u64::from(d.pictures), "picture"),
                    mib(d.decoded_bytes)
                ),
                false,
            ));
        }
        for c in &w.data_copies {
            // QString holds two bytes per character.
            rows.push((
                w.title.clone(),
                format!(
                    "  data copy {} · {} characters (about {} MiB)",
                    c.name,
                    thousands(c.chars),
                    mib(c.chars.saturating_mul(2))
                ),
                false,
            ));
        }
    }
    rows
}

/// The census lines at a window close (S218): each type with more alive than at the mark.
pub fn census_rows(closed: &str, read: &CensusRead) -> Vec<MemoryRow> {
    read.types
        .iter()
        .filter(|t| t.alive > 0)
        .map(|t| {
            let file = if t.file.is_empty() {
                String::new()
            } else {
                format!(" ({})", t.file)
            };
            (
                "QML objects".to_owned(),
                format!(
                    "after closing {closed}: {}{file} {} alive · {} made · {} ended",
                    t.type_name,
                    thousands(t.alive.unsigned_abs()),
                    thousands(t.made),
                    thousands(t.ended)
                ),
                false,
            )
        })
        .collect()
}

/// The breakdown lines (S217): memory by kind, then each file and heap.
pub fn breakdown_rows(b: &Breakdown) -> Vec<MemoryRow> {
    let row = |text: String| ("Breakdown".to_owned(), text, false);
    let mut rows = vec![row(format!(
        "private {} MiB · mapped {} MiB · program files {} MiB · {} regions · took {:.0} ms",
        mib(b.private_bytes),
        mib(b.mapped_bytes),
        mib(b.image_bytes),
        thousands(u64::from(b.regions)),
        b.took_ms
    ))];
    rows.extend(
        b.files
            .iter()
            .map(|f| row(format!("  file {} {} MiB", f.file, mib(f.committed_bytes)))),
    );
    rows.extend(b.heaps.iter().map(|h| {
        row(format!(
            "  heap{} committed {} MiB, used {} MiB",
            if h.process_heap {
                " (process heap)"
            } else {
                ""
            },
            mib(h.committed_bytes),
            mib(h.allocated_bytes)
        ))
    }));
    rows
}
