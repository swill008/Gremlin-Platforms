// SPDX-License-Identifier: GPL-3.0-only

//! "Did you mean" and the suggestion list (Python `search_query.distance`,
//! `did_you_mean`, `suggestions`).

use std::collections::{BTreeSet, HashMap};

use super::pychars;
use super::{tokens, PREFIXES};
use crate::pytext;

/// Edit distance (adjacent swaps count 1), stopping past `limit` (Python `distance`).
pub fn distance(a: &str, b: &str, limit: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut prev2: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let i = i + 1;
        let mut cur = vec![0usize; b.len() + 1];
        cur[0] = i;
        for (j, &cb) in b.iter().enumerate() {
            let j = j + 1;
            let cost = usize::from(ca != cb);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && ca == b[j - 2] && a[i - 2] == cb {
                cur[j] = cur[j].min(prev2[j - 2] + 1);
            }
        }
        if cur.iter().copied().min().unwrap_or(0) > limit {
            return limit + 1;
        }
        prev2 = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

/// The vocabulary's words by their folded form, first one kept, in first-seen order
/// (Python `_words`: runs of `[\w./+-]`).
fn words<S: AsRef<str>>(vocabulary: &[S]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let word = |c: char| pychars::is_alnum(c) || c == '_' || matches!(c, '.' | '/' | '+' | '-');
    for entry in vocabulary {
        for w in entry
            .as_ref()
            .split(|c: char| !word(c))
            .filter(|w| !w.is_empty())
        {
            let folded = pytext::casefold(w);
            if !seen.contains_key(&folded) {
                seen.insert(folded.clone(), out.len());
                out.push((folded, w.to_owned()));
            }
        }
    }
    out
}

/// The text with misspelt words replaced by the nearest known word, or `None` when every
/// word is known or nothing is near (Python `did_you_mean`).
pub fn did_you_mean<S: AsRef<str>>(text: &str, vocabulary: &[S]) -> Option<String> {
    let words = words(vocabulary);
    if words.is_empty() {
        return None;
    }
    let known: HashMap<&str, ()> = words.iter().map(|(f, _)| (f.as_str(), ())).collect();
    let mut changed = false;
    let mut out: Vec<String> = Vec::new();
    for (prefix, value) in tokens(text) {
        let mut fixed: Vec<String> = Vec::new();
        for w in pychars::split(&value) {
            let folded = pytext::casefold(w);
            let len = folded.chars().count();
            if known.contains_key(folded.as_str()) || len < 3 {
                fixed.push(w.to_owned());
                continue;
            }
            let limit = (len / 4).max(1);
            let mut best: Option<&str> = None;
            let mut best_d = limit + 1;
            for (known_folded, known) in &words {
                let d = distance(&folded, known_folded, limit);
                if d < best_d {
                    best = Some(known);
                    best_d = d;
                }
            }
            match best {
                Some(b) => {
                    fixed.push(b.to_owned());
                    changed = true;
                }
                None => fixed.push(w.to_owned()),
            }
        }
        let mut joined = fixed.join(" ");
        if joined.contains(' ') && !prefix.is_empty() {
            joined = format!("\"{joined}\"");
        }
        out.push(if prefix.is_empty() {
            joined
        } else {
            format!("{prefix}:{joined}")
        });
    }
    changed.then(|| out.join(" "))
}

/// Characters `from..to` of `text` with Python's slice rules for a negative `to`.
fn slice_to(text: &str, to: isize) -> String {
    let len = text.chars().count() as isize;
    let end = if to < 0 {
        (len + to).max(0)
    } else {
        to.min(len)
    };
    text.chars().take(end as usize).collect()
}

/// Whole-text completions: recent searches first, then prefix names, then known names
/// starting with the last word (Python `suggestions`). `vocabulary` entries that fold to
/// the same text are listed in text order (Python's order for them depends on its hash
/// seed).
pub fn suggestions<S: AsRef<str>, R: AsRef<str>>(
    text: &str,
    vocabulary: &[S],
    recent: &[R],
    limit: usize,
) -> Vec<String> {
    let folded = pychars::strip(&pytext::casefold(text)).to_owned();
    let mut out: Vec<String> = Vec::new();
    let add = |out: &mut Vec<String>, item: String| {
        if !item.is_empty() && !out.contains(&item) && pytext::casefold(&item) != folded {
            out.push(item);
        }
    };
    for item in recent {
        let item = item.as_ref();
        if folded.is_empty() || pytext::casefold(item).starts_with(&folded) {
            add(&mut out, item.to_owned());
        }
    }
    if folded.is_empty() {
        out.truncate(limit);
        return out;
    }
    let (head, last) = match text.rfind(' ') {
        Some(at) => (&text[..at], &text[at + 1..]),
        None => ("", text),
    };
    let stem = pytext::casefold(last);
    let lead = if head.is_empty() {
        String::new()
    } else {
        format!("{head} ")
    };
    if !stem.is_empty() && !stem.contains(':') {
        for (name, _, _) in PREFIXES {
            if name.starts_with(&stem) {
                add(&mut out, format!("{lead}{name}:"));
            }
        }
    }
    let value = stem
        .split_once(':')
        .map_or(stem.as_str(), |(_, rest)| rest)
        .trim_matches('"')
        .to_owned();
    let pre = if stem.contains(':') {
        let to = last.chars().count() as isize - value.chars().count() as isize;
        slice_to(last, to)
    } else {
        String::new()
    };
    let pre = pre.trim_end_matches('"').to_owned();
    if !value.is_empty() {
        let known: BTreeSet<&str> = vocabulary.iter().map(AsRef::as_ref).collect();
        let mut known: Vec<(String, &str)> = known
            .into_iter()
            .map(|v| (pytext::casefold(v), v))
            .collect();
        known.sort();
        for (entry_folded, entry) in known {
            if entry_folded.starts_with(&value) {
                let shown = if entry.contains(' ') {
                    format!("\"{entry}\"")
                } else {
                    entry.to_owned()
                };
                add(&mut out, format!("{lead}{pre}{shown}"));
            }
            if out.len() >= limit {
                break;
            }
        }
    }
    out.truncate(limit);
    out
}
