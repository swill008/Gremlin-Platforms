// SPDX-License-Identifier: GPL-3.0-only

//! `SearchRule`: the search boxes' matching rule (01 S141) for the searches QML does itself
//! (Help, Options' pages, Keyboard Shortcuts); `import Gremlin.Backend`. The rule is
//! [`gremlin_core::search_tags`]; `query` is `SearchBox.qml`'s.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type SearchRule = super::SearchRuleRust;

        /// Every tag of the query and its typed text are in the text.
        #[qinvokable]
        fn finds(self: &SearchRule, query: &QString, text: &QString) -> bool;

        /// The query's tags.
        #[qinvokable]
        fn tags(self: &SearchRule, query: &QString) -> QStringList;

        /// The query's text still being typed.
        #[qinvokable]
        fn typed(self: &SearchRule, query: &QString) -> QString;

        /// Where a tag is in the text: start, end, start, end... as JavaScript counts them.
        #[qinvokable]
        fn spans(self: &SearchRule, tag: &QString, text: &QString) -> QList_i32;
    }
}

use cxx_qt_lib::{QList, QString, QStringList};
use gremlin_core::search_tags;

/// Rust state behind `SearchRule` (none).
#[derive(Default)]
pub struct SearchRuleRust;

/// The tag's places in UTF-16 units, start and end in turn.
fn flat_spans(tag: &str, text: &str) -> Vec<i32> {
    let spans = search_tags::tag_spans(tag, text, false);
    if spans.is_empty() {
        return Vec::new();
    }
    // at[i]: where character i starts.
    let mut at = vec![0i32];
    for c in text.chars() {
        at.push(at[at.len() - 1] + c.len_utf16() as i32);
    }
    spans.iter().flat_map(|(a, b)| [at[*a], at[*b]]).collect()
}

impl qobject::SearchRule {
    fn finds(&self, query: &QString, text: &QString) -> bool {
        search_tags::finds(&query.to_string(), &text.to_string())
    }

    fn tags(&self, query: &QString) -> QStringList {
        let mut list = QStringList::default();
        for tag in search_tags::split(&query.to_string()).tags {
            list.append(QString::from(tag.as_str()));
        }
        list
    }

    fn typed(&self, query: &QString) -> QString {
        QString::from(search_tags::split(&query.to_string()).text.as_str())
    }

    fn spans(&self, tag: &QString, text: &QString) -> QList<i32> {
        let mut list = QList::<i32>::default();
        for place in flat_spans(&tag.to_string(), &text.to_string()) {
            list.append(place);
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::flat_spans;

    #[test]
    fn places_count_as_javascript_counts() {
        assert_eq!(flat_spans("b", "a b \u{1f600} b"), [2, 3, 7, 8]);
        assert!(flat_spans("5", "15").is_empty());
    }
}
