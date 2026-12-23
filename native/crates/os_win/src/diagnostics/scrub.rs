// SPDX-License-Identifier: GPL-3.0-only

//! The scrub of Save Diagnostics (01 S132, S240): the user's name and folders replaced by
//! placeholders in the zip's texts and file names. Moved out of `diagnostics.rs` (the file
//! size rule); the placeholders themselves stay in [`super`].

use gremlin_core::pytext;

use super::{USER, USER_FOLDER, USER_IN_NAMES};

/// `Path(text).name`.
pub(crate) fn path_name(text: &str) -> String {
    let text = text.replace('/', "\\");
    let rest = text.split_once(':').map_or(text.as_str(), |(drive, rest)| {
        if drive.chars().count() == 1 {
            rest
        } else {
            text.as_str()
        }
    });
    rest.split('\\')
        .rfind(|part| !part.is_empty() && *part != ".")
        .unwrap_or("")
        .to_owned()
}

/// The user's name as it shows in folder paths: the Windows user name (`USERNAME`) and the
/// name of the user's own folder (`USERPROFILE`'s last part), as they can differ; names of two
/// characters or more, longest first.
pub fn user_names(username: &str, userprofile: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in [username.to_owned(), path_name(userprofile)] {
        if name.chars().count() >= 2 && !names.contains(&name) {
            names.push(name);
        }
    }
    // Longest name first; equal lengths keep no particular order.
    names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    names
}

/// The characters `re` also matches with IGNORECASE for a lower-case letter (the
/// table is the case-folding of the old program's `re`, kept so the match stays the same).
const CASEFIX: &str = include_str!("casefix.txt");

fn simple_lower(c: char) -> char {
    pytext::lower(&c.to_string()).chars().next().unwrap_or(c)
}

fn casefix(lower: char) -> Vec<char> {
    let key = format!("{:x}", u32::from(lower));
    CASEFIX
        .lines()
        .find_map(|line| {
            let mut parts = line.split(' ');
            (parts.next() == Some(key.as_str())).then(|| {
                parts
                    .filter_map(|h| u32::from_str_radix(h, 16).ok().and_then(char::from_u32))
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// A literal character of a pattern under IGNORECASE against a character of the text.
fn same_char(pattern: char, text: char) -> bool {
    if pattern == text {
        return true;
    }
    let lo = simple_lower(pattern);
    let lt = simple_lower(text);
    lt == lo || casefix(lo).contains(&lt)
}

pub(crate) fn matches_at(text: &[char], at: usize, name: &[char]) -> bool {
    at + name.len() <= text.len() && name.iter().zip(&text[at..]).all(|(p, t)| same_char(*p, *t))
}

/// Replaces one name case-insensitively in `text`, where
/// `ok(before, after)` says whether the match is allowed by its look-behind and look-ahead.
pub(crate) fn replace_name(
    text: &str,
    name: &str,
    repl: &str,
    ok: &dyn Fn(Option<char>, Option<char>) -> bool,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if matches_at(&chars, i, &name)
            && ok(
                i.checked_sub(1).map(|p| chars[p]),
                chars.get(i + name.len()).copied(),
            )
        {
            out.push_str(repl);
            i += name.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// text with the user's name in folder paths replaced by `<user name>`: the name as a whole folder
/// in a path, after a slash or backslash, up to the next one, a quote, a space, `:;,)]>` or the
/// end of the line.
pub fn scrub(text: &str, names: &[String]) -> String {
    let mut text = text.to_owned();
    for name in names {
        text = replace_name(&text, name, USER, &|before, after| {
            before.is_some_and(|c| c == '\\' || c == '/')
                && after.is_none_or(|c| {
                    matches!(
                        c,
                        '\\' | '/' | '"' | '\'' | ':' | ';' | ',' | ')' | ']' | '>'
                    ) || pytext::is_space(c)
                })
        });
    }
    text
}

/// A folder to hide: its path and what replaces it.
pub type Folder = (String, &'static str);

/// The user's own folder (`USERPROFILE`) as a [`Folder`]; none when it is empty.
pub fn user_folders(userprofile: &str) -> Vec<Folder> {
    folder_pairs(&[(userprofile, USER_FOLDER)])
}

/// The folders of `list` that are not empty, as [`Folder`]s.
pub fn folder_pairs(list: &[(&str, &'static str)]) -> Vec<Folder> {
    list.iter()
        .filter(|(path, _)| !path.trim().is_empty())
        .map(|(path, mark)| ((*path).to_owned(), *mark))
        .collect()
}

/// A path as its parts, either slash.
fn path_parts(path: &str) -> Vec<Vec<char>> {
    path.split(['\\', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| part.chars().collect())
        .collect()
}

/// The length in characters of the text at `at` when it is the folder `parts`, written with
/// `\`, `\\` (as in a JSON file) or `/` between its parts, and ending at a folder's end (not
/// inside a longer name); `None` when it is not.
fn folder_len(text: &[char], at: usize, parts: &[Vec<char>]) -> Option<usize> {
    let mut i = at;
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            match text.get(i).copied() {
                Some('/') => i += 1,
                Some('\\') => i += if text.get(i + 1) == Some(&'\\') { 2 } else { 1 },
                _ => return None,
            }
        }
        if !matches_at(text, i, part) {
            return None;
        }
        i += part.len();
    }
    let ends = text
        .get(i)
        .is_none_or(|c| !pytext::is_alnum(*c) && *c != '_');
    ends.then_some(i - at)
}

/// `text` with each folder of `folders` (the user's folder, the data folder, the Library
/// folder) replaced by its mark wherever it is written as a path, whatever the case or slash
/// (a JSON file's doubled backslashes included); the rest of the path stays. The longest
/// folder wins where two start at the same place.
pub fn scrub_folders(text: &str, folders: &[Folder]) -> String {
    let mut list: Vec<(Vec<Vec<char>>, &'static str)> = folders
        .iter()
        .map(|(path, mark)| (path_parts(path), *mark))
        .filter(|(parts, _)| !parts.is_empty())
        .collect();
    list.sort_by_key(|(parts, _)| std::cmp::Reverse(parts.iter().map(Vec::len).sum::<usize>()));
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    'next: while i < chars.len() {
        // A folder starts a path: not in the middle of a name.
        let starts = i == 0 || !(pytext::is_alnum(chars[i - 1]) || chars[i - 1] == '_');
        if starts {
            for (parts, mark) in &list {
                if let Some(len) = folder_len(&chars, i, parts) {
                    out.push_str(mark);
                    i += len;
                    continue 'next;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The one scrub of the zip's texts: the folders first, then the user's name wherever it is
/// still a folder in a path ([`scrub`]).
pub fn scrub_text(text: &str, names: &[String], folders: &[Folder]) -> String {
    scrub(&scrub_folders(text, folders), names)
}

/// A file name with the user's name in it replaced by `(user)` (the name as a whole word: not
/// next to a letter or digit).
pub fn scrub_name(file_name: &str, names: &[String]) -> String {
    let mut text = file_name.to_owned();
    for name in names {
        text = replace_name(&text, name, USER_IN_NAMES, &|before, after| {
            before.is_none_or(|c| !pytext::is_alnum(c))
                && after.is_none_or(|c| !pytext::is_alnum(c))
        });
    }
    text
}

