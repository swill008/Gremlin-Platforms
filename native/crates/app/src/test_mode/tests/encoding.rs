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
