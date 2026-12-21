// SPDX-License-Identifier: GPL-3.0-only

//! Release notes Markdown to the small safe HTML the Update window (01 S133) and the What's
//! New window (01 S203) show. Moved from `gremlin/updater.py` (`safe_notes`, `whats_new`,
//! `_inline_html`, `_section_html`, `notes_html`); Python's `updater.notes_html` calls
//! [`notes_html`] through the `gremlin_ui` module. The patterns are Python `re` patterns,
//! run by `fancy-regex` for the same lookaround and backtracking results. No Qt.

use std::borrow::Cow;
use std::sync::LazyLock;

use fancy_regex::{Captures, Regex};

use gremlin_core::pytext::strip as py_strip;

/// Captures of a match in a `str`.
type Caps<'t> = Captures<'t, str>;

/// Release notes past this many characters are cut (a GitHub body can be long).
const NOTES_LIMIT: usize = 20000;
/// Shown for a release without a What's new part.
pub const UNAVAILABLE: &str = "Release notes unavailable.";

/// A pattern of this module; all are constants checked by the tests below.
fn pattern(re: &str) -> Regex {
    #[allow(clippy::expect_used)] // constant patterns, each compiled by the unit tests
    Regex::new(re).expect("constant pattern compiles")
}

static CODE_SPAN: LazyLock<Regex> = LazyLock::new(|| pattern(r"`[^`\n]*`"));
// Python's `$` without MULTILINE also matches before a final newline.
static COMMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<!--.*?(?:-->|(?=\n?\z))"));
static RUNNABLE: LazyLock<Regex> = LazyLock::new(|| {
    let alternatives: Vec<String> = ["script", "style", "iframe", "object", "embed"]
        .iter()
        .map(|tag| format!(r"{tag}\b.*?(?:</{tag}\s*>|(?=\n?\z))"))
        .collect();
    pattern(&format!("(?si)<(?:{})", alternatives.join("|")))
});
static TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"</?[A-Za-z][^>]*>"));
static IMAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[([^\]]*)\]\([^)]*\)"));
static IMAGE_REF: LazyLock<Regex> = LazyLock::new(|| pattern(r"!\[([^\]]*)\]\[[^\]]*\]"));
// The release-notes file's first line (D-REL-NOTES-FILES).
static WHATS_NEW: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?mi)^##[ \t]+What['’]s new in[ \t]+v?([0-9][0-9.]*)[ \t]*$"));
// The next "#" or "##" heading ends the What's new part.
static SECTION_END: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^#{1,2}[ \t]"));
static BOLD: LazyLock<Regex> = LazyLock::new(|| pattern(r"\*\*(.+?)\*\*|__(.+?)__"));
static ITALIC: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])"));
static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[([^\]]*)\]\(([^)\s]*)\)"));
static BULLET: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([ \t]*)[-*+][ \t]+(.*)$"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| pattern(r"^#{1,6}[ \t]+(.*?)[ \t#]*$"));
// A notes file's date line, right after its heading (01 S203f).
static RELEASED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^Released[ \t]+([0-9]{4}-[0-9]{2}-[0-9]{2})[ \t]*$"));

/// `re.sub`: every match replaced; on a matcher error (backtrack limit) the text is kept.
fn sub<'t, F>(re: &Regex, text: &'t str, rep: F) -> Cow<'t, str>
where
    F: FnMut(&Caps<'_>) -> String,
{
    match re.try_replacen(text, 0, rep) {
        Ok(out) => out,
        Err(e) => {
            log::warn!(target: "system", "release notes: pattern failed ({e})");
            Cow::Borrowed(text)
        }
    }
}

/// Group `i` of a match, "" when it did not take part.
fn group<'t>(caps: &Caps<'t>, i: usize) -> &'t str {
    caps.get(i).map_or("", |m| m.as_str())
}

/// Python's `re.split` on a one-group pattern: plain text and code spans alternate, plain
/// first (`parts[odd]` are the spans with their backticks).
fn split_code(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut last = 0;
    for found in CODE_SPAN.find_iter(text) {
        let Ok(found) = found else { break };
        parts.push(&text[last..found.start()]);
        parts.push(found.as_str());
        last = found.end();
    }
    parts.push(&text[last..]);
    parts
}

