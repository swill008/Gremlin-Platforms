# Rust crates for the network and OS-media jobs (CRATE-STUDY, 2026-12-12)

Read-only study for `claude/plans/rust-port-stage-j.md` (RUST-UPDATER-NET, RUST-HOST-TRAITS). Sources: the Python
code in this repo, crates.io API pages, docs.rs feature pages, the crates' GitHub READMEs. Nothing was built or
installed. Licence allow-list is `native/deny.toml`: GPL-3.0-only, MIT, Apache-2.0 (+LLVM-exception), BSD-2/3,
ISC, Unicode-3.0, Zlib, MPL-2.0, LGPL-3.0-only. `native/Cargo.toml` already has `windows` 0.62.2 (unsafe is
denied workspace-wide; only os_win/drivers/ui_shim may allow it).

Marks: [read] = read on crates.io / docs.rs / the repo today; [not read] = from general knowledge, must be proved
with `cargo deny check` before adoption. No crate's transitive licences were checked (no build allowed).

Effort for every option: no timing data for "add a crate and wrap it"; closest kind is timings.md "Rust port agent
(one module + tests, cargo fmt/clippy/test)", 5-10 min per agent. Rough guess per job below, a label not a quote.

## 1. Updater: HTTPS release check and download

Python today:
- `gremlin/updater.py:25-32` URLs: `https://api.github.com/repos/swill008/Gremlin-Platforms/releases/latest` and
  `.../releases?per_page=30`; `updater.py:183-194` checks size and SHA-256 of the download; `:209-213` allows https
  anywhere, http only for localhost/127.0.0.1 (test server).
- `gremlin/ui/update_model.py:63-70` `_request` (User-Agent "Gremlin-Platforms", `Connection: close`, http/https only);
  `:154-160` `fetch` = `urllib.request.urlopen(..., timeout)`; `:163-197` `download` streams in chunks, stall timeout,
  cancel callback, `.part` file, returns finished/cancelled/write/network.
- Underneath: Python `ssl` (OpenSSL bundled with Python) with the default context. On Windows Python loads the
  Windows system certificate stores (ROOT, CA), so trust = the Windows trust store. `urllib` also reads the system
  proxy (environment, and the Windows registry settings).

Candidates:

| | ureq 3.6.0 | reqwest (blocking) | `windows` crate WinHTTP (`Win32_Networking_WinHttp`) |
|---|---|---|---|
| Licence | MIT OR Apache-2.0 [read] | MIT OR Apache-2.0 [not read] | MIT OR Apache-2.0 (already in tree) [not read: crate page] |
| Maintenance | updated 2026-12-05, 308M downloads [read] | very active [not read] | Microsoft, active (0.62.2 in use) |
| Weight | blocking, no async runtime [read: crates.io/docs.rs]. Default features `gzip`, `rustls` (rustls + aws-lc-rs + webpki-roots) [read] | pulls tokio, hyper, h2 even for blocking [not read]: heaviest | no new crate; needs `unsafe` in os_win with a safe wrapper |
| TLS | default bundled rustls with the webpki (Mozilla) root list, not the Windows store. Features `native-tls` (Windows Schannel via the `native-tls` crate, system store), `platform-verifier` (rustls + the OS verifier) [read] | rustls or native-tls (Schannel) [not read] | Schannel, system store, system proxy (WinHTTP native) |
| Fit to Python | stall timeout, chunked read, cancel: easy in a read loop | same, plus runtime weight | everything by hand (status, redirects, chunks, timeouts) |

Licence flags to prove with `cargo deny`: the default rustls path pulls `webpki-roots` (data licence believed
CDLA-Permissive-2.0, not in the allow-list) [not read] and `aws-lc-rs`/`aws-lc-sys` (contains OpenSSL-licensed code,
believed "ISC AND (Apache-2.0 OR ISC) AND OpenSSL") [not read]. The ureq feature `native-tls` also pulls
`webpki-root-certs` [read: feature page lists it], so use only the sub-feature `native-tls-no-default`
[read: listed as its own feature, pulls just `der` and `native-tls`] and avoid the others.

Recommendation: a) ureq 3.x with `default-features = false, features = ["native-tls-no-default"]` (add `gzip` only if
GitHub's reply needs it; Python sent no Accept-Encoding, so it does not). Reason: Schannel plus the Windows store
means the same trust decisions as Python, no bundled roots, no aws-lc C build, small blocking API that maps 1:1
onto `fetch`/`download`. Put it behind a trait in `core::updater` (fake in tests, no real network), the real
client in `os_win`. Rough guess: one agent, 5-10 min plus one `cargo deny` pass.
b) ureq with `platform-verifier` (rustls with the OS verifier): same trust store, but keeps aws-lc/ring licence
questions. c) WinHTTP through `windows`: no new dependency, most code, most `unsafe`; only if a) fails deny.

