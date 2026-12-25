// SPDX-License-Identifier: GPL-3.0-only

//! The words the old program's XML parser (expat) gave for XML that is not well
//! formed, for the cases an action block of a pack can hit: the driver check raises it and the
//! window says "This file can't be read (<this text>)." Columns count characters of the line.
//!
//! Only the error text is made here; the parse itself is `parse_element`'s. A document this
//! scanner finds well formed (or one it does not cover, like a DOCTYPE) gets `None`.

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

fn name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b':' || c >= 0x80
}

fn name_char(c: u8) -> bool {
    name_start(c) || c.is_ascii_digit() || c == b'-' || c == b'.'
}

struct Scan<'a> {
    text: &'a [u8],
}

impl Scan<'_> {
    fn at(&self, i: usize) -> Option<u8> {
        self.text.get(i).copied()
    }

    fn err(&self, what: &str, pos: usize) -> String {
        let before = &self.text[..pos.min(self.text.len())];
        let line = 1 + before.iter().filter(|c| **c == b'\n').count();
        let start = before
            .iter()
            .rposition(|c| *c == b'\n')
            .map_or(0, |n| n + 1);
        // Characters, not bytes: expat counts a multi-byte letter once.
        let col = before[start..]
            .iter()
            .filter(|c| (**c & 0xC0) != 0x80)
            .count();
        format!("{what}: line {line}, column {col}")
    }

    fn find(&self, from: usize, pattern: &[u8]) -> Option<usize> {
        self.text
            .get(from..)?
            .windows(pattern.len())
            .position(|w| w == pattern)
            .map(|n| from + n)
    }

    fn skip_space(&self, mut i: usize) -> usize {
        while self.at(i).is_some_and(is_space) {
            i += 1;
        }
        i
    }

    fn name_end(&self, mut i: usize) -> usize {
        while self.at(i).is_some_and(name_char) {
            i += 1;
        }
        i
    }

    /// A `&...;` reference at `i` (the `&`); the position after it, or the error.
    fn reference(&self, i: usize) -> Result<usize, String> {
        let Some(next) = self.at(i + 1) else {
            return Err(self.err("unclosed token", i));
        };
        if next == b'#' {
            let mut j = i + 2;
            let hex = self.at(j) == Some(b'x');
            if hex {
                j += 1;
            }
            let from = j;
            while self.at(j).is_some_and(|c| {
                if hex {
                    c.is_ascii_hexdigit()
                } else {
                    c.is_ascii_digit()
                }
            }) {
                j += 1;
            }
            return match self.at(j) {
                None => Err(self.err("unclosed token", i)),
                Some(b';') if j > from => {
                    let digits = std::str::from_utf8(&self.text[from..j]).unwrap_or("");
                    let value = u32::from_str_radix(digits, if hex { 16 } else { 10 });
                    let valid = value.is_ok_and(|v| {
                        matches!(v, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD)
                            || (0x10000..=0x10FFFF).contains(&v)
                    });
                    if valid {
                        Ok(j + 1)
                    } else {
                        Err(self.err("reference to invalid character number", i))
                    }
                }
                Some(_) => Err(self.err("not well-formed (invalid token)", j)),
            };
        }
        if !name_start(next) {
            return Err(self.err("not well-formed (invalid token)", i + 1));
        }
        let end = self.name_end(i + 1);
        match self.at(end) {
            None => Err(self.err("unclosed token", i)),
            Some(b';') => {
                let name = &self.text[i + 1..end];
                if matches!(name, b"amp" | b"lt" | b"gt" | b"quot" | b"apos") {
                    Ok(end + 1)
                } else {
                    Err(self.err("undefined entity", i))
                }
            }
            Some(_) => Err(self.err("not well-formed (invalid token)", end)),
        }
    }

    /// A start tag at `i` (the `<`): (position after it, name, self-closing).
    fn start_tag(&self, i: usize) -> Result<(usize, Vec<u8>, bool), String> {
        let unclosed = || self.err("unclosed token", i);
        let Some(first) = self.at(i + 1) else {
            return Err(unclosed());
        };
        if !name_start(first) {
            return Err(self.err("not well-formed (invalid token)", i + 1));
        }
        let name_to = self.name_end(i + 1);
        let name = self.text[i + 1..name_to].to_vec();
        let mut seen: Vec<&[u8]> = Vec::new();
        let mut j = name_to;
        loop {
            let after = self.skip_space(j);
            let spaced = after > j;
            j = after;
            match self.at(j) {
                None => return Err(unclosed()),
                Some(b'>') => return Ok((j + 1, name, false)),
                Some(b'/') => {
                    return match self.at(j + 1) {
                        None => Err(unclosed()),
                        Some(b'>') => Ok((j + 2, name, true)),
                        Some(_) => Err(self.err("not well-formed (invalid token)", j + 1)),
                    }
                }
                Some(c) => {
                    if !spaced || !name_start(c) {
                        return Err(self.err("not well-formed (invalid token)", j));
                    }
                    let attr_to = self.name_end(j);
                    let attr = &self.text[j..attr_to];
                    if seen.contains(&attr) {
                        return Err(self.err("duplicate attribute", j));
                    }
                    seen.push(attr);
                    j = self.skip_space(attr_to);
                    match self.at(j) {
                        None => return Err(unclosed()),
                        Some(b'=') => j += 1,
                        Some(_) => return Err(self.err("not well-formed (invalid token)", j)),
                    }
                    j = self.skip_space(j);
                    let quote = match self.at(j) {
                        None => return Err(unclosed()),
                        Some(q @ (b'"' | b'\'')) => q,
                        Some(_) => return Err(self.err("not well-formed (invalid token)", j)),
                    };
                    j += 1;
                    loop {
                        match self.at(j) {
                            None => return Err(unclosed()),
                            Some(c) if c == quote => {
                                j += 1;
                                break;
                            }
                            Some(b'<') => {
                                return Err(self.err("not well-formed (invalid token)", j))
                            }
                            Some(b'&') => j = self.reference(j)?,
                            Some(_) => j += 1,
                        }
                    }
                }
            }
        }
    }

    fn check(&self) -> Result<(), String> {
        let len = self.text.len();
        let mut stack: Vec<Vec<u8>> = Vec::new();
        let mut root = false;
        let mut done = false;
        let mut i = 0;
        loop {
            if i >= len {
                return if stack.is_empty() && root {
                    Ok(())
                } else {
                    Err(self.err("no element found", len))
                };
            }
            let c = self.text[i];
            if stack.is_empty() && is_space(c) {
                i += 1;
                continue;
            }
            if stack.is_empty() && c != b'<' {
                return Err(self.err(
                    if root {
                        "junk after document element"
                    } else {
                        "syntax error"
                    },
                    i,
                ));
            }
            if c == b'&' {
                i = self.reference(i)?;
                continue;
            }
            if c != b'<' {
                i += 1;
                continue;
            }
            let rest = &self.text[i..];
            let skip = |open: &[u8], close: &[u8]| -> Option<Result<usize, String>> {
                rest.starts_with(open).then(|| {
                    self.find(i + open.len(), close)
                        .map(|n| n + close.len())
                        .ok_or_else(|| self.err("unclosed token", i))
                })
            };
            if let Some(next) = skip(b"<!--", b"-->")
                .or_else(|| skip(b"<![CDATA[", b"]]>"))
                .or_else(|| skip(b"<?", b"?>"))
            {
                i = next?;
                continue;
            }
            if rest.starts_with(b"<!") {
                // A DOCTYPE and the like: not covered here.
                return Ok(());
            }
            if done && rest.starts_with(b"</") {
                return Err(self.err("not well-formed (invalid token)", i + 1));
            }
            if done {
                return Err(self.err("junk after document element", i));
            }
            if rest.starts_with(b"</") {
                let name_to = self.name_end(i + 2);
                let close = self.skip_space(name_to);
                match self.at(close) {
                    None => return Err(self.err("unclosed token", i)),
                    Some(b'>') => {}
                    Some(_) => return Err(self.err("not well-formed (invalid token)", close)),
                }
                if stack.last().map(Vec::as_slice) != Some(&self.text[i + 2..name_to]) {
                    return Err(self.err("mismatched tag", i + 2));
                }
                stack.pop();
                done = stack.is_empty();
                i = close + 1;
                continue;
            }
            let (next, name, closed) = self.start_tag(i)?;
            root = true;
            if closed {
                done = stack.is_empty();
            } else {
                stack.push(name);
            }
            i = next;
        }
    }
}