/// Python `html.escape(text, quote)`.
fn escape(text: &str, quote: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if quote => out.push_str("&quot;"),
            '\'' if quote => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

include!("notes_data/charrefs.rs");

/// `html.entities.html5`, sorted by name (names keep their `;`), read once from
/// `notes_data/entities.tsv`: one `name<TAB>code points` line per entity, the code points
/// in hex and separated by spaces (some entities are two characters).
static NAMED: LazyLock<Vec<(&'static str, String)>> = LazyLock::new(|| {
    include_str!("notes_data/entities.tsv")
        .lines()
        .filter_map(|line| {
            let (name, points) = line.split_once('\t')?;
            let value = points
                .split(' ')
                .filter_map(|hex| u32::from_str_radix(hex, 16).ok().and_then(char::from_u32))
                .collect();
            Some((name, value))
        })
        .collect()
});

/// Python `html.unescape` (3.13): numeric references (with its invalid-charref table, the
/// surrogate and out-of-range replacement and the dropped invalid code points) and the full
/// HTML5 named table, including the legacy names without `;` and the longest-prefix rule.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let used = reference(rest, &mut out);
        rest = &rest[used..];
    }
    out.push_str(rest);
    out
}

/// Decode the reference at the start of `text` (which starts with `&`) into `out`, as
/// Python's `&(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\f <&#;]{1,32};?)` and its replacer do;
/// returns the bytes used (1 when nothing matches, leaving the `&`).
fn reference(text: &str, out: &mut String) -> usize {
    let body = &text[1..];
    if let Some(num) = body.strip_prefix('#') {
        let (digits, radix, skip) = match num.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 3),
            None => (num, 10, 2),
        };
        let len = digits
            .bytes()
            .take_while(|b| (*b as char).is_digit(radix))
            .count();
        if len == 0 {
            out.push('&');
            return 1;
        }
        let value = digits[..len].bytes().fold(0u32, |acc, b| {
            let digit = (b as char).to_digit(radix).unwrap_or(0);
            acc.saturating_mul(radix)
                .saturating_add(digit)
                .min(0x11_0000)
        });
        out.push_str(&numeric(value));
        return skip + len + usize::from(digits[len..].starts_with(';'));
    }
    let name_len = body
        .char_indices()
        .take(32)
        .take_while(|(_, c)| !matches!(c, '\t' | '\n' | '\x0c' | ' ' | '<' | '&' | '#' | ';'))
        .last()
        .map_or(0, |(at, c)| at + c.len_utf8());
    if name_len == 0 {
        out.push('&');
        return 1;
    }
    let end = name_len + usize::from(body[name_len..].starts_with(';'));
    let name = &body[..end];
    if let Some(value) = named(name) {
        out.push_str(value);
    } else if let Some((value, cut)) = longest_prefix(name) {
        out.push_str(value);
        out.push_str(&name[cut..]);
    } else {
        out.push('&');
        out.push_str(name);
    }
    1 + end
}

/// Python's `_replace_charref` for a number (already clamped to at most 0x110000).
fn numeric(value: u32) -> String {
    if let Ok(at) = INVALID_CHARREFS.binary_search_by_key(&value, |(num, _)| *num) {
        return INVALID_CHARREFS[at].1.to_owned();
    }
    if (0xD800..=0xDFFF).contains(&value) || value > 0x10_FFFF {
        return "\u{FFFD}".to_owned();
    }
    if INVALID_CODEPOINTS.binary_search(&value).is_ok() {
        return String::new();
    }
    char::from_u32(value).map_or_else(String::new, String::from)
}

fn named(name: &str) -> Option<&'static str> {
    let table: &'static [(&'static str, String)] = &NAMED;
    table
        .binary_search_by_key(&name, |(key, _)| *key)
        .ok()
        .map(|at| table[at].1.as_str())
}

/// The longest proper prefix of `name` (at least 2 characters) that is a table name, with
/// its byte length (Python tries prefix lengths len-1 down to 2, in characters).
fn longest_prefix(name: &str) -> Option<(&'static str, usize)> {
    let cuts: Vec<usize> = name.char_indices().map(|(at, _)| at).collect();
    (2..cuts.len())
        .rev()
        .find_map(|chars| named(&name[..cuts[chars]]).map(|value| (value, cuts[chars])))
}

