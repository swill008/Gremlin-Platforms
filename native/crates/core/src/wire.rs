// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-pipe 1, the pure part: frames, handshake messages, MACs, limits and
//! error codes. The Rust twin of `gremlin/pipe_wire.py` (claude/plans/pipe-wire-contract.md);
//! the pipe itself is in `gremlin_os_win::pipe`. Held to
//! `test/golden_files/pipe_wire_handshake.json` byte for byte.

use std::fmt;
use std::time::Duration;

use hmac::{Hmac, Mac};
use serde_json::{Map, Value};
use sha2::Sha256;

pub const WIRE_VERSION: u64 = 1;
pub const HANDSHAKE_FRAME_MAX: usize = 1024;
pub const FRAME_HARD_CAP: usize = 16 * 1024 * 1024;
/// Handshake reads, a frame's body after its length, every write.
pub const IO_TIMEOUT: Duration = Duration::from_secs(5);
pub const PIPE_PREFIX: &str = r"\\.\pipe\";
pub const PROTO_NAME: &str = "gremlin-pipe";
/// Bytes in a nonce (64 hex characters on the wire).
pub const NONCE_BYTES: usize = 32;

/// One frame: a JSON object, keys in the order they were built or received.
pub type Frame = Map<String, Value>;

type HmacSha256 = Hmac<Sha256>;

/// What kind of pipe failure; `as_str` gives the Python `PipeError.code`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PipeErrorCode {
    AuthFailed,
    VersionMismatch,
    Timeout,
    Closed,
    TooLarge,
    WrongProcess,
    BadFrame,
    OsError,
}

impl PipeErrorCode {
    pub const ALL: [PipeErrorCode; 8] = [
        Self::AuthFailed,
        Self::VersionMismatch,
        Self::Timeout,
        Self::Closed,
        Self::TooLarge,
        Self::WrongProcess,
        Self::BadFrame,
        Self::OsError,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthFailed => "auth_failed",
            Self::VersionMismatch => "version_mismatch",
            Self::Timeout => "timeout",
            Self::Closed => "closed",
            Self::TooLarge => "too_large",
            Self::WrongProcess => "wrong_process",
            Self::BadFrame => "bad_frame",
            Self::OsError => "os_error",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == code)
    }
}

impl fmt::Display for PipeErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A pipe failure, as Python's `PipeError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeError {
    pub code: PipeErrorCode,
    pub message: String,
    /// The Windows error number behind an `OsError` (0 otherwise).
    pub winerror: u32,
}

impl PipeError {
    pub fn new(code: PipeErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            winerror: 0,
        }
    }

    pub fn os(message: impl Into<String>, winerror: u32) -> Self {
        Self {
            code: PipeErrorCode::OsError,
            message: message.into(),
            winerror,
        }
    }
}

impl fmt::Display for PipeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code: {})", self.message, self.code)
    }
}

impl std::error::Error for PipeError {}

fn mac_hex(key: &[u8], text: &str) -> String {
    hex::encode(mac_bytes(key, text))
}