Behaviour that would change: (1) proxy: urllib honours the Windows/environment proxy; ureq honours environment
variables only (proxy support is a ureq feature; the Windows registry proxy is not used) [partly read, verify].
WinHTTP (c) would match. (2) TLS library/ciphers differ (Schannel vs OpenSSL): same trust, possibly different error
text; the "transport's words" shown in the Update window (`_why(exc)`) will differ. (3) Redirects: both follow GitHub's
download redirects; limits may differ.

## 2. OSC discovery (zeroconf)

Python today: `gremlin/osc_discovery.py:36` imports the pure-Python `zeroconf` library (pyproject.toml:29,
0.147.0); `:30` service type `_osc._udp.local.`; `:221` `ServiceBrowser(..., handlers=[_on_change])` on zeroconf's own
thread; `:263` `ServiceInfo(...)` to announce; `:134` close at quit with a 2 s wait. Underneath: its own multicast UDP
sockets on port 5353 (no Windows API, no Bonjour service).

Candidates:

| | mdns-sd 0.22.1 | Windows DNS-SD API (`windows` crate `Win32_NetworkManagement_Dns`: DnsServiceBrowse, DnsServiceRegister) | `zeroconf` crate |
|---|---|---|---|
| Licence | Apache-2.0 OR MIT [read] | MIT OR Apache-2.0 | MIT/Apache [not read] |
| Maintenance | updated 2026-12-02 [read] | Microsoft | [not read] |
| Weight | "small set of dependencies", `flume` channels, own daemon thread, no async runtime [read]; Windows listed as supported [read] | none new; unsafe in os_win; callbacks on OS threads; feature exists [read] | needs Apple Bonjour/Avahi on the system [not read]: unsuitable on a clean Windows PC |
| Same wire behaviour as Python | yes: own multicast sockets, like python-zeroconf | uses the Windows mDNS responder (Windows 10 1703+) [not read] | n/a |

Recommendation: a) mdns-sd. Reason: it does the same job the same way as python-zeroconf (own sockets, browse and
announce, background daemon thread), pure Rust, no OS service dependence. It spawns its own thread, so wrap its
daemon start in `gremlin_core::threads` rules (bounded shutdown, like the 2 s wait now) and keep the existing
`osc_discovery` Python-side API as a trait with a fake for tests. Rough guess: one agent, 5-10 min (the matching and
announce logic already exist in Python to port; the crate is the small part).
Behaviour change to watch: which network interfaces it binds (python-zeroconf: all; mdns-sd: all up non-loopback by
default [not read], verify); TXT record and name handling should be tested against the Python service name
"Gremlin-Platforms on <PC name>".

## 3. Sound playback (Play Sound action)

Python today: `action_plugins/play_sound/__init__.py:61` `AudioPlayer().enqueue(filename, volume)`;
`gremlin/audio_player.py:15` `import miniaudio`; `:46` `miniaudio.decode_file` (decodes the whole file to 16-bit
samples), volume applied in software (`:47-48`), `:60` `PlaybackDevice` (the miniaudio C library, default device,
WASAPI on Windows). Accepted formats per the editor: `.wav`, `.mp3`, `.ogg`
(`action_plugins/play_sound/PlaySoundAction.qml:57,101`); miniaudio itself also reads FLAC.

Candidates:

| | rodio 0.23.0 | `miniaudio` crate 0.10.0 | `windows` crate (Media_Playback / MediaPlayer, Media_Core) |
|---|---|---|---|
| Licence | MIT OR Apache-2.0 [read]; its decoders are Symphonia (MPL-2.0, allowed) and cpal (Apache-2.0) [not read] | MIT [read] | MIT OR Apache-2.0 |
| Maintenance | updated 2026-10-11 [read] | last updated 2020-07-23 [read]: dead | Microsoft |
| Weight | default features dither, flac, mp3, mp4, playback, recording, vorbis, wav (symphonia-mp3/ogg/vorbis/wav/flac/aac/isomp4) [read]; backend cpal ^0.18.2 [read] (cpal uses WASAPI on Windows [not read]) | wraps the same miniaudio C library as Python (bundled C build) | WinRT; async/COM, UI-thread rules, needs a stream or file object |
| Same as Python | same Windows backend (WASAPI), same formats wav/mp3/ogg(vorbis)/flac; decoding by Symphonia not miniaudio's dr_*/stb_vorbis (tiny sample differences possible) | identical decoder and device code but 6 years stale | different engine, different formats |