/// `str(ElementTree.ParseError)` for a text that is not well-formed XML; `None` when this
/// finds nothing wrong (or does not cover the document).
pub fn parse_error_text(text: &str) -> Option<String> {
    Scan {
        text: text.as_bytes(),
    }
    .check()
    .err()
}

/// What a file is, for the plain sentence [`plain_read_reason`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Profile,
    DeviceFile,
}

/// The plain sentence for a file that can't be read (gripe 92): the parser's or the
/// loader's own words never reach a window. Callers log the exact `reason`.
/// "This file uses the old layout. Update it to open it." (a profile or pack in the layout
/// before the Binding Flow Editor), "This file says version N but is already in the new
/// layout." (16 S279), "This file is nested too deeply to read." (F7), "The file is empty."
/// (no XML at all), "This isn't a profile file." / "This isn't a device file." (not XML, or
/// not a device file), "This profile was made by a newer version of the program.", a declared
/// encoding this program can't read (its own sentence, naming it:
/// [`crate::file_text::RefusedEncoding`]) and otherwise "This file can't be read.".
pub fn plain_read_reason(kind: FileKind, reason: &str) -> String {
    // ONE-TIME (OT-8): before "newer version" and the generic sentence (16 S304, S305).
    if reason.contains(crate::error::OLD_LAYOUT_SENTENCE) {
        return crate::error::OLD_LAYOUT_SENTENCE.to_owned();
    }
    if let Some(refused) = refused_encoding(reason) {
        return refused.to_owned();
    }
    // ONE-TIME (OT-8): a new-layout file that says version 14-16 (16 S279), the shared sentence.
    for version in crate::profile_xml::OLD_VERSIONS {
        let sentence = crate::error::already_new_layout_sentence(version);
        if reason.contains(&sentence) {
            return sentence;
        }
    }
    // F7: a file nested too deeply is refused in the reader's own sentence.
    if reason.contains(crate::error::NESTED_TOO_DEEPLY_SENTENCE) {
        return crate::error::NESTED_TOO_DEEPLY_SENTENCE.to_owned();
    }
    let xml_parse = reason.contains(": line ") && reason.contains(", column ");
    if reason.contains("no element found") {
        return "The file is empty.".to_owned();
    }
    match kind {
        FileKind::Profile => {
            if xml_parse {
                return "This isn't a profile file.".to_owned();
            }
            if newer_profile_version(reason) {
                return "This profile was made by a newer version of Gremlin-Platforms. Update the program to open it.".to_owned();
            }
        }
        FileKind::DeviceFile => {
            // Bytes that aren't a zip are no device file either (08 S79a).
            if reason.contains("no gmap.json")
                || reason.contains("gmap.json is not one")
                || reason.contains("Not a valid zip")
            {
                return "This isn't a device file.".to_owned();
            }
        }
    }
    "This file can't be read. Check that it's the right file and try again.".to_owned()
}

/// The refused-encoding sentence inside `reason`, the encoding's name and all.
fn refused_encoding(reason: &str) -> Option<&str> {
    use crate::file_text::{REFUSED_ENCODING_END, REFUSED_ENCODING_START};
    let from = reason.find(REFUSED_ENCODING_START)?;
    let to = from + reason[from..].find(REFUSED_ENCODING_END)? + REFUSED_ENCODING_END.len();
    Some(&reason[from..to])
}

/// "This profile is of version N; only version 17 can be read." with N above every version
/// the program reads.
fn newer_profile_version(reason: &str) -> bool {
    let Some(rest) = reason.split("This profile is of version ").nth(1) else {
        return false;
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let newest = crate::profile_xml::READABLE_VERSIONS
        .iter()
        .copied()
        .max()
        .unwrap_or(0);
    digits.parse::<u32>().is_ok_and(|n| n > newest)
}

#[cfg(test)]
mod tests;
