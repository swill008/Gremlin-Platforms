// SPDX-License-Identifier: GPL-3.0-only

//! F8 (04, new encoding statement; answer 13 a): a profile file's encoding is read as declared
//! (by the one decoder, `gremlin_core::file_text`), bad UTF-8 opens with the replaced-characters
//! warning, and a clean file says nothing.

use gremlin_core::error::CHARACTERS_REPLACED_SENTENCE;

use super::tests::world;
use super::*;

const ID: &str = "22222222-2222-4222-8222-222222222222";

/// A small profile whose one device is named `name`, under `head` (the XML declaration).
fn profile(head: &str, name: &str) -> Vec<u8> {
    let mut bytes = head.as_bytes().to_vec();
    bytes.extend_from_slice(
        format!(
            "<profile version=\"17\"><inputs/><settings><startup-mode>Last Active</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><library/>\
             <modes><mode>Default</mode></modes><scripts/><devices><device>\
             <device-id>{{{ID}}}</device-id><device-name>"
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(name.as_bytes());
    bytes.extend_from_slice(b"</device-name></device></devices></profile>");
    bytes
}

/// The device's name once `bytes` is opened, and the load warnings.
fn open(tag: &str, bytes: &[u8]) -> (Option<String>, Vec<String>) {
    let w = world(tag, 0);
    std::fs::write(w.dir.0.join("p.xml"), bytes).unwrap();
    let warnings = w.host.load(&w.dir.0.join("p.xml")).unwrap();
    let name = w.host.profile_names().get(&ID.to_uppercase()).cloned();
    (name, warnings)
}

/// Fails on the old code: the Latin-1 byte was replaced and the name came out with U+FFFD.
#[test]
fn a_latin1_profile_with_a_declaration_opens_with_its_characters() {
    let mut bytes = profile(
        "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>",
        "Caf@ Stick",
    );
    let at = bytes.iter().position(|&b| b == b'@').unwrap();
    bytes[at] = 0xE9;
    let (name, warnings) = open("f8-latin1", &bytes);
    assert_eq!(name.as_deref(), Some("Caf\u{e9} Stick"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Fails on the old code: 0x93/0x94 became U+FFFD.
#[test]
fn a_windows_1252_profile_reads_its_curly_quotes() {
    let mut bytes = profile("<?xml version='1.0' encoding='windows-1252'?>", "@Quoted@");
    let (a, b) = (
        bytes.iter().position(|&x| x == b'@').unwrap(),
        bytes.iter().rposition(|&x| x == b'@').unwrap(),
    );
    bytes[a] = 0x93;
    bytes[b] = 0x94;
    let (name, warnings) = open("f8-1252", &bytes);
    assert_eq!(name.as_deref(), Some("\u{201c}Quoted\u{201d}"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Fails on the old code: it opened with no warning.
#[test]
fn bad_utf8_with_no_declaration_opens_with_the_replaced_warning() {
    let mut bytes = profile("<?xml version=\"1.0\"?>", "Caf@ Stick");
    let at = bytes.iter().position(|&b| b == b'@').unwrap();
    bytes[at] = 0xE9;
    let (name, warnings) = open("f8-bad", &bytes);
    assert_eq!(name.as_deref(), Some("Caf\u{fffd} Stick"));
    assert_eq!(warnings, vec![CHARACTERS_REPLACED_SENTENCE.to_owned()]);
}

#[test]
fn a_clean_utf8_file_with_or_without_a_byte_order_mark_has_no_warning() {
    let clean = profile(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "Caf\u{e9} Stick",
    );
    let (name, warnings) = open("f8-clean", &clean);
    assert_eq!(name.as_deref(), Some("Caf\u{e9} Stick"));
    assert!(warnings.is_empty(), "{warnings:?}");
    let mut marked = b"\xEF\xBB\xBF".to_vec();
    marked.extend(clean);
    let (name, warnings) = open("f8-bom", &marked);
    assert_eq!(name.as_deref(), Some("Caf\u{e9} Stick"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn an_unsupported_declared_encoding_is_refused_with_its_name() {
    let w = world("f8-refuse", 0);
    std::fs::write(
        w.dir.0.join("p.xml"),
        profile("<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>", "x"),
    )
    .unwrap();
    let issue = w.host.load(&w.dir.0.join("p.xml")).unwrap_err();
    assert!(matches!(issue, ProfileLoadError::Refused(_)), "{issue}");
    assert!(issue.detail().contains("Shift_JIS"), "{issue}");
    assert_eq!(w.host.profile_path(), None);
}

/// CHECK-F8 nit 4: a declared UTF-8 with a bad byte warns like an undeclared one. Passes on the
/// old code too (its UTF-8 arm replaced and said it); it pins that a declaration hides nothing.
#[test]
fn a_declared_utf8_file_with_a_bad_byte_warns() {
    let mut bytes = profile("<?xml version=\"1.0\" encoding=\"UTF-8\"?>", "Caf@ Stick");
    let at = bytes.iter().position(|&b| b == b'@').unwrap();
    bytes[at] = 0xE9;
    let (name, warnings) = open("f8-utf8-bad", &bytes);
    assert_eq!(name.as_deref(), Some("Caf\u{fffd} Stick"));
    assert_eq!(warnings, vec![CHARACTERS_REPLACED_SENTENCE.to_owned()]);
}

/// Answer 13 a: ASCII (a strict subset of UTF-8) is honoured. Fails on the old code: it was
/// refused as an encoding the program can't read.
#[test]
fn a_declared_ascii_profile_opens() {
    for ascii in ["US-ASCII", "ascii"] {
        let head = format!("<?xml version=\"1.0\" encoding=\"{ascii}\"?>");
        let (name, warnings) = open(&format!("f8-{ascii}"), &profile(&head, "Plain Stick"));
        assert_eq!(name.as_deref(), Some("Plain Stick"), "{ascii}");
        assert!(warnings.is_empty(), "{ascii}: {warnings:?}");
    }
}

/// CHECK-F8 nit 5: the declaration is read however far its spacing takes it. Fails on the old
/// code: only 256 bytes were looked at, so the Latin-1 byte was replaced with a warning.
#[test]
fn a_declaration_spread_past_256_bytes_is_still_read() {
    let head = format!(
        "<?xml version=\"1.0\"{}encoding=\"ISO-8859-1\"?>",
        " ".repeat(300)
    );
    let mut bytes = profile(&head, "Caf@ Stick");
    let at = bytes.iter().position(|&b| b == b'@').unwrap();
    bytes[at] = 0xE9;
    let (name, warnings) = open("f8-long-decl", &bytes);
    assert_eq!(name.as_deref(), Some("Caf\u{e9} Stick"));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// CHECK-F8 nit 5: a stylesheet instruction (`<?xml-stylesheet`) is no declaration. Fails on the
/// old code: "encoding" inside its href was taken for a declared encoding and refused.
#[test]
fn a_stylesheet_instruction_declares_no_encoding() {
    let bytes = profile(
        "<?xml-stylesheet href=\"encoding='Big5'.xsl\"?>",
        "Plain Stick",
    );
    let (name, warnings) = open("f8-stylesheet", &bytes);
    assert_eq!(name.as_deref(), Some("Plain Stick"));
    assert!(warnings.is_empty(), "{warnings:?}");
}
