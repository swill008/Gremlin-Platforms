// SPDX-License-Identifier: GPL-3.0-only

//! Damaged files (the damaged-file study, findings/q3-damaged-files.md; post-C batch 1): each
//! test opens the study's smallest file for its fault. The lead's rule: "nothing is lost or
//! changed silently".

use super::*;
use crate::device_pack::xml_error::{plain_read_reason, FileKind};
use crate::profile_xml::{MAX_DEPTH, NESTED_TOO_DEEPLY_SENTENCE};

/// What a file that didn't open says: the load's own text and the window's sentence.
fn refusal(text: &str) -> (String, String) {
    let error = ProfileModel::load_python(text, None, &LoadContext::default())
        .expect_err("the file is refused");
    let window = plain_read_reason(FileKind::Profile, &error.to_string());
    (error.detail().to_owned(), window)
}

/// A version 17 profile whose one box holds `levels` nested `<n>` elements (the root is level
/// 1, `<library>` 2, the box 3).
fn nested(levels: usize) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs/><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         </settings><library><action id=\"33333333-3333-4333-8333-333333333333\" \
         type=\"description\"><lane mode=\"Default\"/>{}{}</action></library><modes>\
         <mode>Default</mode></modes><scripts/><devices/></profile>",
        "<n>".repeat(levels),
        "</n>".repeat(levels)
    )
}

/// Runs `f` on a thread with Windows' main-thread stack (1 MB, the program sets no other size).
/// The wait is a hang backstop only: a stack overflow under Wine never returns.
fn on_a_1_mb_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    crate::threads::on_stack_of(1 << 20, std::time::Duration::from_secs(120), f)
        .expect("the read did not finish on a 1 MB stack (a stack overflow)")
}

/// F7 (H12, 3,000 levels in one box): the reader refuses the file with "This file is nested
/// too deeply to read." on Windows' 1 MB main-thread stack, and the window says that sentence;
/// it never overflows the stack. Old code: the thread overflowed at about 2,500 levels.
#[test]
fn a_file_nested_too_deeply_is_refused_on_a_1_mb_stack() {
    let (detail, window, read) = on_a_1_mb_stack(|| {
        let text = include_str!("testdata/q3_h12_deep_nesting_3000.xml");
        let (detail, window) = refusal(text);
        (
            detail,
            window,
            profile_xml::read(text).unwrap_err().to_string(),
        )
    });
    assert_eq!(detail, "This file is nested too deeply to read.");
    assert_eq!(window, "This file is nested too deeply to read.");
    assert_eq!(read, NESTED_TOO_DEEPLY_SENTENCE);
}

/// F7: the limit is [`MAX_DEPTH`] levels: a file that deep opens, is saved and opens again on a
/// 1 MB stack; one level more is refused.
#[test]
fn a_file_at_the_depth_limit_opens_and_one_level_more_is_refused() {
    let (saved, refused) = on_a_1_mb_stack(|| {
        let deepest = nested(MAX_DEPTH - 3);
        let model = ProfileModel::load(&deepest, None, &LoadContext::default()).unwrap();
        let saved = model.xml_text();
        let again = ProfileModel::load(&saved, None, &LoadContext::default()).unwrap();
        assert_eq!(again.xml_text(), saved);
        (saved, refusal(&nested(MAX_DEPTH - 2)).0)
    });
    // The innermost is written empty, `<n/>`.
    assert_eq!(
        saved.matches("<n>").count() + saved.matches("<n/>").count(),
        MAX_DEPTH - 3
    );
    assert_eq!(refused, NESTED_TOO_DEEPLY_SENTENCE);
}

/// F6, the reader's side (H6: a version 17 body that says version 16): opening it says "This
/// file says version 16 but is already in the new layout." (the one sentence the converter
/// says too), not the old-layout sentence, and the window shows it; the file is byte-identical
/// afterwards. Old code: "This file uses the old layout. Update it to open it.".
#[test]
fn a_new_layout_file_that_says_version_16_is_named_so_and_left_as_it_is() {
    let bytes = include_bytes!("testdata/q3_h6_v17_marked_16.xml");
    let dir = std::env::temp_dir().join(format!("gremlin-q3-h6-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("h6.xml");
    std::fs::write(&path, bytes).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let (detail, window) = refusal(&text);
    let sentence = crate::error::already_new_layout_sentence(16);
    assert_eq!(
        sentence,
        "This file says version 16 but is already in the new layout."
    );
    assert_eq!(detail, sentence);
    assert_eq!(window, sentence);
    let read = profile_xml::read(&text).unwrap_err();
    assert!(!read.is_old_layout(), "{read}");
    assert_eq!(read.to_string(), sentence);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// F6: a file that says 14, 15 or 16 with the old shape, or with neither shape, is still the
/// old layout; a box's `<connect>` or `<lane>` is the new shape as much as a `<binding>` is.
#[test]
fn only_the_new_shape_without_the_old_one_gets_the_new_layout_sentence() {
    let old_list = "<inputs><input><device-id>d</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><action-configuration>\
        <root-action>r</root-action><behavior>button</behavior></action-configuration>\
        <binding id=\"s\"><behavior>button</behavior></binding></input></inputs>";
    for text in [
        "<profile version=\"16\"><inputs/><library/></profile>".to_owned(),
        format!("<profile version=\"15\">{old_list}</profile>"),
    ] {
        let error = profile_xml::read(&text).unwrap_err();
        assert!(error.is_old_layout(), "{text}: {error}");
    }
    for (version, library) in [
        (
            14,
            "<action id=\"a\" type=\"x\"><lane mode=\"Default\"/></action>",
        ),
        (
            15,
            "<action id=\"a\" type=\"x\"><connect id=\"c\" to=\"a\"/></action>",
        ),
    ] {
        let text = format!("<profile version=\"{version}\"><library>{library}</library></profile>");
        let error = profile_xml::read(&text).unwrap_err();
        assert_eq!(
            error.to_string(),
            crate::error::already_new_layout_sentence(version),
            "{text}"
        );
    }
}
