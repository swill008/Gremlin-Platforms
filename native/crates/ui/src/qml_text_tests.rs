// SPDX-License-Identifier: GPL-3.0-only

//! The one set of helpers the tests that read QML and JS source text share (they were private
//! copies in about a dozen test files). Each one panics with the marker it could not find and
//! the first lines of the source it searched, so a renamed marker names its file at once.
//! Test-only.

/// The source with CRLF line ends turned into LF, so a marker with `\n` matches on Windows.
pub(crate) fn src(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The Device Mapping Editor's QML source as one text: the files split out of the window (by
/// subject) first, the window last, so a function is found where it lives and not at the
/// one-line forwarder the window keeps for it. Test-only.
pub(crate) fn editor_qml() -> String {
    [
        include_str!("../../../../qml/DeviceMapOpening.qml"),
        include_str!("../../../../qml/DeviceMapSidePanels.qml"),
        include_str!("../../../../qml/DeviceMapHelpReveal.qml"),
        include_str!("../../../../qml/DeviceMapMessages.qml"),
        include_str!("../../../../qml/DeviceMapWindowCalls.qml"),
        include_str!("../../../../qml/DeviceMapMenuParts.qml"),
        include_str!("../../../../qml/DeviceMapFileDialogs.qml"),
        include_str!("../../../../qml/DeviceMapShortcuts.qml"),
        include_str!("../../../../qml/DialogDeviceMappingEditor.qml"),
    ]
    .map(src)
    .join("\n")
}

/// The main window's QML source as one text, in the same order as `editor_qml`.
pub(crate) fn main_window_qml() -> String {
    [
        include_str!("../../../../qml/MainWindows.qml"),
        include_str!("../../../../qml/MainDevicePages.qml"),
        include_str!("../../../../qml/MainGoTo.qml"),
        include_str!("../../../../qml/MainProfileSave.qml"),
        include_str!("../../../../qml/MainRun.qml"),
        include_str!("../../../../qml/Main.qml"),
    ]
    .map(src)
    .join("\n")
}

/// The first code line of `text` (comments and blank lines skipped), for the panic messages.
fn head(text: &str) -> String {
    let line = text
        .lines()
        .find(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*") && !t.starts_with('*')
        })
        .unwrap_or("");
    format!("the source that starts `{}`", line.trim())
}

/// From `start` to the first `end` after it, `end` included. Panics when either is missing.
pub(crate) fn cut(text: &str, start: &str, end: &str) -> String {
    let text = src(text);
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("`{start}` is not in {}", head(&text)));
    let len = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("`{start}` does not end with `{end}` in {}", head(&text)));
    text[from..from + len + end.len()].to_owned()
}

/// From `start` to the first `end` after it, `end` left out. Panics when either is missing.
pub(crate) fn cut_before<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("`{start}` is not in {}", head(text)));
    let len = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("`{start}` does not end with `{end}` in {}", head(text)));
    &text[from..from + len]
}

/// The `n` bytes from `anchor` on (clipped to the source and to a character edge). Panics when
/// the anchor is missing, so a negative check made on it cannot pass on a vanished marker.
pub(crate) fn block_after<'a>(text: &'a str, anchor: &str, n: usize) -> &'a str {
    let from = text
        .find(anchor)
        .unwrap_or_else(|| panic!("`{anchor}` is not in {}", head(text)));
    let mut to = (from + n).min(text.len());
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    &text[from..to]
}

/// The block that starts at the last `open` before `anchor`, to its matching closing brace.
/// Panics when the anchor or the opening is missing, or the block is not closed.
pub(crate) fn block(text: &str, anchor: &str, open: &str) -> String {
    let text = src(text);
    let at = text
        .find(anchor)
        .unwrap_or_else(|| panic!("`{anchor}` is not in {}", head(&text)));
    let from = text[..at].rfind(open).unwrap_or_else(|| {
        panic!(
            "`{open}` does not start before `{anchor}` in {}",
            head(&text)
        )
    });
    let mut depth = 0usize;
    for (i, c) in text[from..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return text[from..from + i + 1].to_owned();
                }
            }
            _ => {}
        }
    }
    panic!("`{open}` is not closed in {}", head(&text));
}