/// `urlparse(url).scheme == "https"`: leading C0 controls and spaces go, tabs and line
/// breaks anywhere go, then the scheme (before the first `:`) compared without case.
fn is_https(url: &str) -> bool {
    let cleaned: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    cleaned
        .get(..6)
        .is_some_and(|head| head.eq_ignore_ascii_case("https:"))
}

/// Release notes Markdown with nothing that runs or loads: raw HTML (scripts, styles,
/// comments, tags) goes and images become their alt text. Inside `code` a tag is only text
/// (e.g. `<user>`), so it stays.
pub fn safe_notes(body: &str) -> String {
    let cut: String = body.chars().take(NOTES_LIMIT).collect();
    let text = cut.replace("\r\n", "\n");
    let text = sub(&COMMENT, &text, |_: &Caps<'_>| String::new()).into_owned();
    let text = sub(&RUNNABLE, &text, |_: &Caps<'_>| String::new()).into_owned();
    let mut out = String::with_capacity(text.len());
    for (index, part) in split_code(&text).into_iter().enumerate() {
        if index % 2 == 1 {
            out.push_str(part);
            continue;
        }
        let part = sub(&TAG, part, |_: &Caps<'_>| String::new());
        let alt = |caps: &Caps<'_>| group(caps, 1).to_owned();
        let part = sub(&IMAGE, &part, alt).into_owned();
        out.push_str(&sub(&IMAGE_REF, &part, alt));
    }
    py_strip(&out).to_owned()
}

/// The What's new part of a release text (01 S133): what follows
/// "## What's new in <version>" up to the next "## " heading, as safe Markdown; "" when
/// the release has none (older releases).
pub fn whats_new(body: &str, version: &str) -> String {
    let text = safe_notes(body);
    let found: Vec<Caps<'_>> = WHATS_NEW.captures_iter(text.as_str()).flatten().collect();
    let Some(first) = found.first() else {
        return String::new();
    };
    let chosen = found
        .iter()
        .find(|caps| group(caps, 1) == version)
        .unwrap_or(first);
    let end = chosen.get(0).map_or(0, |m| m.end());
    let rest = &text[end..];
    let section = match SECTION_END.find(rest) {
        Ok(Some(next)) => &rest[..next.start()],
        _ => rest,
    };
    py_strip(section).to_owned()
}

/// A What's new part split into its "Released <YYYY-MM-DD>" date (01 S203f), when its first
/// line is one, and the rest.
fn split_released(part: &str) -> (Option<String>, &str) {
    let (first, rest) = part.split_once('\n').unwrap_or((part, ""));
    match RELEASED.captures(py_strip(first)) {
        Ok(Some(caps)) => (Some(group(&caps, 1).to_owned()), py_strip(rest)),
        _ => (None, part),
    }
}

/// The release date of a notes file: its "Released <YYYY-MM-DD>" line, on the line after
/// "## What's new in <version>" (01 S203f); `None` when it has none.
pub fn released_date(body: &str, version: &str) -> Option<String> {
    split_released(&whats_new(body, version)).0
}

/// One version's notes for its section in the What's New window (01 S203): the What's new
/// part as HTML, without the file's own heading and "Released" line (the section's header
/// shows the version and date). "" when there is no What's new part.
pub fn version_html(body: &str, version: &str) -> String {
    let part = whats_new(body, version);
    section_html(split_released(&part).1)
}

fn link_html(caps: &Caps<'_>) -> String {
    let (label, url) = (group(caps, 1), group(caps, 2));
    if !is_https(&unescape(url)) {
        return label.to_owned();
    }
    let url = url.replace('"', "%22").replace('\'', "%27");
    format!("<a href=\"{url}\">{label}</a>")
}

/// One line of Markdown as HTML: **bold**, *italic*, `code` and https links; everything
/// else is plain text.
fn inline_html(text: &str) -> String {
    let mut out = String::new();
    for (index, part) in split_code(text).into_iter().enumerate() {
        if index % 2 == 1 {
            let inner = &part[1..part.len() - 1];
            out.push_str(&format!("<code>{}</code>", escape(inner, true)));
            continue;
        }
        let part = escape(part, false);
        let part = sub(&BOLD, &part, |caps: &Caps<'_>| {
            let inner = caps
                .get(1)
                .or_else(|| caps.get(2))
                .map_or("", |m| m.as_str());
            format!("<b>{inner}</b>")
        })
        .into_owned();
        let part = sub(&ITALIC, &part, |caps: &Caps<'_>| {
            format!("<i>{}</i>", group(caps, 1))
        })
        .into_owned();
        out.push_str(&sub(&LINK, &part, link_html));
    }
    out
}

/// Python `expandtabs(4)` width of a run of spaces and tabs.
fn indent_width(lead: &str) -> usize {
    lead.chars().fold(0, |col, c| match c {
        '\t' => col + 4 - col % 4,
        _ => col + 1,
    })
}

/// A What's new part as small HTML: "### New" etc. become bold lines at the text's own
/// size; bullets and their indented sub-points are lists.
fn section_html(markdown: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut levels: Vec<usize> = Vec::new(); // indent of each open list
    let mut paragraph: Vec<&str> = Vec::new();

    fn end_paragraph(out: &mut Vec<String>, paragraph: &mut Vec<&str>) {
        if !paragraph.is_empty() {
            out.push(format!("<p>{}</p>", inline_html(&paragraph.join(" "))));
            paragraph.clear();
        }
    }
    fn close_lists(out: &mut Vec<String>, levels: &mut Vec<usize>, indent: Option<usize>) {
        while levels.last().is_some_and(|top| Some(*top) > indent) {
            levels.pop();
            out.push("</li></ul>".to_owned());
        }
    }

    for line in markdown.split('\n') {
        let stripped = py_strip(line);
        if stripped.is_empty() {
            end_paragraph(&mut out, &mut paragraph);
            continue;
        }
        if let Ok(Some(bullet)) = BULLET.captures(line) {
            end_paragraph(&mut out, &mut paragraph);
            let indent = indent_width(group(&bullet, 1));
            close_lists(&mut out, &mut levels, Some(indent));
            if levels.last() == Some(&indent) {
                out.push("</li><li>".to_owned());
            } else {
                levels.push(indent);
                out.push("<ul><li>".to_owned());
            }
            out.push(inline_html(py_strip(group(&bullet, 2))));
            continue;
        }
        if let Ok(Some(heading)) = HEADING.captures(stripped) {
            end_paragraph(&mut out, &mut paragraph);
            close_lists(&mut out, &mut levels, None);
            out.push(format!(
                "<p class=\"kind\"><b>{}</b></p>",
                inline_html(group(&heading, 1))
            ));
            continue;
        }
        if !levels.is_empty() && (line.starts_with(' ') || line.starts_with('\t')) {
            out.push(format!(" {}", inline_html(stripped))); // a bullet's next line
            continue;
        }
        close_lists(&mut out, &mut levels, None);
        paragraph.push(stripped);
    }
    end_paragraph(&mut out, &mut paragraph);
    close_lists(&mut out, &mut levels, None);
    out.concat()
}

/// The What's new of each release `(version, body)`, in the order given, as HTML (01
/// S133). With several, each starts with a small "What's new in <version>" line (class
/// "ver"), with a thin rule between versions (D-01-UPDATE-VERSION-LINE); one has none. ""
/// when none of them has a What's new part.
pub fn notes_html(entries: &[(String, String)]) -> String {
    let sections: Vec<(&str, String)> = entries
        .iter()
        .map(|(version, body)| (version.as_str(), whats_new(body, version)))
        .collect();
    if sections.iter().all(|(_, text)| text.is_empty()) {
        return String::new();
    }
    let several = sections.len() > 1;
    let mut parts = String::new();
    for (index, (version, text)) in sections.iter().enumerate() {
        if several {
            if index > 0 {
                parts.push_str("<hr>");
            }
            parts.push_str(&format!(
                "<p class=\"ver\">What's new in {}</p>",
                escape(version, true)
            ));
        }
        if text.is_empty() {
            parts.push_str(&format!("<p class=\"none\">{UNAVAILABLE}</p>"));
        } else {
            parts.push_str(&section_html(text));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    //! Expected values are the outputs of the Python functions this module replaces
    //! (`gremlin/updater.py` before the move), recorded 2026-12-11.
    use super::*;

    fn one(version: &str, body: &str) -> String {
        notes_html(&[(version.to_owned(), body.to_owned())])
    }

    #[test]
    fn the_entity_table_reads_whole_and_in_order() {
        assert_eq!(NAMED.len(), 2231);
        assert!(NAMED.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(
            include_str!("notes_data/entities.tsv").lines().count(),
            NAMED.len()
        );
    }

    #[test]
    fn entities_keep_their_exact_values() {
        // (name, value) pairs of Python 3.13 `html.entities.html5`.
        let spot: [(&str, &str); 14] = [
            ("AElig", "\u{c6}"),
            ("AMP;", "&"),
            ("Afr;", "\u{1d504}"),
            ("NewLine;", "\n"),
            ("Tab;", "\t"),
            ("lt;", "<"),
            ("quot", "\""),
            ("NotEqualTilde;", "\u{2242}\u{338}"),
            ("ThickSpace;", "\u{205f}\u{200a}"),
            ("bne;", "=\u{20e5}"),
            ("fjlig;", "fj"),
            ("ngE;", "\u{2267}\u{338}"),
            ("nvlt;", "<\u{20d2}"),
            ("zwnj;", "\u{200c}"),
        ];
        for (name, value) in spot {
            assert_eq!(named(name), Some(value), "{name}");
        }
        assert_eq!(named("nosuchentity;"), None);
    }

    #[test]
    fn every_pattern_compiles() {
        for re in [
            &CODE_SPAN,
            &COMMENT,
            &RUNNABLE,
            &TAG,
            &IMAGE,
            &IMAGE_REF,
            &WHATS_NEW,
            &SECTION_END,
            &BOLD,
            &ITALIC,
            &LINK,
            &BULLET,
            &HEADING,
            &RELEASED,
        ] {
            assert!(re.is_match("").is_ok());
        }
    }

    #[test]
    fn single_release_has_no_version_line() {
        let body = "## What's new in 1.0.12\n\n### New\n- thing 1.0.12\n";
        assert_eq!(
            one("1.0.12", body),
            "<p class=\"kind\"><b>New</b></p><ul><li>thing 1.0.12</li></ul>"
        );
    }

    #[test]
    fn several_releases_get_version_lines_and_rules() {
        let entries = vec![
            (
                "1.0.12".to_owned(),
                "## What's new in 1.0.12\n- a\n".to_owned(),
            ),
            ("1.0.11".to_owned(), "no section".to_owned()),
        ];
        assert_eq!(
            notes_html(&entries),
            "<p class=\"ver\">What's new in 1.0.12</p><ul><li>a</li></ul><hr>\
             <p class=\"ver\">What's new in 1.0.11</p>\
             <p class=\"none\">Release notes unavailable.</p>"
        );
    }

    #[test]
    fn nothing_to_show_is_empty() {
        assert_eq!(one("1.0.1", "plain text"), "");
        assert_eq!(notes_html(&[]), "");
    }

    #[test]
    fn section_stops_at_next_heading_and_picks_the_version() {
        let body = "## What's new in 1.0.2\n- two\n## What’s New In v1.0.1\n- one\n# End\n- x";
        assert_eq!(whats_new(body, "1.0.1"), "- one");
        assert_eq!(whats_new(body, "9.9.9"), "- two");
    }

    #[test]
    fn unsafe_html_goes_and_code_keeps_tags() {
        let body = "a <!-- hidden --> b <script>x()</script> c <b>bold</b> `<user>` \
                    ![alt](http://x/p.png) ![ref][r] <STYLE>s</style>";
        assert_eq!(safe_notes(body), "a  b  c bold `<user>` alt ref");
        assert_eq!(safe_notes("x <!-- open\n"), "x");
        assert_eq!(safe_notes("x <iframe src=y>\nmore"), "x");
    }

    #[test]
    fn inline_marks_and_links() {
        assert_eq!(
            inline_html("**b** *i* __u__ `<c>` [ok](https://a.b/?q=1&r='2') [no](http://x) [js](javascript:x)"),
            "<b>b</b> <i>i</i> <b>u</b> <code>&lt;c&gt;</code> \
             <a href=\"https://a.b/?q=1&amp;r=%272%27\">ok</a> no js"
        );
        assert_eq!(
            inline_html("a*b*c 2 * 3 * 4 *x*"),
            "a*b*c 2 * 3 * 4 <i>x</i>"
        );
        assert_eq!(
            inline_html("[e](&#104;ttps://x) [t](HTTPS://y)"),
            "e <a href=\"HTTPS://y\">t</a>"
        );
    }

    #[test]
    fn lists_nest_and_continue() {
        let md = "- a\n  - b\n    more\n- c\n\npara\nline\n### Fixes #\n\t- tab";
        assert_eq!(
            section_html(md),
            "<ul><li>a<ul><li>b more</li></ul></li><li>c</li></ul>\
             <p>para line</p><p class=\"kind\"><b>Fixes</b></p><ul><li>tab</li></ul>"
        );
    }

    /// 01 S203, S203f, D-REL-RECOMP-STYLE: a section shows the summary paragraph and the icon
    /// headings, never the file's own heading or its "Released" line; the date is read apart.
    #[test]
    fn version_html_leaves_out_heading_and_released_line() {
        let body = "## What's new in 2.0.1\nReleased 2026-12-20\n\n\
                    **Gremlin-Platforms 2.0.1 fixes things.** More text.\n\n\
                    ### ✨ New Features\n\n- **A Thing**: it works.\n\n\
                    ### 🐛 Fixes\n\n- **Other**: fixed.\n\n## How to install\n- x\n";
        assert_eq!(released_date(body, "2.0.1").as_deref(), Some("2026-12-20"));
        assert_eq!(
            version_html(body, "2.0.1"),
            "<p><b>Gremlin-Platforms 2.0.1 fixes things.</b> More text.</p>\
             <p class=\"kind\"><b>✨ New Features</b></p><ul><li><b>A Thing</b>: it works.</li></ul>\
             <p class=\"kind\"><b>🐛 Fixes</b></p><ul><li><b>Other</b>: fixed.</li></ul>"
        );
    }

    /// A file with no date line (a draft, or GitHub's text) has no date and keeps all of
    /// its notes; a "Released" line further down is only text.
    #[test]
    fn no_released_line_means_no_date() {
        let body = "## What's new in 1.0.0\n\n### New\n- a\n\nReleased 2026-01-01\n";
        assert_eq!(released_date(body, "1.0.0"), None);
        assert_eq!(
            version_html(body, "1.0.0"),
            "<p class=\"kind\"><b>New</b></p><ul><li>a</li></ul><p>Released 2026-01-01</p>"
        );
        assert_eq!(
            released_date("## What's new in 1.0.0\nReleased 2026-02-03", "1.0.0").as_deref(),
            Some("2026-02-03")
        );
        assert_eq!(
            version_html("## What's new in 1.0.0\nReleased 2026-02-03", "1.0.0"),
            ""
        );
        assert_eq!(released_date("no heading", "1.0.0"), None);
    }

    #[test]
    fn long_notes_are_cut() {
        let body = "x".repeat(NOTES_LIMIT + 50);
        assert_eq!(safe_notes(&body).chars().count(), NOTES_LIMIT);
    }

    #[test]
    fn helpers_match_python() {
        assert_eq!(
            escape("<a href=\"x\">'&'</a>", true),
            "&lt;a href=&quot;x&quot;&gt;&#x27;&amp;&#x27;&lt;/a&gt;"
        );
        assert_eq!(
            unescape("&amp;&lt;&#65;&#x42;&colon;&bogus;"),
            "&<AB:&bogus;"
        );
        assert_eq!(
            unescape("&notit;&amp&#x80;&#xD800;&#1;"),
            "\u{ac}it;&\u{20ac}\u{FFFD}"
        );
        assert!(is_https(" \u{1}ht\ttps://x"));
        assert!(!is_https("http://x"));
        assert_eq!(indent_width("\t  \t"), 8);
        assert_eq!(py_strip("\u{1c} x \u{a0}"), "x");
    }

    /// Every case in `unescape_golden.txt` (saved answers, kept by hand from Python 3.13's
    /// `html.unescape`) gives the same bytes.
    #[test]
    fn unescape_matches_python_golden() {
        fn unhex(hex: &str) -> String {
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
                .collect();
            String::from_utf8(bytes).unwrap()
        }
        let golden = include_str!("notes_testdata/unescape_golden.txt");
        let mut count = 0;
        for line in golden.lines() {
            let (input, want) = line.split_once(' ').unwrap();
            let (input, want) = (unhex(input), unhex(want));
            assert_eq!(unescape(&input), want, "input {input:?}");
            count += 1;
        }
        assert!(count > 12_000, "only {count} golden cases");
    }
}
