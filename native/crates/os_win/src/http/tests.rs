// SPDX-License-Identifier: GPL-3.0-only

//! The updater's HTTP against the old program (saved answers, kept by hand):
//! address handling, the proxy choice, and `fetch` / `download` over a scripted server on
//! 127.0.0.1 with an OS-picked port (the same script the old program was run against). Nothing here
//! leaves this PC.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_core::updater::TransferEnd;
use serde_json::Value;

use super::proxy::{self, Choice, ProxyError, RegistryProxy};
use super::*;

fn doc(text: &str) -> Value {
    serde_json::from_str(text).expect("golden json")
}

fn s(v: &Value) -> &str {
    v.as_str().expect("string")
}

// --- url.json -------------------------------------------------------------------------------

#[test]
fn urljoin_equals_python() {
    let d = doc(include_str!("testdata/url.json"));
    for c in d["join"].as_array().unwrap() {
        assert_eq!(
            url::urljoin(s(&c["base"]), s(&c["url"])),
            s(&c["joined"]),
            "join {} + {}",
            c["base"],
            c["url"]
        );
    }
}

#[test]
fn urlparse_and_unparse_equal_python() {
    let d = doc(include_str!("testdata/url.json"));
    for c in d["parse"].as_array().unwrap() {
        let p = url::urlparse(s(&c["url"]), s(&c["default"]));
        let got = [
            &p.scheme,
            &p.netloc,
            &p.path,
            &p.params,
            &p.query,
            &p.fragment,
        ];
        let want: Vec<&str> = c["parts"].as_array().unwrap().iter().map(s).collect();
        assert_eq!(
            got.to_vec(),
            want,
            "parse {:?} default {:?}",
            c["url"],
            c["default"]
        );
        assert_eq!(
            url::urlunparse(&p),
            s(&c["unparsed"]),
            "unparse {:?}",
            c["url"]
        );
    }
}

#[test]
fn quote_and_splitport_equal_python() {
    let d = doc(include_str!("testdata/url.json"));
    for c in d["quote"].as_array().unwrap() {
        assert_eq!(
            url::quote_latin1(s(&c["text"])),
            s(&c["quoted"]),
            "quote {:?}",
            c["text"]
        );
    }
    for c in d["splitport"].as_array().unwrap() {
        let (host, port) = url::splitport(s(&c["host"]));
        let want = c["result"].as_array().unwrap();
        assert_eq!(host, s(&want[0]), "splitport {:?}", c["host"]);
        assert_eq!(port, want[1].as_str(), "splitport {:?}", c["host"]);
    }
}

#[test]
fn redirect_addresses_equal_python() {
    let d = doc(include_str!("testdata/url.json"));
    for c in d["redirect"].as_array().unwrap() {
        let got = next_url(s(&c["base"]), s(&c["location"]), 302, "Found");
        if let Some(url) = c.get("url") {
            assert_eq!(
                got.unwrap(),
                s(url),
                "redirect {:?} from {:?}",
                c["location"],
                c["base"]
            );
        } else if let Some(err) = c.get("error") {
            assert_eq!(
                got.unwrap_err().text(),
                s(err),
                "redirect {:?}",
                c["location"]
            );
        } else {
            panic!("a redirect that gives neither an address nor an error");
        }
    }
}

#[test]
fn redirect_loop_limits_equal_python() {
    let d = doc(include_str!("testdata/url.json"));
    for c in d["loops"].as_array().unwrap() {
        let mut visited = Vec::new();
        let mut hops = 0;
        let mut error = None;
        let mut current = "http://h/start".to_owned();
        for target in c["targets"].as_array().unwrap() {
            let next = next_url(&current, s(target), 302, "Found").unwrap();
            match visit(&mut visited, &next, 302, "Found") {
                Ok(()) => {
                    hops += 1;
                    current = next;
                }
                Err(e) => {
                    error = Some(e.text());
                    break;
                }
            }
        }
        assert_eq!(hops, c["hops"].as_u64().unwrap(), "{}: hops", c["name"]);
        assert_eq!(
            error.as_deref(),
            c["error"].as_str(),
            "{}: refusal",
            c["name"]
        );
    }
}

