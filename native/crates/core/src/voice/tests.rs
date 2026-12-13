// SPDX-License-Identifier: GPL-3.0-only

//! Voice Settings' shared rules (contract sections 2, 5 and 8.1). New with the feature: each
//! test fails on the old code because `voice.rs` did not exist.

use super::*;

#[test]
fn engine_keys_round_trip_and_only_edge_is_online() {
    for engine in EngineId::ALL {
        assert_eq!(EngineId::from_key(engine.key()), Some(engine));
        assert!(!engine.label().is_empty());
    }
    assert_eq!(EngineId::from_key("sapi"), None);
    assert_eq!(
        EngineId::ALL.map(EngineId::key),
        ["windows", "piper", "kokoro", "edge"]
    );
    assert_eq!(
        EngineId::ALL.map(EngineId::online),
        [false, false, false, true]
    );
    assert_eq!(
        EngineId::ALL.map(EngineId::needs_files),
        [false, true, true, false]
    );
}

#[test]
fn saved_voice_keys_name_their_engine() {
    assert_eq!(
        voice_key(EngineId::Piper, "en_US-joe-medium"),
        "piper:en_US-joe-medium"
    );
    assert_eq!(
        split_voice_key("windows:Microsoft David Desktop"),
        Some((EngineId::Windows, "Microsoft David Desktop"))
    );
    assert_eq!(
        split_voice_key("edge:en-US-AriaNeural"),
        Some((EngineId::Edge, "en-US-AriaNeural"))
    );
    assert_eq!(split_voice_key(""), None);
    assert_eq!(split_voice_key("Microsoft David Desktop"), None);
    assert_eq!(split_voice_key("nope:x"), None);
}

/// S59, S186, S187, S193: an unknown engine is Windows, another engine's voice is the
/// default, Speed and Volume stay in their limits; the old setting's plain voice name is not
/// read (no migration).
#[test]
fn stored_settings_are_read_inside_their_limits() {
    let s = VoiceSettings::from_stored("piper", "piper:en_GB-alba-medium", 1.5, 80, false);
    assert_eq!(s.engine, EngineId::Piper);
    assert_eq!(s.voice, "en_GB-alba-medium");
    assert_eq!(s.stored_voice(), "piper:en_GB-alba-medium");
    assert_eq!(s.speed, 1.5);
    assert_eq!(s.volume_percent, 80);

    let s = VoiceSettings::from_stored("kokoro", "piper:en_GB-alba-medium", 9.0, 400, true);
    assert_eq!(s.voice, "", "another engine's voice: the engine default");
    assert_eq!(s.stored_voice(), "");
    assert_eq!(s.speed, 2.0);
    assert_eq!(s.volume_percent, 100);
    assert!(s.online_confirmed);

    let s = VoiceSettings::from_stored("bogus", "Microsoft David Desktop", f64::NAN, -5, false);
    assert_eq!(s.engine, EngineId::Windows);
    assert_eq!(s.voice, "", "an old plain voice name is not migrated");
    assert_eq!(s.speed, 1.0);
    assert_eq!(s.volume_percent, 0);

    assert_eq!(
        VoiceSettings::default(),
        VoiceSettings::from_stored("windows", "", 1.0, 100, false)
    );
}

fn master(speed: f64, volume_percent: u8) -> VoiceSettings {
    VoiceSettings {
        speed,
        volume_percent,
        ..VoiceSettings::default()
    }
}

/// 05 S182, 09 S187: at master 1.0 every Windows phrase speaks exactly as before (Qt's
/// mapping); the master scales it and a rate outside Windows' range is refused.
#[test]
fn windows_rate_is_qts_mapping_times_the_master() {
    let at =
        |rate: f64, speed: f64| Prosody::new(rate, 1.0, 0.0, &master(speed, 100)).windows_rate();
    assert_eq!(at(-1.0, 1.0), Some(0.5));
    assert_eq!(at(-0.5, 1.0), Some(0.75));
    assert_eq!(at(0.0, 1.0), Some(1.0));
    assert_eq!(at(0.5, 1.0), Some(3.5));
    assert_eq!(at(1.0, 1.0), Some(6.0));
    assert_eq!(at(0.0, 2.0), Some(2.0));
    assert_eq!(at(0.0, 0.5), Some(0.5));
    assert_eq!(at(-1.0, 0.5), None, "0.25 is below Windows' range");
    assert_eq!(at(1.0, 2.0), None, "12 is above Windows' range");
}

#[test]
fn volume_is_the_action_times_the_master() {
    let p = Prosody::new(0.0, 0.8, 0.0, &master(1.0, 50));
    assert!((p.volume() - 0.4).abs() < 1e-12);
    assert_eq!(Prosody::new(0.0, 1.0, 0.0, &master(1.0, 100)).volume(), 1.0);
    assert_eq!(Prosody::new(0.0, 3.0, 0.0, &master(1.0, 100)).volume(), 1.0);
    assert_eq!(Prosody::new(0.0, 0.5, 0.0, &master(1.0, 0)).volume(), 0.0);
}

/// The SC assistant's mapping: rate -1 = half, 0 = normal, 1 = double, then the master,
/// kept inside 0.5..2.0; Microsoft's rate text from it.
#[test]
fn neural_speed_and_edge_rate_text() {
    let p = |rate: f64, speed: f64| Prosody::new(rate, 1.0, 0.0, &master(speed, 100));
    assert_eq!(p(0.0, 1.0).neural_speed(), 1.0);
    assert_eq!(p(-1.0, 1.0).neural_speed(), 0.5);
    assert_eq!(p(1.0, 1.0).neural_speed(), 2.0);
    assert_eq!(p(1.0, 2.0).neural_speed(), 2.0, "kept at 2.0");
    assert_eq!(p(-1.0, 0.5).neural_speed(), 0.5, "kept at 0.5");
    assert_eq!(p(0.0, 1.25).neural_speed(), 1.25);
    assert_eq!(p(0.0, 1.25).edge_rate_text(), "+25%");
    assert_eq!(p(0.0, 1.0).edge_rate_text(), "+0%");
    assert_eq!(p(-1.0, 1.0).edge_rate_text(), "-50%");
    assert_eq!(p(1.0, 1.0).edge_rate_text(), "+100%");
}

