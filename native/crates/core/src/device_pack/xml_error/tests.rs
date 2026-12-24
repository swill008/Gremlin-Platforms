// SPDX-License-Identifier: GPL-3.0-only

//! The plain sentence for an old-layout file, for the versions around 17 and for a refused
//! encoding.

use super::{plain_read_reason, FileKind};
use crate::error::GremlinError;

/// 16 S304, S305: a profile or pack in the old layout says the one sentence, not "a newer
/// version" or "can't be read". Old code: there was no old-layout reason, so the reader's
/// refusal of version 16 fell to the generic sentence.
#[test]
fn an_old_layout_reason_gives_the_old_layout_sentence() {
    let reason = GremlinError::old_layout().to_string();
    for kind in [FileKind::Profile, FileKind::DeviceFile] {
        assert_eq!(
            plain_read_reason(kind, &reason),
            "This file uses the old layout. Update it to open it."
        );
        // Wrapped by a caller's context, as the pack and Library readers pass it on.
        assert_eq!(
            plain_read_reason(kind, &format!("'{reason}'")),
            "This file uses the old layout. Update it to open it."
        );
    }
}

/// 04 S25: only version 17 is read, so 18 is "newer" and 13 is neither old layout nor newer.
/// Old code: 17 was "newer" (the program read 14 to 16).
#[test]
fn version_18_is_newer_and_17_is_not() {
    let reason = |n: u32| format!("This profile is of version {n}; only version 17 can be read.");
    assert_eq!(
        plain_read_reason(FileKind::Profile, &reason(18)),
        "This profile was made by a newer version of Gremlin-Platforms. Update the program to open it."
    );
    for n in [13, 17] {
        assert_eq!(
            plain_read_reason(FileKind::Profile, &reason(n)),
            "This file can't be read. Check that it's the right file and try again.",
            "{n}"
        );
    }
}

/// 04 (new encoding statement, answer 13 a): a declared encoding the program can't read is
/// named in the window, as the reader says it, also inside a caller's context. Old code: there
/// was no case for it, so the window showed the generic sentence.
#[test]
fn a_refused_encoding_keeps_its_own_sentence_naming_it() {
    let said = "This profile says it is written in the encoding 'Shift_JIS', which this program \
                can't read. Save it as UTF-8, ISO-8859-1 or Windows-1252.";
    assert_eq!(plain_read_reason(FileKind::Profile, said), said);
    assert_eq!(
        plain_read_reason(
            FileKind::Profile,
            &format!("p.xml couldn't be read: {said} (more)")
        ),
        said
    );
}