#[test]
fn a_request_is_parsed_as_urllib_does() {
    let r = Request::parse("HTTP://User%40x:80/a/b?q=1#frag").unwrap();
    assert_eq!(r.scheme, "http");
    assert_eq!((r.hostname.as_str(), r.port), ("User@x", 80));
    assert_eq!(r.selector, "/a/b?q=1");
    let r = Request::parse("https://[::1]:8443").unwrap();
    assert_eq!(
        (r.hostname.as_str(), r.port, r.selector.as_str()),
        ("::1", 8443, "/")
    );
    assert_eq!(Request::parse("http://h:/p").unwrap().port, 80);
    assert_eq!(Request::parse("http://h:99999/p").unwrap().port, 34463);
    assert_eq!(
        Request::parse("http://h:x/p").unwrap_err().text(),
        "nonnumeric port: 'x'"
    );
    assert_eq!(
        Request::parse("http:///p").unwrap_err().text(),
        "<urlopen error no host given>"
    );
}

#[test]
fn raw_headers_are_split_like_http_client() {
    let (code, reason, headers) = parse_raw_headers(
        "HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\nLocation: /x\r\nWWW-Authenticate: Basic realm=x\r\n\r\n",
    );
    assert_eq!((code, reason.as_str()), (404, "Not Found"));
    assert_eq!(headers[1], ("Location".to_owned(), "/x".to_owned()));
    let (code, reason, _) = parse_raw_headers("HTTP/1.1 404\r\n\r\n");
    assert_eq!((code, reason.as_str()), (404, ""));
    let (_, reason, _) = parse_raw_headers("HTTP/1.1 200 OK with spaces \r\n\r\n");
    assert_eq!(reason, "OK with spaces");
}

// --- proxy.json -----------------------------------------------------------------------------

#[test]
fn proxy_choice_equals_python() {
    let d = doc(include_str!("testdata/proxy.json"));
    let cases = d.as_array().unwrap();
    assert!(cases.len() > 300);
    for c in cases {
        let env: Vec<(String, String)> = c["env"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), s(v).to_owned()))
            .collect();
        let reg = match c["registry"].as_object() {
            None => RegistryProxy::default(),
            Some(r) => RegistryProxy {
                enable: r.get("ProxyEnable").map(|v| v.as_u64().unwrap() as u32),
                server: r.get("ProxyServer").map(|v| s(v).to_owned()),
                override_list: r.get("ProxyOverride").map(|v| s(v).to_owned()),
            },
        };
        let name = format!("{} / {} / {}", c["env_name"], c["reg_name"], c["url"]);
        // The proxies mapping.
        let mut got: Vec<(String, String)> = proxy::getproxies(&env, &reg);
        got.sort();
        let want: Vec<(String, String)> = c["proxies"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), s(v).to_owned()))
            .collect();
        assert_eq!(got, want, "proxies: {name}");
        // The choice.
        let req = Request::parse(s(&c["url"])).unwrap();
        let choice = proxy::choose(&req.scheme, &req.host, &env, &reg);
        if c.get("direct").is_some() {
            assert_eq!(choice, Ok(Choice::Direct), "{name}");
        } else if let Some(hostport) = c.get("proxy") {
            let auth = c["auth"].as_str();
            match choice {
                Ok(Choice::Proxy {
                    hostport: h,
                    user,
                    password,
                }) => {
                    assert_eq!(h, s(hostport), "{name}");
                    let header = match (user, password) {
                        (Some(u), Some(p)) => Some(format!(
                            "Basic {}",
                            base64_encode(format!("{u}:{p}").as_bytes())
                        )),
                        _ => None,
                    };
                    assert_eq!(header.as_deref(), auth, "{name}: credentials");
                }
                other => panic!("{name}: expected a proxy, got {other:?}"),
            }
        } else if let Some(kind) = c.get("reopened_as") {
            assert_eq!(
                choice,
                Err(ProxyError::Unsupported(s(kind).to_owned())),
                "{name}"
            );
        } else if let Some(reason) = c.get("url_error") {
            // The old program's stand-in parent has no handler for these types; the real one would try
            // FTP for ftp. Both are refused here.
            match choice {
                Err(ProxyError::Url(r)) => assert_eq!(r, s(reason), "{name}"),
                Err(ProxyError::Unsupported(kind)) => {
                    assert!(s(reason).ends_with(&kind), "{name}: {kind} vs {reason}")
                }
                other => panic!("{name}: expected an error, got {other:?}"),
            }
        } else if let Some(text) = c.get("value_error") {
            assert_eq!(choice, Err(ProxyError::Value(s(text).to_owned())), "{name}");
        } else {
            panic!("{name}: unknown expectation");
        }
    }
}