fn mac_bytes(key: &[u8], text: &str) -> Vec<u8> {
    // HMAC takes a key of any length; this cannot fail.
    let mut mac = match HmacSha256::new_from_slice(key) {
        Ok(m) => m,
        Err(_) => unreachable!("HMAC accepts keys of any length"),
    };
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn client_text(link: &str, server_nonce_hex: &str, client_nonce_hex: &str) -> String {
    format!("{PROTO_NAME} {WIRE_VERSION} client|{link}|{server_nonce_hex}|{client_nonce_hex}")
}

fn server_text(link: &str, server_nonce_hex: &str, client_nonce_hex: &str) -> String {
    format!("{PROTO_NAME} {WIRE_VERSION} server|{link}|{server_nonce_hex}|{client_nonce_hex}")
}

/// HMAC-SHA256 the client proves the key with, as lowercase hex.
pub fn client_mac(
    key: &[u8],
    link: &str,
    server_nonce_hex: &str,
    client_nonce_hex: &str,
) -> String {
    mac_hex(key, &client_text(link, server_nonce_hex, client_nonce_hex))
}

/// HMAC-SHA256 the server proves the key with, as lowercase hex.
pub fn server_mac(
    key: &[u8],
    link: &str,
    server_nonce_hex: &str,
    client_nonce_hex: &str,
) -> String {
    mac_hex(key, &server_text(link, server_nonce_hex, client_nonce_hex))
}

/// Constant-time check of a received MAC. Like Python's compare of the hex
/// strings, only the exact lowercase hex form passes.
fn mac_matches(key: &[u8], text: &str, received: Option<&Value>) -> bool {
    let Some(Value::String(got)) = received else {
        return false;
    };
    if got.len() != 64 || !is_lower_hex(got) {
        return false;
    }
    let Ok(raw) = hex::decode(got) else {
        return false;
    };
    let mut mac = match HmacSha256::new_from_slice(key) {
        Ok(m) => m,
        Err(_) => unreachable!("HMAC accepts keys of any length"),
    };
    mac.update(text.as_bytes());
    mac.verify_slice(&raw).is_ok()
}

fn is_lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// True for a 64-character lowercase hex string.
pub fn is_nonce(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::String(s)) if s.len() == 2 * NONCE_BYTES && is_lower_hex(s))
}

/// A nonce as it goes on the wire.
pub fn nonce_hex(raw: &[u8; NONCE_BYTES]) -> String {
    hex::encode(raw)
}

/// The full pipe path: `name` as is when it already starts with `\\.\pipe\`.
pub fn pipe_path(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with(PIPE_PREFIX) {
        name.to_owned()
    } else {
        format!("{PIPE_PREFIX}{name}")
    }
}

/// The frame body: compact JSON, non-ASCII kept as UTF-8, keys in order
/// (Python `json.dumps(obj, separators=(",", ":"), ensure_ascii=False)`).
pub fn encode_body(obj: &Frame) -> Vec<u8> {
    // `allow_nan=False` can't trip: a frame read here refuses NaN and Infinity, and a held
    // big int or lone surrogate is written as Python writes it.
    crate::pyjson::dumps(
        &serde_json::Value::Object(obj.clone()),
        &crate::pyjson::Style::COMPACT.utf8(),
    )
    .into_bytes()
}

/// The 4-byte big-endian length followed by the body.
pub fn encode_frame(obj: &Frame) -> Vec<u8> {
    let body = encode_body(obj);
    let mut out = Vec::with_capacity(body.len() + 4);
    // Bodies over u32::MAX can't be framed; callers check FRAME_HARD_CAP first.
    let len = u32::try_from(body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&body);
    out
}

/// The body length a frame header announces.
pub fn frame_len(header: [u8; 4]) -> usize {
    u32::from_be_bytes(header) as usize
}

/// A received body as an object, or `BadFrame`.
pub fn decode_body(body: &[u8]) -> Result<Frame, PipeError> {
    let not_json =
        |e: String| PipeError::new(PipeErrorCode::BadFrame, format!("frame is not JSON: {e}"));
    let text = std::str::from_utf8(body)
        .map_err(|_| not_json(crate::pyjson::utf8_error_text(body).unwrap_or_default()))?;
    let value: Value = crate::pyjson::parse_refusing_constants(text).map_err(not_json)?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(PipeError::new(
            PipeErrorCode::BadFrame,
            "frame is not a JSON object",
        )),
    }
}

/// The "too large" error text for a frame of `size` bytes over `limit`.
pub fn too_large(size: usize, limit: usize) -> PipeError {
    if limit == FRAME_HARD_CAP {
        PipeError::new(
            PipeErrorCode::TooLarge,
            format!("frame of {size} bytes is over the {FRAME_HARD_CAP} byte limit"),
        )
    } else {
        PipeError::new(
            PipeErrorCode::TooLarge,
            format!("frame of {size} bytes is over {limit}"),
        )
    }
}

// ---------------------------------------------------------------------------
// Handshake messages

