// SPDX-License-Identifier: GPL-3.0-only

//! What changed between two texts, line by line and word by word, for the History window's
//! Before and After (08 S104, D-08-HISTORY-DIFF). Port of `gremlin/text_diff.py`, with its
//! `difflib.SequenceMatcher(autojunk=False)` (no junk function) written out so the rows
//! pair up exactly as Python's do. Ranges are in characters (Python's code points).

use std::collections::HashMap;
use std::hash::Hash;

use serde_json::{json, Value};

/// One row of the diff: the two texts lined up row for row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// "same", "removed", "added" or "changed".
    pub kind: &'static str,
    pub before: String,
    pub after: String,
    pub before_spans: Vec<[usize; 2]>,
    pub after_spans: Vec<[usize; 2]>,
    /// The change block the row is in; -1 on a same row.
    pub block: i64,
}

impl Row {
    /// The row as Python's dict (JSON).
    pub fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "before": self.before,
            "after": self.after,
            "beforeSpans": self.before_spans,
            "afterSpans": self.after_spans,
            "block": self.block,
        })
    }
}

/// `difflib` opcode tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag {
    Equal,
    Other,
}

/// `SequenceMatcher(None, a, b, autojunk=False).get_opcodes()` (tag, i1, i2, j1, j2); every
/// non-equal opcode (replace, delete, insert) reads the same to the diff.
fn opcodes<T: Eq + Hash>(a: &[T], b: &[T]) -> Vec<(Tag, usize, usize, usize, usize)> {
    let mut b2j: HashMap<&T, Vec<usize>> = HashMap::new();
    for (j, elt) in b.iter().enumerate() {
        b2j.entry(elt).or_default().push(j);
    }
    let longest = |alo: usize, ahi: usize, blo: usize, bhi: usize| -> (usize, usize, usize) {
        let (mut besti, mut bestj, mut bestsize) = (alo, blo, 0usize);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for (i, elt) in a.iter().enumerate().take(ahi).skip(alo) {
            let mut newj2len: HashMap<usize, usize> = HashMap::new();
            if let Some(js) = b2j.get(elt) {
                for &j in js {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j2len.get(&j.wrapping_sub(1)).copied().unwrap_or(0) + 1;
                    newj2len.insert(j, k);
                    if k > bestsize {
                        besti = i + 1 - k;
                        bestj = j + 1 - k;
                        bestsize = k;
                    }
                }
            }
            j2len = newj2len;
        }
        (besti, bestj, bestsize)
    };
    let mut queue = vec![(0usize, a.len(), 0usize, b.len())];
    let mut blocks: Vec<(usize, usize, usize)> = Vec::new();
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = longest(alo, ahi, blo, bhi);
        if k > 0 {
            blocks.push((i, j, k));
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    blocks.sort_unstable();
    // Adjacent blocks collapse into one.
    let mut merged: Vec<(usize, usize, usize)> = Vec::new();
    for (i, j, k) in blocks {
        match merged.last_mut() {
            Some(last) if last.0 + last.2 == i && last.1 + last.2 == j => last.2 += k,
            _ => merged.push((i, j, k)),
        }
    }
    merged.push((a.len(), b.len(), 0));
    let (mut i, mut j) = (0usize, 0usize);
    let mut out = Vec::new();
    for (ai, bj, size) in merged {
        if i < ai || j < bj {
            out.push((Tag::Other, i, ai, j, bj));
        }
        i = ai + size;
        j = bj + size;
        if size > 0 {
            out.push((Tag::Equal, ai, i, bj, j));
        }
    }
    out
}

/// `str.isspace()`.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `\w`: letters, digits and the underscore.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `_tokens`: words, runs of spaces and single other characters, with their character range.
fn tokens(line: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let end = if is_word(c) {
            (at..chars.len()).find(|&n| !is_word(chars[n]))
        } else if is_space(c) {
            (at..chars.len()).find(|&n| !is_space(chars[n]))
        } else {
            Some(at + 1)
        }
        .unwrap_or(chars.len());
        out.push((at, end, chars[at..end].iter().collect()));
        at = end;
    }
    out
}

fn add_span(spans: &mut Vec<[usize; 2]>, start: usize, end: usize) {
    if start >= end {
        return;
    }
    match spans.last_mut() {
        Some(last) if last[1] >= start => last[1] = last[1].max(end),
        _ => spans.push([start, end]),
    }
}