#[test]
fn fnmatch_follows_python_on_windows() {
    // fnmatch.fnmatch(name, pat) after ntpath.normcase: case folded, `/` is `\`.
    assert!(proxy::fnmatch_windows("API.GitHub.com", "api.*"));
    assert!(proxy::fnmatch_windows("a.b", "a.?"));
    assert!(proxy::fnmatch_windows("ax", "[ab]x"));
    assert!(!proxy::fnmatch_windows("cx", "[ab]x"));
    assert!(proxy::fnmatch_windows("cx", "[!ab]x"));
    assert!(
        proxy::fnmatch_windows("a[x", "a[x"),
        "no closing bracket: a plain ["
    );
    assert!(proxy::fnmatch_windows("a/b", "a\\b"));
    assert!(!proxy::fnmatch_windows("abc", "ab"));
    assert!(proxy::fnmatch_windows("", "*"));
}

// --- net.json: a scripted server on 127.0.0.1 -----------------------------------------------

/// The requests a server got: path and lower-cased headers.
type Seen = Vec<(String, HashMap<String, String>)>;

const TIMEOUT: Duration = Duration::from_millis(400);
/// The limit where nothing is meant to stall: a loaded PC must not turn a plain reply into a
/// timeout.
const PATIENT: Duration = Duration::from_secs(10);

/// The limit a request to `url` is made with: short only for the replies that stall and
/// for an address nobody listens on (`refused`, whose connect retries on Windows).
fn url_or_name(name: &str, url: &str) -> String {
    format!("{name} {url}")
}

fn limit_for(url: &str) -> Duration {
    if url.contains("/slow_") || url.contains("refused") || url.contains("port_too_big") {
        TIMEOUT
    } else {
        PATIENT
    }
}

/// The server replies whose old-program text WinHTTP cannot give: (path, our text). A chunked body
/// that stops after a whole chunk: the old program says how many bytes it had (WinHTTP hands over none
/// before failing); a status line that is not HTTP: the old program quotes the line, WinHTTP only says
/// the response is invalid.
const KNOWN_DIFFERENCES: [(&str, &str); 2] = [
    ("/truncated_chunked", "IncompleteRead(0 bytes read)"),
    ("/garbage", "Remote end closed connection without response"),
];

fn body_of(n: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 7 + 3) % 251) as u8).collect()
}

struct Server {
    port: u16,
    stop: Arc<Event>,
    requests: Arc<Mutex<Seen>>,
    accept: threads::ThreadHandle,
}

