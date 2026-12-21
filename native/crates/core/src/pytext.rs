// SPDX-License-Identifier: GPL-3.0-only

//! Python's text rules, exactly: the one owner of `str.casefold`, `str.lower`,
//! `str.upper`, `str.isalnum`, `str.isdigit` and `str.isprintable` (what `repr`
//! escapes). Rust's own `to_lowercase`, `is_alphanumeric` and friends follow a newer
//! Unicode and differ in places (`ß` stays `ß` when lowered, `ﬁ` folds to `fi`, `İ` lowers to two characters,
//! combining marks count as alphanumeric, ...), so every place that mirrors a Python text
//! rule calls this module instead. The tables in `pytext/*.txt` come from Python 3.13
//! itself, saved answers kept by hand.

use std::collections::HashMap;
use std::sync::OnceLock;

const LOWER: &str = include_str!("pytext/python_lower.txt");
const UPPER: &str = include_str!("pytext/python_upper.txt");
const CASEFOLD: &str = include_str!("pytext/python_casefold.txt");
const ALNUM: &str = include_str!("pytext/python_alnum.txt");
const UNPRINTABLE: &str = include_str!("pytext/python_unprintable.txt");
const DECIMAL: &str = include_str!("pytext/python_decimal.txt");
const DIGIT: &str = include_str!("pytext/python_digit.txt");

fn hex_char(text: &str) -> char {
    u32::from_str_radix(text, 16)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or('\u{fffd}')
}

fn map_table(source: &'static str) -> HashMap<char, String> {
    source
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(from, to)| (hex_char(from), to.split(' ').map(hex_char).collect()))
        .collect()
}

fn range_table(source: &'static str) -> Vec<(u32, u32)> {
    source
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(a, b)| (hex_char(a) as u32, hex_char(b) as u32))
        .collect()
}

fn in_ranges(ranges: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    ranges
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

/// Python `str.casefold`: full case folding, one character to one or more (`ß` to `ss`,
/// `ﬁ` to `fi`, `İ` to `i̇`). No neighbour rules (a capital sigma always folds to `σ`).
pub fn casefold(text: &str) -> String {
    static TABLE: OnceLock<HashMap<char, String>> = OnceLock::new();
    let table = TABLE.get_or_init(|| map_table(CASEFOLD));
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match table.get(&c) {
            Some(folded) => out.push_str(folded),
            None => out.push(c),
        }
    }
    out
}

/// Python `str.lower`. Each character goes through Python's own table (the Unicode
/// version of Python 3.13; Rust's newer one lower-cases letters of scripts Python does not
/// know yet). A capital sigma takes its form (`σ` or final `ς`) from Rust's `to_lowercase`,
/// which applies the same final-sigma rule.
pub fn lower(text: &str) -> String {
    static TABLE: OnceLock<HashMap<char, String>> = OnceLock::new();
    let table = TABLE.get_or_init(|| map_table(LOWER));
    let mut rust = text.to_lowercase().chars().collect::<Vec<_>>().into_iter();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\u{3a3}' {
            out.extend(rust.next());
            continue;
        }
        // Skip what Rust made of this character.
        rust.by_ref().take(c.to_lowercase().count()).for_each(drop);
        match table.get(&c) {
            Some(lowered) => out.push_str(lowered),
            None => out.push(c),
        }
    }
    out
}

/// Python `str.upper`: full upper-casing from Python's own table (`ß` to `SS`, `ŉ` to `ʼN`).
/// No neighbour rules (Python's `upper` has none).
pub fn upper(text: &str) -> String {
    static TABLE: OnceLock<HashMap<char, String>> = OnceLock::new();
    let table = TABLE.get_or_init(|| map_table(UPPER));
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match table.get(&c) {
            Some(up) => out.push_str(up),
            None => out.push(c),
        }
    }
    out
}

/// Python `str.isalnum` for one character: letters, decimal digits and every other kind
/// of number, not the combining marks Rust's `is_alphanumeric` also takes.
pub fn is_alnum(c: char) -> bool {
    static RANGES: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    in_ranges(RANGES.get_or_init(|| range_table(ALNUM)), c)
}

