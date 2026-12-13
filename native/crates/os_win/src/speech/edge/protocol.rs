// SPDX-License-Identifier: GPL-3.0-only

//! The Microsoft online voice protocol (Edge "Read aloud"), pure: addresses, headers, the
//! `Sec-MS-GEC` token, the frames sent and the frames read back. No network here; the
//! engine (`speech/edge.rs`) carries the frames over the program's WinHTTP WebSocket.
//!
//! The service is unofficial and Microsoft changes it; every value below was read on
//! 2026-12-13 from the two maintained clients (text only, nothing downloaded or run):
//! - edge-tts (Python, rany2):
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/constants.py (endpoint,
//!   `TRUSTED_CLIENT_TOKEN`, voice-list URL, Chromium version, `Sec-MS-GEC-Version`
//!   `2-<version>`, the WebSocket headers),
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/drm.py (the v2 token:
//!   5-minute Windows-epoch ticks + token, CS64 + salted SHA-256, the MUID cookie),
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/protocol.py (date format,
//!   connection id, SSML, the `Path:ssml` frame, header/body split),
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/communicate.py (URL query,
//!   `speech.config` frame, binary frames: 2-byte big-endian header length, `Path:audio`,
//!   `audio/mpeg`; text frames: `turn.start`, `response`, `audio.metadata`, `turn.end`),
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/text.py (characters
//!   replaced, 4096-byte split),
//!   https://github.com/rany2/edge-tts/blob/master/src/edge_tts/voices.py (voice list with
//!   the token in its query).
//! - msedge-tts (Rust, hs-CN): https://github.com/hs-CN/msedge-tts/blob/master/src/tts/drm.rs
//!   (the same v2 token: every table and step below agrees with drm.py) and
//!   https://github.com/hs-CN/msedge-tts/blob/master/CHANGELOG.md (0.4.1: Microsoft made the
//!   v2 token mandatory in October 2026; a v1 token, plain SHA-256, now gets "403" on the
//!   WebSocket handshake; the service reads only the "2-" of the version).
//!
//! Left out on purpose: edge-tts's clock-skew retry (it reads the `Date` of a 403 answer and
//! tries once more); this program's clock is Windows' synchronised clock, and a failure
//! falls back to a Windows voice (S189).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// `TRUSTED_CLIENT_TOKEN` (edge-tts constants.py; msedge-tts drm.rs).
pub const TRUSTED_CLIENT_TOKEN: &str = "6A5AA1D4EAFF4E9FB37E23D68491D6F4";
/// `BASE_URL` without its scheme.
const BASE: &str = "speech.platform.bing.com/consumer/speech/synthesize/readaloud";
/// `CHROMIUM_FULL_VERSION` (edge-tts constants.py; the major version is inside `USER_AGENT`).
pub const CHROMIUM_FULL_VERSION: &str = "143.0.3650.75";
/// `SEC_MS_GEC_VERSION`: "2-" selects the v2 token.
pub const SEC_MS_GEC_VERSION: &str = "2-143.0.3650.75";
/// The Edge browser's user agent (edge-tts `BASE_HEADERS`).
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                              (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0";
/// `outputFormat`: 24 kHz mono MP3 at 48 kbit/s.
pub const OUTPUT_FORMAT: &str = "audio-24khz-48kbitrate-mono-mp3";
/// `split_text_by_byte_length(..., 4096)`.
pub const MAX_SSML_TEXT_BYTES: usize = 4096;

/// Seconds from 1601-01-01 (Windows) to 1970-01-01 (Unix).
const WIN_EPOCH: u64 = 11_644_473_600;

/// The synthesis WebSocket address for one connection.
pub fn synth_url(connection_id: &str, unix_secs: u64) -> String {
    format!(
        "wss://{BASE}/edge/v1?TrustedClientToken={TRUSTED_CLIENT_TOKEN}\
         &ConnectionId={connection_id}&Sec-MS-GEC={}&Sec-MS-GEC-Version={SEC_MS_GEC_VERSION}",
        sec_ms_gec(unix_secs)
    )
}

/// The voice list address (`VOICE_LIST` + the token).
pub fn voice_list_url(unix_secs: u64) -> String {
    format!(
        "https://{BASE}/voices/list?trustedclienttoken={TRUSTED_CLIENT_TOKEN}\
         &Sec-MS-GEC={}&Sec-MS-GEC-Version={SEC_MS_GEC_VERSION}",
        sec_ms_gec(unix_secs)
    )
}

/// The handshake headers (`WSS_HEADERS` + `BASE_HEADERS` + the MUID cookie). Left out:
/// `Sec-WebSocket-Version` and the other upgrade headers, which WinHTTP writes itself, and
/// `Accept-Encoding`, which means nothing on a WebSocket.
pub fn websocket_headers(muid: &str) -> Vec<(String, String)> {
    [
        ("Pragma", "no-cache".to_owned()),
        ("Cache-Control", "no-cache".to_owned()),
        (
            "Origin",
            "chrome-extension://jdiccldimpdaibmpdkjnbmckianbfold".to_owned(),
        ),
        ("User-Agent", USER_AGENT.to_owned()),
        ("Accept-Language", "en-US,en;q=0.9".to_owned()),
        ("Cookie", format!("muid={muid};")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

/// `connect_id()`: 16 random bytes as 32 lowercase hex digits (`uuid4().hex`; the version
/// bits are not checked by the service).
pub fn connection_id(random: &[u8; 16]) -> String {
    random.iter().map(|b| format!("{b:02x}")).collect()
}

/// `generate_muid()`: 16 random bytes as 32 uppercase hex digits.
pub fn muid(random: &[u8; 16]) -> String {
    random.iter().map(|b| format!("{b:02X}")).collect()
}

/// Seconds since 1970 of a time (0 before it).
pub fn unix_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

// --- the Sec-MS-GEC token, version 2 ------------------------------------------------------

/// `generate_sec_ms_gec_v2(unix_timestamp)`: the time rounded down to 5 minutes, in 100 ns
/// ticks since 1601, followed by the token, hashed: "<CS64, 16 hex>-<SHA-256, 64 hex>",
/// uppercase. Same token for the whole 5 minutes.
pub fn sec_ms_gec(unix_secs: u64) -> String {
    let windows_secs = unix_secs + WIN_EPOCH;
    let ticks = u128::from(windows_secs - windows_secs % 300) * 10_000_000;
    let data = format!("{ticks}{TRUSTED_CLIENT_TOKEN}");
    let digest = salted_sha256(data.as_bytes());
    let (c0, c1) = cs64(data.as_bytes(), &digest);
    let mut out = String::with_capacity(81);
    for b in c0.to_le_bytes().iter().chain(c1.to_le_bytes().iter()) {
        out.push_str(&format!("{b:02X}"));
    }
    out.push('-');
    for b in digest {
        out.push_str(&format!("{b:02X}"));
    }
    out
}

/// SHA-256's round constants (FIPS 180-4).
const K: [u32; 64] = [
    0x428A2F98, 0x71374491, 0xB5C0FBCF, 0xE9B5DBA5, 0x3956C25B, 0x59F111F1, 0x923F82A4, 0xAB1C5ED5,
    0xD807AA98, 0x12835B01, 0x243185BE, 0x550C7DC3, 0x72BE5D74, 0x80DEB1FE, 0x9BDC06A7, 0xC19BF174,
    0xE49B69C1, 0xEFBE4786, 0x0FC19DC6, 0x240CA1CC, 0x2DE92C6F, 0x4A7484AA, 0x5CB0A9DC, 0x76F988DA,
    0x983E5152, 0xA831C66D, 0xB00327C8, 0xBF597FC7, 0xC6E00BF3, 0xD5A79147, 0x06CA6351, 0x14292967,
    0x27B70A85, 0x2E1B2138, 0x4D2C6DFC, 0x53380D13, 0x650A7354, 0x766A0ABB, 0x81C2C92E, 0x92722C85,
    0xA2BFE8A1, 0xA81A664B, 0xC24B8B70, 0xC76C51A3, 0xD192E819, 0xD6990624, 0xF40E3585, 0x106AA070,
    0x19A4C116, 0x1E376C08, 0x2748774C, 0x34B0BCB5, 0x391C0CB3, 0x4ED8AA4A, 0x5B9CCA4F, 0x682E6FF3,
    0x748F82EE, 0x78A5636F, 0x84C87814, 0x8CC70208, 0x90BEFFFA, 0xA4506CEB, 0xBEF9A3F7, 0xC67178F2,
];
/// `_SHA256_INITIAL`: SHA-256's initial hash.
const H0: [u32; 8] = [
    0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB, 0x5BE0CD19,
];
/// `_SHA256_STATE`: the working state after rounds 0-13 of the hidden first block.
const SALT_STATE: [u32; 8] = [
    0xFD9FBEA2, 0x91243CE7, 0xBE499094, 0xCD2E1E0A, 0x6C006F49, 0x04BD35AB, 0xFEB0A7E4, 0x03EFFBD2,
];
/// `_SHA256_SCHEDULE`: the hidden block's part of schedule words 16-29.
const SALT_SCHEDULE: [u32; 14] = [
    0xEB24BF9E, 0x1558691F, 0xA0C09EE2, 0x0CFA32BA, 0xA622EE8C, 0xD1DD9491, 0xC0DD25A0, 0xF9E70AB6,
    0xF0C31573, 0x7058CE4E, 0x7188E606, 0x00E5AB33, 0xD258B060, 0x72766564,
];
/// `_SHA256_ADJUSTMENT`: K[14] of the first block (the hidden byte 0x2E of word 14 folded in).
const ADJUSTMENT: u32 = 0xC9DC06A7;
/// `_SHA256_SIGMA0_ADJUSTMENT` = sigma0(0x2E000000); `_SHA256_SIGMA1_ADJUSTMENT` =
/// sigma1(0x2E000000).
const SIGMA0_ADJUSTMENT: u32 = 0x059C0B80;
const SIGMA1_ADJUSTMENT: u32 = 0x000B92C0;
/// `_CS64_COEFFICIENTS`: (coefficient, offset).
const CS64_COEFFICIENTS: [(u32, u32); 14] = [
    (0xE82E91B1, 0xB32700D0),
    (0x44DE24C6, 0x88DFF51D),
    (0x3BEB65BC, 0x29514038),
    (0xC89C5933, 0xB328CBDF),
    (0x8D1EC211, 0xD405B4D5),
    (0x314EF5D5, 0x26E55F3C),
    (0xE92491B1, 0x607801C6),
    (0xF0A5B9D5, 0x82B2C1FB),
    (0x06064CF3, 0xFA51A3DA),
    (0xDA79FA60, 0x207CC464),
    (0xBED20560, 0x3C3C74F3),
    (0x89F9C9F8, 0xD2D14B61),
    (0x35FA38C6, 0xBB04A2C1),
    (0xCB49E3C6, 0xC5626167),
];
const CS64_FACTOR: u32 = 0x82893933;

fn sigma0(v: u32) -> u32 {
    v.rotate_right(7) ^ v.rotate_right(18) ^ (v >> 3)
}

fn sigma1(v: u32) -> u32 {
    v.rotate_right(17) ^ v.rotate_right(19) ^ (v >> 10)
}

/// Schedule words `from..64` from the earlier ones (standard SHA-256).
fn expand(w: &mut [u32; 64], from: usize) {
    for i in from..64 {
        w[i] = sigma1(w[i - 2])
            .wrapping_add(w[i - 7])
            .wrapping_add(sigma0(w[i - 15]))
            .wrapping_add(w[i - 16]);
    }
}

/// SHA-256 rounds `first..64` over `w` from `state`; the working variables after them.
fn rounds(state: [u32; 8], w: &[u32; 64], first: usize, k: &[u32; 64]) -> [u32; 8] {
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
    for (ki, wi) in k[first..].iter().zip(&w[first..]) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(*ki)
            .wrapping_add(*wi);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    [a, b, c, d, e, f, g, h]
}

/// `_sha256_init(data[:7])`: the hash state after the hidden first block, whose last seven
/// bytes are the salt.
fn salted_init(salt: &[u8]) -> [u32; 8] {
    let mut w = [0_u32; 64];
    w[14] = u32::from_be_bytes([0, salt[0], salt[1], salt[2]]);
    w[15] = u32::from_be_bytes([salt[3], salt[4], salt[5], salt[6]]);
    for i in 16..=29 {
        let mut v = SALT_SCHEDULE[i - 16];
        let s1 = sigma1(w[i - 2]);
        v = v.wrapping_add(if i == 16 { s1 ^ SIGMA1_ADJUSTMENT } else { s1 });
        if i >= 21 {
            v = v.wrapping_add(w[i - 7]);
        }
        if i >= 29 {
            let s0 = sigma0(w[i - 15]);
            v = v.wrapping_add(if i == 29 { s0 ^ SIGMA0_ADJUSTMENT } else { s0 });
        }
        w[i] = v;
    }
    w[30] = sigma1(w[28])
        .wrapping_add(w[23])
        .wrapping_add(sigma0(w[15]))
        .wrapping_add(w[14])
        .wrapping_add(ADJUSTMENT)
        .wrapping_sub(K[14]);
    expand(&mut w, 31);
    let mut first_block_k = K;
    first_block_k[14] = ADJUSTMENT;
    let working = rounds(SALT_STATE, &w, 14, &first_block_k);
    let mut out = H0;
    for (o, v) in out.iter_mut().zip(working) {
        *o = o.wrapping_add(v);
    }
    out
}

/// `_sha256_digest(data)`: SHA-256 of the hidden 57 bytes followed by `data` (at least 7
/// bytes; the token's text always has 50).
fn salted_sha256(data: &[u8]) -> [u8; 32] {
    let length = 57 + data.len() as u64;
    let mut padded = data[7..].to_vec();
    padded.push(0x80);
    let zeros = (55_i64 - length as i64).rem_euclid(64) as usize;
    padded.extend_from_slice(&vec![0_u8; zeros]);
    padded.extend_from_slice(&(length * 8).to_be_bytes());
    let mut state = salted_init(&data[..7]);
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0_u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        expand(&mut w, 16);
        let working = rounds(state, &w, 0, &K);
        for (s, v) in state.iter_mut().zip(working) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0_u8; 32];
    for (i, v) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn rol16(v: u32) -> u32 {
    v.rotate_left(16)
}

/// `_cs64_digest(data, digest)`: two words mixed from the data, keyed by the digest.
fn cs64(data: &[u8], digest: &[u8; 32]) -> (u32, u32) {
    let key_a = u32::from_le_bytes([digest[0], digest[1], digest[2], digest[3]]) | 1;
    let key_b = u32::from_le_bytes([digest[4], digest[5], digest[6], digest[7]]) | 1;
    let fa = key_a.wrapping_mul(CS64_FACTOR);
    let fb = key_b.wrapping_mul(CS64_FACTOR);
    let mut terms = Vec::new();
    let mut offsets = Vec::new();
    for (i, (c, o)) in CS64_COEFFICIENTS.iter().enumerate() {
        terms.push(c.wrapping_mul(if i % 2 == 0 { fa } else { fb }));
        offsets.push(*o);
    }
    // `words_le4_even(b"\x00" + data)`: a zero byte first, zero-padded little-endian words,
    // an even count.
    let mut bytes = Vec::with_capacity(data.len() + 4);
    bytes.push(0);
    bytes.extend_from_slice(data);
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
    let mut words: Vec<u32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    if words.len() % 2 == 1 {
        words.push(0);
    }
    for (j, word) in words.iter().enumerate() {
        let (mut term, mut offset) = if j % 2 == 0 {
            (
                word.wrapping_mul(key_a),
                rol16(*word).wrapping_mul(0xEF0569FB),
            )
        } else {
            (
                word.wrapping_mul(key_b),
                rol16(*word).wrapping_mul(0xC31713DB),
            )
        };
        if j == 0 {
            term = term.wrapping_add(0xF2F90B1A_u32.wrapping_mul(fa));
            offset = offset.wrapping_add(0x0B1A0000);
        }
        terms.push(term);
        offsets.push(offset);
    }
    let (mut swap_acc, mut swap_last, mut state, mut acc) = (0_u32, 0_u32, 0_u32, 0_u32);
    for i in (0..terms.len()).step_by(2) {
        let (x, y) = (terms[i], terms[i + 1]);
        let t = rol16(offsets[i].wrapping_add(x));
        let q = t.wrapping_mul(0x76F50F34);
        swap_acc = swap_acc.wrapping_add(rol16(q).wrapping_mul(0xC3EFEA97).wrapping_add(q));
        let t = rol16(offsets[i + 1].wrapping_add(y));
        let q = t.wrapping_mul(0x1881CE3C);
        swap_last = rol16(q).wrapping_mul(0x35BD1EC9).wrapping_add(q);
        swap_acc = swap_acc.wrapping_add(swap_last);

        state = state.wrapping_mul(key_a).wrapping_add(x);
        state = rol16(state).wrapping_mul(0xCF98B111);
        state = rol16(state).wrapping_mul(0x87085B9F);
        state = rol16(state).wrapping_mul(0x12CEB96D);
        state = rol16(state).wrapping_mul(0x257E1D83);
        acc = acc.wrapping_add(state);
        let t = state.wrapping_mul(key_b).wrapping_add(y);
        let t = rol16(t).wrapping_mul(0xA27416F5);
        let t = rol16(t).wrapping_mul(0xD38396FF);
        state = rol16(rol16(t).wrapping_mul(0x7C932B89)).wrapping_mul(0xBFA49F69);
        acc = acc.wrapping_add(state);
    }
    (swap_last ^ state, swap_acc ^ acc)
}

// --- the frames sent ------------------------------------------------------------------------

const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `date_to_string()`: "Mon Jan 01 2024 12:00:00 GMT+0000 (Coordinated Universal Time)".
pub fn date_text(unix_secs: u64) -> String {
    let days = unix_secs / 86_400;
    let secs = unix_secs % 86_400;
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{} {} {:02} {} {:02}:{:02}:{:02} GMT+0000 (Coordinated Universal Time)",
        DAYS[(days % 7) as usize],
        MONTHS[(month - 1) as usize],
        day,
        year,
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// The `speech.config` frame: MP3 out, sentence boundaries on, word boundaries off.
pub fn config_frame(unix_secs: u64) -> String {
    format!(
        "X-Timestamp:{}\r\nContent-Type:application/json; charset=utf-8\r\n\
         Path:speech.config\r\n\r\n\
         {{\"context\":{{\"synthesis\":{{\"audio\":{{\"metadataoptions\":{{\
         \"sentenceBoundaryEnabled\":\"true\",\"wordBoundaryEnabled\":\"false\"}},\
         \"outputFormat\":\"{OUTPUT_FORMAT}\"}}}}}}}}\r\n",
        date_text(unix_secs)
    )
}

/// What one phrase asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct SsmlRequest<'a> {
    pub voice: &'a str,
    /// `Prosody::edge_rate_text`, e.g. "+25%".
    pub rate: &'a str,
    /// Always "+0%": the volume is applied when the MP3 is played.
    pub volume: &'a str,
    /// Always "+0Hz": pitch is per action and Windows voices only (S187).
    pub pitch: &'a str,
}

/// `mkssml` + `ssml_headers_plus_data`: the `Path:ssml` frame for one piece of escaped text.
pub fn ssml_frame(
    request_id: &str,
    unix_secs: u64,
    req: &SsmlRequest<'_>,
    escaped: &str,
) -> String {
    format!(
        "X-RequestId:{request_id}\r\nContent-Type:application/ssml+xml\r\n\
         X-Timestamp:{}Z\r\nPath:ssml\r\n\r\n\
         <speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='en-US'>\
         <voice name='{}'><prosody pitch='{}' rate='{}' volume='{}'>{escaped}</prosody>\
         </voice></speak>",
        date_text(unix_secs),
        xml_escape(req.voice),
        req.pitch,
        req.rate,
        req.volume
    )
}

/// `remove_incompatible_characters`: control characters other than tab, line feed and
/// carriage return become spaces.
pub fn clean_text(text: &str) -> String {
    text.chars()
        .map(|c| match c as u32 {
            0..=8 | 11 | 12 | 14..=31 => ' ',
            _ => c,
        })
        .collect()
}

/// `xml.sax.saxutils.escape`: `&`, `<` and `>`.
pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The phrase as escaped pieces of at most `limit` bytes (`split_text_by_byte_length`):
/// split at the last line break, else the last space, else a character boundary, never
/// inside an `&...;`; pieces trimmed, empty ones dropped.
pub fn split_text(escaped: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = escaped;
    while rest.len() > limit {
        let window = &rest.as_bytes()[..limit];
        let mut cut = match window.iter().rposition(|b| *b == b'\n') {
            Some(i) => i,
            None => window.iter().rposition(|b| *b == b' ').unwrap_or_else(|| {
                // The longest prefix that ends on a character boundary.
                (0..=limit)
                    .rev()
                    .find(|i| rest.is_char_boundary(*i))
                    .unwrap_or(0)
            }),
        };
        // Not inside an entity: an `&` before the cut with no `;` after it moves the cut.
        if let Some(amp) = rest[..cut].rfind('&') {
            if !rest[amp..cut].contains(';') {
                cut = amp;
            }
        }
        if cut == 0 {
            // Nothing fits before a space or entity: step over one character.
            cut = rest.chars().next().map_or(1, char::len_utf8);
        }
        let piece = rest[..cut].trim();
        if !piece.is_empty() {
            out.push(piece.to_owned());
        }
        rest = &rest[cut..];
    }
    let piece = rest.trim();
    if !piece.is_empty() {
        out.push(piece.to_owned());
    }
    out
}

// --- the frames read back -------------------------------------------------------------------

/// What one received frame means for the phrase.
#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    /// MP3 bytes (`Path:audio`, `audio/mpeg`); may be empty.
    Audio(Vec<u8>),
    /// `Path:turn.end`: this piece is complete.
    TurnEnd,
    /// `turn.start`, `response`, `audio.metadata` or any other path: nothing to do.
    Other,
}

fn headers(text: &str) -> HashMap<String, String> {
    text.split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect()
}

/// A text frame: headers, a blank line, a body.
pub fn parse_text(frame: &str) -> Frame {
    let head = frame.split_once("\r\n\r\n").map_or(frame, |(h, _)| h);
    match headers(head).get("Path").map(String::as_str) {
        Some("turn.end") => Frame::TurnEnd,
        _ => Frame::Other,
    }
}

/// A binary frame: a 2-byte big-endian header length, the headers, the audio.
pub fn parse_binary(frame: &[u8]) -> Result<Frame, String> {
    if frame.len() < 2 {
        return Err("Microsoft voice: a binary frame without its header length".to_owned());
    }
    let length = usize::from(u16::from_be_bytes([frame[0], frame[1]]));
    if 2 + length > frame.len() {
        return Err("Microsoft voice: a binary frame shorter than its header".to_owned());
    }
    let head = String::from_utf8_lossy(&frame[2..2 + length]);
    let found = headers(&head);
    if found.get("Path").map(String::as_str) != Some("audio") {
        return Ok(Frame::Other);
    }
    match found.get("Content-Type").map(String::as_str) {
        None | Some("audio/mpeg") => Ok(Frame::Audio(frame[2 + length..].to_vec())),
        Some(other) => Err(format!("Microsoft voice: unexpected audio type {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2023-11-14 22:13:20 UTC (edge-tts test_drm.py's timestamp).
    const T: u64 = 1_700_000_000;

    /// Standard SHA-256 from the same rounds (for the v1 comparison).
    fn plain_sha256(data: &[u8]) -> [u8; 32] {
        let mut msg = data.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
        let mut state = H0;
        for chunk in msg.as_chunks::<64>().0 {
            let mut w = [0_u32; 64];
            for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
                w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
            }
            expand(&mut w, 16);
            let working = rounds(state, &w, 0, &K);
            for (s, v) in state.iter_mut().zip(working) {
                *s = s.wrapping_add(v);
            }
        }
        let mut out = [0_u8; 32];
        for (i, v) in state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }

    #[test]
    fn the_token_has_the_v2_shape_and_changes_every_five_minutes() {
        let token = sec_ms_gec(T + 100);
        assert_eq!(token.len(), 81);
        let (cs, sha) = token.split_once('-').unwrap();
        assert_eq!(cs.len(), 16);
        assert_eq!(sha.len(), 64);
        assert!(token
            .chars()
            .all(|c| c == '-' || c.is_ascii_digit() || ('A'..='F').contains(&c)));
        // edge-tts test_drm.py: +299 s same token, +300 s a new one (the Windows-epoch
        // offset is a multiple of 300, so the windows are the Unix ones).
        assert_eq!(sec_ms_gec(T + 100), sec_ms_gec(T + 399));
        assert_ne!(sec_ms_gec(T + 100), sec_ms_gec(T + 400));
    }

    #[test]
    fn the_token_is_not_the_old_plain_sha256() {
        // v1 was plain SHA-256 of the same text, uppercase hex; v2's hash half must differ.
        let ticks = u128::from((T + WIN_EPOCH) / 300 * 300) * 10_000_000;
        let v1: String = plain_sha256(format!("{ticks}{TRUSTED_CLIENT_TOKEN}").as_bytes())
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        let token = sec_ms_gec(T);
        assert_ne!(token.split_once('-').unwrap().1, v1);
    }

    #[test]
    fn the_salt_adjustments_are_the_hidden_byte_through_sigma() {
        // Cross-check of the copied tables: each adjustment is the hidden top byte (0x2E)
        // of word 14 put through the step that uses it.
        assert_eq!(sigma1(0x2E00_0000), SIGMA1_ADJUSTMENT);
        assert_eq!(sigma0(0x2E00_0000), SIGMA0_ADJUSTMENT);
        assert_eq!(ADJUSTMENT.wrapping_sub(K[14]), 0x2E00_0000);
    }

    #[test]
    fn the_rounds_are_sha256() {
        // With the plain initial hash, `rounds` + `expand` give SHA-256("abc").
        let mut w = [0_u32; 64];
        w[0] = 0x6162_6380;
        w[15] = 24;
        expand(&mut w, 16);
        let working = rounds(H0, &w, 0, &K);
        let got: Vec<u32> = H0
            .iter()
            .zip(working)
            .map(|(h, v)| h.wrapping_add(v))
            .collect();
        assert_eq!(
            got,
            [
                0xBA7816BF, 0x8F01CFEA, 0x414140DE, 0x5DAE2223, 0xB00361A3, 0x96177A9C, 0xB410FF61,
                0xF20015AD
            ]
        );
    }

    #[test]
    fn addresses_carry_the_token_and_version() {
        let url = synth_url("0123456789abcdef0123456789abcdef", T);
        assert!(url.starts_with(
            "wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1?\
             TrustedClientToken=6A5AA1D4EAFF4E9FB37E23D68491D6F4\
             &ConnectionId=0123456789abcdef0123456789abcdef&Sec-MS-GEC="
        ));
        assert!(url.ends_with(&format!(
            "&Sec-MS-GEC={}&Sec-MS-GEC-Version=2-143.0.3650.75",
            sec_ms_gec(T)
        )));
        let list = voice_list_url(T);
        assert!(list.starts_with(
            "https://speech.platform.bing.com/consumer/speech/synthesize/readaloud/voices/list?\
             trustedclienttoken=6A5AA1D4EAFF4E9FB37E23D68491D6F4&Sec-MS-GEC="
        ));
    }

    #[test]
    fn ids_and_cookie() {
        let r = [0xAB_u8; 16];
        assert_eq!(connection_id(&r), "ab".repeat(16));
        assert_eq!(muid(&r), "AB".repeat(16));
        let h = websocket_headers(&muid(&r));
        assert!(h.contains(&("Cookie".to_owned(), format!("muid={};", "AB".repeat(16)))));
        assert!(h.iter().all(|(k, _)| k != "Sec-WebSocket-Version"));
    }

    #[test]
    fn dates_are_written_like_javascript() {
        assert_eq!(
            date_text(T),
            "Tue Nov 14 2023 22:13:20 GMT+0000 (Coordinated Universal Time)"
        );
        assert_eq!(
            date_text(1_704_110_400),
            "Mon Jan 01 2024 12:00:00 GMT+0000 (Coordinated Universal Time)"
        );
        assert_eq!(
            date_text(951_782_400),
            "Tue Feb 29 2000 00:00:00 GMT+0000 (Coordinated Universal Time)"
        );
    }

    #[test]
    fn the_frames_sent() {
        let config = config_frame(T);
        assert!(config.starts_with(
            "X-Timestamp:Tue Nov 14 2023 22:13:20 GMT+0000 (Coordinated Universal Time)\r\n\
             Content-Type:application/json; charset=utf-8\r\nPath:speech.config\r\n\r\n"
        ));
        assert!(config.ends_with(
            "{\"context\":{\"synthesis\":{\"audio\":{\"metadataoptions\":{\
             \"sentenceBoundaryEnabled\":\"true\",\"wordBoundaryEnabled\":\"false\"},\
             \"outputFormat\":\"audio-24khz-48kbitrate-mono-mp3\"}}}}\r\n"
        ));
        let req = SsmlRequest {
            voice: "en-GB-RyanNeural",
            rate: "+25%",
            volume: "+0%",
            pitch: "+0Hz",
        };
        let frame = ssml_frame("ff", T, &req, "Mode &amp; more");
        assert_eq!(
            frame,
            "X-RequestId:ff\r\nContent-Type:application/ssml+xml\r\n\
             X-Timestamp:Tue Nov 14 2023 22:13:20 GMT+0000 (Coordinated Universal Time)Z\r\n\
             Path:ssml\r\n\r\n<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' \
             xml:lang='en-US'><voice name='en-GB-RyanNeural'><prosody pitch='+0Hz' \
             rate='+25%' volume='+0%'>Mode &amp; more</prosody></voice></speak>"
        );
    }

    #[test]
    fn text_is_cleaned_escaped_and_split() {
        assert_eq!(clean_text("a\u{b}b\tc\u{1}"), "a b\tc ");
        assert_eq!(xml_escape("<a & b>"), "&lt;a &amp; b&gt;");
        assert_eq!(split_text("  one two  ", 100), ["one two"]);
        assert_eq!(split_text("one two three", 8), ["one two", "three"]);
        assert_eq!(split_text("line\nmore words", 12), ["line", "more words"]);
        // Never inside an entity.
        assert_eq!(split_text("abcd&amp;efgh", 7), ["abcd", "&amp;ef", "gh"]);
        // Never inside a character.
        assert_eq!(split_text("ééé", 3), ["é", "é", "é"]);
        assert!(split_text("   ", 10).is_empty());
    }

    #[test]
    fn frames_read_back() {
        assert_eq!(
            parse_text("X-RequestId:1\r\nContent-Type:application/json\r\nPath:turn.end\r\n\r\n{}"),
            Frame::TurnEnd
        );
        assert_eq!(
            parse_text("X-RequestId:1\r\nPath:turn.start\r\n\r\n{}"),
            Frame::Other
        );
        let head = b"X-RequestId:1\r\nContent-Type:audio/mpeg\r\nPath:audio\r\n";
        let mut frame = (head.len() as u16).to_be_bytes().to_vec();
        frame.extend_from_slice(head);
        frame.extend_from_slice(&[0xFF, 0xF3, 1, 2]);
        assert_eq!(
            parse_binary(&frame),
            Ok(Frame::Audio(vec![0xFF, 0xF3, 1, 2]))
        );
        // No Content-Type: an empty audio frame (edge-tts allows it).
        let head = b"X-RequestId:1\r\nPath:audio\r\n";
        let mut frame = (head.len() as u16).to_be_bytes().to_vec();
        frame.extend_from_slice(head);
        assert_eq!(parse_binary(&frame), Ok(Frame::Audio(Vec::new())));
        assert!(parse_binary(&[0]).is_err());
        assert!(parse_binary(&[0, 50, b'P']).is_err());
        let head = b"Content-Type:audio/wav\r\nPath:audio\r\n";
        let mut frame = (head.len() as u16).to_be_bytes().to_vec();
        frame.extend_from_slice(head);
        assert!(parse_binary(&frame).is_err());
    }
}
