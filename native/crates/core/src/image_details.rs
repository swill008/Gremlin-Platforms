// SPDX-License-Identifier: GPL-3.0-only

//! A picture without the details a camera or an editor hides in it (08 S138): where and when it
//! was taken, who made it, the program that saved it. Only the picture's own data stays, and
//! what a viewer needs to show it as it was meant: the colour profile and, for a JPEG, the way
//! it is turned.

use crate::module_pictures::DEVICE_PHOTO_KEY;

const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The picture `bytes` without its hidden details. A picture of another type, and one that is
/// damaged, come back as they are. A clean picture comes back unchanged.
pub fn strip(bytes: &[u8]) -> Vec<u8> {
    let cleaned = if bytes.starts_with(&PNG) {
        strip_png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        strip_jpeg(bytes)
    } else {
        None
    };
    cleaned.unwrap_or_else(|| bytes.to_vec())
}

/// PNG: drops the text chunks (tEXt, zTXt, iTXt), the Exif chunk and the time chunk. The text
/// chunk that holds the device photo's own key stays: the program reads it back
/// (`photo_key_matches`). None: the data is damaged.
fn strip_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = bytes[..8].to_vec();
    let mut at = 8;
    while at < bytes.len() {
        let head = bytes.get(at..at + 8)?;
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let end = at.checked_add(12)?.checked_add(len)?;
        let chunk = bytes.get(at..end)?;
        let kind = &head[4..8];
        let keep = match kind {
            b"eXIf" | b"tIME" => false,
            b"tEXt" | b"zTXt" | b"iTXt" => {
                let body = &chunk[8..8 + len];
                body.split(|b| *b == 0).next() == Some(DEVICE_PHOTO_KEY.as_bytes())
            }
            _ => true,
        };
        if keep {
            out.extend_from_slice(chunk);
        }
        at = end;
        if kind == b"IEND" {
            // Whatever follows the last chunk is not part of the picture; it stays as it is.
            out.extend_from_slice(&bytes[at..]);
            return Some(out);
        }
    }
    None
}

/// JPEG: drops the Exif, XMP and other application parts (APP1 to APP13, except the colour
/// profile in APP2) and the comments. The way the picture is turned is kept as a small Exif part
/// with only that. None: the data is damaged.
fn strip_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = bytes[..2].to_vec();
    // Where the leading JFIF part ends: the Exif part with the turn goes there.
    let mut after_jfif = 2;
    let mut leading = true;
    let mut turn = None;
    let mut at = 2;
    while at < bytes.len() {
        if bytes[at] != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            0xFF => {
                // Fill byte.
                at += 1;
                continue;
            }
            // A part with no length: the start of an image, a restart or a bare marker.
            0x01 | 0xD0..=0xD8 => {
                out.extend_from_slice(&bytes[at..at + 2]);
                at += 2;
                leading = false;
                continue;
            }
            // The end of the picture or its data: all of the rest is the picture's own.
            0xD9 | 0xDA => {
                out.extend_from_slice(&bytes[at..]);
                if let Some(turn) = turn.filter(|t| *t != 1) {
                    out.splice(after_jfif..after_jfif, turn_part(turn));
                }
                return Some(out);
            }
            _ => {}
        }
        let len = u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?]) as usize;
        if len < 2 {
            return None;
        }
        let end = at.checked_add(2)?.checked_add(len)?;
        let part = bytes.get(at..end)?;
        let body = &part[4..];
        let keep = match marker {
            0xE1 => {
                if turn.is_none() {
                    turn = exif_turn(body);
                }
                false
            }
            0xE2 => body.starts_with(b"ICC_PROFILE\0"),
            0xE3..=0xED | 0xFE => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(part);
            if leading && marker == 0xE0 {
                after_jfif = out.len();
            } else {
                leading = false;
            }
        }
        at = end;
    }
    None
}

/// The way an Exif part (its bytes after the length) says the picture is turned: 1 to 8.
fn exif_turn(body: &[u8]) -> Option<u16> {
    let tiff = body.strip_prefix(b"Exif\0\0")?;
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let b = [*tiff.get(at)?, *tiff.get(at + 1)?];
        Some(if big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let b = [
            *tiff.get(at)?,
            *tiff.get(at + 1)?,
            *tiff.get(at + 2)?,
            *tiff.get(at + 3)?,
        ];
        Some(if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    };
    let first = u32_at(4)? as usize;
    let count = u16_at(first)? as usize;
    for i in 0..count {
        let entry = first.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        if u16_at(entry)? == 0x0112 {
            let value = u16_at(entry + 8)?;
            return (1..=8).contains(&value).then_some(value);
        }
    }
    None
}

/// An Exif part that holds only the turn, with its marker and length.
fn turn_part(turn: u16) -> Vec<u8> {
    let mut part = vec![0xFF, 0xE1, 0x00, 0x22];
    part.extend_from_slice(b"Exif\0\0");
    part.extend_from_slice(b"MM\0\x2A\0\0\0\x08");
    // One entry: tag 0x0112, type SHORT, one value.
    part.extend_from_slice(&[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1]);
    part.extend_from_slice(&turn.to_be_bytes());
    part.extend_from_slice(&[0, 0]);
    // No next list.
    part.extend_from_slice(&[0, 0, 0, 0]);
    part
}

#[cfg(test)]
#[path = "image_details_tests.rs"]
mod tests;
