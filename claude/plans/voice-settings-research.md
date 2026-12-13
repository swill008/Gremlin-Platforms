# Voice Settings: how other programs do it (web research, 2026-12-13)

Lead research for D-VOICE-SETTINGS (New features batch). Every point is from a web search on 2026-12-13 and is unverified until the build checks it.

## Kokoro and Piper together: sherpa-onnx
- sherpa-onnx (k2-fsa) runs Kokoro and Piper (Piper through its VITS path) from one native library with a C API. Official Rust crate `sherpa-onnx` (safe bindings over the C API); docs list prebuilt Windows x64 archives. Older community crate `sherpa-rs` (Limit-LAB).
- Kokoro is configured with model.onnx, voices.bin, tokens.txt and an espeak-ng-data directory; the model archives include espeak-ng-data.
- One blog: about 24.5 MB of binaries plus about 132 MB for the Kokoro model; no Python.
- Recent fixes: Windows wide-character file paths, espeak-ng-data install.
- Sources: https://docs.rs/sherpa-onnx , https://k2-fsa.github.io/sherpa/onnx/tts/pretrained_models/kokoro.html , https://k2-fsa.github.io/sherpa/onnx/tts/all/English/kokoro-en-v0_19.html , https://github.com/Limit-LAB/sherpa-rs , https://localaimaster.com/blog/best-local-tts-windows

## Other Rust options
- Kokoro over the `ort` crate (ONNX Runtime): kokoroxide, Kokoros (`koko`), kokoro-micro, kokoro-tiny; need espeak-ng separately. https://docs.rs/kokoroxide , https://github.com/lucasjinreal/kokoros , https://docs.rs/kokoro-micro
- Piper: piper-rs (thewh1teagle, MIT; has C parts; needs espeak-ng data), piper-tts-rs, piper1-rs. Upstream Piper's repository is archived. https://lib.rs/crates/piper-rs , https://github.com/rhasspy/piper/discussions/504

## Microsoft online (Edge)
- Rust crates `msedge-tts` (sync and async, voice list, SpeechConfig) and `edge-tts-rust`; `read-aloud` warns that changes to the unofficial service can break it. https://docs.rs/msedge-tts , https://docs.rs/crate/edge-tts-rust/0.1.2 , https://docs.rs/crate/read-aloud/latest

## How other apps present it
- Piper (iOS) ships without voices: download, sample and delete each voice in the app. https://apps.apple.com/us/app/piper-neural-tts/id6759636010
- Kokoro desktop tools pick a voice from a list and download the model on first use from Hugging Face. https://github.com/PierrunoYT/Kokoro-TTS-Local , https://dev.to/alichherawalla/how-to-run-text-to-speech-locally-on-your-desktop-in-2026-kokoro-offline-voice-4a73
- Same flow as the user's SC assistant (select -> download -> use).

## Recommendation fed to V-CONTRACT
One neural owner over sherpa-onnx for both Piper and Kokoro (one native dependency, espeak-ng data in the model archives), unless the contract finds a reason not to; Edge through a maintained client crate with the online safeguards; download manifest fits sherpa-onnx archives and per-voice files.
