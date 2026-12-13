// SPDX-License-Identifier: GPL-3.0-only

//! Microsoft online voices as data (09 S186): the built-in list shown until the online list
//! has been read once, the parsing of Microsoft's voice list, and the cache file's text.
//! Pure: the network and the file are the engine's (`os_win::speech::edge`).
//!
//! Copied from the SC assistant (`citizen-assistant/app/tts/edge.py`: `DEFAULT_VOICE`,
//! `FALLBACK_VOICES`, `_voice_name`, `_to_voices`, the cache rows `{id, name, detail}`).

use serde_json::{json, Value};

use super::VoiceInfo;

/// The engine's default voice (SC `DEFAULT_VOICE`).
pub const DEFAULT_VOICE: &str = "en-US-AriaNeural";

/// Shown until the online list has been read once (SC `FALLBACK_VOICES`): (id, gender).
pub const FALLBACK_VOICES: [(&str, &str); 8] = [
    ("en-US-AriaNeural", "Female"),
    ("en-US-GuyNeural", "Male"),
    ("en-US-JennyNeural", "Female"),
    ("en-US-AndrewNeural", "Male"),
    ("en-US-EmmaNeural", "Female"),
    ("en-US-BrianNeural", "Male"),
    ("en-GB-SoniaNeural", "Female"),
    ("en-GB-RyanNeural", "Male"),
];

/// "en-GB-RyanNeural" -> "Ryan (en-GB)"; "en-US-AvaMultilingualNeural" -> "Ava multilingual
/// (en-US)"; anything else as it is.
pub fn voice_name(short_name: &str) -> String {
    let parts: Vec<&str> = short_name.splitn(3, '-').collect();
    if let [lang, region, rest] = parts[..] {
        let name = rest.strip_suffix("Neural").unwrap_or(rest);
        let name = name.replace("Multilingual", " multilingual");
        return format!("{name} ({lang}-{region})");
    }
    short_name.to_owned()
}

/// The language part of a voice id: "en-GB-RyanNeural" -> "en-GB".
fn language_of(short_name: &str) -> String {
    let parts: Vec<&str> = short_name.splitn(3, '-').collect();
    match parts[..] {
        [lang, region, _] => format!("{lang}-{region}"),
        _ => String::new(),
    }
}

fn info(id: &str, name: String, detail: String, language: String) -> VoiceInfo {
    VoiceInfo {
        id: id.to_owned(),
        name,
        detail,
        language,
        needs_download: false,
        download_bytes: 0,
    }
}

/// The built-in list as voices.
pub fn fallback_voices() -> Vec<VoiceInfo> {
    FALLBACK_VOICES
        .iter()
        .map(|(id, gender)| info(id, voice_name(id), (*gender).to_owned(), language_of(id)))
        .collect()
}

/// US and GB first, then by id (SC's sort key).
fn sort(voices: &mut [VoiceInfo]) {
    voices.sort_by(|a, b| {
        let other = |v: &VoiceInfo| !(v.id.starts_with("en-US-") || v.id.starts_with("en-GB-"));
        (other(a), &a.id).cmp(&(other(b), &b.id))
    });
}