impl Server {
    fn start(script: Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(Event::new());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (stop2, req2) = (Arc::clone(&stop), Arc::clone(&requests));
        let script = Arc::new(script);
        let accept = threads::start(
            "test http server",
            move || {
                let mut n = 0_u64;
                while !stop2.is_set() {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            n += 1;
                            let (script, stop, req) =
                                (Arc::clone(&script), Arc::clone(&stop2), Arc::clone(&req2));
                            let _ = threads::start(
                                &format!("test http connection {n}"),
                                move || serve(conn, port, &script, &stop, &req),
                                None,
                            );
                        }
                        Err(_) => SystemClock.sleep(Duration::from_millis(2)),
                    }
                }
            },
            None,
        )
        .unwrap();
        Self {
            port,
            stop,
            requests,
            accept,
        }
    }

    fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    fn take_requests(&self) -> Seen {
        std::mem::take(&mut *lock(&self.requests))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.set();
        self.accept.wait(Duration::from_secs(5));
    }
}

fn serve(mut conn: TcpStream, port: u16, script: &Value, stop: &Event, requests: &Mutex<Seen>) {
    let _ = conn.set_nonblocking(false);
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut data = Vec::new();
    let mut buf = [0_u8; 4096];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        match conn.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => data.extend_from_slice(&buf[..n]),
        }
    }
    let head = String::from_utf8_lossy(&data).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let path = first.split(' ').nth(1).unwrap_or("/").to_owned();
    let headers: HashMap<String, String> = lines
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    lock(requests).push((path.clone(), headers));
    let Some(spec) = script.get(&path) else {
        let _ = conn
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    reply(&mut conn, port, spec, stop);
    let _ = conn.shutdown(Shutdown::Both);
}

fn reply(conn: &mut TcpStream, port: u16, spec: &Value, stop: &Event) {
    let mode = spec["mode"].as_str().unwrap_or("");
    match mode {
        "close_immediately" => return,
        "garbage" => {
            let _ = conn.write_all(b"\x00\x01 this is not http\r\n\r\n");
            return;
        }
        "stall_before_headers" => {
            stop.wait_timeout(Duration::from_millis(
                spec["stall_ms"].as_u64().unwrap_or(2000),
            ));
            return;
        }
        _ => {}
    }
    let base = format!("http://127.0.0.1:{port}");
    let host = format!("127.0.0.1:{port}");
    let version = spec["version"].as_str().unwrap_or("HTTP/1.1");
    let mut out = format!("{version} {}\r\n", s(&spec["status"]));
    for h in spec["headers"].as_array().into_iter().flatten() {
        let value = s(&h[1]).replace("{base}", &base).replace("{host}", &host);
        out.push_str(&format!("{}: {value}\r\n", s(&h[0])));
    }
    let chunks = spec["chunks"].as_array();
    if chunks.is_some() {
        out.push_str("Transfer-Encoding: chunked\r\n");
    } else if !spec["no_length"].as_bool().unwrap_or(false) {
        out.push_str(&format!(
            "Content-Length: {}\r\n",
            spec["body_len"].as_u64().unwrap_or(0)
        ));
    }
    out.push_str("Connection: close\r\n\r\n");
    let _ = conn.write_all(out.as_bytes());
    if let Some(chunks) = chunks {
        for (i, n) in chunks.iter().enumerate() {
            let n = n.as_u64().unwrap() as usize;
            let mut piece = format!("{n:x}\r\n").into_bytes();
            piece.extend(body_of(n));
            piece.extend(b"\r\n");
            let _ = conn.write_all(&piece);
            if mode == "close_after_first_chunk" && i == 0 {
                return;
            }
            if mode == "stall_after_part" {
                stop.wait_timeout(Duration::from_secs(2));
                return;
            }
        }
        let _ = conn.write_all(b"0\r\n\r\n");
        return;
    }
    let body = body_of(spec["body_len"].as_u64().unwrap_or(0) as usize);
    let send = spec["send"].as_u64().map_or(body.len(), |n| n as usize);
    let _ = conn.write_all(&body[..send]);
    if mode == "stall_after_part" {
        stop.wait_timeout(Duration::from_secs(2));
    }
}

