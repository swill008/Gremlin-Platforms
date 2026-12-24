// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's open of a profile file reads it as the window does (04, new encoding statement;
//! answer 13 a): through `gremlin_core::file_text::decode`.

use super::*;

const AVJOY: &str = include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");

/// A declared Latin-1 profile opens with its characters. Fails on the old code:
/// `fs::read_to_string` refused its byte as "stream did not contain valid UTF-8".
#[test]
fn a_declared_latin1_profile_opens_as_in_the_window() {
    let (engine, dir) = behaviour_engine("encoding-latin1", AVJOY);
    let mut bytes = AVJOY
        .replacen(
            "<?xml version=\"1.0\" ?>",
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>",
            1,
        )
        .into_bytes();
    // A second mode's name carries the byte: Latin-1 reads it as the e acute.
    let at = bytes
        .windows(20)
        .rposition(|w| w == b"<mode>Default</mode>")
        .unwrap();
    bytes.splice(
        at..at + 20,
        b"<mode>Default</mode><mode>Caf\xE9</mode>".iter().copied(),
    );
    let path = dir.join("latin1.xml");
    fs::write(&path, bytes).unwrap();
    // Honoured, not replaced: the byte is the e acute, not U+FFFD, and nothing is said.
    let replaced = engine.open_here(path.to_str().unwrap()).unwrap();
    assert!(!replaced, "a declared Latin-1 file has nothing replaced");
    let modes: Vec<String> = lock(&engine.state)
        .profile
        .as_ref()
        .unwrap()
        .modes
        .iter()
        .map(|m| m.name.clone())
        .collect();
    assert_eq!(modes, vec!["Default".to_owned(), "Caf\u{e9}".to_owned()]);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A file with no declaration and a byte that isn't UTF-8 opens with the character replaced, and
/// the open says so (the log says it once per file). Fails on the old code: `open_here` answered
/// nothing about it.
#[test]
fn an_undeclared_bad_byte_opens_replaced_and_says_so() {
    let (engine, dir) = behaviour_engine("encoding-bad", AVJOY);
    let mut bytes = AVJOY.as_bytes().to_vec();
    bytes.extend_from_slice(b"<!-- caf\xE9 -->");
    let path = dir.join("bad.xml");
    fs::write(&path, bytes).unwrap();
    assert!(engine.open_here(path.to_str().unwrap()).unwrap());
    assert!(!gremlin_core::file_text::first_replaced_log(
        path.to_str().unwrap()
    ));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A declared encoding the program can't read is refused, naming it, even when the file holds
/// only ASCII. Fails on the old code: the ASCII file opened.
#[test]
fn another_declared_encoding_is_refused_naming_it() {
    let (engine, dir) = behaviour_engine("encoding-sjis", AVJOY);
    let text = AVJOY.replacen(
        "<?xml version=\"1.0\" ?>",
        "<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>",
        1,
    );
    let path = dir.join("sjis.xml");
    fs::write(&path, text).unwrap();
    let why = engine.open_here(path.to_str().unwrap()).unwrap_err();
    assert!(why.contains("the encoding 'Shift_JIS'"), "{why}");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

fn load_args(path: &std::path::Path) -> serde_json::Map<String, Value> {
    let mut args = serde_json::Map::new();
    args.insert("path".into(), json!(path.to_str().unwrap()));
    args
}

/// Test mode's `profile.load` says replaced characters in `load_warnings`, a list of the
/// sentence, the field and form `profile.import` answers with; a clean file has no such field.
/// Fails on the old code: the answer's field was `note` (a string).
#[test]
fn profile_load_says_replaced_characters_in_load_warnings() {
    let (engine, dir) = behaviour_engine("encoding-load-warnings", AVJOY);
    let mut bytes = AVJOY.as_bytes().to_vec();
    bytes.extend_from_slice(b"<!-- caf\xE9 -->");
    let bad = dir.join("bad.xml");
    fs::write(&bad, bytes).unwrap();
    let answer = engine.profile_load(&load_args(&bad)).unwrap();
    assert_eq!(
        answer,
        json!({
            "profile": bad.to_str().unwrap(),
            "load_warnings": [gremlin_core::error::CHARACTERS_REPLACED_SENTENCE],
        })
    );
    let good = dir.join("good.xml");
    fs::write(&good, AVJOY).unwrap();
    assert_eq!(
        engine.profile_load(&load_args(&good)).unwrap(),
        json!({"profile": good.to_str().unwrap(), "load_warnings": []})
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A refusal that already ends with a full stop is not given a second one. Fails on the old
/// code: the answer ended "Windows-1252.." (the stop was added without looking).
#[test]
fn a_refused_profile_load_ends_with_one_full_stop() {
    let (engine, dir) = behaviour_engine("encoding-one-stop", AVJOY);
    let text = AVJOY.replacen(
        "<?xml version=\"1.0\" ?>",
        "<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>",
        1,
    );
    let path = dir.join("sjis.xml");
    fs::write(&path, text).unwrap();
    let error = engine.profile_load(&load_args(&path)).unwrap_err();
    assert!(error.text.ends_with("Windows-1252."), "{}", error.text);
    assert!(!error.text.ends_with(".."), "{}", error.text);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
