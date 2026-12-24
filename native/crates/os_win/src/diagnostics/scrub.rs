// SPDX-License-Identifier: GPL-3.0-only

//! The scrub of Save Diagnostics (01 S132, S240): the user's name and folders replaced by
//! placeholders in the zip's texts and file names. Moved out of `diagnostics.rs` (the file
//! size rule); the placeholders themselves stay in [`super`].
//!
//! Limit: a path is split on `\`, `/` only. A percent-encoded one (`C%3A%5CUsers%5C...`) is not
//! scrubbed and the privacy check does not read it either: no writer of such a line was found
//! (after-checkpoint question 2 a; 01 S132 lists the forms that are read).

use gremlin_core::pytext;
use windows::core::{GUID, HSTRING};
use windows::Win32::Storage::FileSystem::GetShortPathNameW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Favorites, FOLDERID_Links,
    FOLDERID_LocalAppData, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_RoamingAppData,
    FOLDERID_SavedGames, FOLDERID_SkyDrive, FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT,
};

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
    user_names_with(username, userprofile, short_path(userprofile).as_deref())
}

/// [`user_names`] with the 8.3 short form of the user's folder (`C:\Users\STACIE~1`) given:
/// its last part is a name too (tests give their own).
pub fn user_names_with(username: &str, userprofile: &str, short: Option<&str>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let short_name = short.map(path_name).unwrap_or_default();
    for name in [username.to_owned(), path_name(userprofile), short_name] {
        if name.chars().count() >= 2 && !names.contains(&name) {
            names.push(name);
        }
    }
    // Longest name first; equal lengths keep no particular order.
    names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    names
}

/// The 8.3 short form of an existing path as Windows gives it (`C:\Users\STACIE~1` for
/// `C:\Users\Stacie Williamson`); `None` when the path is empty, does not exist, has no short
/// form or it is the same as the path.
pub fn short_path(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    let mut buf = vec![0u16; 1024];
    // SAFETY: the HSTRING is a valid null-terminated wide string and `buf` is a writable buffer
    // whose length is given; the call writes at most that many units.
    let len = unsafe { GetShortPathNameW(&HSTRING::from(path), Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    let short = String::from_utf16(&buf[..len]).ok()?;
    (!short.eq_ignore_ascii_case(path)).then_some(short)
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

/// Windows' known folders that are replaced wherever they are (01 S132): the mark each becomes
/// and its id. The one list: the privacy check reads the marks from here too.
const KNOWN_FOLDERS: [(&str, GUID); 12] = [
    ("<Desktop>", FOLDERID_Desktop),
    ("<Documents>", FOLDERID_Documents),
    ("<Downloads>", FOLDERID_Downloads),
    ("<Pictures>", FOLDERID_Pictures),
    ("<Music>", FOLDERID_Music),
    ("<Videos>", FOLDERID_Videos),
    ("<OneDrive>", FOLDERID_SkyDrive),
    ("<Saved Games>", FOLDERID_SavedGames),
    ("<AppData>", FOLDERID_RoamingAppData),
    ("<Local AppData>", FOLDERID_LocalAppData),
    ("<Favorites>", FOLDERID_Favorites),
    ("<Links>", FOLDERID_Links),
];

/// The marks of [`KNOWN_FOLDERS`] (the privacy check reads them as placeholders).
pub fn known_folder_marks() -> impl Iterator<Item = &'static str> {
    KNOWN_FOLDERS.iter().map(|(mark, _)| *mark)
}

/// Where Windows keeps a known folder now (it can be moved off the user's folder, such as a
/// Documents folder on E:); `None` when Windows doesn't say.
fn known_folder_path(id: &GUID) -> Option<String> {
    // SAFETY: `id` is a valid GUID; on success Windows hands back a null-terminated wide string
    // that is read once and then freed with CoTaskMemFree, as the API requires.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
        text
    }
}

/// The known folders as they are on this PC, each with its mark (01 S132).
pub fn known_folders() -> Vec<Folder> {
    known_folders_from(
        KNOWN_FOLDERS
            .iter()
            .filter_map(|(mark, id)| known_folder_path(id).map(|path| (path, *mark)))
            .collect(),
    )
}

/// [`known_folders`] for the given paths (tests give their own).
pub(crate) fn known_folders_from(paths: Vec<(String, &'static str)>) -> Vec<Folder> {
    let paths: Vec<(String, &'static str)> = paths
        .into_iter()
        // A known folder that is a whole drive (`D:\`) would hide every path on that drive and
        // the privacy check would no longer see a drive: leave it out.
        .filter(|(path, _)| path_parts(path).len() > 1)
        .collect();
    let list: Vec<(&str, &'static str)> = paths.iter().map(|(p, m)| (p.as_str(), *m)).collect();
    folder_pairs(&list)
}

/// The folders to hide that Windows and the user decide: the user's own folder (`USERPROFILE`,
/// none when it is empty) and the known folders ([`known_folders`]). Where a known folder lies
/// inside the user's folder the longer one wins ([`scrub_folders`]).
pub fn user_folders(userprofile: &str) -> Vec<Folder> {
    user_folders_with(userprofile, short_path(userprofile).as_deref())
}

/// [`user_folders`] with the 8.3 short form of the user's folder given: it is hidden as the user's
/// folder too (tests give their own).
pub fn user_folders_with(userprofile: &str, short: Option<&str>) -> Vec<Folder> {
    let mut list = folder_pairs(&[(userprofile, USER_FOLDER)]);
    list.extend(folder_pairs(&[(short.unwrap_or(""), USER_FOLDER)]));
    list.extend(known_folders());
    list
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

/// The `%XX` at `at` as the ASCII character it stands for (a `file:///` address writes a space
/// as `%20`).
fn percent_char(text: &[char], at: usize) -> Option<char> {
    let hi = text.get(at + 1)?.to_digit(16)?;
    let lo = text.get(at + 2)?.to_digit(16)?;
    u8::try_from(hi * 16 + lo)
        .ok()
        .filter(u8::is_ascii)
        .map(char::from)
}

/// Where the part `part` of a path ends when it starts at `at` (any case; a `%XX` stands for its
/// character); `None` when the text there is not the part.
fn part_end(text: &[char], at: usize, part: &[char]) -> Option<usize> {
    let mut i = at;
    for &want in part {
        let (c, len) = match text.get(i).copied()? {
            '%' => percent_char(text, i).map_or(('%', 1), |c| (c, 3)),
            c => (c, 1),
        };
        if !same_char(want, c) {
            return None;
        }
        i += len;
    }
    Some(i)
}

/// The length in characters of the text at `at` when it is the folder `parts`, written in any
/// way a path is written (01 S132): with `\`, with a run of backslashes (`\\` inside a JSON
/// string, more inside a JSON string in a JSON string) or with `/` between its parts (a
/// `file:///` address too, where a space is `%20`), and ending at a folder's end (not inside a
/// longer name); `None` when it is not.
fn folder_len(text: &[char], at: usize, parts: &[Vec<char>]) -> Option<usize> {
    let mut i = at;
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            let start = i;
            while matches!(text.get(i), Some('/' | '\\')) {
                i += 1;
            }
            if i == start {
                return None;
            }
        }
        i = part_end(text, i, part)?;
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