fn client() -> HttpClient {
    // No proxy at all, whatever this PC has set: the golden was made without one.
    struct NoProxy;
    impl ProxySource for NoProxy {
        fn environment(&self) -> Vec<(String, String)> {
            Vec::new()
        }
        fn registry(&self) -> RegistryProxy {
            RegistryProxy::default()
        }
    }
    HttpClient::new(false, Arc::new(NoProxy))
}

fn temp_dir(name: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin_http_{}_{name}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The golden's SHA-256 when `data` has it, else "MISMATCH": the program's own check
/// (`gremlin_core::updater::file_matches`) does the hashing.
fn sha_or_mismatch(data: &[u8], want: &str) -> String {
    let dir = temp_dir("sha");
    let file = dir.join("data.bin");
    std::fs::write(&file, data).unwrap();
    let hit = gremlin_core::updater::file_matches(&file, data.len() as u64, want);
    if hit {
        want.to_owned()
    } else {
        "MISMATCH".to_owned()
    }
}

fn fetch_result(c: &HttpClient, url: &str, want: &Value, limit: Duration) -> Value {
    match c.fetch(url, limit) {
        Ok(data) => serde_json::json!({
            "ok_len": data.len(),
            "ok_sha": sha_or_mismatch(&data, want["ok_sha"].as_str().unwrap_or("-")),
        }),
        Err(e) => serde_json::json!({"error": e}),
    }
}

fn download_result(
    c: &HttpClient,
    url: &str,
    part: &std::path::Path,
    cancel_after: Option<usize>,
    tmp: &std::path::Path,
    want: &Value,
    limit: Duration,
) -> Value {
    let progress = Mutex::new(Vec::<u64>::new());
    let polls = AtomicU64::new(0);
    let end = c.download(url, part, limit, &|n| lock(&progress).push(n), &|| {
        cancel_after.is_some_and(|k| polls.fetch_add(1, Ordering::SeqCst) as usize >= k)
    });
    let (kind, text) = match end {
        TransferEnd::Finished => ("finished", String::new()),
        TransferEnd::Cancelled => ("cancelled", String::new()),
        TransferEnd::NetworkError(t) => ("network", t),
        TransferEnd::WriteError(t) => ("write", t),
    };
    let data = std::fs::read(part).ok();
    serde_json::json!({
        "kind": kind,
        "text": text.replace(&tmp.to_string_lossy().replace("\\", "\\\\"), "{tmp}"),
        "progress": *lock(&progress),
        "size": data.as_ref().map(Vec::len),
        "sha": data.as_deref().map(|d| sha_or_mismatch(d, want["sha"].as_str().unwrap_or("-"))),
    })
}

/// The server's address (it changes every run) written as `{base}`.
fn scrub(v: Value, base: &str) -> Value {
    serde_json::from_str(&v.to_string().replace(base, "{base}")).unwrap()
}

/// Everything that can differ is listed with its path, so one run shows all differences.
fn compare(what: &str, got: &Value, want: &Value, diffs: &mut Vec<String>) {
    // The old program's `str(OSError)` for the part file escapes the path; compare the parts that
    // do not contain the machine's temp folder.
    if got != want {
        diffs.push(format!("{what}:\n   rust   {got}\n   python {want}"));
    }
}

#[test]
fn fetch_and_download_equal_python_over_the_scripted_server() {
    let d = doc(include_str!("testdata/net.json"));
    let server = Server::start(d["script"].clone());
    let tmp = temp_dir("net");
    let c = client();
    let mut diffs = Vec::new();
    for case in d["cases"].as_array().unwrap() {
        let path = s(&case["path"]);
        if let Some(ours) = KNOWN_DIFFERENCES.iter().find(|k| k.0 == path) {
            // The words the old program has for these cannot be had from WinHTTP (see the notes on
            // page 14, J1-I): only the outcome (fetch and download fail) must be the same.
            let url = format!("{}{path}", server.base());
            assert_eq!(c.fetch(&url, TIMEOUT).unwrap_err(), ours.1, "fetch {path}");
            let end = c.download(&url, &tmp.join("known.part"), TIMEOUT, &|_| {}, &|| false);
            assert_eq!(
                end,
                TransferEnd::NetworkError(ours.1.to_owned()),
                "download {path}"
            );
            continue;
        }
        let url = format!("{}{path}", server.base());
        let part = tmp.join(format!("{}.part", path.trim_matches('/').replace('/', "_")));
        compare(
            &format!("fetch {path}"),
            &fetch_result(&c, &url, &case["fetch"], limit_for(&url)),
            &case["fetch"],
            &mut diffs,
        );
        compare(
            &format!("download {path}"),
            &download_result(
                &c,
                &url,
                &part,
                None,
                &tmp,
                &case["download"],
                limit_for(&url),
            ),
            &case["download"],
            &mut diffs,
        );
    }
    assert!(
        diffs.is_empty(),
        "{} differences:\n{}",
        diffs.len(),
        diffs.join("\n")
    );
}

#[test]
fn request_headers_equal_python() {
    let d = doc(include_str!("testdata/net.json"));
    let server = Server::start(d["script"].clone());
    let tmp = temp_dir("headers");
    let c = client();
    let norm = |h: &HashMap<String, String>| -> std::collections::BTreeMap<String, String> {
        h.iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    v.replace(&format!("127.0.0.1:{}", server.port), "{host}"),
                )
            })
            .collect()
    };
    let want = |v: &Value| -> std::collections::BTreeMap<String, String> {
        v.as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                let text = s(v);
                let host_end = text.rfind(':').filter(|_| k == "host");
                (
                    k.clone(),
                    if host_end.is_some() {
                        "{host}".to_owned()
                    } else {
                        text.to_owned()
                    },
                )
            })
            .collect()
    };
    server.take_requests();
    c.fetch(&format!("{}/ok", server.base()), PATIENT).unwrap();
    let got = server.take_requests();
    assert_eq!(norm(&got[0].1), want(&d["fetch_headers"]), "fetch headers");
    let _ = download_result(
        &c,
        &format!("{}/ok", server.base()),
        &tmp.join("h.part"),
        None,
        &tmp,
        &Value::Null,
        PATIENT,
    );
    let got = server.take_requests();
    assert_eq!(
        norm(&got[0].1),
        want(&d["download_headers"]),
        "download headers"
    );
}

