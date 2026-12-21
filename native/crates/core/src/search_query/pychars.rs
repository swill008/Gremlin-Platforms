// SPDX-License-Identifier: GPL-3.0-only

//! The Python character rules `search_query` needs besides `core::pytext`: `str.isspace`
//! (also what `\s`, `split()` and `strip()` use), and `str.isupper` / `str.islower` of
//! one character. The tables `testdata/python_isupper.txt` and `python_islower.txt` come
//! from Python 3.13 (kept by hand).

use std::sync::OnceLock;

use crate::pytext;

const UPPER: &str = include_str!("testdata/python_isupper.txt");
const LOWER: &str = include_str!("testdata/python_islower.txt");

fn ranges(source: &str) -> Vec<(u32, u32)> {
    source
        .lines()
        .filter_map(|line| {
            let (a, b) = line.split_once(' ')?;
            Some((
                u32::from_str_radix(a, 16).ok()?,
                u32::from_str_radix(b, 16).ok()?,
            ))
        })
        .collect()
}

fn contains(table: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    table
        .binary_search_by(|&(first, last)| {
            if c < first {
                std::cmp::Ordering::Greater
            } else if c > last {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// True when the character is white space, as Python's `str.isspace`.
pub fn is_space(c: char) -> bool {
    matches!(c as u32,
        0x09..=0x0d | 0x1c..=0x20 | 0x85 | 0xa0 | 0x1680 | 0x2000..=0x200a
        | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000)
}

/// True when the character is upper case, as Python's `str.isupper`.
pub fn is_upper(c: char) -> bool {
    static TABLE: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    contains(TABLE.get_or_init(|| ranges(UPPER)), c)
}

/// True when the character is lower case, as Python's `str.islower`.
pub fn is_lower(c: char) -> bool {
    static TABLE: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    contains(TABLE.get_or_init(|| ranges(LOWER)), c)
}

/// True when the character is a letter or digit, as Python's `str.isalnum`.
pub fn is_alnum(c: char) -> bool {
    pytext::is_alnum(c)
}

/// The text without white space at both ends, as Python's `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The text split at runs of white space, as Python's `str.split()`.
pub fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|w| !w.is_empty())
}