/// Python `str.isprintable` for one character: false for controls, unassigned code points,
/// separators other than the plain space, and format characters; `repr` writes those as
/// `\x..`, `\u....` or `\U........`.
pub fn is_printable(c: char) -> bool {
    static RANGES: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    !in_ranges(RANGES.get_or_init(|| range_table(UNPRINTABLE)), c)
}

/// Python's decimal digit value of one character (what the regex digit class matches and
/// `int()` reads): 0-9 for the ASCII digits and every other script's, `None` otherwise.
pub fn decimal_digit(c: char) -> Option<u32> {
    static ZEROS: OnceLock<Vec<u32>> = OnceLock::new();
    let zeros = ZEROS.get_or_init(|| {
        DECIMAL
            .lines()
            .filter_map(|line| u32::from_str_radix(line.trim(), 16).ok())
            .collect()
    });
    let c = c as u32;
    let at = zeros.partition_point(|&zero| zero <= c);
    let zero = *zeros.get(at.checked_sub(1)?)?;
    (c - zero < 10).then_some(c - zero)
}

/// Python `str.isdigit` for one character: the decimal digits and the other digit forms
/// (superscripts, subscripts, circled digits, Ethiopic digits, ...).
pub fn is_digit(c: char) -> bool {
    static RANGES: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    in_ranges(RANGES.get_or_init(|| range_table(DIGIT)), c)
}

/// Python `str.isspace` for one character: ASCII white space, the separators `\x1c`-`\x1f`,
/// `\x85`, and the Unicode space separators.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{0B}'
            | '\u{0C}'
            | '\r'
            | '\u{1C}'..='\u{1F}'
            | ' '
            | '\u{85}'
            | '\u{A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Python `str.strip()` with no argument.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// Python `str.splitlines()`: breaks at `\n`, `\r`, `\r\n`, `\v`, `\f`, `\x1c`-`\x1e`,
/// `\x85`, U+2028 and U+2029; no empty last line after a final break.
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r'
                | '\u{b}'
                | '\u{c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        lines.push(&text[start..i]);
        let mut end = i + c.len_utf8();
        if c == '\r' && matches!(chars.peek(), Some((_, '\n'))) {
            chars.next();
            end += 1;
        }
        start = end;
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// One part of [`NaturalKey`]: text casefolded, or a number by value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NaturalPart {
    Text(String),
    /// Digits without leading zeros: shorter is smaller, then by digits.
    Num(usize, String),
}

/// Python's `natural_key(text)` (`gremlin/common.py`): the text split by `re.split(r"(\d+)")`,
/// numbers compared by value, text casefolded, then the text itself breaks ties. Digits are
/// Python's `\d`: every script's decimal digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NaturalKey(Vec<NaturalPart>, String);