#[test]
fn redirect_chains_ask_the_same_addresses_as_python() {
    let d = doc(include_str!("testdata/net.json"));
    let server = Server::start(d["script"].clone());
    let c = client();
    for (path, want) in d["chain_requests"].as_object().unwrap() {
        server.take_requests();
        let _ = c.fetch(&format!("{}{path}", server.base()), PATIENT);
        let got: Vec<String> = server.take_requests().into_iter().map(|(p, _)| p).collect();
        let want: Vec<String> = want
            .as_array()
            .unwrap()
            .iter()
            .map(|v| s(v).to_owned())
            .collect();
        assert_eq!(got, want, "requests for {path}");
    }
}

/// The saved answer with each `{plain:n}` replaced by Windows' plain reason for socket error `n`.
fn with_plain_reasons(case: &Value) -> Value {
    let mut text = case.to_string();
    while let Some(start) = text.find("{plain:") {
        let end = start + text[start..].find('}').unwrap();
        let code: i32 = text[start + 7..end].parse().unwrap();
        let words = gremlin_core::os_errors::plain_reason(&std::io::Error::from_raw_os_error(code));
        text.replace_range(start..=end, &words);
    }
    serde_json::from_str(&text).unwrap()
}

#[test]
fn odd_addresses_and_write_errors_equal_python() {
    let d = doc(include_str!("testdata/net.json"));
    let server = Server::start(d["script"].clone());
    let tmp = temp_dir("others");
    let c = client();
    // A port nobody listens on.
    let dead = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let mut diffs = Vec::new();
    for (name, case) in d["others"].as_object().unwrap() {
        let url = s(&case["url"])
            .replace("{base}", &server.base())
            .replace("{dead}", &dead.to_string())
            .replace("{port}", &server.port.to_string());
        let part = tmp.join(format!("o_{name}.part"));
        // A socket error is shown in Windows' own words, not Python's `[Errno n]` form
        // (question 22 a); the saved answer holds `{plain:n}` where Python had that form.
        let case = &with_plain_reasons(case);
        let fetched = scrub(
            fetch_result(
                &c,
                &url,
                &case["fetch"],
                limit_for(&url_or_name(name, &url)),
            ),
            &server.base(),
        );
        compare(
            &format!("fetch {name} ({url})"),
            &fetched,
            &case["fetch"],
            &mut diffs,
        );
        let got = scrub(
            download_result(
                &c,
                &url,
                &part,
                None,
                &tmp,
                &case["download"],
                limit_for(&url_or_name(name, &url)),
            ),
            &server.base(),
        );
        compare(
            &format!("download {name}"),
            &got,
            &case["download"],
            &mut diffs,
        );
    }
    // The part file in a folder that is not there.
    let nodir = tmp.join("no_such_dir").join("a.part");
    let got = download_result(
        &c,
        &format!("{}/ok", server.base()),
        &nodir,
        None,
        &tmp,
        &Value::Null,
        PATIENT,
    );
    let want = &d["edge"]["write_missing_dir"];
    assert_eq!(got["kind"], want["kind"]);
    // The text is the plain reason (question 22 a); Python's full text goes to the log.
    assert_eq!(s(&got["text"]), s(&want["text"]));
    for key in ["cancel_at_once", "cancel_after_two"] {
        let (limit, name) = if key == "cancel_at_once" {
            (0, "c0")
        } else {
            (2, "c2")
        };
        let got = download_result(
            &c,
            &format!("{}/big", server.base()),
            &tmp.join(format!("{name}.part")),
            Some(limit),
            &tmp,
            &d["edge"][key],
            PATIENT,
        );
        compare(key, &got, &d["edge"][key], &mut diffs);
    }
    assert!(
        diffs.is_empty(),
        "{} differences:\n{}",
        diffs.len(),
        diffs.join("\n")
    );
}

