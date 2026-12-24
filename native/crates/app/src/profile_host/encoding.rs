// SPDX-License-Identifier: GPL-3.0-only

//! Reading a profile file's bytes as text (04 S26): the XML declaration's encoding is honoured
//! (UTF-8, ISO-8859-1, Windows-1252; any other is refused with its name); with no declaration,
//! bytes that aren't UTF-8 are replaced and `replaced` says so, for the load warnings. A UTF-8
//! byte order mark is accepted silently.

use gremlin_core::profile_model::ProfileLoadError;

/// A profile file's text and whether any byte couldn't be read and was replaced.
pub(super) struct Decoded {
    pub text: String,
    pub replaced: bool,
}

/// Windows-1252's characters for the bytes 0x80..=0x9F (the five it leaves unused stay the
/// control characters of the same number).
const CP1252_HIGH: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

enum Declared {
    Utf8,
    Latin1,
    Cp1252,
}

/// The encoding named by the `<?xml ... encoding="..."?>` declaration at the start, if any:
/// `Ok(None)` when it names none, `Err(name)` for one this reader doesn't support.
fn declared(bytes: &[u8]) -> Result<Option<Declared>, String> {
    let head = &bytes[..bytes.len().min(256)];
    if !head.starts_with(b"<?xml") {
        return Ok(None);
    }
    let end = head
        .windows(2)
        .position(|w| w == b"?>")
        .unwrap_or(head.len());
    let decl = String::from_utf8_lossy(&head[..end]).into_owned();
    let Some(at) = decl.find("encoding") else {
        return Ok(None);
    };
    let rest = decl[at + "encoding".len()..].trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return Ok(None);
    };
    let rest = rest.trim_start();
    let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return Ok(None);
    };
    let name = rest[1..].split(quote).next().unwrap_or("").trim();
    match name.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => Ok(Some(Declared::Utf8)),
        "iso-8859-1" | "iso8859-1" | "iso_8859-1" | "latin1" | "latin-1" | "l1" => {
            Ok(Some(Declared::Latin1))
        }
        "windows-1252" | "cp1252" => Ok(Some(Declared::Cp1252)),
        _ => Err(name.to_owned()),
    }
}

/// The text of a profile file's bytes.
pub(super) fn decode(bytes: &[u8]) -> Result<Decoded, ProfileLoadError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let declared = declared(bytes).map_err(|name| {
        ProfileLoadError::Refused(format!(
            "This profile says it is written in the encoding '{name}', which this program can't read. \
             Save it as UTF-8, ISO-8859-1 or Windows-1252."
        ))
    })?;
    Ok(match declared {
        Some(Declared::Latin1) => Decoded {
            text: bytes.iter().map(|&b| char::from(b)).collect(),
            replaced: false,
        },
        Some(Declared::Cp1252) => Decoded {
            text: bytes
                .iter()
                .map(|&b| match b {
                    0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
                    _ => char::from(b),
                })
                .collect(),
            replaced: false,
        },
        Some(Declared::Utf8) | None => match String::from_utf8(bytes.to_vec()) {
            Ok(text) => Decoded {
                text,
                replaced: false,
            },
            Err(_) => Decoded {
                text: String::from_utf8_lossy(bytes).into_owned(),
                replaced: true,
            },
        },
    })
}
