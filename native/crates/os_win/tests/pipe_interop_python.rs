// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-pipe 1 between Rust and the Python twin (gremlin/pipe_wire.py), both
//! ways, through a child Python process from the Poetry venv. Skipped with a
//! line on stderr when that Python isn't found (set GREMLIN_REQUIRE_INTEROP=1 to
//! fail instead; GREMLIN_TEST_PYTHON names the interpreter directly).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use gremlin_core::wire::{encode_body, Frame, FRAME_HARD_CAP, IO_TIMEOUT};
use gremlin_os_win::pipe::{connect, new_nonce, Listener};
use serde_json::json;

const KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const WAIT: Duration = Duration::from_secs(15);

/// Python side when it listens: one client, echo one frame, wait for close.
const PY_LISTEN: &str = r#"
import faulthandler, os, sys, threading
faulthandler.dump_traceback_later(30, exit=True)
from gremlin import pipe_wire as w
name, key = sys.argv[1], bytes.fromhex(sys.argv[2])
l = w.Listener(name, key, "control")
print("READY", os.getpid(), flush=True)
c = l.accept(threading.Event(), timeout=20.0)
if c is None:
    print("NOCLIENT", flush=True)
    sys.exit(2)
f = c.recv(5.0)
c.send({"echo": f, "peer_pid": c.peer_pid})
try:
    c.recv(5.0)
except w.PipeError as e:
    print("END " + e.code, flush=True)
c.close()
l.close()
"#;

/// Python side when it connects: send one frame, print the answer.
const PY_CONNECT: &str = r#"
import faulthandler, json, os, sys
faulthandler.dump_traceback_later(30, exit=True)
from gremlin import pipe_wire as w
name, key, ppid = sys.argv[1], bytes.fromhex(sys.argv[2]), int(sys.argv[3])
print("PID", os.getpid(), flush=True)
c = w.connect(name, key, "control", timeout=10.0, expect_pid=ppid)
c.send({"from": "python", "t": "é€", "n": [1, 2.5, None, False]})
r = c.recv(10.0)
print("RESULT " + json.dumps(r, separators=(",", ":"), ensure_ascii=False), flush=True)
c.close()
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn venv_python() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("GREMLIN_TEST_PYTHON") {
        return Some(PathBuf::from(p));
    }
    let out = Command::new("poetry")
        .args(["env", "info", "-p"])
        .current_dir(repo_root())
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let dir = String::from_utf8(out.stdout).ok()?;
    let exe = Path::new(dir.trim()).join("Scripts").join("python.exe");
    exe.is_file().then_some(exe)
}

#[allow(
    clippy::print_stderr,
    reason = "a skipped test says why on the test output"
)]
fn python_or_skip(test: &str) -> Option<PathBuf> {
    let found = venv_python();
    if found.is_none() {
        assert!(
            std::env::var_os("GREMLIN_REQUIRE_INTEROP").is_none(),
            "{test}: the Poetry venv python was not found"
        );
        eprintln!("SKIPPED {test}: the Poetry venv python was not found (poetry env info -p)");
    }
    found
}

/// A child Python killed on drop, with a temporary USERPROFILE.
struct PyChild {
    child: Child,
    home: PathBuf,
}

impl PyChild {
    fn start(python: &Path, script: &str, args: &[&str]) -> Self {
        let home =
            std::env::temp_dir().join(format!("gremlin-wire-home-{}", &new_nonce().unwrap()[..12]));
        std::fs::create_dir_all(&home).unwrap();
        let child = Command::new(python)
            .arg("-c")
            .arg(script)
            .args(args)
            .current_dir(repo_root())
            .env("USERPROFILE", &home)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self { child, home }
    }

    /// One stdout line, byte by byte (nothing read past it); bounded by the
    /// child's own 30 s limit.
    fn line(&mut self) -> String {
        let mut bytes = Vec::new();
        if let Some(out) = self.child.stdout.as_mut() {
            let mut byte = [0u8; 1];
            while out.read(&mut byte).unwrap_or(0) == 1 && byte[0] != b'\n' {
                bytes.push(byte[0]);
            }
        }
        String::from_utf8_lossy(&bytes).trim().to_owned()
    }

    /// The rest of stdout and stderr; the child ends within its own 30 s limit.
    fn finish(&mut self) -> (String, String) {
        let mut out = String::new();
        let mut err = String::new();
        if let Some(mut s) = self.child.stdout.take() {
            s.read_to_string(&mut out).unwrap();
        }
        if let Some(mut s) = self.child.stderr.take() {
            s.read_to_string(&mut err).unwrap();
        }
        let _ = self.child.wait();
        (out, err)
    }
}

impl Drop for PyChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn frame(v: serde_json::Value) -> Frame {
    v.as_object().unwrap().clone()
}

#[test]
fn rust_client_python_listener() {
    let Some(python) = python_or_skip("rust_client_python_listener") else {
        return;
    };
    let name = format!("gremlin-wire-interop-{}", &new_nonce().unwrap()[..16]);
    let mut py = PyChild::start(&python, PY_LISTEN, &[&name, KEY_HEX]);
    let first = py.line();
    let Some(pid) = first.strip_prefix("READY ") else {
        let (out, err) = py.finish();
        panic!("python listener did not start: {first}\n{out}\n{err}");
    };
    let pid: u32 = pid.trim().parse().unwrap();
    let key = hex_key();
    let conn = connect(&name, &key, "control", WAIT, Some(pid)).unwrap();
    let msg = frame(json!({"from": "rust", "t": "é€", "n": [1, 2.5, null, false]}));
    conn.send(&msg, IO_TIMEOUT).unwrap();
    let answer = conn.recv(Some(WAIT), FRAME_HARD_CAP).unwrap();
    assert_eq!(answer["echo"], serde_json::Value::Object(msg));
    assert_eq!(answer["peer_pid"], std::process::id());
    drop(conn);
    let (out, err) = py.finish();
    assert!(out.contains("END closed"), "python said: {out}\n{err}");
}

#[test]
fn python_client_rust_listener() {
    let Some(python) = python_or_skip("python_client_rust_listener") else {
        return;
    };
    let name = format!("gremlin-wire-interop-{}", &new_nonce().unwrap()[..16]);
    let key = hex_key();
    let listener = Listener::new(&name, &key, "control", false).unwrap();
    let me = std::process::id().to_string();
    let mut py = PyChild::start(&python, PY_CONNECT, &[&name, KEY_HEX, &me]);
    let first = py.line();
    let pid: u32 = first
        .strip_prefix("PID ")
        .unwrap_or_default()
        .trim()
        .parse()
        .unwrap();
    let stop = AtomicBool::new(false);
    let conn = listener
        .accept(&stop, Some(WAIT), Some(pid))
        .unwrap()
        .expect("python connected");
    let got = conn.recv(Some(WAIT), FRAME_HARD_CAP).unwrap();
    // Same keys in the same order, byte for byte as Python wrote them.
    assert_eq!(
        String::from_utf8(encode_body(&got)).unwrap(),
        r#"{"from":"python","t":"é€","n":[1,2.5,null,false]}"#
    );
    conn.send(&frame(json!({ "echo": got, "ok": true })), IO_TIMEOUT)
        .unwrap();
    let (out, err) = py.finish();
    assert!(
        out.contains(
            r#"RESULT {"echo":{"from":"python","t":"é€","n":[1,2.5,null,false]},"ok":true}"#
        ),
        "python said: {out}\n{err}"
    );
}

fn hex_key() -> Vec<u8> {
    (0..KEY_HEX.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&KEY_HEX[i..i + 2], 16).unwrap())
        .collect()
}