#[test]
fn offline_goes_nowhere() {
    let c = HttpClient::new(true, Arc::new(SystemProxySource));
    assert_eq!(
        c.fetch("http://127.0.0.1:9/x", TIMEOUT).unwrap_err(),
        "offline"
    );
    let tmp = temp_dir("offline");
    let part = tmp.join("x.part");
    let end = c.download("http://127.0.0.1:9/x", &part, TIMEOUT, &|_| {}, &|| false);
    assert_eq!(end, TransferEnd::NetworkError("offline".to_owned()));
    assert!(!part.exists(), "offline returns before the file is opened");
}

#[test]
fn the_download_stops_within_the_stall_time_and_never_hangs() {
    // A server that sends 10 bytes and goes quiet: the stall ends it near TIMEOUT, not after
    // the server's own 2 s.
    let script = serde_json::json!({"/slow": {"status": "200 OK", "body_len": 100, "send": 10, "mode": "stall_after_part"}});
    let server = Server::start(script);
    let tmp = temp_dir("stall");
    let c = client();
    let clock = SystemClock;
    let begin = clock.monotonic();
    let end = c.download(
        &format!("{}/slow", server.base()),
        &tmp.join("s.part"),
        TIMEOUT,
        &|_| {},
        &|| false,
    );
    let took = clock.monotonic() - begin;
    assert_eq!(end, TransferEnd::NetworkError("timed out".to_owned()));
    assert!(took < Duration::from_millis(1800), "ended after {took:?}");
}