#[test]
fn test_voice_uses_the_master_only() {
    let s = master(1.5, 60);
    let p = Prosody::test(&s);
    assert_eq!(p.action_rate, 0.0);
    assert_eq!(p.action_volume, 1.0);
    assert_eq!(p.pitch, 0.0);
    assert_eq!(p.master_speed, 1.5);
    assert!((p.volume() - 0.6).abs() < 1e-12);
    assert_eq!(
        TEST_SAMPLE,
        "This is the voice for your Text to Speech actions."
    );
}

#[test]
fn a_parts_host_is_read_from_its_url() {
    assert_eq!(VoiceManifest::host(&SHERPA_RUNTIME), "github.com");
    let hf = Part {
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/x/a.onnx",
        ..SHERPA_RUNTIME
    };
    assert_eq!(VoiceManifest::host(&hf), "huggingface.co");
}

/// The runtime pin is contract 8.3a's, https and checksum-pinned (an unpinned part is refused
/// by the download owner).
#[test]
fn the_runtime_part_is_pinned() {
    assert!(SHERPA_RUNTIME.url.starts_with("https://"));
    assert_eq!(SHERPA_RUNTIME.size, 20_494_724);
    assert_eq!(SHERPA_RUNTIME.sha256.len(), 64);
    assert_eq!(SHERPA_RUNTIME.scope, Scope::Neural);
}

/// Every Piper and Kokoro voice the catalogue lists has a manifest that starts with the
/// shared runtime (shared parts first, S184); other engines have none.
#[test]
fn download_voices_have_manifests_with_shared_parts_first() {
    for engine in [EngineId::Piper, EngineId::Kokoro] {
        let voices = catalogue_voices(engine);
        assert!(!voices.is_empty(), "{engine:?} lists voices");
        assert!(
            voices.iter().any(|(id, _, _)| *id == default_voice(engine)),
            "{engine:?}'s default is listed"
        );
        for (id, _, _) in voices {
            let m = manifest(engine, id).expect("manifest");
            assert_eq!(m.engine, engine);
            assert_eq!(m.voice_id, id);
            assert_eq!(m.parts.first().map(|p| p.id), Some(SHERPA_RUNTIME.id));
        }
    }
    assert_eq!(manifest(EngineId::Windows, ""), None);
    assert_eq!(manifest(EngineId::Edge, "en-US-AriaNeural"), None);
    assert!(catalogue_voices(EngineId::Windows).is_empty());
    assert_eq!(default_voice(EngineId::Windows), "");
    assert_eq!(default_voice(EngineId::Piper), "en_US-joe-medium");
    assert_eq!(default_voice(EngineId::Kokoro), "am_michael");
    assert_eq!(default_voice(EngineId::Edge), "en-US-AriaNeural");
}

fn ids(parts: &[&'static Part]) -> Vec<&'static str> {
    let mut ids: Vec<_> = parts.iter().map(|p| p.id).collect();
    ids.sort_unstable();
    ids
}

/// S185: Remove deletes the voice's own parts; the shared runtime only when no other neural
/// voice stays ready; Kokoro's model with its (last) voice.
#[test]
fn remove_keeps_shared_parts_another_voice_still_needs() {
    let joe = manifest(EngineId::Piper, "en_US-joe-medium").expect("joe");
    let alba = manifest(EngineId::Piper, "en_GB-alba-medium").expect("alba");
    let michael = manifest(EngineId::Kokoro, "am_michael").expect("michael");
    let joe_own: Vec<_> = joe
        .parts
        .iter()
        .filter(|p| p.scope == Scope::Voice)
        .map(|p| p.id)
        .collect();
    assert!(!joe_own.is_empty(), "a Piper voice has its own part");

    // Only Joe is ready: everything of Joe goes, runtime too.
    let only_joe = |p: &Part| joe.parts.iter().any(|q| q.id == p.id);
    assert_eq!(ids(&parts_to_remove(&joe, &only_joe)), ids(&joe.parts));

    // Joe and Alba ready: only Joe's own part goes.
    let both = |p: &Part| joe.parts.iter().chain(&alba.parts).any(|q| q.id == p.id);
    let mut want = joe_own.clone();
    want.sort_unstable();
    assert_eq!(ids(&parts_to_remove(&joe, &both)), want);

    // Joe and Kokoro ready: Joe's own part goes, the runtime stays for Kokoro.
    let joe_kokoro = |p: &Part| joe.parts.iter().chain(&michael.parts).any(|q| q.id == p.id);
    assert_eq!(ids(&parts_to_remove(&joe, &joe_kokoro)), want);

    // Removing Kokoro's voice with Joe ready: the Kokoro model goes, the runtime stays.
    let gone = ids(&parts_to_remove(&michael, &joe_kokoro));
    assert!(!gone.contains(&SHERPA_RUNTIME.id));
    assert!(michael
        .parts
        .iter()
        .filter(|p| p.scope == Scope::Engine)
        .all(|p| gone.contains(&p.id)));

    // Kokoro alone: model and runtime go.
    let only_kokoro = |p: &Part| michael.parts.iter().any(|q| q.id == p.id);
    assert_eq!(
        ids(&parts_to_remove(&michael, &only_kokoro)),
        ids(&michael.parts)
    );
}