/// `_range`: the character range of `tokens[first..last]` without spaces at its ends.
fn range(tokens: &[(usize, usize, String)], mut first: usize, mut last: usize) -> (usize, usize) {
    let space = |t: &(usize, usize, String)| !t.2.is_empty() && t.2.chars().all(is_space);
    while first < last && space(&tokens[first]) {
        first += 1;
    }
    while last > first && space(&tokens[last - 1]) {
        last -= 1;
    }
    if first >= last {
        return (0, 0);
    }
    (tokens[first].0, tokens[last - 1].1)
}

/// `word_spans`: the changed words' `[start, end)` ranges in each line.
pub fn word_spans(before: &str, after: &str) -> (Vec<[usize; 2]>, Vec<[usize; 2]>) {
    let (old, new) = (tokens(before), tokens(after));
    let a: Vec<&str> = old.iter().map(|t| t.2.as_str()).collect();
    let b: Vec<&str> = new.iter().map(|t| t.2.as_str()).collect();
    let (mut old_spans, mut new_spans) = (Vec::new(), Vec::new());
    for (tag, i1, i2, j1, j2) in opcodes(&a, &b) {
        if tag == Tag::Equal {
            continue;
        }
        let (s, e) = range(&old, i1, i2);
        add_span(&mut old_spans, s, e);
        let (s, e) = range(&new, j1, j2);
        add_span(&mut new_spans, s, e);
    }
    (old_spans, new_spans)
}

/// `str.splitlines()`.
fn split_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut current));
            }
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => lines.push(std::mem::take(&mut current)),
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn row(kind: &'static str, before: &str, after: &str) -> Row {
    let (before_spans, after_spans) = if kind == "changed" {
        word_spans(before, after)
    } else {
        (Vec::new(), Vec::new())
    };
    Row {
        kind,
        before: before.to_string(),
        after: after.to_string(),
        before_spans,
        after_spans,
        block: -1,
    }
}

/// `rows`: the two texts lined up row for row. A line only on one side faces a blank filler
/// row on the other; rows next to each other that are not "same" are one block.
pub fn rows(before: &str, after: &str) -> Vec<Row> {
    let (old, new) = (split_lines(before), split_lines(after));
    let mut out: Vec<Row> = Vec::new();
    for (tag, i1, i2, j1, j2) in opcodes(&old, &new) {
        if tag == Tag::Equal {
            out.extend(old[i1..i2].iter().map(|l| row("same", l, l)));
            continue;
        }
        let paired = (i2 - i1).min(j2 - j1);
        for k in 0..paired {
            out.push(row("changed", &old[i1 + k], &new[j1 + k]));
        }
        out.extend(old[i1 + paired..i2].iter().map(|l| row("removed", l, "")));
        out.extend(new[j1 + paired..j2].iter().map(|l| row("added", "", l)));
    }
    let mut block = -1;
    let mut previous_same = true;
    for r in &mut out {
        if r.kind == "same" {
            previous_same = true;
            continue;
        }
        if previous_same {
            block += 1;
        }
        previous_same = false;
        r.block = block;
    }
    out
}

/// `blocks`: the first row index of each change block, in order.
pub fn blocks(diff_rows: &[Row]) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut seen = -1;
    for (index, r) in diff_rows.iter().enumerate() {
        if r.block > seen {
            seen = r.block;
            starts.push(index);
        }
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `gremlin.text_diff` on 57 texts (`make_text_diff_expected.py`): every row, its spans,
    /// its block and the block starts.
    #[test]
    fn every_case_lines_up_as_python_does() {
        const TEXT: &str = include_str!("../../../../test/golden_files/text_diff_expected.json");
        let cases: Vec<Value> = serde_json::from_str(TEXT).unwrap();
        for case in &cases {
            let (before, after) = (
                case["before"].as_str().unwrap(),
                case["after"].as_str().unwrap(),
            );
            let rows = rows(before, after);
            let mine: Vec<Value> = rows.iter().map(Row::to_json).collect();
            assert_eq!(Value::Array(mine), case["rows"], "{before:?} -> {after:?}");
            let starts: Vec<Value> = blocks(&rows).into_iter().map(|b| json!(b)).collect();
            assert_eq!(
                Value::Array(starts),
                case["blocks"],
                "{before:?} -> {after:?}"
            );
        }
    }
}
