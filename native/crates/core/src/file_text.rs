// SPDX-License-Identifier: GPL-3.0-only

//! A profile file's bytes as text, for every reader of one (04, new encoding statement; the
//! user's answer 13 a): the window's open, the Device Library, Search and the control API's
//! import. The XML declaration's encoding is honoured (UTF-8, ASCII, ISO-8859-1, Windows-1252);
//! any other is refused, naming it. With no declaration, bytes that aren't UTF-8 are replaced
//! and `replaced` says so: the reader adds [`crate::error::CHARACTERS_REPLACED_SENTENCE`] to
//! what it tells the user, and a closed profile read that way is never written back
//! ([`kept_as_it_was`]). A UTF-8 byte order mark is accepted silently.

use std::borrow::Cow;

use crate::error::CHARACTERS_REPLACED_SENTENCE;

/// A file's text and whether any byte couldn't be read and was replaced.
pub struct Decoded<'a> {
    pub text: Cow<'a, str>,
    pub replaced: bool,
}

/// The start of the sentence for a declared encoding this program can't read; the window's
/// plain sentence finds it by this (`device_pack::xml_error::plain_read_reason`).
pub const REFUSED_ENCODING_START: &str = "This profile says it is written in the encoding '";

/// The end of that sentence.
pub const REFUSED_ENCODING_END: &str = "Save it as UTF-8, ISO-8859-1 or Windows-1252.";

/// A declared encoding this program can't read: its name, as the file spells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedEncoding(pub String);

impl std::fmt::Display for RefusedEncoding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{REFUSED_ENCODING_START}{}', which this program can't read. {REFUSED_ENCODING_END}",
            self.0
        )
    }
}

impl std::error::Error for RefusedEncoding {}

/// Windows-1252's characters for the bytes 0x80..=0x9F (the five it leaves unused decode to
/// U+FFFD, the replacement character, and `decode` says they were replaced).
const CP1252_HIGH: [char; 32] = [
    '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{fffd}', '\u{17d}', '\u{fffd}',
    '\u{fffd}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{fffd}', '\u{17e}', '\u{178}',
];

/// The bytes Windows-1252 leaves unused.
const CP1252_UNUSED: [u8; 5] = [0x81, 0x8D, 0x8F, 0x90, 0x9D];

enum Declared {
    /// UTF-8, or ASCII (a strict subset of it).
    Utf8,
    Latin1,
    Cp1252,
}

/// The encoding named by the XML declaration, if any: `Ok(None)` when there is none or it names
/// none, `Err(name)` for one this reader doesn't support. XML puts the declaration first, so it
/// is only looked for at the start: exactly `<?xml` and a space (so `<?xml-stylesheet` is no
/// declaration), up to its first `>` (its `?>`), however long its spacing makes it.
fn declared(bytes: &[u8]) -> Result<Option<Declared>, String> {
    let Some(rest) = bytes.strip_prefix(b"<?xml") else {
        return Ok(None);
    };
    if !rest.first().is_some_and(|b| b" \t\r\n".contains(b)) {
        return Ok(None);
    }
    // The declaration ends at its first '>' (its "?>"): an unclosed one never reaches into the
    // body.
    let end = rest.iter().position(|&b| b == b'>').unwrap_or(rest.len());
    let decl = String::from_utf8_lossy(&rest[..end]);
    let Some(at) = decl.find("encoding") else {
        return Ok(None);
    };
    let after = decl[at + "encoding".len()..].trim_start();
    let Some(after) = after.strip_prefix('=') else {
        return Ok(None);
    };
    let after = after.trim_start();
    let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return Ok(None);
    };
    let name = after[1..].split(quote).next().unwrap_or("").trim();
    match name.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" | "us-ascii" | "ascii" => Ok(Some(Declared::Utf8)),
        "iso-8859-1" | "iso8859-1" | "iso_8859-1" | "latin1" | "latin-1" | "l1" => {
            Ok(Some(Declared::Latin1))
        }
        "windows-1252" | "cp1252" => Ok(Some(Declared::Cp1252)),
        _ => Err(name.to_owned()),
    }
}

/// The text of a profile file's bytes (its byte order mark left out).
pub fn decode(bytes: &[u8]) -> Result<Decoded<'_>, RefusedEncoding> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    Ok(match declared(bytes).map_err(RefusedEncoding)? {
        Some(Declared::Latin1) => Decoded {
            text: Cow::Owned(bytes.iter().map(|&b| char::from(b)).collect()),
            replaced: false,
        },
        Some(Declared::Cp1252) => Decoded {
            // The five bytes Windows-1252 leaves unused count as replaced, as Python's cp1252
            // refuses them: the warning shows and a closed profile isn't written back.
            replaced: bytes.iter().any(|b| CP1252_UNUSED.contains(b)),
            text: Cow::Owned(
                bytes
                    .iter()
                    .map(|&b| match b {
                        0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
                        _ => char::from(b),
                    })
                    .collect(),
            ),
        },
        Some(Declared::Utf8) | None => match std::str::from_utf8(bytes) {
            Ok(text) => Decoded {
                text: Cow::Borrowed(text),
                replaced: false,
            },
            Err(_) => Decoded {
                text: String::from_utf8_lossy(bytes),
                replaced: true,
            },
        },
    })
}

/// Whether the replaced-characters sentence for `path` hasn't been logged yet in this program
/// run: a Search re-reads the same closed profile often, and the log says it once per file.
pub fn first_replaced_log(path: &str) -> bool {
    static SAID: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    SAID.get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(path.to_owned())
}

/// Why a closed profile whose read replaced characters isn't written back (the lead's call under
/// the answer 13 a: nothing is lost silently): the file named, with the shared sentence.
pub fn kept_as_it_was(name: &str) -> String {
    format!("{name} wasn't changed: {CHARACTERS_REPLACED_SENTENCE} It was left as it was.")
}

#[cfg(test)]
mod tests;
