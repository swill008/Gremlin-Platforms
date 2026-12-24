// SPDX-License-Identifier: GPL-3.0-only

//! The one decoder of a profile file's bytes (04, new encoding statement; answer 13 a). The
//! module is new (it moved from the app's open profile), so these don't build on the old code;
//! the readers' own tests (app `profile_host/encoding_tests.rs`, `library_profiles/tests.rs`,
//! `library_copy/tests/other.rs`, the API's `profile_tests.rs`) are the old-code proofs.

use std::borrow::Cow;

use super::*;

fn text(bytes: &[u8]) -> (String, bool) {
    let decoded = decode(bytes).unwrap();
    (decoded.text.into_owned(), decoded.replaced)
}

#[test]
fn the_declared_encodings_are_honoured() {
    let mut latin1 = b"<?xml version='1.0' encoding='ISO-8859-1'?><a>caf_</a>".to_vec();
    *latin1.iter_mut().rfind(|b| **b == b'_').unwrap() = 0xE9;
    assert_eq!(
        text(&latin1),
        (
            "<?xml version='1.0' encoding='ISO-8859-1'?><a>caf\u{e9}</a>".to_owned(),
            false
        )
    );
    let cp1252 = b"<?xml version=\"1.0\" encoding=\"windows-1252\"?><a>\x80\x93</a>";
    assert!(text(cp1252).0.ends_with("<a>\u{20ac}\u{201c}</a>"));
    for ascii in ["US-ASCII", "ascii"] {
        let bytes = format!("<?xml version=\"1.0\" encoding=\"{ascii}\"?><a>x</a>");
        assert_eq!(text(bytes.as_bytes()), (bytes.clone(), false), "{ascii}");
    }
}

#[test]
fn bad_utf8_is_replaced_and_said_with_or_without_a_utf8_declaration() {
    for head in [
        "",
        "<?xml version=\"1.0\"?>",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
    ] {
        let mut bytes = head.as_bytes().to_vec();
        bytes.extend_from_slice(b"<a>caf\xE9</a>");
        let (text, replaced) = text(&bytes);
        assert!(replaced, "{head}");
        assert!(text.ends_with("<a>caf\u{fffd}</a>"), "{head}: {text}");
    }
}

#[test]
fn a_clean_file_is_borrowed_and_its_byte_order_mark_left_out() {
    let decoded = decode(b"\xEF\xBB\xBF<a>caf\xC3\xA9</a>").unwrap();
    assert!(matches!(decoded.text, Cow::Borrowed("<a>caf\u{e9}</a>")));
    assert!(!decoded.replaced);
}

#[test]
fn another_declared_encoding_is_refused_with_its_name() {
    let refused = decode(b"<?xml version=\"1.0\" encoding=\"Shift_JIS\"?><a/>").err();
    assert_eq!(refused, Some(RefusedEncoding("Shift_JIS".to_owned())));
    assert_eq!(
        refused.unwrap().to_string(),
        "This profile says it is written in the encoding 'Shift_JIS', which this program can't \
         read. Save it as UTF-8, ISO-8859-1 or Windows-1252."
    );
}

/// XML's declaration is first and is exactly `<?xml` and a space: a stylesheet instruction
/// (`<?xml-stylesheet`) declares nothing, and one spread past 256 bytes is still read.
#[test]
fn only_a_declaration_at_the_start_counts_however_long() {
    let sheet = b"<?xml-stylesheet href=\"encoding='Big5'.xsl\"?><a/>";
    assert_eq!(
        text(sheet),
        (String::from_utf8(sheet.to_vec()).unwrap(), false)
    );
    let late = b"<a/><?xml version=\"1.0\" encoding=\"Shift_JIS\"?>";
    assert!(decode(late).is_ok(), "not at the start: no declaration");
    let mut long = format!(
        "<?xml version=\"1.0\"{}encoding=\"ISO-8859-1\"?><a>_</a>",
        " ".repeat(300)
    )
    .into_bytes();
    *long.iter_mut().rfind(|b| **b == b'_').unwrap() = 0xE9;
    let (text, replaced) = text(&long);
    assert!(!replaced);
    assert!(text.ends_with("<a>\u{e9}</a>"), "{text}");
}

#[test]
fn a_closed_profile_kept_as_it_was_names_the_file_with_the_shared_sentence() {
    assert_eq!(
        kept_as_it_was("p.xml"),
        format!(
            "p.xml wasn't changed: {} It was left as it was.",
            crate::error::CHARACTERS_REPLACED_SENTENCE
        )
    );
}

/// Fails on the old code: an unclosed declaration (no `?>`) was searched to the end of the file,
/// so an `encoding=` in the body was taken as the declared encoding and refused.
#[test]
fn an_unclosed_declaration_stops_at_its_first_close_bracket() {
    let bytes = b"<?xml version=\"1.0\"><a title=\"encoding='Shift_JIS'\">caf\xC3\xA9</a>";
    let (text, replaced) = text(bytes);
    assert!(text.ends_with("caf\u{e9}</a>"), "{text}");
    assert!(!replaced);
}

/// Fails on the old code: the five bytes Windows-1252 leaves unused were read as controls with
/// `replaced` false (Python's cp1252 refuses them).
#[test]
fn windows_1252_unused_bytes_count_as_replaced() {
    for byte in [0x81u8, 0x8D, 0x8F, 0x90, 0x9D] {
        let mut bytes = b"<?xml version=\"1.0\" encoding=\"windows-1252\"?><a>".to_vec();
        bytes.push(byte);
        bytes.extend_from_slice(b"</a>");
        let (decoded, replaced) = text(&bytes);
        assert!(replaced, "{byte:#x}");
        assert!(
            decoded.ends_with("<a>\u{fffd}</a>"),
            "{byte:#x}: {decoded:?}"
        );
    }
    let used = b"<?xml version=\"1.0\" encoding=\"cp1252\"?><a>\x80\x9F</a>";
    assert!(!text(used).1);
}