/// Microsoft's voice list (a JSON array of objects with `ShortName`, `Gender`, `Locale`,
/// `VoiceTag.VoicePersonalities`): the English voices, US and GB first. Err when the text is
/// not such a list or holds no English voice (the caller keeps what it had).
pub fn parse_voice_list(text: &[u8]) -> Result<Vec<VoiceInfo>, String> {
    let value: Value = serde_json::from_slice(text)
        .map_err(|e| format!("Microsoft voice list: not a voice list ({e})"))?;
    let rows = value
        .as_array()
        .ok_or_else(|| "Microsoft voice list: not a voice list".to_owned())?;
    let mut out = Vec::new();
    for row in rows {
        let Some(id) = row.get("ShortName").and_then(Value::as_str) else {
            continue;
        };
        if !id.starts_with("en-") {
            continue;
        }
        let gender = row.get("Gender").and_then(Value::as_str).unwrap_or("");
        let traits: Vec<&str> = row
            .get("VoiceTag")
            .and_then(|t| t.get("VoicePersonalities"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let traits = traits.join(", ");
        let detail = match (gender.is_empty(), traits.is_empty()) {
            (_, true) => gender.to_owned(),
            (true, false) => traits,
            (false, false) => format!("{gender} · {traits}"),
        };
        let language = row
            .get("Locale")
            .and_then(Value::as_str)
            .map_or_else(|| language_of(id), str::to_owned);
        out.push(info(id, voice_name(id), detail, language));
    }
    if out.is_empty() {
        return Err("Microsoft voice list: no English voices in the answer".to_owned());
    }
    sort(&mut out);
    Ok(out)
}

/// The cache file's text (`voices.json`): rows of `{id, name, detail, language}`.
pub fn cache_text(voices: &[VoiceInfo]) -> String {
    let rows: Vec<Value> = voices
        .iter()
        .map(|v| json!({"id": v.id, "name": v.name, "detail": v.detail, "language": v.language}))
        .collect();
    serde_json::to_string_pretty(&Value::Array(rows)).unwrap_or_else(|_| "[]".to_owned())
}

/// Reads the cache file's text; None when it is not a list of voices (the caller then
/// shows the built-in list) or holds none.
pub fn read_cache(text: &str) -> Option<Vec<VoiceInfo>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let mut out = Vec::new();
    for row in value.as_array()? {
        let id = row.get("id")?.as_str()?;
        let name = row.get("name")?.as_str()?.to_owned();
        let detail = row.get("detail").and_then(Value::as_str).unwrap_or("");
        let language = row
            .get("language")
            .and_then(Value::as_str)
            .map_or_else(|| language_of(id), str::to_owned);
        out.push(info(id, name, detail.to_owned(), language));
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_shown_like_the_sc_assistant() {
        assert_eq!(voice_name("en-GB-RyanNeural"), "Ryan (en-GB)");
        assert_eq!(
            voice_name("en-US-AvaMultilingualNeural"),
            "Ava multilingual (en-US)"
        );
        assert_eq!(voice_name("odd"), "odd");
    }

    #[test]
    fn the_built_in_list_is_the_sc_list_with_aria_first() {
        let voices = fallback_voices();
        assert_eq!(voices.len(), 8);
        assert_eq!(voices[0].id, DEFAULT_VOICE);
        assert_eq!(voices[0].name, "Aria (en-US)");
        assert_eq!(voices[0].detail, "Female");
        assert_eq!(voices[0].language, "en-US");
        assert_eq!(voices[7].id, "en-GB-RyanNeural");
        assert!(voices
            .iter()
            .all(|v| !v.needs_download && v.download_bytes == 0));
    }

    /// The shape of Microsoft's list (fields as edge-tts reads them; values made up).
    const LIST: &str = r#"[
      {"Name": "Microsoft Server Speech Text to Speech Voice (de-DE, KatjaNeural)",
       "ShortName": "de-DE-KatjaNeural", "Gender": "Female", "Locale": "de-DE",
       "VoiceTag": {"ContentCategories": ["General"], "VoicePersonalities": ["Friendly"]}},
      {"ShortName": "en-IN-NeerjaNeural", "Gender": "Female", "Locale": "en-IN"},
      {"ShortName": "en-US-GuyNeural", "Gender": "Male", "Locale": "en-US",
       "VoiceTag": {"VoicePersonalities": ["Passion"]}},
      {"ShortName": "en-GB-SoniaNeural", "Gender": "Female", "Locale": "en-GB",
       "VoiceTag": {"VoicePersonalities": ["Friendly", "Positive"]}},
      {"Gender": "Male"}
    ]"#;

    #[test]
    fn the_online_list_keeps_english_voices_us_and_gb_first() {
        let voices = parse_voice_list(LIST.as_bytes()).unwrap();
        let ids: Vec<&str> = voices.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            ["en-GB-SoniaNeural", "en-US-GuyNeural", "en-IN-NeerjaNeural"]
        );
        assert_eq!(voices[0].detail, "Female · Friendly, Positive");
        assert_eq!(voices[2].detail, "Female");
        assert_eq!(voices[2].language, "en-IN");
    }

    #[test]
    fn a_bad_or_english_free_list_is_refused() {
        assert!(parse_voice_list(b"<html>").is_err());
        assert!(parse_voice_list(b"{}").is_err());
        let err = parse_voice_list(br#"[{"ShortName": "de-DE-KatjaNeural"}]"#).unwrap_err();
        assert!(err.contains("no English voices"), "{err}");
    }

    #[test]
    fn the_cache_reads_back_what_was_written() {
        let voices = parse_voice_list(LIST.as_bytes()).unwrap();
        assert_eq!(read_cache(&cache_text(&voices)), Some(voices));
        assert_eq!(read_cache("not json"), None);
        assert_eq!(read_cache("[]"), None);
        assert_eq!(read_cache(r#"[{"name": "no id"}]"#), None);
    }
}
