# Voice Settings: study for a new Options section (VOICE-STUDY, 2026-12-13)

Correction (V-CONTRACT, 2026-12-13): the Kokoro English voice count is 28, not 29 (SC assistant `kokoro.py` `KOKORO_VOICES` has 28 entries).

Status: study only (read-only; nothing built, no spec edited, nothing committed). Batch 10 is held.
Request (user, 2026-12-13): "lets add the audio from SC assistant to the options page. a new section called Voice Settings". Background: claude/todo.md item 192 (VOICE-FROM-SC-ASSISTANT).

How to read this: each fact is labelled. **[read]** = read in the code or spec named. **[unverified]** = from memory of other projects or services; no network, so none of it was checked, and it must be checked before it drives a decision.

## Part A. In plain words

1. **SC assistant has one Voice section** (Settings > VOICE) with: an on/off switch plus a volume slider, an Engine drop-down (four engines), a Voice drop-down for the chosen engine, a Download button (only while the chosen voice still needs files), a Speed slider (0.5x to 2.0x), a "Says" style drop-down plus a Test button, and a grey note line (licence, "online", errors).
2. **The four engines**:
   - Windows voices: the voices already installed in Windows. Nothing downloaded, nothing sent out.
   - Piper: natural-sounding voices that run on the PC. Needs a download (about 34 MB program part plus 60-136 MB per voice).
   - Kokoro: the most natural voices, also on the PC. Needs a download (about 9 MB program part plus a 92 MB model plus 0.5 MB per voice) and uses more processor time.
   - Microsoft online voices (Edge): Microsoft's speech service. Every phrase is sent to Microsoft over the internet.
3. **Gremlin-Platforms today** has one Voice drop-down (Windows voices only) under Options > Actions > Text to Speech. It has no speed, no volume, no test button. Each Text to Speech action already carries its own rate, volume and pitch. Speech happens only while a Run is on.
4. **What I recommend** (details in Parts C-E): a new Options section "Voice Settings" with Engine, Voice, Speed, Volume and a Test voice button. Build it first with the Windows engine only, and put the engine drop-down in from day one so Piper, Kokoro and Microsoft online can arrive as later batches. Neural engines (Piper, Kokoro) are feasible in Rust but need an ONNX runtime and espeak-ng; both can be downloaded on demand with the user's OK, as SC assistant does. The licence problem that forces SC assistant to download them (its program is MIT, espeak-ng is GPL-3.0) does not exist here: Gremlin-Platforms is GPL-3.0-only, so they could also ship in the installer. Size, not licence, decides. The Microsoft online engine is the riskiest (unofficial service, and Text to Speech action text can be private), so build it last and opt-in, or leave it out. Running the engines through the program's embedded Python does not work (Part C.5).

## Part B. What SC assistant does, engine by engine [read: citizen-assistant app/tts/*.py, app/config.py, app/ui/settings_panel.py, app/voice.py]

### B.1 Shape of the code