/// Frame 1, server to client.
pub fn server_hello(link: &str, server_nonce: &str) -> Frame {
    let mut f = Frame::new();
    f.insert("proto".into(), PROTO_NAME.into());
    f.insert("v".into(), WIRE_VERSION.into());
    f.insert("link".into(), link.into());
    f.insert("nonce".into(), server_nonce.into());
    f
}

/// Frame 2, client to server.
pub fn client_answer(key: &[u8], link: &str, server_nonce: &str, client_nonce: &str) -> Frame {
    let mut f = Frame::new();
    f.insert("v".into(), WIRE_VERSION.into());
    f.insert("nonce".into(), client_nonce.into());
    f.insert(
        "mac".into(),
        client_mac(key, link, server_nonce, client_nonce).into(),
    );
    f
}

/// Frame 3 when the client passed.
pub fn server_ok(key: &[u8], link: &str, server_nonce: &str, client_nonce: &str) -> Frame {
    let mut f = Frame::new();
    f.insert("ok".into(), true.into());
    f.insert(
        "mac".into(),
        server_mac(key, link, server_nonce, client_nonce).into(),
    );
    f
}

/// Frame 3 when the server refuses (then it closes).
pub fn server_refusal(code: PipeErrorCode, text: &str) -> Frame {
    let mut f = Frame::new();
    f.insert("ok".into(), false.into());
    f.insert("code".into(), code.as_str().into());
    f.insert("error".into(), text.into());
    f.insert("v".into(), WIRE_VERSION.into());
    f
}

/// A JSON value written the way Python's `str()` shows the decoded value,
/// for error texts that must match the Python twin.
fn py_str(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".into(),
        Some(Value::Bool(true)) => "True".into(),
        Some(Value::Bool(false)) => "False".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if n.is_f64() && x.fract() == 0.0 && x.abs() < 1e16 => format!("{x:.1}"),
            _ => n.to_string(),
        },
        Some(other) => other.to_string(),
    }
}

fn version_ok(value: Option<&Value>) -> bool {
    // Python: type(v) is int and v == 1 (so no bool, no 1.0).
    matches!(value, Some(Value::Number(n)) if n.as_u64() == Some(WIRE_VERSION))
}

fn version_error(value: Option<&Value>) -> PipeError {
    PipeError::new(
        PipeErrorCode::VersionMismatch,
        format!(
            "pipe protocol {WIRE_VERSION} expected, got {}",
            py_str(value)
        ),
    )
}

/// Server side: checks frame 2. On `Err`, send `server_refusal(err.code, &err.message)`.
pub fn check_client_answer(
    key: &[u8],
    link: &str,
    server_nonce: &str,
    msg: &Frame,
) -> Result<String, PipeError> {
    let v = msg.get("v");
    if !version_ok(v) {
        return Err(version_error(v));
    }
    let nonce = msg.get("nonce");
    let Some(Value::String(client_nonce)) = nonce.filter(|n| is_nonce(Some(n))) else {
        return Err(PipeError::new(
            PipeErrorCode::AuthFailed,
            "malformed handshake",
        ));
    };
    if !mac_matches(
        key,
        &client_text(link, server_nonce, client_nonce),
        msg.get("mac"),
    ) {
        return Err(PipeError::new(
            PipeErrorCode::AuthFailed,
            "the key check failed",
        ));
    }
    Ok(client_nonce.clone())
}

/// Client side: checks frame 1 and returns the server nonce.
pub fn check_server_hello(hello: &Frame) -> Result<String, PipeError> {
    if hello.get("proto").and_then(Value::as_str) != Some(PROTO_NAME) {
        return Err(PipeError::new(
            PipeErrorCode::BadFrame,
            "the pipe does not speak gremlin-pipe",
        ));
    }
    let v = hello.get("v");
    if !version_ok(v) {
        return Err(version_error(v));
    }
    // A different link name is not refused here: the MAC then fails on the
    // server, which answers auth_failed.
    match hello.get("nonce") {
        Some(Value::String(n)) if is_nonce(hello.get("nonce")) => Ok(n.clone()),
        _ => Err(PipeError::new(
            PipeErrorCode::BadFrame,
            "malformed handshake",
        )),
    }
}

