// SPDX-License-Identifier: GPL-3.0-only

//! What the store asks of a picture file's header (`QtGui.QImageReader(path).size()` and
//! `.text(key)` in `store.picture_size` and `store.device_photo_key`): a trait so core stays
//! Qt-free, and [`HeaderProbe`], the Qt-free reader of the five picture types the store
//! accepts (PNG, JPEG, BMP, WebP; PNG text chunks). The app may inject Qt's own reader
//! through `StoreEnv::picture_probe`.

use std::fs;
use std::io::Read;
use std::path::Path;

/// The header facts of a picture file.
pub trait PictureProbe: Send + Sync {
    /// The size in pixels, or None when the file can't be read as a picture.
    fn size(&self, path: &Path) -> Option<(u32, u32)>;
    /// The text chunk `key` (PNG), "" when there is none.
    fn text(&self, path: &Path, key: &str) -> String;
}

/// The header reader that needs no Qt.
pub struct HeaderProbe;

fn head(path: &Path, limit: u64) -> Vec<u8> {
    let Ok(file) = fs::File::open(path) else {
        return Vec::new();
    };
    let mut data = Vec::new();
    let _ = file.take(limit).read_to_end(&mut data);
    data
}

const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn le32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn le16(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes(
        d.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn be16(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        d.get(at..at + 2)?.try_into().ok()?,
    )))
}

/// The pixel size a picture's first bytes give.
pub fn size_of(d: &[u8]) -> Option<(u32, u32)> {
    if d.starts_with(&PNG) {
        return Some((be32(d, 16)?, be32(d, 20)?));
    }
    if d.starts_with(b"BM") {
        let width = le32(d, 18)? as i32;
        let height = le32(d, 22)? as i32;
        return Some((width.unsigned_abs(), height.unsigned_abs()));
    }
    if d.starts_with(&[0xFF, 0xD8]) {
        let mut at = 2;
        while at + 4 <= d.len() {
            if d[at] != 0xFF {
                at += 1;
                continue;
            }
            let marker = d[at + 1];
            if marker == 0xFF {
                at += 1;
                continue;
            }
            if matches!(marker, 0x01 | 0xD0..=0xD9) {
                at += 2;
                continue;
            }
            let len = be16(d, at + 2)? as usize;
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                return Some((be16(d, at + 7)?, be16(d, at + 5)?));
            }
            at += 2 + len;
        }
        return None;
    }
    if d.len() >= 30 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        return match &d[12..16] {
            b"VP8 " => Some((le16(d, 26)? & 0x3FFF, le16(d, 28)? & 0x3FFF)),
            b"VP8L" => {
                let bits = le32(d, 21)?;
                Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
            }
            b"VP8X" => {
                let w = le16(d, 24)? | (u32::from(*d.get(26)?) << 16);
                let h = le16(d, 27)? | (u32::from(*d.get(29)?) << 16);
                Some((w + 1, h + 1))
            }
            _ => None,
        };
    }
    None
}

/// The longest text chunk the reader inflates (a device picture key is a few dozen bytes).
const MAX_TEXT: u64 = 8 << 20;

/// Inflate a zlib text body; None when it is not valid zlib.
fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(data)
        .take(MAX_TEXT)
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

/// `QImageReader(path).text(key)` for a PNG, as Qt's libpng reader gives it: the text of a
/// `tEXt`, `zTXt` or `iTXt` chunk (compressed or not) with this key ("" when there is none).
/// `tEXt` and `zTXt` text is Latin-1, `iTXt` text is UTF-8.
pub fn png_text(data: &[u8], key: &str) -> String {
    if !data.starts_with(&PNG) {
        return String::new();
    }
    let mut at = 8;
    while at + 8 <= data.len() {
        let len = be32(data, at).unwrap_or(0) as usize;
        let kind = &data[at + 4..at + 8];
        let end = at + 8 + len;
        if end > data.len() {
            break;
        }
        let body = &data[at + 8..end];
        let name_end = body.iter().position(|b| *b == 0);
        match (kind, name_end) {
            (b"tEXt", Some(i)) if &body[..i] == key.as_bytes() => {
                return body[i + 1..].iter().map(|b| char::from(*b)).collect();
            }
            (b"zTXt", Some(i)) if &body[..i] == key.as_bytes() && body.get(i + 1) == Some(&0) => {
                if let Some(text) = inflate(&body[i + 2..]) {
                    return text.iter().map(|b| char::from(*b)).collect();
                }
            }
            (b"iTXt", Some(i))
                if &body[..i] == key.as_bytes() && body.len() > i + 2 && body[i + 2] == 0 =>
            {
                // flag, method, language\0, translated keyword\0, text
                let flag = body[i + 1];
                let mut parts = body[i + 3..].splitn(3, |b| *b == 0);
                parts.next();
                parts.next();
                if let Some(text) = parts.next() {
                    let text = match flag {
                        0 => Some(text.to_vec()),
                        1 => inflate(text),
                        _ => None,
                    };
                    if let Some(text) = text {
                        return String::from_utf8_lossy(&text).into_owned();
                    }
                }
            }
            (b"IEND", _) => break,
            _ => {}
        }
        at = end + 4;
    }
    String::new()
}

impl PictureProbe for HeaderProbe {
    fn size(&self, path: &Path) -> Option<(u32, u32)> {
        size_of(&head(path, 1 << 20))
    }

    fn text(&self, path: &Path, key: &str) -> String {
        png_text(&head(path, 1 << 20), key)
    }
}