- `base.Engine` (base.py): every engine declares `id`, `label`, `note`, `online`, `speaks_directly`, and implements `available()`, `voices()`, `default_voice()`, `needs_download(voice)`, `download(voice, progress, cancelled)`, and either `synth(text, voice, speed) -> Audio` (Piper, Kokoro, Edge) or `speak(text, voice, speed, volume)` (Windows). `Audio` is raw 16-bit PCM or MP3 bytes.
- Engines are looked up by id and imported lazily; a broken engine module just drops out, so the Windows voices always work (`__init__.py`).
- `worker.py`: one worker thread at below-normal priority; newest phrase wins (a waiting phrase is replaced; a finished phrase older than the newest is dropped). `DownloadThread` runs a download with progress and cancel.
- `player.py`: plays PCM through Qt's audio sink and MP3 through Qt's media player (Qt's FFmpeg decodes). Volume is applied at playback. No temp files.
- `voice.py` (the facade): if the chosen engine is missing, not downloaded, or fails, the phrase is spoken by a Windows voice instead and a notice line says why ("<reason>; using a Windows voice").
- Settings (config.py): `voice_enabled` (true), `voice_volume` (0.8), `voice_engine` ("windows" | "piper" | "kokoro" | "edge"), `voice_voice` ("" = engine default), `voice_speed` (1.0, clamped 0.5-2.0), `voice_style` (what is said; SC-specific), `voice_idle_reset_seconds` (12.0; SC-specific).

### B.2 Windows voices (windows.py)

- Uses Qt's `QTextToSpeech`. It lists **both** Qt Windows engines side by side, "winrt" and "sapi" (Qt's "mock" engine hidden). A voice id is `<engine>:<voice name>`, e.g. `winrt:Microsoft David`. The list shows English voices first, then others; the detail line is `en-US · male · winrt`.
- Speed 0.5-2.0 is mapped to Qt's rate -1..1 (0.5 -> -1, 1.0 -> 0, 2.0 -> 1). Volume 0..1 goes straight to the engine. Speaking happens on the GUI thread; Windows plays the audio itself.
- Nothing downloaded, nothing sent anywhere.

### B.3 Piper (piper.py, addons.py)