Recommendation: a) rodio with `default-features = false, features = ["playback", "wav", "mp3", "vorbis", "flac"]`
(drop `recording`, `dither`, `mp4`/aac, `noise`/`rand`). Reason: maintained, covers every format the editor offers and
Python's miniaudio decodes, WASAPI like Python, per-sink volume (0..1) replaces the software scaling, and a `Sink`
`stop()` replaces the cancel-within-50-ms logic. Use `Decoder` on a `File`, one output stream held by an
`os_win` host behind the HostTraits sound trait (fake in tests, no real audio device). Rough guess: one agent,
5-10 min (Rust port agent kind), plus a decision on the queue/cancel semantics already in `AudioPlayer`.
Behaviour change to watch: formats Symphonia may refuse but miniaudio accepts (odd WAV extensible headers, some MP3
with junk); rodio resamples to the device rate itself (Python resampled via miniaudio's device conversion), so
sound is equivalent but not bit-identical; volume curve is linear in both (`volume/100`); ask the user whether a
bit-identical copy of the miniaudio decode matters (it is not needed for behaviour). Option b) is rejected (stale),
c) is only for a native Windows-only design and changes formats.

## 4. Text to speech

Python today: `gremlin/tts.py:12-13,83` `QTextToSpeech("winrt")` (`_ENGINE = "winrt"` at `:44`) through
PySide6 QtTextToSpeech; voices via `availableVoices()` (`:86,184,191`), `setVoice`, `setRate`/`setVolume`/`setPitch`
(`:215-216`), state change signal (`:203`). Underneath: Qt's WinRT backend, i.e. the Windows.Media.SpeechSynthesis
API (the "OneCore" voices, not the old SAPI 5 list).

Candidates:

| | `windows` crate, `Media_SpeechSynthesis` (SpeechSynthesizer) | tts 0.26.3 | `cxx-qt` Qt TTS |
|---|---|---|---|
| Licence | MIT OR Apache-2.0 | MIT [read] | Qt module LGPL-3.0 (allowed in deny.toml) [not read] |
| Maintenance | Microsoft; features `Media_SpeechSynthesis`, `Media_Playback`, `Media_Core`, `Storage_Streams`, `Foundation_Collections` all exist in 0.62.2 [read] | last updated 2024-07-06 [read]; README lists NVDA, Tolk (screen readers/SAPI), WinRT on Windows [read]; last-commit date not shown [not read] | Qt Speech must be present in the bundled Qt; cxx-qt 0.10 does not wrap it [not read] |
| Weight | no new crate, async WinRT calls, plays through MediaPlayer | pulls per-platform backends | extra Qt module in the installer |
| Same voices | identical to Qt "winrt" (same API underneath) | WinRT backend is the same API; default backend selection may pick NVDA/Tolk first [read] | same engine (it is Qt's) |

Recommendation: a) `windows` crate direct: `SpeechSynthesizer` (voices: `SpeechSynthesizer::AllVoices()`,
`SetVoice`, synthesize to stream with `SynthesizeTextToStreamAsync`) played through a `MediaPlayer`
(`Win32`-free, `Media_Playback`/`Media_Core`); rate, volume and pitch are SSML (`<prosody rate pitch>`) and
`MediaPlayer::SetVolume`. Reason: this is exactly what Qt's winrt engine does, so the voice list and voice
names stay identical; no unmaintained wrapper; the dependency already exists in the workspace; unsafe is
needed only for COM init (os_win). Add features `Media_SpeechSynthesis`, `Media_Playback`, `Media_Core`,
`Storage_Streams`, `Foundation`, `Foundation_Collections` [read: exist]. Rough guess: the heaviest job here (async WinRT,
queue modes queue-back/front/clear in `tts.py`, rate/volume/pitch mapping to SSML/properties): 10-20 min, no timing
data for WinRT. Option b) tts 0.26.3 is acceptable as a faster fallback (Rust port agent kind, 5-10 min) but
its backend choice and stale state are risks; a) is preferred.
Behaviour change to watch: Qt maps `setRate(-1..1)` and `setPitch(-1..1)` to the speech engine its own way
[not read]; the SSML mapping must be tested against the Python numbers so the same request sounds the same. Voice
IDs/names come out identical. Qt's `State` changes (Ready/Speaking/Paused/Error) must be rebuilt from MediaPlayer events.

## Summary

| Job | Recommendation (a) | Licence check still owed |
|---|---|---|
| Updater HTTPS | ureq 3.x, `native-tls-no-default` (Schannel, system trust store) | `cargo deny` on the native-tls tree (schannel, windows-sys) |
| OSC discovery | mdns-sd 0.22 | `cargo deny` (flume, socket2 trees) |
| Play Sound | rodio 0.23 with wav/mp3/vorbis/flac, `playback` only | Symphonia MPL-2.0 is allowed; check cpal tree |
| TTS | `windows` crate WinRT SpeechSynthesizer (same API as Qt "winrt") | none new |

Nothing here was verified by building; run `cargo deny check` and `cargo tree -e features` in the first agent that adds
each crate, and stop if a licence outside the allow-list appears (add to deny.toml only with the user's OK).
