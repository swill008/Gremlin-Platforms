// SPDX-License-Identifier: GPL-3.0-only

//! Python's text of values, copied on purpose so saved text stays the same: an OS error in plain words, `Path.as_uri` and the order of a set of
//! integers.

use std::io;
use std::path::Path;

use gremlin_core::error::GremlinError;
use gremlin_core::module_file_io::py_path_text;
use gremlin_core::os_errors::{os_error_text_paths, os_strerror, OsStyle};
use gremlin_core::py_repr::str_repr;

/// What an OS error was, in plain words: `no permission: Access is denied`. The words follow
/// the errno, the way Python's `OSError` picks its class (the file name is not in the text).
pub fn os_error_words(error: &io::Error) -> String {
    if error.raw_os_error().is_none() {
        return format!("system error: {error}");
    }
    let head = os_error_text_paths(error, &[], OsStyle::Errno);
    let errno = head
        .strip_prefix("[Errno ")
        .and_then(|rest| rest.split_once(']'))
        .and_then(|(n, _)| n.parse::<i32>().ok());
    let Some(errno) = errno else {
        return format!("system error: {error}");
    };
    let what = match errno {
        1 | 13 => "no permission",
        2 => "file not found",
        3 => "no such process",
        4 => "interrupted",
        10 => "no child process",
        11 => "would block",
        17 => "already exists",
        20 => "not a folder",
        21 => "is a folder",
        32 => "pipe closed",
        110 => "timed out",
        _ => "system error",
    };
    format!("{what}: {}", os_strerror(error, OsStyle::WinError))
}

/// The error an owner returned for a failed write, as the Persist log shows a value: its plain
/// words in quotes.
pub(super) fn repr_of(error: &GremlinError) -> String {
    match error {
        GremlinError::Io { source, .. } => str_repr(&os_error_words(source)),
        other => str_repr(&format!("system error: {other}")),
    }
}

/// `Path.as_uri()` of an absolute Windows path: `file:///C:/a%20b/c`.
pub fn as_uri(path: &Path) -> String {
    let text = py_path_text(path).replace('\\', "/");
    let (drive, rest) = match text.as_bytes() {
        [d, b':', ..] if d.is_ascii_alphabetic() => (&text[..2], &text[2..]),
        _ => ("", text.as_str()),
    };
    let mut out = String::from(if drive.is_empty() {
        if rest.starts_with("//") {
            "file:"
        } else {
            "file://"
        }
    } else {
        "file:///"
    });
    out.push_str(drive);
    for byte in rest.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `" ".join(text.split())`.
pub(super) fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `list({int(k) for k in keys})`: CPython's set of small ints iterates in its table order,
/// the order a set builds by adding each key in turn (3.12: eight slots, linear probes of 9
/// then perturbation, resized to four times its size when the table is three-fifths full).
pub fn py_int_set_order(keys: &[i64]) -> Vec<i64> {
    const MODULUS: i128 = (1 << 61) - 1;
    fn hash_of(key: i64) -> u64 {
        let h = i128::from(key);
        let mut hash = if h >= 0 {
            h % MODULUS
        } else {
            -((-h) % MODULUS)
        };
        if hash == -1 {
            hash = -2;
        }
        hash as i64 as u64
    }
    fn place(table: &mut [Option<(i64, u64)>], key: i64, hash: u64) -> bool {
        let mask = table.len() - 1;
        let mut perturb = hash;
        let mut i = (hash as usize) & mask;
        loop {
            let probes = if i + 9 <= mask { 9 } else { 0 };
            for j in 0..=probes {
                match table[i + j] {
                    None => {
                        table[i + j] = Some((key, hash));
                        return true;
                    }
                    Some((held, _)) if held == key => return false,
                    Some(_) => {}
                }
            }
            perturb >>= 5;
            i = i
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(perturb as usize)
                & mask;
        }
    }
    let mut table: Vec<Option<(i64, u64)>> = vec![None; 8];
    let mut used = 0usize;
    for &key in keys {
        if !place(&mut table, key, hash_of(key)) {
            continue;
        }
        used += 1;
        let mask = table.len() - 1;
        if used * 5 >= mask * 3 {
            let minused = if used > 50000 { used * 2 } else { used * 4 };
            let mut size = 8;
            while size <= minused {
                size <<= 1;
            }
            let old = std::mem::replace(&mut table, vec![None; size]);
            for (k, h) in old.into_iter().flatten() {
                place(&mut table, k, h);
            }
        }
    }
    table.into_iter().flatten().map(|(k, _)| k).collect()
}
