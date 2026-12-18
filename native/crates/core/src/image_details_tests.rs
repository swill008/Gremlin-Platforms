// SPDX-License-Identifier: GPL-3.0-only

//! 08 S138: a picture loses what hides in it and keeps what shows it. The pictures are built
//! by hand here. On the old code `strip` did not exist, so each test fails by not compiling.

use super::*;

fn seg(marker: u8, body: &[u8]) -> Vec<u8> {
    let len = (body.len() + 2) as u16;
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(body);
    out
}

/// An Exif part (little endian) with the turn `turn` and a GPS pointer and text after it.
fn exif(turn: u8) -> Vec<u8> {
    let mut body = b"Exif\0\0II*\0\x08\0\0\0".to_vec();
    body.extend_from_slice(&[2, 0]);
    body.extend_from_slice(&[0x12, 0x01, 3, 0, 1, 0, 0, 0, turn, 0, 0, 0]);
    body.extend_from_slice(&[0x25, 0x88, 4, 0, 1, 0, 0, 0, 0x1A, 0, 0, 0]);
    body.extend_from_slice(&[0, 0, 0, 0]);
    body.extend_from_slice(b"SECRETGPS 51.5N 0.1W");
    seg(0xE1, &body)
}

const JFIF: &[u8] = b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0";
const ICC: &[u8] = b"ICC_PROFILE\0\x01\x01profile-bytes";
const SCAN: &[u8] = &[
    0xFF, 0xDA, 0, 4, 1, 0, 0x12, 0x34, 0xFF, 0x00, 0x56, 0xFF, 0xD9,
];

fn jpeg(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    for part in parts {
        out.extend_from_slice(part);
    }
    out.extend_from_slice(SCAN);
    out
}

fn has(data: &[u8], needle: &[u8]) -> bool {
    data.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn a_jpeg_loses_its_exif_gps_and_comments_but_keeps_profile_and_turn() {
    let made_by = seg(0xED, b"Photoshop 3.0\0made by Sam");
    let photo = jpeg(&[
        seg(0xE0, JFIF),
        exif(6),
        seg(0xFE, b"a comment from Sam"),
        seg(0xE2, ICC),
        made_by,
        seg(
            0xE1,
            b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>Sam</x:xmpmeta>",
        ),
    ]);
    let clean = strip(&photo);
    assert!(!has(&clean, b"SECRETGPS"));
    assert!(!has(&clean, b"Sam"));
    assert!(!has(&clean, b"xmpmeta"));
    assert!(has(&clean, ICC), "the colour profile stays");
    assert!(has(&clean, JFIF));
    assert!(clean.ends_with(SCAN), "the picture's own data is unchanged");
    // The turn is still there, as the only thing in an Exif part, right after the JFIF part.
    let at = 2 + 4 + JFIF.len();
    assert_eq!(&clean[at..at + 2], &[0xFF, 0xE1]);
    let len = u16::from_be_bytes([clean[at + 2], clean[at + 3]]) as usize;
    assert_eq!(exif_turn(&clean[at + 4..at + 2 + len]), Some(6));
    assert!(!has(&clean, b"GPS"));
    assert_eq!(
        strip(&clean),
        clean,
        "cleaning a clean picture changes nothing"
    );
}

#[test]
fn a_jpeg_that_is_not_turned_keeps_no_exif_at_all() {
    let photo = jpeg(&[seg(0xE0, JFIF), exif(1)]);
    let clean = strip(&photo);
    assert_eq!(clean, jpeg(&[seg(0xE0, JFIF)]));
    // A clean picture is the same bytes.
    let plain = jpeg(&[seg(0xE0, JFIF), seg(0xE2, ICC)]);
    assert_eq!(strip(&plain), plain);
}

/// A PNG chunk with a made-up check value (nothing here reads it).
fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&[1, 2, 3, 4]);
    out
}

fn kinds(png: &[u8]) -> Vec<String> {
    let mut at = 8;
    let mut out = Vec::new();
    while at + 8 <= png.len() {
        let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
        out.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
        at += 12 + len;
    }
    out
}

fn png(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = PNG.to_vec();
    for c in chunks {
        out.extend_from_slice(c);
    }
    out
}

#[test]
fn a_png_loses_its_text_exif_and_time_but_keeps_the_programs_own_key() {
    let key = format!("{DEVICE_PHOTO_KEY}\0abc123");
    let photo = png(&[
        chunk(b"IHDR", &[0; 13]),
        chunk(b"tEXt", b"Author\0Sam"),
        chunk(b"zTXt", b"Comment\0\0xx"),
        chunk(b"iTXt", b"Software\0\0\0\0\0Sam's editor"),
        chunk(b"eXIf", b"SECRETGPS"),
        chunk(b"tIME", &[7, 0xE9, 12, 18, 1, 2, 3]),
        chunk(b"tEXt", key.as_bytes()),
        chunk(b"IDAT", b"pixels"),
        chunk(b"IEND", b""),
    ]);
    let clean = strip(&photo);
    assert_eq!(kinds(&clean), ["IHDR", "tEXt", "IDAT", "IEND"]);
    assert!(!has(&clean, b"Sam") && !has(&clean, b"SECRETGPS"));
    assert!(has(&clean, key.as_bytes()), "photo_key_matches reads it");
    assert_eq!(strip(&clean), clean);
}

#[test]
fn damaged_and_other_pictures_come_back_as_they_are() {
    let photo = png(&[chunk(b"IHDR", &[0; 13]), chunk(b"tEXt", b"Author\0Sam")]);
    // No end chunk: damaged.
    assert_eq!(strip(&photo), photo);
    let cut = &photo[..photo.len() - 5];
    assert_eq!(strip(cut), cut);
    let jpg = jpeg(&[seg(0xE0, JFIF), exif(6)]);
    let cut = &jpg[..jpg.len() - SCAN.len() - 6];
    assert_eq!(strip(cut), cut);
    assert_eq!(strip(b"GIF89a....Sam"), b"GIF89a....Sam");
    assert_eq!(strip(b""), b"");
}
