// SPDX-License-Identifier: GPL-3.0-only

//! Search query tests: every answer of Python's `gremlin/search_query.py` for a broad
//! corpus (`testdata/expected.json`, made by `testdata/make_search_query.py`: queries x
//! flags x rows for parse and match, tokens, display, prefix texts, distance, did you
//! mean, suggestions), compared exactly (scores as the same `f64`), then a few direct
//! checks.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use serde_json::Value;

use super::*;

const EXPECTED: &str = include_str!("testdata/expected.json");

/// The label rules `make_search_query.py` puts in place of the program's.
struct FakeLabels;

impl Labels for FakeLabels {
    fn input_label(&self, kind: i64, id: &Value) -> Option<String> {
        (kind != 99).then(|| format!("L<{kind}:{}>", value_str(id)))
    }
    fn device_name(&self, guid: &Value) -> String {
        match guid.as_str() {
            Some("bad" | "empty") => value_str(guid),
            _ => format!("D<{}>", value_str(guid)),
        }
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn row_of(v: &Value) -> Row {
    let s = |k: &str| v[k].as_str().unwrap().to_owned();
    Row {
        input_label: s("input_label"),
        custom_name: s("custom_name"),
        action_name: s("action_name"),
        action_tag: s("action_tag"),
        text: s("text"),
        notes: strings(&v["notes"]),
        targets: strings(&v["targets"]),
        target_keys: v["target_keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_array().unwrap().clone())
            .collect(),
        mode: s("mode"),
        device_name: s("device_name"),
        source_name: s("source_name"),
        kinds: strings(&v["kinds"]),
    }
}

fn spans_json(spans: &[(String, Vec<Span>)]) -> Value {
    Value::Array(
        spans
            .iter()
            .map(|(k, v)| {
                serde_json::json!([k, v.iter().map(|(a, b)| [*a, *b]).collect::<Vec<_>>()])
            })
            .collect(),
    )
}

fn doc() -> Value {
    serde_json::from_str(EXPECTED).unwrap()
}

fn report(what: &str, bad: &[String]) {
    assert!(
        bad.is_empty(),
        "{what}: {} differ from Python, first ones:\n{}",
        bad.len(),
        bad.iter()
            .take(60)
            .map(|l| l.chars().take(400).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn constants_match_python() {
    let d = doc();
    let fields = d["constants"]["fields"].as_array().unwrap();
    assert_eq!(fields.len(), FIELDS.len());
    for (got, want) in FIELDS.iter().zip(fields) {
        assert_eq!(got.0, want[0].as_str().unwrap());
        assert_eq!(got.1, want[1].as_str().unwrap().parse::<f64>().unwrap());
    }
    let scores = d["constants"]["scores"].as_array().unwrap();
    for (got, want) in [EXACT, WORD_START, CONTIGUOUS, SCATTERED]
        .iter()
        .zip(scores)
    {
        assert_eq!(*got, want.as_str().unwrap().parse::<f64>().unwrap());
    }
    let popup = d["popup"].as_array().unwrap();
    assert_eq!(popup.len(), PREFIXES.len());
    for ((name, _, line), want) in PREFIXES.iter().zip(popup) {
        assert_eq!(*name, want[0].as_str().unwrap());
        assert_eq!(*line, want[1].as_str().unwrap());
    }
}

#[test]
fn parse_and_match_equal_python() {
    let d = doc();
    let rows: Vec<Row> = d["rows"].as_array().unwrap().iter().map(row_of).collect();
    let prepared: Vec<Prepared> = rows.iter().map(|r| Prepared::new(r)).collect();
    let mut bad = Vec::new();
    let mut matches_seen = 0;
    for case in d["cases"].as_array().unwrap() {
        let text = case["q"].as_str().unwrap();
        let flags = (
            case["case"].as_bool().unwrap(),
            case["word"].as_bool().unwrap(),
            case["regex"].as_bool().unwrap(),
        );
        let label = format!("{text:?} {flags:?}");
        let q = parse(text, flags.0, flags.1, flags.2);
        let want = &case["parse"];
        if q.error != want["error"].as_str().unwrap() {
            bad.push(format!(
                "{label}: error {:?} want {:?}",
                q.error, want["error"]
            ));
            continue;
        }
        let terms: Vec<Value> = q
            .terms
            .iter()
            .map(|t| {
                serde_json::json!({
                    "text": t.text, "prefix": t.prefix, "folded": t.folded,
                    "pattern": t.pattern.is_some()
                })
            })
            .collect();
        if Value::Array(terms.clone()) != want["terms"] || q.text != want["text"].as_str().unwrap()
        {
            bad.push(format!("{label}: terms {terms:?} want {}", want["terms"]));
            continue;
        }
        let mut got: Vec<(usize, Match)> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            if let Some(m) = match_row(row, &prepared[i], &q, &FakeLabels) {
                got.push((i, m));
            }
        }
        let want_matches = case["matches"].as_array().unwrap();
        matches_seen += want_matches.len();
        let same = got.len() == want_matches.len()
            && got.iter().zip(want_matches).all(|((i, m), w)| {
                *i as u64 == w[0].as_u64().unwrap()
                    && m.score.to_bits()
                        == w[1]["score"]
                            .as_str()
                            .unwrap()
                            .parse::<f64>()
                            .unwrap()
                            .to_bits()
                    && spans_json(&m.spans) == w[1]["spans"]
            });
        if !same {
            let mine: Vec<String> = got
                .iter()
                .map(|(i, m)| format!("{i}:{:?}:{}", m.score, spans_json(&m.spans)))
                .collect();
            let theirs: Vec<String> = want_matches
                .iter()
                .map(|w| format!("{}:{}:{}", w[0], w[1]["score"], w[1]["spans"]))
                .collect();
            let first = (0..mine.len().max(theirs.len()))
                .find(|&k| mine.get(k) != theirs.get(k))
                .unwrap_or(0);
            bad.push(format!(
                "{label}: rows {:?} want {:?}; first difference: got {:?} want {:?}",
                got.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
                want_matches
                    .iter()
                    .map(|w| w[0].as_u64().unwrap())
                    .collect::<Vec<_>>(),
                mine.get(first),
                theirs.get(first)
            ));
        }
    }
    assert!(matches_seen > 3000, "{matches_seen}");
    report("parse/match", &bad);
}

#[test]
fn tokens_equal_python() {
    let d = doc();
    let mut bad = Vec::new();
    for case in d["tokens"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        let got: Vec<Value> = tokens(text)
            .into_iter()
            .map(|(p, v)| serde_json::json!([p, v]))
            .collect();
        if Value::Array(got.clone()) != case[1] {
            bad.push(format!("{text:?}: {got:?} want {}", case[1]));
        }
    }
    report("tokens", &bad);
}

#[test]
fn display_equals_python() {
    let d = doc();
    let mut bad = Vec::new();
    for case in d["display"].as_array().unwrap() {
        let key = case[0].as_array().unwrap();
        let got = display(key, &FakeLabels);
        if got != case[1].as_str().unwrap() {
            bad.push(format!("{key:?}: {got:?} want {}", case[1]));
        }
    }
    report("display", &bad);
}

#[test]
fn prefix_texts_equal_python() {
    let d = doc();
    let rows: Vec<Row> = d["rows"].as_array().unwrap().iter().map(row_of).collect();
    let mut bad = Vec::new();
    for case in d["prefix_texts"].as_array().unwrap() {
        let name = case[0].as_str().unwrap();
        let row = &rows[case[1].as_u64().unwrap() as usize];
        let got: Vec<Value> = prefix_texts(name, row, &FakeLabels)
            .into_iter()
            .map(|(k, t)| serde_json::json!([k, t]))
            .collect();
        if Value::Array(got.clone()) != case[2] {
            bad.push(format!("{name} row {}: {got:?} want {}", case[1], case[2]));
        }
    }
    report("prefix texts", &bad);
}

#[test]
fn distance_equals_python() {
    let d = doc();
    let mut bad = Vec::new();
    for case in d["distance"].as_array().unwrap() {
        let (a, b) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        let limit = case[2].as_u64().unwrap() as usize;
        let got = distance(a, b, limit);
        if got as u64 != case[3].as_u64().unwrap() {
            bad.push(format!("{a:?} {b:?} {limit}: {got} want {}", case[3]));
        }
    }
    report("distance", &bad);
}

#[test]
fn did_you_mean_equals_python() {
    let d = doc();
    let vocabs: Vec<Vec<String>> = d["vocabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    let mut bad = Vec::new();
    for case in d["did_you_mean"].as_array().unwrap() {
        let text = case[1].as_str().unwrap();
        let got = did_you_mean(text, &vocabs[case[0].as_u64().unwrap() as usize]);
        let want = case[2].as_str().map(str::to_owned);
        if got != want {
            bad.push(format!("vocab {} {text:?}: {got:?} want {want:?}", case[0]));
        }
    }
    report("did you mean", &bad);
}

#[test]
fn suggestions_equal_python() {
    let d = doc();
    let vocabs: Vec<Vec<String>> = d["vocabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    let recents: Vec<Vec<String>> = d["recents"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    let mut bad = Vec::new();
    let mut nonempty = 0;
    for case in d["suggestions"].as_array().unwrap() {
        let text = case[2].as_str().unwrap();
        let limit = case[3].as_u64().unwrap() as usize;
        let got = suggestions(
            text,
            &vocabs[case[0].as_u64().unwrap() as usize],
            &recents[case[1].as_u64().unwrap() as usize],
            limit,
        );
        nonempty += usize::from(!got.is_empty());
        if Value::from(got.clone()) != case[4] {
            bad.push(format!(
                "vocab {} recent {} {text:?} limit {limit}: {got:?} want {}",
                case[0], case[1], case[4]
            ));
        }
    }
    assert!(nonempty > 300, "{nonempty}");
    report("suggestions", &bad);
}

#[test]
fn a_bad_pattern_is_an_error_not_a_failure() {
    let q = parse("a(", false, false, true);
    assert_eq!(
        q.error,
        "Not a valid pattern: missing ), unterminated subpattern at position 1"
    );
    assert!(q.terms.is_empty() && !q.is_empty());
    assert!(match_one(&Row::default(), &q, &NoLabels).is_none());
    assert!(parse("", false, false, false).is_empty());
}

#[test]
fn free_and_prefixed_terms_split() {
    let q = parse("gear vjoy:1 \"two words\"", false, false, false);
    assert_eq!(q.free().count(), 2);
    assert_eq!(q.prefixed().count(), 1);
}

#[test]
fn without_labels_a_control_reads_type_and_id() {
    let key: TargetKey = vec!["vjoy".into(), 1.into(), 2.into(), 3.into()];
    assert_eq!(display(&key, &NoLabels), "vJoy 1 2 3");
}

#[test]
fn patterns_equal_python() {
    let d = doc();
    let texts = strings(&d["ptexts"]);
    let mut bad = Vec::new();
    let (mut errors, mut found) = (0, 0);
    for case in d["patterns"].as_array().unwrap() {
        let p = case["p"].as_str().unwrap();
        let (c, w) = (
            case["case"].as_bool().unwrap(),
            case["word"].as_bool().unwrap(),
        );
        let label = format!("{p:?} case={c} word={w}");
        let got = compile(p, c, w, true);
        if let Some(want) = case.get("error") {
            errors += 1;
            match got {
                Err(e) if want.as_str() == Some(e.as_str()) => {}
                Err(e) => bad.push(format!("{label}: error {e:?} want {want}")),
                Ok(_) => bad.push(format!("{label}: accepted, want error {want}")),
            }
            continue;
        }
        let pattern = match got {
            Ok(pat) => pat,
            Err(e) => {
                bad.push(format!("{label}: error {e:?}, Python accepts"));
                continue;
            }
        };
        let mut mine = Vec::new();
        for (i, text) in texts.iter().enumerate() {
            let spans = pattern.spans(text);
            if !spans.is_empty() {
                mine.push(serde_json::json!([
                    i,
                    spans.iter().map(|(a, b)| [*a, *b]).collect::<Vec<_>>()
                ]));
            }
        }
        found += mine.len();
        if Value::Array(mine.clone()) != case["found"] {
            bad.push(format!("{label}: spans {mine:?} want {}", case["found"]));
        }
    }
    assert!(errors > 200 && found > 500, "{errors} {found}");
    report("patterns", &bad);
}

// ---- tags (01 S141, S159, gripe 115)

fn button(n: i64, device: &str) -> Row {
    Row {
        input_label: format!("Button {n}"),
        device_name: device.into(),
        kinds: vec!["action".into()],
        ..Row::default()
    }
}

fn hit(row: &Row, query: &str) -> bool {
    match_one(row, &parse(query, false, false, false), &NoLabels).is_some()
}

#[test]
fn a_tag_matches_exactly_and_typed_text_stays_loose() {
    let (five, fifteen) = (button(5, "Gladiator"), button(15, "Gladiator"));
    assert!(hit(&five, "Button 5\u{1}"));
    assert!(!hit(&fifteen, "Button 5\u{1}"));
    // The words of a tag belong together; typed, they may be apart.
    assert!(!hit(&five, "5 Button\u{1}"));
    assert!(hit(&five, "5 Button"));
    assert!(hit(&fifteen, "btn"), "typed text matches letters in order");
    assert!(!hit(&fifteen, "btn\u{1}"));
}

#[test]
fn every_tag_and_the_typed_text_must_match() {
    let row = button(5, "VKBsim Gladiator EVO");
    assert!(hit(&row, "Gladiator\u{1}Button 5\u{1}"));
    assert!(!hit(&row, "Gladiator\u{1}Button 6\u{1}"));
    assert!(hit(&row, "Gladiator\u{1}butt"));
    assert!(!hit(&row, "Gladiator\u{1}axis"));
}

#[test]
fn a_tag_reads_prefixes_and_quotes_and_never_a_pattern() {
    let row = button(5, "VKBsim Gladiator EVO");
    // What Listen fills in, turned into one tag.
    assert!(hit(
        &row,
        "device:\"VKBsim Gladiator EVO\" \"Button 5\"\u{1}"
    ));
    assert!(!hit(&row, "device:\"VKBsim\" \"Button 6\"\u{1}"));
    assert!(!hit(&row, "device:Button\u{1}"));
    let regex = parse("Button 5\u{1}gl.*r", false, false, true);
    assert!(regex.error.is_empty());
    assert!(match_one(&row, &regex, &NoLabels).is_some());
    let dots = parse("Button .\u{1}", false, false, true);
    assert!(match_one(&row, &dots, &NoLabels).is_none());
    // Aa counts for a tag too.
    let case = parse("button 5\u{1}", true, false, false);
    assert!(match_one(&row, &case, &NoLabels).is_none());
}

#[test]
fn a_tags_letters_are_marked() {
    let found = match_one(
        &button(5, "Stick"),
        &parse("Button 5\u{1}", false, false, false),
        &NoLabels,
    )
    .unwrap();
    assert_eq!(found.spans, vec![("input_label".to_owned(), vec![(0, 8)])]);
}