pub fn natural_key(text: &str) -> NaturalKey {
    let mut parts = Vec::new();
    let mut run = String::new();
    let mut digits = false;
    let flush = |run: &mut String, digits: bool, parts: &mut Vec<NaturalPart>| {
        if digits {
            let ascii: String = run
                .chars()
                .filter_map(|c| decimal_digit(c).and_then(|d| char::from_digit(d, 10)))
                .collect();
            let t = ascii.trim_start_matches('0');
            let t = if t.is_empty() { "0" } else { t };
            parts.push(NaturalPart::Num(t.len(), t.to_owned()));
        } else {
            parts.push(NaturalPart::Text(casefold(run)));
        }
        run.clear();
    };
    // Python's split puts a (possibly empty) text part first, then alternates.
    if text
        .chars()
        .next()
        .is_some_and(|c| decimal_digit(c).is_some())
    {
        parts.push(NaturalPart::Text(String::new()));
    }
    for c in text.chars() {
        let is_digit = decimal_digit(c).is_some();
        if !run.is_empty() && is_digit != digits {
            flush(&mut run, digits, &mut parts);
        }
        digits = is_digit;
        run.push(c);
    }
    if !run.is_empty() {
        flush(&mut run, digits, &mut parts);
    }
    // Text must end the alternation like `re.split`: a trailing number is followed by "".
    if matches!(parts.last(), Some(NaturalPart::Num(..))) {
        parts.push(NaturalPart::Text(String::new()));
    }
    if parts.is_empty() {
        parts.push(NaturalPart::Text(String::new()));
    }
    NaturalKey(parts, text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_puts_numbers_by_value() {
        assert!(natural_key("Button 2") < natural_key("Button 10"));
        assert!(natural_key("button 2") != natural_key("Button 2"));
        assert!(natural_key("") < natural_key("a"));
        assert!(natural_key("2x") < natural_key("a"));
        // Any script's digits count by value: Arabic-Indic 3 before ASCII 10.
        assert!(natural_key("x\u{663}") < natural_key("x10"));
        // Moved from the UI copy: capitals, leading zeros and "" order the same way.
        assert!(natural_key("F2") < natural_key("F10"));
        assert!(natural_key("f2") > natural_key("F2"));
        assert!(natural_key("x1") > natural_key("x01"));
        assert!(natural_key("") < natural_key("1"));
    }

    #[test]
    fn python_int_radix_reads_base_16() {
        use crate::pyfloat::python_int_radix;
        assert_eq!(python_int_radix(" 0x_ff ", 16), Some(255));
        assert_eq!(python_int_radix("-1_0", 10), Some(-10));
        assert_eq!(python_int_radix("0x", 16), None);
        assert_eq!(python_int_radix("1__0", 10), None);
        assert_eq!(python_int_radix("\u{663}", 10), Some(3));
        assert_eq!(python_int_radix("g", 16), None);
    }

    #[test]
    fn upper_matches_python() {
        // Expected texts printed by `str.upper` of Python 3.13.
        assert_eq!(
            upper("Stra\u{df}e \u{149}x \u{1c6}"),
            "STRASSE \u{2bc}NX \u{1c4}"
        );
        assert_eq!(upper("\u{ab70}abc"), "\u{13a0}ABC");
    }

    #[test]
    fn casefold_matches_python() {
        // Expected texts printed by `str.casefold` of Python 3.13.
        for (text, folded) in [
            ("Straße", "strasse"),
            ("\u{fb01}x", "fix"),
            ("\u{130}", "i\u{307}"),
            ("\u{3a3}\u{391}\u{3a3}", "\u{3c3}\u{3b1}\u{3c3}"),
            ("\u{3c2}", "\u{3c3}"),
            ("\u{13a0}\u{13f8}", "\u{13a0}\u{13f0}"),
            ("\u{10a0}\u{1c90}", "\u{2d00}\u{10d0}"),
            ("\u{1e9e}", "ss"),
            ("ABC xyz 12", "abc xyz 12"),
        ] {
            assert_eq!(casefold(text), folded, "{text:?}");
        }
    }

    #[test]
    fn lower_matches_python() {
        for (text, lowered) in [
            ("Straße", "straße"),
            ("\u{130}X", "i\u{307}x"),
            ("\u{391}\u{3a3}", "\u{3b1}\u{3c2}"),
            ("\u{3a3}\u{391}", "\u{3c3}\u{3b1}"),
            ("\u{13a0}", "\u{ab70}"),
            ("\u{10a0}", "\u{2d00}"),
            ("\u{1c5}", "\u{1c6}"),
        ] {
            assert_eq!(lower(text), lowered, "{text:?}");
        }
    }

    #[test]
    fn lower_follows_python_not_newer_unicode() {
        // Letters Python 3.13 does not lower, which Rust's newer table does.
        for cp in [0x10d50u32, 0x1c89, 0xa7cb, 0x16ea0] {
            let c = char::from_u32(cp).unwrap();
            assert_eq!(lower(&c.to_string()), c.to_string(), "{cp:x}");
            assert_ne!(c.to_lowercase().to_string(), c.to_string(), "{cp:x}");
        }
    }

    #[test]
    fn alnum_matches_python() {
        for c in [
            'a', 'Z', '7', '\u{b2}', '\u{bd}', '\u{e9}', '\u{4e2d}', '\u{13a0}',
        ] {
            assert!(is_alnum(c), "{c:?}");
        }
        // Combining marks and punctuation are not alphanumeric for Python; Rust's
        // `is_alphanumeric` takes some marks (U+0345).
        for c in ['_', '-', ' ', '\u{301}', '\u{345}', '\u{200d}', '\u{20ac}'] {
            assert!(!is_alnum(c), "{c:?}");
        }
        assert!('\u{345}'.is_alphanumeric());
    }

    #[test]
    fn printable_matches_python() {
        for c in ['a', ' ', '~', '\u{a1}', '\u{e9}', '\u{4e2d}', '\u{1f600}'] {
            assert!(is_printable(c), "{c:?}");
        }
        for c in [
            '\0',
            '\n',
            '\u{7f}',
            '\u{a0}',
            '\u{ad}',
            '\u{85}',
            '\u{200b}',
            '\u{2028}',
            '\u{3000}',
            '\u{feff}',
            '\u{e000}',
            '\u{378}',
            '\u{10ffff}',
            '\u{fff9}',
        ] {
            assert!(!is_printable(c), "{c:?}");
        }
    }

    #[test]
    fn tables_cover_python_counts() {
        // Counts of the saved tables, taken for Python 3.13.15.
        assert_eq!(CASEFOLD.lines().count(), 1530);
        assert_eq!(LOWER.lines().count(), 1432);
    }
    #[test]
    fn decimal_digit_matches_python() {
        // `unicodedata.decimal` of Python 3.13.
        assert_eq!(decimal_digit('7'), Some(7));
        assert_eq!(decimal_digit('\u{663}'), Some(3)); // Arabic-Indic three
        assert_eq!(decimal_digit('\u{9ef}'), Some(9)); // Bengali nine
        assert_eq!(decimal_digit('\u{ff15}'), Some(5)); // fullwidth five
        assert_eq!(decimal_digit('\u{1d7ff}'), Some(9)); // mathematical monospace nine
        assert_eq!(decimal_digit('\u{b2}'), None); // superscript two is not decimal
        assert_eq!(decimal_digit('\u{2166}'), None); // Roman numeral seven
        assert_eq!(decimal_digit('a'), None);
        assert_eq!(decimal_digit('\0'), None);
    }

    #[test]
    fn is_digit_matches_python() {
        // `str.isdigit` of Python 3.13.
        assert!(is_digit('7'));
        assert!(is_digit('\u{663}')); // Arabic-Indic three
        assert!(is_digit('\u{b2}')); // superscript two
        assert!(is_digit('\u{2460}')); // circled one
        assert!(is_digit('\u{1369}')); // Ethiopic digit one
        assert!(is_digit('\u{1f10a}')); // digit nine comma
        assert!(!is_digit('\u{2166}')); // Roman numeral seven (numeric, not a digit)
        assert!(!is_digit('\u{bd}')); // one half
        assert!(!is_digit('a'));
        assert!(!is_digit('\0'));
    }

    #[test]
    fn strip_removes_what_python_strip_removes() {
        assert_eq!(strip("\u{1c}\u{1f} a b\u{85}\u{a0}\u{3000}"), "a b");
        assert_eq!(strip("\u{200b}x"), "\u{200b}x");
        assert!(is_space('\u{2028}') && !is_space('\u{200b}'));
    }

    /// The removed private `py_space` / `py_strip` copies were Rust's `char::is_whitespace`
    /// plus `\x1c`-`\x1f`: the same set as [`is_space`] over every code point.
    #[test]
    fn is_space_matches_the_removed_copies() {
        for c in (0..=0x10FFFF).filter_map(char::from_u32) {
            let copy = c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c);
            assert_eq!(is_space(c), copy, "U+{:04X}", c as u32);
        }
    }

    /// The cases of the removed private `splitlines` copies (Input Tester, Live Log Reader).
    #[test]
    fn splitlines_matches_the_removed_copies() {
        assert_eq!(splitlines("a\nb\r\nc\rd"), ["a", "b", "c", "d"]);
        assert_eq!(splitlines("a\r\nb\rc\nd"), ["a", "b", "c", "d"]);
        assert_eq!(splitlines("a\n"), ["a"]);
        assert_eq!(splitlines("a\n\n"), ["a", ""]);
        assert_eq!(splitlines("a\n\nb"), ["a", "", "b"]);
        assert!(splitlines("").is_empty());
        assert_eq!(splitlines("x\u{2028}y\x0cz"), ["x", "y", "z"]);
        assert_eq!(
            splitlines("a\u{2028}b\u{85}c\u{0b}d\u{0c}e"),
            ["a", "b", "c", "d", "e"]
        );
        assert_eq!(splitlines("a\x1fb"), ["a\x1fb"]);
    }
}

#[cfg(test)]
mod parity_tests;