#[test]
fn a_cancel_during_the_transfer_is_seen_at_the_next_chunk() {
    let script = serde_json::json!({"/big": {"status": "200 OK", "body_len": 400_000}});
    let server = Server::start(script);
    let tmp = temp_dir("cancel");
    let c = client();
    let seen = AtomicU64::new(0);
    let end = c.download(
        &format!("{}/big", server.base()),
        &tmp.join("b.part"),
        PATIENT,
        &|n| seen.store(n, Ordering::SeqCst),
        &|| seen.load(Ordering::SeqCst) >= 65_536,
    );
    assert_eq!(end, TransferEnd::Cancelled);
    assert_eq!(seen.load(Ordering::SeqCst), 65_536);
}

/// Measured 2026-12-12 against the old program's `fetch` (3.13, `_ssl.c:1032`) and a TLS server on
/// 127.0.0.1 with test certificates (leaf from an unknown CA; a self-signed leaf; the leaf
/// with its self-signed CA; a self-signed leaf for another name). The old program names the OpenSSL
/// error of the chain; WinHTTP gives flags, and the certificates the server sent give the rest.
#[test]
fn certificate_failures_use_pythons_words() {
    let verify = "[SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed: ";
    let ca = wh::WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CA;
    let cn = wh::WINHTTP_CALLBACK_STATUS_FLAG_CERT_CN_INVALID;
    let date = wh::WINHTTP_CALLBACK_STATUS_FLAG_CERT_DATE_INVALID;
    let words = |flags, chain| ssl_reason(flags, "127.0.0.1", chain);
    // Port 18442: leaf alone, issuer not sent.
    assert_eq!(
        words(ca, Some(Chain::UnknownIssuer)),
        format!("{verify}unable to get local issuer certificate (_ssl.c:1032)")
    );
    // 18441 and 18444 (the second also has the wrong name: the chain is reported first).
    for flags in [ca, ca | cn] {
        assert_eq!(
            words(flags, Some(Chain::SelfSigned)),
            format!("{verify}self-signed certificate (_ssl.c:1032)")
        );
    }
    // 18443: leaf and its self-signed CA.
    assert_eq!(
        words(ca, Some(Chain::SelfSignedInChain)),
        format!("{verify}self-signed certificate in certificate chain (_ssl.c:1032)")
    );
    assert_eq!(
        ssl_reason(cn, "127.0.0.1", None),
        format!(
            "{verify}Hostname mismatch, certificate isn't valid for '127.0.0.1'. (_ssl.c:1032)"
        )
    );
    assert_eq!(
        ssl_reason(date, "h", None),
        format!("{verify}certificate has expired (_ssl.c:1032)")
    );
}

fn name(n: u8) -> Vec<u8> {
    vec![n]
}

#[test]
fn the_chain_is_followed_through_the_certificates_the_server_sent() {
    // (subject, issuer), the server's certificate first.
    assert_eq!(classify_chain(&[]), Chain::UnknownIssuer);
    assert_eq!(classify_chain(&[(name(1), name(1))]), Chain::SelfSigned);
    assert_eq!(classify_chain(&[(name(1), name(2))]), Chain::UnknownIssuer);
    assert_eq!(
        classify_chain(&[(name(1), name(2)), (name(2), name(2))]),
        Chain::SelfSignedInChain
    );
    assert_eq!(
        classify_chain(&[(name(1), name(2)), (name(2), name(3)), (name(3), name(3))]),
        Chain::SelfSignedInChain
    );
    // Sent in another order, with one that is not needed.
    assert_eq!(
        classify_chain(&[
            (name(1), name(2)),
            (name(9), name(9)),
            (name(3), name(3)),
            (name(2), name(3))
        ]),
        Chain::SelfSignedInChain
    );
    // The chain stops before a root.
    assert_eq!(
        classify_chain(&[(name(1), name(2)), (name(2), name(3))]),
        Chain::UnknownIssuer
    );
    // Issuers that go round end the walk.
    assert_eq!(
        classify_chain(&[(name(1), name(2)), (name(2), name(3)), (name(3), name(2))]),
        Chain::UnknownIssuer
    );
}