- How it speaks: the `piper-tts` Python package (1.8.0 wheel, 34 MB, plus a small `pathvalidate` wheel) runs a Piper voice model with **onnxruntime** (the app's own copy; one CPU thread, no idle spinning). Text is turned into phonemes by **espeak-ng** inside the wheel, then the ONNX model makes 16-bit audio at the voice's sample rate. Speed is applied as Piper's `length_scale / speed`.
- Licences: piper-tts and espeak-ng are GPL-3.0; that is why SC assistant (MIT) never bundles them and downloads them on demand. Each voice has its own dataset licence; SC assistant offers only voices whose card says public domain, CC0 or plain CC-BY (never NC, SA, ND or unknown). The list is 17 English voices in the code, pinned to a Hugging Face revision of `rhasspy/piper-voices` with the size and sha256 of every file.
- Sizes: voices are 63 MB (low/medium quality) to 137 MB (high); the "libritts" voices have 904-2306 speakers. Default voice `en_US-joe-medium` (CC0, 63 MB).
- Where it lives: `%LOCALAPPDATA%\SC Assistant\voices\piper\{lib,voices,download}`. `lib` holds the extracted wheels (unsafe paths refused), `voices` the model files, `download` partial `.part` files.

### B.4 Kokoro (kokoro.py)

- How it speaks: `kokoro-onnx` (MIT) with a Kokoro-82M model (int8 ONNX export, 92 MB, Apache-2.0) and one small style file per voice (0.5 MB each, 28 English voices, Apache-2.0). Phonemes come from `phonemizer` plus `espeakng-loader` (GPL-3.0), hence the same on-demand add-on rule. The model is fed the voice's style vector; speed is passed straight to the model. Output is 24 kHz audio. It is labelled "uses more CPU" than Piper.
- Package download: 8 wheels, about 10 MB in total (espeakng-loader is 9.4 MB of it). Model 92 MB, once. Default voice `am_michael`.
- Same folder layout under `...\voices\kokoro\`.

### B.5 Microsoft online (Edge) (edge.py)

- How it speaks: the `edge-tts` Python package (an **unofficial** client for the speech service behind Microsoft Edge's Read Aloud) opens a WebSocket per phrase and receives **MP3** audio. SC assistant states it "has broken before when Microsoft changed the endpoint", and has a 12 s limit per phrase and an 8 s voice-list limit.
- What leaves the PC: **the text of every phrase**, the chosen voice and rate, and the PC's network address as seen by Microsoft; the voice list is also fetched online (cached in `%LOCALAPPDATA%\SC Assistant\voices\edge\voices.json`, with an 8-voice built-in fallback list). SC assistant labels the engine "online: sends the phrase to Microsoft".
- The edge-tts package itself is not bundled either (it is "installed or not", checked with `find_spec`). Speed is the "+25%" style rate string. Voices: English only (`en-` voices), US and GB first.

### B.6 The add-on download flow (addons.py, settings_panel.py)

1. The user picks an engine and a voice. If files are missing, a DOWNLOAD row appears showing the size; nothing downloads by itself.
2. The user clicks DOWNLOAD: one progress bar for everything the voice needs (package + model + voice); CANCEL stops it and deletes partial files.
3. Every file is pinned by exact name, size and sha256; a wrong size or hash deletes the file and refuses it. PyPI wheels are fetched via the PyPI JSON API after checking PyPI lists the same sha256. Extraction goes to `lib.new` and is swapped in only when all wheels pass.
4. Add-on code is put on `sys.path` only when used; nothing is imported until the first phrase.
5. There is no uninstall/remove button in this code [read: none found in addons.py]; the user deletes the folder.

### B.7 Test button and SC-specific parts

- Test says a fixed sample reading ("Feynmaline, nineteen deposits" in the chosen "Says" style).
- SC-specific, to leave out: `voice_style`/`phrases.py` (how an ore reading is worded, number-to-words), `voice_idle_reset_seconds` (repeat suppression for scanner readings), and the on/off switch is "speak the ore name when a signature locks" (Gremlin-Platforms has no such event; Text to Speech actions are the only speakers).

## Part C. How each engine could work in the Rust program

### C.1 What Gremlin-Platforms has today [read: branch fu21-b9]

- `native/crates/os_win/src/speech.rs`: `SpeechHost` is the queue (Interrupt, Queue Front, Queue Back), kept on the main thread, speaking only between `start()` and `stop()` of a Run (spec 09 S56, `running` flag). Everything real sits behind two small traits: `SpeechEngine` (`voices()`, `set_voice(name)`, `failed()`, `is_ready()`, `stop()`, `say(text, rate, volume, pitch)`) and `EngineFactory` (`engine_listed()`, `create(on_ready)`). So **a new engine is a new `SpeechEngine` + `EngineFactory`**, not a change to the queue.
- `speech/winrt.rs`: the only engine. Windows `SpeechSynthesizer` makes a WAV stream, then **rodio** decodes and plays it on the default device on a thread named "text to speech", polling every 10 ms so Stop/replace ends it within a moment. Rate/pitch/volume mapped exactly like Qt's WinRT plugin (rate -1..1 -> 0.5..6.0; pitch -1..1 -> 0..2).
- Play Sound (`os_win/src/sound.rs`) is a separate player (queue, three playback modes) on rodio with features `playback, wav, mp3, vorbis, flac` (workspace Cargo.toml). So the program already **decodes MP3 and plays PCM**: Edge's MP3 and the neural engines' PCM can be played with what is there. A shared "play these bytes/samples and stop on request" function would be the clean owner (today `utter()` in winrt.rs is private to the Windows engine).
- Voice setting: registry key `action/text-to-speech/voice` (string, "" = system voice, not exposed; `settings_registry/table.rs`). The Options row is a QML row `OptionTTSVoiceSelection.qml` over the Rust `TTSVoiceSelectionModel`; the host is `options_host.rs` `ProgramSpeech` (`voices()`, `update_voice(name)`). The voice is the Windows display name, not an id with an engine.
- Layout (`ui/src/backends/options_window/layout.rs`, port of `settings_layout.py`): sidebar sections General, Interface, Actions, Profiles, Home, OSC, Folders; each section holds named groups of stored keys. "Actions" has a group "Text to Speech" containing `voice-selection`. OSC shows a one-line pointer (`osc/connection/module-setup`) to its own setup window. HIDDEN lists stored values that are not shown.
- HTTP already exists: `os_win/src/http.rs` is a WinHTTP client (proxy rules, redirects, bounded timeouts) written for the updater. `sha2`, `zip`, `flate2`, `base64` are already workspace dependencies. `windows` crate features already include `Media_SpeechSynthesis`, `Media_Core`, `Storage_Streams`.
- Embedded Python: `scripting/src/lib.rs` [read]: one interpreter for user scripts, **the Python standard library only** (`python313.zip`, `DLLs`, a `._pth` file making it isolated: no site-packages, no `PYTHONPATH`), run on the input thread with the GIL taken only inside script calls.

### C.2 Windows voices (already; two small gaps)

- Works today with WinRT. Missing versus SC assistant: (1) a global Speed and Volume (the engine already takes rate and volume per phrase; the action supplies them); (2) the older **SAPI** voices, which SC assistant lists next to WinRT ones. Whether WinRT's voice list shows SAPI-only voices is **[unverified]** (I believe it lists the newer "OneCore" voices only). SAPI would be a second `SpeechEngine` (COM `ISpVoice` through the `windows` crate, feature `Win32_Media_Speech`) and is **optional**.
- Effort: Speed, Volume, Test, engine drop-down in the new section: no timing data; rough guess 20-40 min of agent work in 2-3 agents (voice owner + Options row + spec/Help/map), then one batch build (timings.md "Rust port agent" kind is 5-10 min per module, but there is no row for a new Options section with a new row type, so that is a guess). SAPI voices: no timing data; rough guess 15-30 min, risk: COM threading on the main thread.

### C.3 Piper and Kokoro in Rust

Both need three pieces: (1) an ONNX runtime, (2) a phonemizer (text to phonemes: espeak-ng), (3) the model plus voice files.

1. **ONNX runtime.** Options [all unverified, check at build time]: the `ort` crate (a Rust wrapper of Microsoft's onnxruntime; wrapper Apache-2.0/MIT, onnxruntime MIT) in its "load-dynamic" mode, so `onnxruntime.dll` is **not** linked into the program but loaded only when a neural voice is used, and so can be a download; or `tract` (pure Rust ONNX runner; no DLL; slower and may not support these models' operators). I recommend `ort` with load-dynamic. Size of `onnxruntime.dll`, CPU build: my memory says roughly 10-15 MB **[unverified]**.
2. **espeak-ng** (GPL-3.0-or-later): a C library plus a data folder. Either linked as a C library (a build-system cost: the Rust build would have to build or ship a C project) or loaded as a DLL at run time. SC assistant's wheels already contain a built Windows library plus data (`espeakng-loader` 9.4 MB for Kokoro; Piper's 34 MB wheel includes its own copy and Hebrew/training extras it skips). The same files can be fetched pinned by sha256 and unpacked, but the DLL's entry points and data layout must be checked **[unverified]**. Licence: GPL-3.0 is compatible with this program's GPL-3.0-only; **bundling is legal here**.
3. **Piper-specific**: read the voice's `.onnx.json` (phoneme-id map, sample rate, speaker count, `length_scale`), phonemize with espeak-ng in the voice's language, map phonemes to ids, run the model, convert float/int to 16-bit PCM. Speed = `length_scale / speed` (as SC does). Community Rust crates for Piper exist **[unverified]**; the logic is small enough to own. Effort: no timing data; rough guess 1 agent, 30-60 min plus a real listening test by the user. Risk: phoneme-id mapping errors give silent or garbled speech; only a listening test finds them.
4. **Kokoro-specific**: tokenise espeak IPA phonemes with Kokoro's vocabulary, pick the style vector by token count (the `.bin` is shaped `[N,1,256]`, as SC loads it), run the int8 model, 24 kHz output. Heavier CPU; the first phrase loads a 92 MB model (SC keeps it loaded). Effort: no timing data; rough guess 45-90 min for one agent after Piper's shared pieces exist. Risk: more CPU on a PC that is running a game and reading joystick input; an inference thread must be low priority (SC uses below-normal) and bounded, per the program's thread rules (`gremlin.threads`, bounded waits).
5. **Licences of the models.** Kokoro model and voices: Apache-2.0 (as SC records); kokoro-onnx MIT. Piper voices: **per voice dataset licence**; SC only offers public domain, CC0 and CC-BY ones, and CC-BY **needs credit** (names must be shown somewhere, e.g. the voice's detail line and Help/About). Voices outside the SC list (lessac, amy, ryan etc.) are left out by SC for unclear terms; keep that filter.
6. **Download vs ship.** On the installer: adds the DLL (about 10-15 MB, unverified) + espeak-ng (about 10-20 MB, unverified) even for users who never use neural voices, and still needs a model (60+ MB), which should never be in the installer. Download on demand (SC's way) keeps the installer small and gives one click per download with the size shown. **Recommended: everything neural is downloaded on demand**, files pinned by sha256, from the same hosts SC uses (Hugging Face model/voice files; the DLL/data from a source to be chosen and verified: the wheels on PyPI, or the upstream releases).
7. **Download plumbing** is already owned: `os_win::http` (WinHTTP, proxies, timeouts) plus `sha2`; a progress and cancel view is new. Files go under the data folder (Folders page lists "data folder"), e.g. `<data>\voices\<engine>\`, **not** C:\.
8. **Running a model on a game PC**: inference time for one short phrase on one CPU thread is SC's measured design (one thread, no idle spinning); Gremlin-Platforms speaks short phrases ("Gear down"), so latency is a first-phrase load cost. This is **[unverified]** for this program; measure in a real test.

### C.4 Microsoft online (Edge) in Rust

- Needs a WebSocket client with TLS. Options: **WinHTTP** (already the program's network owner; supports WebSocket upgrade **[unverified]**) so no new dependency and Windows' certificate store/proxy settings; or a crate such as `tungstenite` with `native-tls`/`rustls` (new dependencies, a bigger audit).
- The service is **unofficial**: edge-tts's request signing (a client token and a time-based `Sec-MS-GEC` header) has changed more than once **[unverified; recalled, and SC's own docstring says the endpoint "has broken before"]**. Expect occasional breakage; the engine must fail soft (fall back to a Windows voice with a notice line, as SC does).
- Terms of use: the endpoint is the Edge browser's Read Aloud service, not a published API for third-party apps **[unverified]**; a possible policy risk for a released program. The official alternative (Azure AI Speech) needs the user's own key and account: out of scope.
- **Privacy (stronger than in SC assistant):** a Text to Speech action's text is whatever the user typed in the profile, plus `${current_mode}` filled in with the mode name. It may contain names, callsigns or anything. Every such phrase would go to Microsoft, over the internet, with the PC's address. It must be **off by default**, labelled "online: sends each phrase to Microsoft" next to the engine name, and ideally need a one-time confirm when first selected.
- MP3 playback: rodio already has mp3. Effort: no timing data; rough guess 45-90 min for one agent, plus ongoing breakage risk. Not testable by the program's tests without the network (they never use the network; a fake transport is the only automated test, a real call would be a hand test).

### C.5 Through the program's embedded Python (not recommended)

The embedded interpreter is the standard library only and isolated (no site-packages) [read]. Piper/Kokoro/edge-tts would need numpy, onnxruntime, aiohttp and their wheels added to the install and to `sys.path`; the interpreter belongs to user scripts and runs on the input thread under the GIL (so a half-second synthesis would hold up input, or a second interpreter would be needed). That adds Python packages to a program the Rust port is removing Python from. It also duplicates the SC design in a worse place. Not worth it; the native route (C.3, C.4) uses no Python.

### C.6 One summary table

| Engine | How | Needs download | Size (from SC, read) | Licence | Sends text out | Effort (no timing data; rough guess) |
|---|---|---|---|---|---|---|
| Windows (WinRT) | built in, already working | none | 0 | Windows | no | already built; speed/volume/test 20-40 min |
| Windows (SAPI) | COM `ISpVoice`, optional | none | 0 | Windows | no | 15-30 min |
| Piper | `ort` + espeak-ng + model | runtime DLL + espeak-ng + voice | ~45 MB package (SC wheel 34 MB) + 63-137 MB per voice | piper GPL-3.0 (fine here); voices PD/CC0/CC-BY (credit for CC-BY) | no | 30-60 min + listening test |
| Kokoro | `ort` + espeak-ng + model | same + 92 MB model | ~10 MB package + 92 MB + 0.5 MB per voice | Apache-2.0 model/voices; kokoro-onnx MIT; espeak GPL-3.0 | no | 45-90 min after Piper |
| Microsoft online | WebSocket, MP3 | none (or none for client) | 0 | service terms unclear | **yes, every phrase** | 45-90 min + breakage risk |

## Part D. Proposed "Voice Settings" section (draft; not applied)

### D.1 Where

New sidebar section **Voice Settings** in `layout.rs` `LAYOUT`, placed after Actions and before Profiles (it is used by one action but is a program-wide setting). The existing group "Text to Speech" under Actions loses its voice row; it keeps a one-line pointer like OSC's ("Voice settings are in Voice Settings"), so the Actions section does not look empty. (An alternative, a window of its own, is Question 4.)

### D.2 Rows (group names are drafts; wording from the glossary, claude/glossary.md, has no speech terms yet, so the glossary needs: **Voice Settings**, **Engine**, **Test voice**)

| Row | Control | Stored key (draft) | Notes |
|---|---|---|---|
| Engine | drop-down | `voice/general/engine` ("windows" default; later "piper", "kokoro", "edge") | Each entry's label says its kind: "Windows voices (built in, offline)", "Piper (offline; download)", "Kokoro (offline; download)", "Microsoft online (sends each phrase to Microsoft)". An engine that is not downloaded is shown but marked, as in SC. |
| Voice | drop-down | `voice/general/voice` (engine-prefixed id, e.g. `windows:Microsoft David`; "" = engine default) | List comes from the engine; a saved voice that is gone falls back to the engine's default, and the row shows "(default)" (09 Q12 intent). Detail line: language, gender, size/licence. |
| Speed | slider 0.5x-2.0x | `voice/general/speed` (1.0) | See Question 5 for how it combines with an action's own rate. |
| Volume | slider 0-100% | `voice/general/volume` (1.0) | Same. |
| Test voice | button | none | Says one fixed sample phrase with the chosen engine/voice/speed/volume, **also when no Run is on**; Stop by pressing again. Shows the error text if the engine fails. |
| Download / Remove | buttons, only for engines/voices that need files | none (files on disk are the state) | Download shows size, source host and licence **before** it starts and needs the user's click; progress bar and Cancel; Remove deletes that voice's files (SC has no Remove). |
| Note line | grey text | none | Licence/credit/online line for the chosen engine; last error. |

Left out of Voice Settings (SC-specific): "Says" style and phrase wording, idle reset, the on/off "speak when a signature locks" switch (a Text to Speech action simply does not exist when not wanted).

### D.3 How Text to Speech actions use it

- The action (text, queue mode, rate, volume, pitch, `${current_mode}`) is unchanged and keeps working; `SpeechHost` keeps its queue and Run rule. It asks the **chosen engine** (from the factory, per the Engine setting) instead of always WinRT. Rate/volume/pitch still come from each action; the global Speed/Volume combine as in Question 5. Pitch cannot be honoured by Piper/Kokoro/Edge (their engines have no pitch): the pitch field is ignored for them, and the editor should say so (a note under the action's Pitch).
- A failing engine (not downloaded, runtime missing, offline) speaks with the Windows voice and logs one warning in the "system" log plus the action's feedback ("Piper is not downloaded; using the Windows voice"), like SC and like 09 Q13's intent.
- Changing Engine/Voice/Speed/Volume while a Run is on applies from the next phrase (like S58's "also when changed while running").

### D.4 Draft spec statements for page 09 (draft wording; numbers assigned when approved; they extend S56-S61 and, once approved, S58/S59 are reworded to "the voice chosen in Voice Settings")

- **S-V1** Options should have a section **Voice Settings** (after Actions) holding Engine, Voice, Speed, Volume and Test voice for every Text to Speech action.
- **S-V2** **Engine** should list the built-in Windows voices and each other engine this program offers; an engine that needs files shows that it does, and nothing is downloaded until the user clicks **Download** for it.
- **S-V3** A download should show, before it starts, what is downloaded, from which host, how big it is and its licence, and should start only when the user clicks it; it should show progress, be cancellable, check each file against its known checksum, and delete a cancelled or failed download.
- **S-V4** Downloaded voice files should be kept in the program's data folder, and **Remove** should delete them.
- **S-V5** **Voice** should list the chosen engine's voices; a saved voice that is no longer there should speak with the engine's default and show "(default)" (extends S59, 09 Q12).
- **S-V6** **Speed** (0.5x to 2.0x) and **Volume** (0 to 100%) should apply to every Text to Speech action from its next phrase (combination rule per Question 5).
- **S-V7** **Test voice** should speak a fixed sample with the chosen settings at any time, with or without a Run (an exception to S56: actions speak only during a Run; the test button is not an action), and pressing it again should stop it.
- **S-V8** If the chosen engine cannot speak (not downloaded, runtime missing, offline), the phrase should be spoken by the Windows voice, one warning should go to the log, and the action's feedback should say why.
- **S-V9** An engine that sends text over the network should say so in its name in the Engine list, should never be the default, and should ask once for confirmation when it is first chosen.
- **S-V10** Speech by a neural engine should be made on a below-normal-priority thread with bounded waits, never on the input thread, and a newer phrase or Stop should drop one still being made (S57).
- Decisions to record (section 12) once answered: D-09-VOICE-PLACE, D-09-VOICE-ENGINES, D-09-VOICE-DOWNLOAD, D-09-VOICE-GLOBAL, D-09-VOICE-TEST.

Also touched when built (change control rule 6): page 09 sections 2/3/4/5/10/11, page 05 (Text to Speech row: pitch note), page 14 or 01 for the Options layout (wherever `settings_layout` is mapped), the registry (new keys; the old key `action/text-to-speech/voice` removed per the unreleased rule: no migration), Help (Text to Speech, a Voice Settings topic), glossary, guard tests for the layout table.

## Part E. Upstream comparison [read: git show upstream/...]

- **upstream/develop**: `gremlin/tts.py` is `TTSManager` on `QTextToSpeech("winrt")` only; one registered setting `action/text-to-speech/voice` (string, "", "Name of the TTS voice to use for all Text to Speech actions.", not exposed) and the Text to Speech action carries text, queue mode, rate, volume, pitch. No engine choice, no global speed/volume, no test, no downloads, no online voices. Gremlin-Platforms' Rust port reproduces this exactly (`speech.rs`, `winrt.rs`).
- **upstream/r13**: `gremlin/tts.py` uses `win32com.client.Dispatch("SAPI.SpVoice")` (the older Windows SAPI engine, a per-action rate/volume); no settings page for voices.
- So upstream has nothing to compare for engines or downloads; Voice Settings is new behaviour beyond upstream (needs the change-control path: spec first).

## Part F. Questions for the user (each with options and effort; recommended first)

All efforts are "no timing data; rough guess" unless a row of timings.md matches (none does for these).

1. **What goes into the first batch of Voice Settings?**
   - a) **Recommended:** the new section with Engine, Voice, Speed, Volume, Test voice, Windows engine only, engine drop-down ready for more. Smallest, no new licence or size, delivers what is visible. Effort: 20-40 min of agents + one batch build.
   - b) a plus Piper (natural offline voices, one download). Adds about 30-60 min and a real listening test by you; needs Questions 2 and 3 answered.
   - c) everything at once (Piper, Kokoro, Microsoft online). 2-3 hours of agent work; most risk; not recommended for one batch.

2. **How should Piper/Kokoro files reach the PC?**
   - a) **Recommended:** download on demand, one click per download showing size, host and licence (as SC assistant does); installer stays small; files pinned by checksum. Effort: 30-60 min for the download/progress/Remove owner (reused by both engines).
   - b) ship the runtime and espeak-ng in the installer (legal here: GPL-3.0 with GPL-3.0), download only voices/models. Adds about 20-35 MB (unverified) to everyone's install; saves one download step. Similar effort.
   - c) route through the embedded Python (not recommended: no packages in it, input-thread GIL; Part C.5). Larger effort and a worse fit.

3. **Which voices for Piper and Kokoro?**
   - a) **Recommended:** English voices only, SC assistant's licence-checked list (17 Piper, 28 Kokoro), credits for CC-BY voices in Help/About. Windows voices stay all-language. Effort: reuse of SC's list; credits text 10 min.
   - b) all languages: needs a licence check of every voice and a language picker; days of review, not recommended now.
   - c) Kokoro only (the most natural; one model, small voice files, no per-voice licence review). Saves the Piper work but the model is 92 MB and heavier on the CPU.

4. **Where does it go?**
   - a) **Recommended:** a new Options sidebar section "Voice Settings" after Actions; the Text to Speech group in Actions keeps a pointer line (like OSC). Effort: included in Question 1.
   - b) keep the voice row in Actions > Text to Speech and add the new rows there too (no new section; contradicts your request).
   - c) its own window opened from Options (room for a voice list with sizes and downloads; more UI work, about +20-30 min).

5. **How do Voice Settings Speed/Volume combine with each action's own rate, volume and pitch?**
   - a) **Recommended:** Voice Settings is the master: the action's value scales it (global 1.5x with an action at "normal" speaks at 1.5x; an action asking for slower speaks slower than that). Predictable and nothing existing changes meaning. Pitch stays per action and is ignored by neural/online engines.
   - b) Voice Settings gives the default for new actions only; existing actions keep their own numbers (no master; more confusing as the section's Speed would not affect old actions).
   - c) no global Speed/Volume at all (Engine, Voice, Test only; actions keep rate/volume/pitch). Smallest, but drops what SC assistant has.

6. **Microsoft online voices (Edge)?**
   - a) **Recommended:** leave out of the first versions; decide after Piper/Kokoro. If added, off by default, named "online" in the list, with a one-time confirm and a note that every phrase (including `${current_mode}`) goes to Microsoft. Effort later: 45-90 min plus breakage risk.
   - b) add it with the other engines now, same safeguards. Same effort, more risk now (unofficial service, terms unclear).
   - c) never add it (nothing leaves the PC; strongest privacy; drops one SC engine).

7. **Test voice while no Run is on?**
   - a) **Recommended:** yes, always allowed; S56 stays for actions and gets the exception (S-V7). Effort: small (a second entry point to the speech owner).
   - b) only during a Run (keeps S56 untouched; but then you cannot hear a voice while setting it up, which defeats the button).

8. **Windows SAPI voices (the older Windows voice set SC lists beside WinRT)?**
   - a) **Recommended:** not now; check first whether WinRT's list already shows the voices you use (a listing run on your PC, about 5 min; unverified). Add SAPI only if voices are missing.
   - b) add SAPI as a second Windows engine now (15-30 min; COM on the main thread; two lists like SC's "winrt"/"sapi" tags).

9. **The old setting `action/text-to-speech/voice`?**
   - a) **Recommended:** replace it with the new Voice Settings keys, no migration (the program is unreleased; your rule: cleanest design first).
   - b) keep the old key for the Windows voice name and add new keys beside it (keeps the profile/config file shape of upstream Joystick Gremlin; needs a reason from you).

Open items not asked (decide small details myself, or after the questions): wording of the notes, sample phrase text, default Volume, where the credits text lives.
