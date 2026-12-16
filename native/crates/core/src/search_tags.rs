// SPDX-License-Identifier: GPL-3.0-only

//! What a search box hands to a search (01 S141): its tags and the text still being typed, in
//! one text, and how each is matched. The one owner of the rule: every window's search asks
//! here (QML through `SearchRule`), so a tag means the same everywhere.
//!
//! A tag matches exactly what it says: its characters in a row, upper or lower case, and not
//! as a part of a longer word or number ("Button 5" is not in "Button 15" or "Button 50").
//! Text still being typed matches as each window always matched it; [`finds`] is the plain way
//! (the text is somewhere in it). Several tags: all must match.
//!
//! The box (`qml/SearchBox.qml`, `query`) writes each tag followed by [`TAG_END`], then the
//! typed text; with no tags the query is the typed text itself.

use crate::pytext;

/// Ends a tag in a query. No key types it, and no trim or whitespace split takes it.
pub const TAG_END: char = '\u{1}';

/// A query taken apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub tags: Vec<String>,
    pub text: String,
}

/// The tags and the typed text of a query (blank tags left out).
pub fn split(query: &str) -> Search {
    let mut parts: Vec<&str> = query.split(TAG_END).collect();
    let text = parts.pop().unwrap_or_default().to_owned();
    Search {
        tags: parts
            .into_iter()
            .map(pytext::strip)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect(),
        text,
    }
}

/// The query of these tags and this text (as the box writes it).
pub fn join(tags: &[String], text: &str) -> String {
    let mut query = String::new();
    for tag in tags {
        query.push_str(tag);
        query.push(TAG_END);
    }
    query.push_str(text);
    query
}

impl Search {
    /// Every tag is in the text.
    pub fn tags_in(&self, text: &str) -> bool {
        self.tags.iter().all(|t| has_tag(t, text))
    }

    /// No tag and nothing typed.
    pub fn is_blank(&self) -> bool {
        self.tags.is_empty() && pytext::strip(&self.text).is_empty()
    }

    /// The search as a message names it: "Gladiator, Button 5".
    pub fn shown(&self) -> String {
        let typed = pytext::strip(&self.text);
        self.tags
            .iter()
            .map(String::as_str)
            .chain((!typed.is_empty()).then_some(typed))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Every tag is in the text, and the typed text is somewhere in it (any case).
pub fn finds(query: &str, text: &str) -> bool {
    let search = split(query);
    let typed = pytext::lower(pytext::strip(&search.text));
    search.tags_in(text) && (typed.is_empty() || pytext::lower(text).contains(&typed))
}

pub fn has_tag(tag: &str, text: &str) -> bool {
    !tag_spans(tag, text, false).is_empty()
}

/// Where the tag is in the text, as character positions `start..end`; `case`: upper and lower
/// case must match too.
pub fn tag_spans(tag: &str, text: &str, case: bool) -> Vec<(usize, usize)> {
    // One character for one, so the positions are the text's own.
    let fold = |c: char| {
        let mut lower = c.to_lowercase();
        match (lower.next(), lower.next()) {
            (Some(one), None) if !case => one,
            _ => c,
        }
    };
    let word = |c: &char| c.is_alphanumeric() || *c == '_';
    let needle: Vec<char> = tag
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .map(fold)
        .collect();
    let hay: Vec<char> = text.chars().map(fold).collect();
    let (Some(first), Some(last)) = (needle.first(), needle.last()) else {
        return Vec::new();
    };
    let (word_first, word_last) = (word(first), word(last));
    let mut out = Vec::new();
    let mut at = 0;
    while at + needle.len() <= hay.len() {
        let end = at + needle.len();
        let whole = hay[at..end] == needle[..]
            && !(word_first && at > 0 && word(&hay[at - 1]))
            && !(word_last && hay.get(end).is_some_and(word));
        if whole {
            out.push((at, end));
            at = end;
        } else {
            at += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_without_tags_is_the_typed_text() {
        assert_eq!(
            split(" gr tog "),
            Search {
                tags: vec![],
                text: " gr tog ".into()
            }
        );
        assert!(split("  ").is_blank());
        assert!(!split("a\u{1}").is_blank());
    }

    #[test]
    fn join_and_split_are_each_others_reverse() {
        let tags = vec!["Gladiator".to_owned(), "Button 5".to_owned()];
        let query = join(&tags, "ma");
        assert_eq!(
            split(&query),
            Search {
                tags,
                text: "ma".into()
            }
        );
        assert_eq!(split(&query).shown(), "Gladiator, Button 5, ma");
        // The windows trim what they are given: a tag at the end stays a tag.
        assert_eq!(pytext::strip("Button 5\u{1}"), "Button 5\u{1}");
        assert_eq!("Button 5\u{1}".trim(), "Button 5\u{1}");
        assert_eq!("Button 5\u{1}x".split_whitespace().count(), 2);
    }

    /// The user's own example: "Button 5" is not 15 or 25 (nor 50).
    #[test]
    fn a_tag_matches_exactly_what_it_says() {
        for text in ["Button 5", "button 5", "vJoy 1 Button 5; x", "(Button 5)"] {
            assert!(has_tag("Button 5", text), "{text}");
        }
        for text in [
            "Button 15",
            "Button 25",
            "Button 50",
            "xButton 5",
            "Button  5",
        ] {
            assert!(!has_tag("Button 5", text), "{text}");
        }
        assert!(has_tag("5", "Button 5"));
        assert!(!has_tag("5", "Button 15"));
        assert!(has_tag("/fader1", "osc /fader1 0.5"));
        assert!(!has_tag("", "anything"));
    }

    #[test]
    fn spans_are_characters_and_case_counts_only_when_asked() {
        assert_eq!(tag_spans("b 5", "é B 5, b 5", false), [(2, 5), (7, 10)]);
        assert_eq!(tag_spans("b 5", "é B 5, b 5", true), [(7, 10)]);
    }

    #[test]
    fn typed_text_is_loose_and_every_tag_must_match() {
        assert!(finds("utton 1", "Button 15"));
        assert!(finds("", "x"));
        assert!(finds(
            "Gladiator\u{1}Button 5\u{1}",
            "Gladiator EVO Button 5"
        ));
        assert!(!finds(
            "Gladiator\u{1}Button 5\u{1}",
            "Gladiator EVO Button 15"
        ));
        assert!(finds("Gladiator\u{1}utton 1", "Gladiator EVO Button 15"));
        assert!(!finds("Gladiator\u{1}axis", "Gladiator EVO Button 15"));
    }
}