/// Client side: checks frame 3.
pub fn check_server_answer(
    key: &[u8],
    link: &str,
    server_nonce: &str,
    client_nonce: &str,
    answer: &Frame,
) -> Result<(), PipeError> {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        if mac_matches(
            key,
            &server_text(link, server_nonce, client_nonce),
            answer.get("mac"),
        ) {
            return Ok(());
        }
        return Err(PipeError::new(
            PipeErrorCode::AuthFailed,
            "the server failed the key check",
        ));
    }
    let code = match answer.get("code").and_then(Value::as_str) {
        Some("version_mismatch") => PipeErrorCode::VersionMismatch,
        _ => PipeErrorCode::AuthFailed,
    };
    let text = match answer.get("error") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => "handshake refused".to_owned(),
        Some(Value::String(s)) if s.is_empty() => "handshake refused".to_owned(),
        other => py_str(other),
    };
    Err(PipeError::new(code, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const SERVER_NONCE: &str = "202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f";
    const CLIENT_NONCE: &str = "404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f";

    fn key() -> Vec<u8> {
        (0u8..32).collect()
    }

    fn golden() -> Value {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../test/golden_files/pipe_wire_handshake.json");
        let text = std::fs::read_to_string(&path).expect("golden file");
        serde_json::from_str(&text).expect("golden JSON")
    }

    fn obj(v: &Value) -> Frame {
        v.as_object().expect("object").clone()
    }

    #[test]
    fn golden_limits() {
        let g = golden();
        assert_eq!(g["wire_version"], WIRE_VERSION);
        assert_eq!(g["handshake_frame_max"], HANDSHAKE_FRAME_MAX as u64);
        assert_eq!(g["frame_hard_cap"], FRAME_HARD_CAP as u64);
        assert_eq!(g["key_hex"], hex::encode(key()));
        assert_eq!(g["server_nonce"], SERVER_NONCE);
        assert_eq!(g["client_nonce"], CLIENT_NONCE);
    }

    #[test]
    fn golden_macs() {
        let g = golden();
        let links = g["links"].as_object().expect("links");
        assert_eq!(links.len(), 2);
        for (link, entry) in links {
            assert_eq!(
                entry["client_mac_text"],
                client_text(link, SERVER_NONCE, CLIENT_NONCE)
            );
            assert_eq!(
                entry["server_mac_text"],
                server_text(link, SERVER_NONCE, CLIENT_NONCE)
            );
            assert_eq!(
                entry["client_mac"],
                client_mac(&key(), link, SERVER_NONCE, CLIENT_NONCE)
            );
            assert_eq!(
                entry["server_mac"],
                server_mac(&key(), link, SERVER_NONCE, CLIENT_NONCE)
            );
        }
    }

    #[test]
    fn golden_frame_bytes() {
        let g = golden();
        let mut checked = 0;
        for (_, entry) in g["links"].as_object().expect("links") {
            for (name, frame) in entry["frames"].as_object().expect("frames") {
                let want = frame["bytes_hex"].as_str().expect("hex");
                assert_eq!(
                    hex::encode(encode_frame(&obj(&frame["object"]))),
                    want,
                    "{name}"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 10);
        let u = &g["unicode_frame"];
        assert_eq!(
            hex::encode(encode_frame(&obj(&u["object"]))),
            u["bytes_hex"].as_str().expect("hex")
        );
    }

    #[test]
    fn golden_frames_built_by_the_handshake() {
        let g = golden();
        let k = key();
        for (link, entry) in g["links"].as_object().expect("links") {
            let f = &entry["frames"];
            let built = [
                ("1_server_hello", server_hello(link, SERVER_NONCE)),
                (
                    "2_client_answer",
                    client_answer(&k, link, SERVER_NONCE, CLIENT_NONCE),
                ),
                (
                    "3_server_ok",
                    server_ok(&k, link, SERVER_NONCE, CLIENT_NONCE),
                ),
                (
                    "3_server_refuse_auth",
                    server_refusal(PipeErrorCode::AuthFailed, "the key check failed"),
                ),
                (
                    "3_server_refuse_version",
                    server_refusal(
                        PipeErrorCode::VersionMismatch,
                        &version_error(Some(&Value::from(2))).message,
                    ),
                ),
            ];
            for (name, frame) in built {
                assert_eq!(
                    hex::encode(encode_frame(&frame)),
                    f[name]["bytes_hex"].as_str().expect("hex"),
                    "{link} {name}"
                );
            }
        }
    }

    #[test]
    fn handshake_checks_pass_both_ways() {
        let k = key();
        let hello = decode_body(&encode_body(&server_hello("control", SERVER_NONCE))).unwrap();
        let sn = check_server_hello(&hello).unwrap();
        let answer = client_answer(&k, "control", &sn, CLIENT_NONCE);
        let cn = check_client_answer(&k, "control", SERVER_NONCE, &answer).unwrap();
        assert_eq!(cn, CLIENT_NONCE);
        let ok = server_ok(&k, "control", SERVER_NONCE, &cn);
        check_server_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE, &ok).unwrap();
    }

    #[test]
    fn wrong_key_or_link_fails() {
        let k = key();
        let answer = client_answer(b"other key", "control", SERVER_NONCE, CLIENT_NONCE);
        let e = check_client_answer(&k, "control", SERVER_NONCE, &answer).unwrap_err();
        assert_eq!(e.code, PipeErrorCode::AuthFailed);
        assert_eq!(e.message, "the key check failed");
        let answer = client_answer(&k, "helper", SERVER_NONCE, CLIENT_NONCE);
        let e = check_client_answer(&k, "control", SERVER_NONCE, &answer).unwrap_err();
        assert_eq!(e.code, PipeErrorCode::AuthFailed);
        let ok = server_ok(b"other key", "control", SERVER_NONCE, CLIENT_NONCE);
        let e = check_server_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE, &ok).unwrap_err();
        assert_eq!(e.message, "the server failed the key check");
    }

    #[test]
    fn uppercase_mac_is_refused() {
        let k = key();
        let mut answer = client_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE);
        let upper = answer["mac"].as_str().unwrap().to_uppercase();
        answer.insert("mac".into(), upper.into());
        assert!(check_client_answer(&k, "control", SERVER_NONCE, &answer).is_err());
    }

    #[test]
    fn version_checks() {
        let k = key();
        for (v, shown) in [
            (Value::from(2), "2"),
            (Value::from(true), "True"),
            (Value::from(1.0), "1.0"),
            (Value::Null, "None"),
            (Value::from("1"), "1"),
        ] {
            let mut answer = client_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE);
            answer.insert("v".into(), v);
            let e = check_client_answer(&k, "control", SERVER_NONCE, &answer).unwrap_err();
            assert_eq!(e.code, PipeErrorCode::VersionMismatch);
            assert_eq!(e.message, format!("pipe protocol 1 expected, got {shown}"));
        }
        let mut hello = server_hello("control", SERVER_NONCE);
        hello.insert("v".into(), 2.into());
        assert_eq!(
            check_server_hello(&hello).unwrap_err().code,
            PipeErrorCode::VersionMismatch
        );
    }

    #[test]
    fn malformed_nonces() {
        let k = key();
        for bad in [
            Value::from("abc"),
            Value::from(SERVER_NONCE.to_uppercase()),
            Value::Null,
        ] {
            let mut answer = client_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE);
            answer.insert("nonce".into(), bad.clone());
            let e = check_client_answer(&k, "control", SERVER_NONCE, &answer).unwrap_err();
            assert_eq!(e.message, "malformed handshake");
            let mut hello = server_hello("control", SERVER_NONCE);
            hello.insert("nonce".into(), bad);
            assert_eq!(
                check_server_hello(&hello).unwrap_err().code,
                PipeErrorCode::BadFrame
            );
        }
        let mut hello = server_hello("control", SERVER_NONCE);
        hello.insert("proto".into(), "other".into());
        assert_eq!(
            check_server_hello(&hello).unwrap_err().message,
            "the pipe does not speak gremlin-pipe"
        );
    }

    #[test]
    fn refusal_read_by_client() {
        let k = key();
        let r = server_refusal(
            PipeErrorCode::VersionMismatch,
            "pipe protocol 1 expected, got 2",
        );
        let e = check_server_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE, &r).unwrap_err();
        assert_eq!(e.code, PipeErrorCode::VersionMismatch);
        assert_eq!(e.message, "pipe protocol 1 expected, got 2");
        let mut odd = Frame::new();
        odd.insert("ok".into(), false.into());
        odd.insert("code".into(), "timeout".into());
        let e = check_server_answer(&k, "control", SERVER_NONCE, CLIENT_NONCE, &odd).unwrap_err();
        assert_eq!(e.code, PipeErrorCode::AuthFailed);
        assert_eq!(e.message, "handshake refused");
    }

    #[test]
    fn decode_rejects_non_objects() {
        for body in [
            &b"[1]"[..],
            b"nope",
            b"\xff\xfe",
            b"",
            b"NaN",
            b"{\"x\":NaN}",
        ] {
            assert_eq!(decode_body(body).unwrap_err().code, PipeErrorCode::BadFrame);
        }
        assert_eq!(decode_body(b"{}").unwrap(), Frame::new());
    }

    #[test]
    fn nan_is_written_as_null() {
        // Python writes NaN (not JSON); serde_json can't hold it in a Value.
        let mut f = Frame::new();
        f.insert("x".into(), serde_json::json!(f64::NAN));
        assert_eq!(encode_body(&f), b"{\"x\":null}");
    }

    #[test]
    fn decoded_order_is_kept() {
        let f = decode_body(b"{\"z\":1,\"a\":2,\"m\":3}").unwrap();
        assert_eq!(encode_body(&f), b"{\"z\":1,\"a\":2,\"m\":3}");
    }

    #[test]
    fn escapes_match_python() {
        // json.dumps({"s": "a\"\\\n\x01\x7f\u2028é"}, separators=(",", ":"), ensure_ascii=False)
        let mut f = Frame::new();
        f.insert("s".into(), "a\"\\\n\u{1}\u{7f}\u{2028}é".into());
        assert_eq!(
            String::from_utf8(encode_body(&f)).unwrap(),
            "{\"s\":\"a\\\"\\\\\\n\\u0001\u{7f}\u{2028}é\"}"
        );
    }

    #[test]
    fn frame_header_and_paths() {
        assert_eq!(frame_len([0, 0, 1, 2]), 258);
        let mut f = Frame::new();
        f.insert("a".into(), 1.into());
        assert_eq!(&encode_frame(&f)[..4], &[0, 0, 0, 7]);
        assert_eq!(pipe_path("x"), r"\\.\pipe\x");
        assert_eq!(pipe_path(r"\\.\PIPE\x"), r"\\.\PIPE\x");
        assert_eq!(too_large(5, 4).message, "frame of 5 bytes is over 4");
        for c in PipeErrorCode::ALL {
            assert_eq!(PipeErrorCode::from_code(c.as_str()), Some(c));
        }
        let e = PipeError::new(PipeErrorCode::Closed, "the pipe is closed");
        assert_eq!(e.to_string(), "the pipe is closed (code: closed)");
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn frame_with_python_only_values_reads_like_python() {
        // A big int and a lone surrogate are fine for Python's json.loads.
        let ok = br#"{"n": 123456789012345678901234567890, "s": "\ud800"}"#;
        assert!(decode_body(ok).is_ok());
        // parse_constant refuses NaN / Infinity with Python's text.
        let err = decode_body(br#"{"a": 1, "b": NaN}"#).unwrap_err();
        assert!(err.to_string().contains("NaN is not valid JSON"), "{err}");
        let err = decode_body(br#"[-Infinity]"#);
        assert!(err.is_err());
    }
}
