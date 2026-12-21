// SPDX-License-Identifier: GPL-3.0-only

//! The updater's HTTP client over WinHTTP (closes RUST-UPDATER-NET): port of the network half
//! of `gremlin/ui/update_model.py` (`UpdateBackend.fetch` and `download`) with the behaviour
//! of the `urllib.request.urlopen` it calls.
//!
//! WinHTTP is the approved transport (D-RUST-J-CRATES): Schannel and the Windows certificate
//! store, like Python's `ssl` on Windows. What `urllib` decides itself is done here, not left
//! to WinHTTP, so a request behaves the same: the proxy ([`proxy`]: `HTTP(S)_PROXY` variables,
//! else the Internet Settings of the user, with `no_proxy` / the override list), the redirects
//! (followed here by hand: 301, 302, 303, 307 and 308, at most 10 and 4 to the same address,
//! http to https and back allowed, the error texts), the headers, and the words of a failure
//! (`str(exc)` of the Python exception: `HTTP Error 404: Not Found`, `<urlopen error ...>`,
//! `timed out`, ...). Only the words of a TLS or connection failure can differ where WinHTTP
//! gives less detail than Python's sockets; see [`WireFailure`] and the J1-I notes on page 14.
//!
//! Nothing here starts a thread or waits unbounded: every wait is a WinHTTP timeout of the
//! given length.

pub mod proxy;
#[cfg(test)]
mod tests;
pub mod url;
pub mod websocket;

use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::os_errors::{os_error_text, plain_reason, winerror_text, OsStyle};
use gremlin_core::py_repr::str_repr;
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::updater::{ReleaseFetcher, TransferEnd};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp as wh;

use self::proxy::{Choice, ProxyError, RegistryProxy};

/// `_CHUNK`: how much one read asks for.
pub const CHUNK: usize = 64 * 1024;
/// `HTTPRedirectHandler.max_redirections` and `max_repeats`.
const MAX_REDIRECTIONS: usize = 10;
const MAX_REPEATS: u32 = 4;
/// `HTTPRedirectHandler.inf_msg`.
const INF_MSG: &str = "The HTTP server returned a redirect error that would lead to an infinite \
                       loop.\nThe last 30x error message was:\n";

/// A failed request, as the Python exception it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// `URLError(reason)`: `str` is `<urlopen error {reason}>`; `_why` gives the reason.
    Url(String),
    /// `HTTPError`: `HTTP Error {code}: {msg}`.
    Http { code: u16, msg: String },
    /// Any other `OSError`, `ValueError` or `HTTPException`: `str(exc)`.
    Text(String),
}

impl NetError {
    /// `str(exc)`: what `fetch` raises with.
    pub fn text(&self) -> String {
        match self {
            Self::Url(reason) => format!("<urlopen error {reason}>"),
            Self::Http { code, msg } => format!("HTTP Error {code}: {msg}"),
            Self::Text(t) => t.clone(),
        }
    }

    /// `_why(exc)`: the transport's words for `download` (a URLError gives its reason).
    pub fn why(&self) -> String {
        match self {
            Self::Url(reason) => reason.clone(),
            other => other.text(),
        }
    }
}

/// How a WinHTTP call failed, before it is put in Python's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireFailure {
    /// The WinHTTP (or Win32) error code.
    pub code: u32,
    /// WinHTTP's secure-failure flags (certificate problems), when it gave any.
    pub secure_flags: u32,
    /// What the server's certificates say about the chain, when they could be read.
    pub chain: Option<Chain>,
}

/// How OpenSSL would find the server's chain when no issuer is trusted: which of its three
/// words for it (`self-signed certificate`, `self-signed certificate in certificate chain`,
/// `unable to get local issuer certificate`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chain {
    /// The server's own certificate signs itself.
    SelfSigned,
    /// The certificates the server sent lead to one that signs itself.
    SelfSignedInChain,
    /// The chain stops at an issuer that was not sent.
    UnknownIssuer,
}

/// (subject, issuer) names of each certificate as DER bytes, the server's own certificate
/// first, then the others it sent.
pub type CertNames = Vec<(Vec<u8>, Vec<u8>)>;

/// Follows the issuers from the server's certificate through the ones it sent (what OpenSSL
/// builds before it looks for a trusted root).
pub fn classify_chain(certs: &[(Vec<u8>, Vec<u8>)]) -> Chain {
    let Some((subject, issuer)) = certs.first() else {
        return Chain::UnknownIssuer;
    };
    if subject == issuer {
        return Chain::SelfSigned;
    }
    let mut wanted = issuer;
    // One step per certificate at most: a loop of issuers ends.
    for _ in 0..certs.len() {
        let Some((sub, iss)) = certs[1..].iter().find(|(sub, _)| sub == wanted) else {
            return Chain::UnknownIssuer;
        };
        if sub == iss {
            return Chain::SelfSignedInChain;
        }
        wanted = iss;
    }
    Chain::UnknownIssuer
}

/// The names of the certificates the server sent (`WINHTTP_OPTION_SERVER_CERT_CONTEXT`).
fn server_cert_names(request: *mut c_void) -> Option<CertNames> {
    use windows::Win32::Security::Cryptography::{
        CertEnumCertificatesInStore, CertFreeCertificateContext, CERT_CONTEXT,
    };
    if request.is_null() {
        return None;
    }
    let mut context: *const CERT_CONTEXT = std::ptr::null();
    let mut len = std::mem::size_of::<*const CERT_CONTEXT>() as u32;
    // SAFETY: the buffer is one pointer, as the option documents; `len` says so.
    let got = unsafe {
        wh::WinHttpQueryOption(
            request,
            wh::WINHTTP_OPTION_SERVER_CERT_CONTEXT,
            Some((&raw mut context).cast()),
            &raw mut len,
        )
    };
    if got.is_err() || context.is_null() {
        return None;
    }
    let names = |cert: *const CERT_CONTEXT| -> Option<(Vec<u8>, Vec<u8>)> {
        // SAFETY: `cert` is a live certificate context; its CERT_INFO and the name blobs
        // it points to stay valid until the context is freed.
        unsafe {
            let info = (*cert).pCertInfo.as_ref()?;
            let blob = |b: &windows::Win32::Security::Cryptography::CRYPT_INTEGER_BLOB| {
                if b.pbData.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec()
                }
            };
            Some((blob(&info.Subject), blob(&info.Issuer)))
        }
    };
    let mut out: CertNames = Vec::new();
    out.extend(names(context));
    // SAFETY: the store belongs to the context; each enumerated context is passed back to
    // the next call (which frees it) until the call gives null.
    unsafe {
        let store = (*context).hCertStore;
        let mut previous: *const CERT_CONTEXT = std::ptr::null();
        loop {
            let next = CertEnumCertificatesInStore(
                store,
                if previous.is_null() {
                    None
                } else {
                    Some(previous)
                },
            );
            if next.is_null() {
                break;
            }
            out.extend(names(next));
            previous = next;
        }
        let _ = CertFreeCertificateContext(Some(context));
    }
    Some(out)
}

/// The chain's words for a secure failure on this request.
fn chain_of(code: u32, request: *mut c_void) -> Option<Chain> {
    let secure = code == wh::ERROR_WINHTTP_SECURE_FAILURE
        || code == wh::ERROR_WINHTTP_SECURE_CHANNEL_ERROR
        || code == wh::ERROR_WINHTTP_SECURE_FAILURE_PROXY;
    if !secure {
        return None;
    }
    server_cert_names(request).map(|names| classify_chain(&names))
}

/// The environment and Internet Settings the proxy choice reads.
pub trait ProxySource: Send + Sync {
    fn environment(&self) -> Vec<(String, String)>;
    fn registry(&self) -> RegistryProxy;
}

/// The real environment and `HKCU\...\Internet Settings`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProxySource;

impl ProxySource for SystemProxySource {
    fn environment(&self) -> Vec<(String, String)> {
        std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect()
    }
    fn registry(&self) -> RegistryProxy {
        read_internet_settings()
    }
}

/// The update client: `UpdateBackend.fetch` / `download`. `offline` is GREMLIN_OFFLINE.
#[derive(Clone)]
pub struct HttpClient {
    offline: bool,
    proxies: Arc<dyn ProxySource>,
}

impl HttpClient {
    pub fn new(offline: bool, proxies: Arc<dyn ProxySource>) -> Self {
        Self { offline, proxies }
    }

    /// The program's client: the real proxy settings.
    pub fn system(offline: bool) -> Self {
        Self::new(offline, Arc::new(SystemProxySource))
    }

    /// `UpdateBackend.fetch`: the reply's bytes; the error text is the transport's.
    pub fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
        if self.offline {
            return Err("offline".to_owned());
        }
        let mut reply = self.open(url, true, timeout).map_err(|e| e.text())?;
        let mut body = Vec::new();
        let mut chunk = vec![0_u8; CHUNK];
        loop {
            match reply.read(&mut chunk, ReadKind::All) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&chunk[..n]),
                Err(e) => return Err(e.text()),
            }
        }
        // `reply.read()`: a body shorter than its Content-Length is an IncompleteRead.
        reply.check_complete_for_read_all().map_err(|e| e.text())?;
        Ok(body)
    }

    /// `UpdateBackend.download`: into the file `part`, `progress(bytes so far)` after each
    /// chunk, ending when `cancelled()` turns true or after `stall` without data.
    pub fn download(
        &self,
        url: &str,
        part: &Path,
        stall: Duration,
        progress: &dyn Fn(u64),
        cancelled: &dyn Fn() -> bool,
    ) -> TransferEnd {
        if self.offline {
            return TransferEnd::NetworkError("offline".to_owned());
        }
        let mut handle = match File::create(part) {
            Ok(h) => h,
            Err(e) => {
                log::info!(
                    target: "system",
                    "The download file couldn't be made: {}",
                    os_error_text(&e, &part.to_string_lossy(), OsStyle::Errno)
                );
                return TransferEnd::WriteError(plain_reason(&e).into_owned());
            }
        };
        let mut reply = match self.open(url, false, stall) {
            Ok(r) => r,
            Err(e) => return TransferEnd::NetworkError(e.why()),
        };
        let mut received: u64 = 0;
        let mut chunk = vec![0_u8; CHUNK];
        while !cancelled() {
            let n = match reply.read(&mut chunk, ReadKind::Chunk) {
                Ok(0) => return TransferEnd::Finished,
                Ok(n) => n,
                Err(e) => return TransferEnd::NetworkError(e.why()),
            };
            if let Err(e) = handle.write_all(&chunk[..n]) {
                log::info!(target: "system", "The download couldn't be written: {e}");
                return TransferEnd::WriteError(plain_reason(&e).into_owned());
            }
            received += n as u64;
            progress(received);
        }
        TransferEnd::Cancelled
    }

    /// A WebSocket (`wss://` or `ws://`) with these extra headers, under the same rules as
    /// a request: offline, the real-mode guard and the proxy choice; each wait of the
    /// handshake is limited to `timeout`. No redirects.
    pub fn websocket(
        &self,
        url: &str,
        headers: &[(String, String)],
        timeout: Duration,
    ) -> Result<websocket::WebSocket, NetError> {
        if self.offline {
            return Err(NetError::Text("offline".to_owned()));
        }
        let Some(address) = websocket::http_address(url) else {
            return Err(NetError::Text(format!("Not a WebSocket address: {url}")));
        };
        let request = Request::parse(&address)?;
        let loopback = matches!(request.hostname.as_str(), "127.0.0.1" | "localhost" | "::1");
        if !loopback && gremlin_core::real_mode::refused() {
            return Err(NetError::Text(
                gremlin_core::real_mode::REFUSED_TEXT.to_owned(),
            ));
        }
        let choice = proxy::choose(
            &request.scheme,
            &request.host,
            &self.proxies.environment(),
            &self.proxies.registry(),
        )
        .map_err(|e| match e {
            ProxyError::Value(t) => NetError::Text(t),
            ProxyError::Url(r) => NetError::Url(r),
            ProxyError::Unsupported(kind) => {
                NetError::Url(format!("a {kind}:// proxy is not supported by this client"))
            }
        })?;
        websocket::open(&request, &choice, headers, timeout)
    }

    /// `urlopen(_request(url, accept), timeout=...)`: the open reply, redirects followed.
    fn open(&self, url: &str, accept: bool, timeout: Duration) -> Result<Reply, NetError> {
        // `_request`: only http(s) is ever opened.
        let scheme = url::urlparse(url, "").scheme;
        if scheme != "http" && scheme != "https" {
            return Err(NetError::Text(format!("Not a web address: {url}")));
        }
        let mut current = unwrap_url(url);
        let mut visited: Vec<(String, u32)> = Vec::new();
        loop {
            let reply = self.open_once(&current, accept, timeout)?;
            let code = reply.status;
            if (200..300).contains(&code) {
                return Ok(reply);
            }
            let msg = reply.reason.clone();
            let redirect = matches!(code, 301 | 302 | 303 | 307 | 308);
            let location = reply
                .header("location")
                .or_else(|| reply.header("uri"))
                .map(str::to_owned);
            let (true, Some(location)) = (redirect, location) else {
                return Err(NetError::Http { code, msg });
            };
            let new_url = next_url(&current, &location, code, &msg)?;
            visit(&mut visited, &new_url, code, &msg)?;
            // A redirect to ftp: urllib would open an FTP connection; this client does not.
            if url::urlparse(&new_url, "").scheme == "ftp" {
                return Err(NetError::Url(
                    "ftp error: this client opens http and https only".into(),
                ));
            }
            drop(reply);
            current = new_url;
        }
    }

    /// One request, no redirect handling: `AbstractHTTPHandler.do_open` and `ProxyHandler`.
    fn open_once(
        &self,
        full_url: &str,
        accept: bool,
        timeout: Duration,
    ) -> Result<Reply, NetError> {
        let request = Request::parse(full_url)?;
        // A name with a user part is looked up as it stands and is not found.
        if request.hostname.contains('@') {
            return Err(NetError::Url(socket_reason(11003, "[Errno 11003] getaddrinfo failed")));
        }
        // Real network only for the real program; tests reach this PC's loopback at most.
        let loopback = matches!(request.hostname.as_str(), "127.0.0.1" | "localhost" | "::1");
        if !loopback && gremlin_core::real_mode::refused() {
            return Err(NetError::Text(
                gremlin_core::real_mode::REFUSED_TEXT.to_owned(),
            ));
        }
        let choice = proxy::choose(
            &request.scheme,
            &request.host,
            &self.proxies.environment(),
            &self.proxies.registry(),
        )
        .map_err(|e| match e {
            ProxyError::Value(t) => NetError::Text(t),
            ProxyError::Url(r) => NetError::Url(r),
            ProxyError::Unsupported(kind) => {
                NetError::Url(format!("a {kind}:// proxy is not supported by this client"))
            }
        })?;
        send(&request, &choice, accept, timeout)
    }
}

impl ReleaseFetcher for HttpClient {
    fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
        HttpClient::fetch(self, url, timeout)
    }
}

/// `HTTPRedirectHandler.http_error_302` up to the new address: the scheme check, the path
/// fix, the percent-encoding and the join with the address just opened.
pub fn next_url(current: &str, location: &str, code: u16, msg: &str) -> Result<String, NetError> {
    let mut parts = url::urlparse(location, "");
    if !matches!(parts.scheme.as_str(), "http" | "https" | "ftp" | "") {
        return Err(NetError::Http {
            code,
            msg: format!("{msg} - Redirection to url '{location}' is not allowed"),
        });
    }
    if parts.path.is_empty() && !parts.netloc.is_empty() {
        parts.path = "/".to_owned();
    }
    Ok(url::urljoin(
        &strip_fragment(current),
        &url::quote_latin1(&url::urlunparse(&parts)),
    ))
}

/// The loop check of `http_error_302`: at most [`MAX_REPEATS`] visits of one address and
/// [`MAX_REDIRECTIONS`] different ones; records the visit.
pub fn visit(
    visited: &mut Vec<(String, u32)>,
    new_url: &str,
    code: u16,
    msg: &str,
) -> Result<(), NetError> {
    let seen = visited
        .iter()
        .find(|(u, _)| u == new_url)
        .map_or(0, |(_, n)| *n);
    if seen >= MAX_REPEATS || visited.len() >= MAX_REDIRECTIONS {
        return Err(NetError::Http {
            code,
            msg: format!("{INF_MSG}{msg}"),
        });
    }
    match visited.iter_mut().find(|(u, _)| u == new_url) {
        Some((_, n)) => *n += 1,
        None => visited.push((new_url.to_owned(), 1)),
    }
    Ok(())
}

/// `urllib.request.unwrap`: spaces, `<...>` and `URL:` around the address are dropped.
fn unwrap_url(url: &str) -> String {
    let mut url = url.trim();
    if url.starts_with('<') && url.ends_with('>') {
        url = url[1..url.len() - 1].trim();
    }
    if let Some(rest) = url.strip_prefix("URL:") {
        url = rest.trim();
    }
    url.to_owned()
}

/// `_splittag`: the address without its `#fragment`.
fn strip_fragment(url: &str) -> String {
    match url.rfind('#') {
        Some(i) => url[..i].to_owned(),
        None => url.to_owned(),
    }
}

/// A parsed request: `Request._parse` and `http.client.HTTPConnection`'s host checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub scheme: String,
    /// `req.host`: `host[:port]` unquoted.
    pub host: String,
    /// The host without port or brackets, and the port.
    pub hostname: String,
    pub port: u16,
    /// `req.selector`: path and query.
    pub selector: String,
}

impl Request {
    /// What `urlopen` makes of the address: Err for the cases Python raises for.
    pub fn parse(full_url: &str) -> Result<Self, NetError> {
        let no_fragment = strip_fragment(full_url);
        // `_splittype`: `([^/:]+):(.*)`.
        let Some(colon) = no_fragment
            .find(':')
            .filter(|&i| i > 0 && !no_fragment[..i].contains('/'))
        else {
            return Err(NetError::Text(format!(
                "unknown url type: {}",
                str_repr(&no_fragment)
            )));
        };
        let scheme = no_fragment[..colon].to_lowercase();
        let rest = &no_fragment[colon + 1..];
        // `_splithost`: `//([^/#?]*)(.*)`.
        let (host, selector) = match rest.strip_prefix("//") {
            Some(after) => {
                let end = after.find(['/', '#', '?']).unwrap_or(after.len());
                let mut sel = after[end..].to_owned();
                if !sel.is_empty() && !sel.starts_with('/') {
                    sel.insert(0, '/');
                }
                (Some(proxy::unquote(&after[..end])), sel)
            }
            None => (None, rest.to_owned()),
        };
        let host = host.unwrap_or_default();
        if host.is_empty() {
            return Err(NetError::Url("no host given".into()));
        }
        let default_port = if scheme == "https" { 443 } else { 80 };
        let (hostname, port) = hostport(&host, default_port)?;
        // `http.client`: no control characters in the host or the path.
        if let Some(c) = hostname.chars().find(|c| *c <= ' ' || *c == '\u{7f}') {
            return Err(NetError::Text(format!(
                "URL can't contain control characters. {} (found at least {})",
                str_repr(&hostname),
                str_repr(&c.to_string())
            )));
        }
        let selector_sent = if selector.is_empty() {
            "/".to_owned()
        } else {
            selector
        };
        if let Some(c) = selector_sent.chars().find(|c| *c <= ' ' || *c == '\u{7f}') {
            return Err(NetError::Text(format!(
                "URL can't contain control characters. {} (found at least {})",
                str_repr(&selector_sent),
                str_repr(&c.to_string())
            )));
        }
        Ok(Self {
            scheme,
            host,
            hostname,
            port,
            selector: selector_sent,
        })
    }
}

/// `HTTPConnection._get_hostport` (port 0 to 65535, as `int()` reads it).
fn hostport(host: &str, default_port: u16) -> Result<(String, u16), NetError> {
    let i = host.rfind(':');
    let j = host.rfind(']');
    let (name, port) = match (i, j) {
        (Some(i), j) if j.is_none_or(|j| i > j) => {
            let digits = &host[i + 1..];
            let port = if digits.is_empty() {
                default_port
            } else {
                match py_int(digits) {
                    Some(n) if n >= 0 => (n & 0xFFFF) as u16,
                    Some(_) => {
                        return Err(NetError::Text("bind(): port must be 0-65535.".to_owned()))
                    }
                    None => return Err(NetError::Text(format!("nonnumeric port: '{digits}'"))),
                }
            };
            (&host[..i], port)
        }
        _ => (host, default_port),
    };
    let name = match name.strip_prefix('[').and_then(|n| n.strip_suffix(']')) {
        Some(inner) if !name.is_empty() => inner,
        _ => name,
    };
    Ok((name.to_owned(), port))
}

/// Python's `int(text)` for decimal text: spaces around, a sign, digits with single underscores.
fn py_int(text: &str) -> Option<i64> {
    let t = text.trim();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    if !clean.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i64 = clean.parse().ok()?;
    Some(if neg { -n } else { n })
}

// --- the wire: WinHTTP --------------------------------------------------------------------

/// A WinHTTP handle, closed on drop (or earlier by the [`Guard`], which cancels a call that
/// is waiting: WinHTTP ends such a call with an error when its handle is closed).
struct Handle(AtomicPtr<c_void>);

impl Handle {
    fn new(raw: *mut c_void) -> Self {
        Self(AtomicPtr::new(raw))
    }

    /// The raw handle; null once closed.
    fn get(&self) -> *mut c_void {
        self.0.load(Ordering::SeqCst)
    }

    /// Closes it (once, from any thread).
    fn close(&self) {
        let raw = self.0.swap(null_mut(), Ordering::SeqCst);
        if !raw.is_null() {
            // SAFETY: the swap makes this the only close of this handle.
            let _ = unsafe { wh::WinHttpCloseHandle(raw) };
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.close();
    }
}

/// The time limit of one waiting call. WinHTTP's own timeouts fire only at multiples of four
/// seconds (measured: a 0.4 s limit fires at 4.0 s, 5 s at 8.0 s, 9 s at 12.0 s), so the limit
/// is kept here: a thread closes the request handle when the call has waited longer than
/// the limit, and the call's failure is then "timed out". WinHTTP's own timeouts are only a
/// backstop, set eight seconds longer.
struct Guard {
    inner: Arc<GuardInner>,
    thread: Option<ThreadHandle>,
}

struct GuardInner {
    state: Mutex<GuardState>,
    wake: Condvar,
    request: Arc<Handle>,
    expired: AtomicBool,
}

#[derive(Default)]
struct GuardState {
    /// Monotonic time the armed call must be done by.
    deadline: Option<Duration>,
    stop: bool,
}

impl Guard {
    fn start(request: Arc<Handle>) -> Self {
        let inner = Arc::new(GuardInner {
            state: Mutex::new(GuardState::default()),
            wake: Condvar::new(),
            request,
            expired: AtomicBool::new(false),
        });
        let watcher = Arc::clone(&inner);
        let thread = threads::start("http time limit", move || watcher.watch(), None).ok();
        Self { inner, thread }
    }

    /// A call that may wait is about to start: it must end within `limit`.
    fn arm(&self, limit: Duration) {
        lock(&self.inner.state).deadline = Some(SystemClock.monotonic() + limit);
        self.inner.wake.notify_all();
    }

    /// The call ended.
    fn disarm(&self) {
        lock(&self.inner.state).deadline = None;
    }

    /// True once the limit closed the request.
    fn expired(&self) -> bool {
        self.inner.expired.load(Ordering::SeqCst)
    }
}

impl GuardInner {
    fn watch(&self) {
        let clock = SystemClock;
        let mut state = lock(&self.state);
        while !state.stop {
            let wait = match state.deadline {
                None => Duration::from_millis(500),
                Some(deadline) => {
                    let now = clock.monotonic();
                    if now >= deadline {
                        state.deadline = None;
                        self.expired.store(true, Ordering::SeqCst);
                        self.request.close();
                        continue;
                    }
                    deadline - now
                }
            };
            state = self
                .wake
                .wait_timeout(state, wait)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        lock(&self.inner.state).stop = true;
        self.inner.wake.notify_all();
        if let Some(thread) = &self.thread {
            thread.wait(Duration::from_secs(2));
        }
    }
}

/// How the body is read (`read()` or `read(CHUNK)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadKind {
    /// `reply.read()`: everything (called until it gives 0).
    All,
    /// `reply.read(_CHUNK)`: up to a chunk, blocking until it is full or the body ends.
    Chunk,
}

/// Context for the status callback: the secure-failure flags WinHTTP reports and whether the
/// request has been sent (a wait after that is Python's `getresponse`, not its `connect`).
struct SecureContext {
    flags: AtomicU32,
    sent: AtomicBool,
}

/// `WINHTTP_CALLBACK_FLAG_REQUEST_SENT` (the status value is the flag).
const FLAG_REQUEST_SENT: u32 = wh::WINHTTP_CALLBACK_STATUS_REQUEST_SENT;

/// An open reply: the status line and headers, then the body to read.
///
/// Field order is drop order: the time limit stops, then the request, connection and session
/// close, before the callback context goes.
pub struct Reply {
    pub status: u16,
    pub reason: String,
    headers: Vec<(String, String)>,
    content_length: Option<u64>,
    chunked: bool,
    got: u64,
    /// Bytes handed out by the current `read` call (an IncompleteRead says how many).
    in_call: usize,
    ended_early: bool,
    done: bool,
    /// How long each waiting call may take (`timeout=` of `urlopen`).
    limit: Duration,
    guard: Guard,
    request: Arc<Handle>,
    _connect: Handle,
    _session: Handle,
    _context: Box<SecureContext>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// `HTTPResponse.read`: bytes into `buf`; 0 at the end of the body. `Chunk` fills the
    /// buffer unless the body ends first; `All` returns what one pass gives (call until 0).
    pub fn read(&mut self, buf: &mut [u8], kind: ReadKind) -> Result<usize, NetError> {
        if self.done {
            return Ok(0);
        }
        let mut filled = 0;
        self.in_call = 0;
        while filled < buf.len() {
            let mut read = 0_u32;
            let asked = u32::try_from(buf.len() - filled).unwrap_or(u32::MAX);
            self.guard.arm(self.limit);
            // SAFETY: `buf[filled..]` is writable for `asked` bytes and outlives the call; a
            // handle closed by the time limit makes the call fail, not misbehave.
            let result = unsafe {
                wh::WinHttpReadData(
                    self.request.get(),
                    buf[filled..].as_mut_ptr().cast(),
                    asked,
                    &raw mut read,
                )
            };
            self.guard.disarm();
            match result {
                Ok(()) if read == 0 => {
                    self.done = true;
                    if self.content_length.is_some_and(|l| self.got < l) {
                        self.ended_early = true;
                    }
                    break;
                }
                Ok(()) => {
                    filled += read as usize;
                    self.got += u64::from(read);
                    self.in_call += read as usize;
                }
                Err(e) => {
                    if self.guard.expired() || win_code(&e) == wh::ERROR_WINHTTP_TIMEOUT {
                        return Err(NetError::Text("timed out".to_owned()));
                    }
                    // The connection closed before the body ended.
                    self.done = true;
                    if self.chunked {
                        return Err(NetError::Text(format!(
                            "IncompleteRead({} bytes read)",
                            self.in_call
                        )));
                    }
                    self.ended_early = true;
                    break;
                }
            }
            if kind == ReadKind::All {
                break;
            }
        }
        Ok(filled)
    }

    /// After an unbounded `read()`: a body shorter than its Content-Length is an
    /// `IncompleteRead(N bytes read, M more expected)`.
    pub fn check_complete_for_read_all(&self) -> Result<(), NetError> {
        match (self.ended_early, self.content_length) {
            (true, Some(len)) => Err(NetError::Text(format!(
                "IncompleteRead({} bytes read, {} more expected)",
                self.got,
                len - self.got
            ))),
            _ => Ok(()),
        }
    }
}

fn win_code(e: &windows::core::Error) -> u32 {
    // HRESULT_FROM_WIN32: the low 16 bits are the code for a WinHTTP (12xxx) error.
    (e.code().0 as u32) & 0xFFFF
}

unsafe extern "system" fn status_callback(
    _handle: *mut c_void,
    context: usize,
    status: u32,
    info: *mut c_void,
    length: u32,
) {
    if status == wh::WINHTTP_CALLBACK_STATUS_REQUEST_SENT && context != 0 {
        // SAFETY: `context` is the address of the `SecureContext` that `send` keeps alive
        // until after the handles are closed.
        unsafe {
            (*(context as *const SecureContext))
                .sent
                .store(true, Ordering::SeqCst)
        };
        return;
    }
    if status == wh::WINHTTP_CALLBACK_STATUS_SECURE_FAILURE
        && !info.is_null()
        && length as usize >= std::mem::size_of::<u32>()
        && context != 0
    {
        // SAFETY: WinHTTP passes the flags as a DWORD; `context` is the address of the
        // `SecureContext` that `send` keeps alive until after the handles are closed.
        unsafe {
            let flags = info.cast::<u32>().read_unaligned();
            (*(context as *const SecureContext))
                .flags
                .fetch_or(flags, Ordering::SeqCst);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_dword(handle: *mut c_void, option: u32, value: u32) {
    // SAFETY: the handle is valid; the option takes a DWORD.
    let _ = unsafe { wh::WinHttpSetOption(Some(handle), option, Some(&value.to_ne_bytes())) };
}

/// Sends the request and reads the status line and headers.
fn send(
    request: &Request,
    choice: &Choice,
    accept: bool,
    timeout: Duration,
) -> Result<Reply, NetError> {
    let secure = request.scheme == "https";
    // Declared first, so it is dropped last: after every handle that may call back.
    let context = Box::new(SecureContext {
        flags: AtomicU32::new(0),
        sent: AtomicBool::new(false),
    });
    let context_addr = &raw const *context as usize;
    let (access, proxy_name) = match choice {
        Choice::Direct => (wh::WINHTTP_ACCESS_TYPE_NO_PROXY, None),
        Choice::Proxy { hostport, .. } => {
            (wh::WINHTTP_ACCESS_TYPE_NAMED_PROXY, Some(wide(hostport)))
        }
    };
    let agent = wide("Gremlin-Platforms");
    // SAFETY: the strings are NUL-terminated and live for the call.
    let session = Handle::new(unsafe {
        wh::WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            access,
            proxy_name
                .as_ref()
                .map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            PCWSTR::null(),
            0,
        )
    });
    if session.get().is_null() {
        return Err(NetError::Url("WinHTTP could not start".to_owned()));
    }
    // WinHTTP's own limits are a backstop only (see [`Guard`]).
    let ms = i32::try_from((timeout + Duration::from_secs(8)).as_millis()).unwrap_or(i32::MAX);
    // SAFETY: the session handle is valid.
    let _ = unsafe { wh::WinHttpSetTimeouts(session.get(), ms, ms, ms, ms) };
    // HTTP/1.1 only: Python's `http.client` speaks nothing newer.
    set_dword(session.get(), wh::WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL, 0);
    // SAFETY: the session is valid; the callback is `extern "system"` with the documented
    // signature and its context outlives the handles.
    let _ = unsafe {
        wh::WinHttpSetStatusCallback(
            session.get(),
            Some(status_callback),
            wh::WINHTTP_CALLBACK_FLAG_SECURE_FAILURE | FLAG_REQUEST_SENT,
            0,
        )
    };
    let server = HSTRING::from(request.hostname.as_str());
    // SAFETY: the session is valid; the name lives for the call.
    let connect =
        Handle::new(unsafe { wh::WinHttpConnect(session.get(), &server, request.port, 0) });
    if connect.get().is_null() {
        return Err(map_send_failure(&failure_now(), request, choice, timeout));
    }
    let verb = wide("GET");
    let object = wide(&request.selector);
    let flags = wh::WINHTTP_OPEN_REQUEST_FLAGS(
        wh::WINHTTP_FLAG_ESCAPE_DISABLE.0
            | wh::WINHTTP_FLAG_ESCAPE_DISABLE_QUERY.0
            | if secure { wh::WINHTTP_FLAG_SECURE.0 } else { 0 },
    );
    // SAFETY: the connect handle is valid; the strings are NUL-terminated.
    let request_handle = Arc::new(Handle::new(unsafe {
        wh::WinHttpOpenRequest(
            connect.get(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(object.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    }));
    if request_handle.get().is_null() {
        return Err(map_send_failure(&failure_now(), request, choice, timeout));
    }
    let guard = Guard::start(Arc::clone(&request_handle));
    // No redirects (followed by hand), no automatic log-on, no cookies, no authentication.
    set_dword(
        request_handle.get(),
        wh::WINHTTP_OPTION_REDIRECT_POLICY,
        wh::WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
    );
    set_dword(
        request_handle.get(),
        wh::WINHTTP_OPTION_AUTOLOGON_POLICY,
        wh::WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
    );
    set_dword(
        request_handle.get(),
        wh::WINHTTP_OPTION_DISABLE_FEATURE,
        wh::WINHTTP_DISABLE_COOKIES | wh::WINHTTP_DISABLE_AUTHENTICATION,
    );
    let mut headers = String::from("Accept-Encoding: identity\r\nConnection: close\r\n");
    if accept {
        headers.push_str("Accept: application/vnd.github+json\r\n");
    }
    // Proxy credentials from the proxy address (`Proxy-authorization: Basic`).
    if let Choice::Proxy {
        user: Some(user),
        password: Some(password),
        ..
    } = choice
    {
        if secure {
            // A tunnelled request: the proxy asks for them on the CONNECT.
            let u: Vec<u8> = wide(user).iter().flat_map(|c| c.to_ne_bytes()).collect();
            let p: Vec<u8> = wide(password)
                .iter()
                .flat_map(|c| c.to_ne_bytes())
                .collect();
            // SAFETY: the request handle is valid; the options take wide strings.
            unsafe {
                let _ = wh::WinHttpSetOption(
                    Some(request_handle.get()),
                    wh::WINHTTP_OPTION_PROXY_USERNAME,
                    Some(&u),
                );
                let _ = wh::WinHttpSetOption(
                    Some(request_handle.get()),
                    wh::WINHTTP_OPTION_PROXY_PASSWORD,
                    Some(&p),
                );
            }
        } else {
            let creds = base64_encode(format!("{user}:{password}").as_bytes());
            headers.push_str(&format!("Proxy-authorization: Basic {creds}\r\n"));
        }
    }
    let header_wide: Vec<u16> = headers.encode_utf16().collect();
    guard.arm(timeout);
    // SAFETY: the request handle is valid (a handle closed by the time limit makes the call
    // fail); the header text lives for the call.
    let sent = unsafe {
        wh::WinHttpSendRequest(
            request_handle.get(),
            Some(&header_wide),
            None,
            0,
            0,
            context_addr,
        )
    };
    guard.disarm();
    if let Err(e) = sent {
        let code = if guard.expired() {
            wh::ERROR_WINHTTP_TIMEOUT
        } else {
            win_code(&e)
        };
        let failure = WireFailure {
            code,
            secure_flags: context.flags.load(Ordering::SeqCst),
            chain: chain_of(code, request_handle.get()),
        };
        // WinHTTP's send call also waits for the answer: once the request is out, a wait
        // that runs out is `getresponse`'s ("timed out"), not `connect`'s.
        if context.sent.load(Ordering::SeqCst) {
            return Err(map_receive_failure(&failure));
        }
        return Err(map_send_failure(&failure, request, choice, timeout));
    }
    guard.arm(timeout);
    // SAFETY: as above.
    let received = unsafe { wh::WinHttpReceiveResponse(request_handle.get(), null_mut()) };
    guard.disarm();
    if let Err(e) = received {
        let code = if guard.expired() {
            wh::ERROR_WINHTTP_TIMEOUT
        } else {
            win_code(&e)
        };
        let failure = WireFailure {
            code,
            secure_flags: context.flags.load(Ordering::SeqCst),
            chain: chain_of(code, request_handle.get()),
        };
        return Err(map_receive_failure(&failure));
    }
    let raw = query_raw_headers(request_handle.get());
    let (status, reason, headers) = parse_raw_headers(&raw);
    let content_length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse().ok());
    let chunked = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked")
    });
    Ok(Reply {
        status,
        reason,
        headers,
        content_length,
        chunked,
        got: 0,
        in_call: 0,
        ended_early: false,
        done: false,
        limit: timeout,
        guard,
        request: request_handle,
        _connect: connect,
        _session: session,
        _context: context,
    })
}

fn failure_now() -> WireFailure {
    WireFailure {
        code: (windows::core::Error::from_thread().code().0 as u32) & 0xFFFF,
        secure_flags: 0,
        chain: None,
    }
}

/// `WINHTTP_QUERY_RAW_HEADERS_CRLF`: the status line and the headers.
fn query_raw_headers(request: *mut c_void) -> String {
    let mut size = 0_u32;
    // SAFETY: a null buffer only asks for the size.
    unsafe {
        let _ = wh::WinHttpQueryHeaders(
            request,
            wh::WINHTTP_QUERY_RAW_HEADERS_CRLF,
            PCWSTR::null(),
            None,
            &raw mut size,
            null_mut(),
        );
    }
    if size == 0 {
        return String::new();
    }
    let mut buf = vec![0_u16; (size as usize).div_ceil(2) + 1];
    let mut len = u32::try_from(buf.len() * 2).unwrap_or(size);
    // SAFETY: `buf` is writable for `len` bytes and outlives the call.
    let ok = unsafe {
        wh::WinHttpQueryHeaders(
            request,
            wh::WINHTTP_QUERY_RAW_HEADERS_CRLF,
            PCWSTR::null(),
            Some(buf.as_mut_ptr().cast()),
            &raw mut len,
            null_mut(),
        )
    };
    if ok.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..(len as usize / 2).min(buf.len())])
}

/// Status line and headers from the raw text: (code, reason, headers).
pub fn parse_raw_headers(raw: &str) -> (u16, String, Vec<(String, String)>) {
    let mut lines = raw.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    // "HTTP/1.1 404 Not Found": the code, then the reason (which may be empty).
    let mut parts = status_line.splitn(3, ' ');
    let _version = parts.next();
    let status = parts
        .next()
        .and_then(|c| c.trim().parse().ok())
        .unwrap_or(0);
    let reason = parts.next().unwrap_or("").trim_end().to_owned();
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect();
    (status, reason, headers)
}

/// The connect and send stage: Python's `URLError(reason)`.
fn map_send_failure(
    f: &WireFailure,
    request: &Request,
    choice: &Choice,
    timeout: Duration,
) -> NetError {
    match f.code {
        c if c == wh::ERROR_WINHTTP_NAME_NOT_RESOLVED => {
            NetError::Url(socket_reason(11001, "[Errno 11001] getaddrinfo failed"))
        }
        c if c == wh::ERROR_WINHTTP_TIMEOUT => NetError::Url("timed out".to_owned()),
        c if c == wh::ERROR_WINHTTP_CANNOT_CONNECT => {
            NetError::Url(connect_reason(request, choice, timeout))
        }
        c if c == wh::ERROR_WINHTTP_CONNECTION_ERROR => NetError::Url(socket_reason(
            10054,
            "[WinError 10054] An existing connection was forcibly closed by the remote host",
        )),
        c if c == wh::ERROR_WINHTTP_SECURE_FAILURE
            || c == wh::ERROR_WINHTTP_SECURE_CHANNEL_ERROR
            || c == wh::ERROR_WINHTTP_SECURE_FAILURE_PROXY =>
        {
            NetError::Url(ssl_reason(f.secure_flags, &request.hostname, f.chain))
        }
        c => NetError::Url(format!("WinHTTP error {c}")),
    }
}

/// The response stage (`getresponse`): not a URLError in Python.
fn map_receive_failure(f: &WireFailure) -> NetError {
    match f.code {
        c if c == wh::ERROR_WINHTTP_TIMEOUT => NetError::Text("timed out".to_owned()),
        // 12152 (invalid server response) is also what WinHTTP says when the server closes
        // without answering; a garbled answer gets the same words (Python quotes the line).
        c if c == wh::ERROR_WINHTTP_CONNECTION_ERROR
            || c == wh::ERROR_WINHTTP_INVALID_SERVER_RESPONSE =>
        {
            NetError::Text("Remote end closed connection without response".to_owned())
        }
        c if c == wh::ERROR_WINHTTP_SECURE_FAILURE
            || c == wh::ERROR_WINHTTP_SECURE_CHANNEL_ERROR =>
        {
            NetError::Url(ssl_reason(f.secure_flags, "", f.chain))
        }
        c => NetError::Text(format!("WinHTTP error {c}")),
    }
}

/// Why a TCP connection failed, in Python's words: WinHTTP only says it could not connect, so
/// the same connect is tried with the standard library to read the Windows error.
fn connect_reason(request: &Request, choice: &Choice, timeout: Duration) -> String {
    use std::net::{TcpStream, ToSocketAddrs};
    let (host, port) = match choice {
        Choice::Proxy { hostport, .. } => match self::hostport(hostport, 80) {
            Ok((h, p)) => (h, p),
            Err(_) => (request.hostname.clone(), request.port),
        },
        Choice::Direct => (request.hostname.clone(), request.port),
    };
    let mut last: Option<io::Error> = None;
    if let Ok(addrs) = (host.as_str(), port).to_socket_addrs() {
        for addr in addrs {
            if let Err(e) = TcpStream::connect_timeout(&addr, timeout) {
                last = Some(e);
            }
        }
    }
    match last {
        Some(e) if e.kind() == io::ErrorKind::TimedOut => "timed out".to_owned(),
        Some(e) => plain_net_reason(&e, &winerror_text(&e)),
        None => socket_reason(
            10061,
            "[WinError 10061] No connection could be made because the target machine \
             actively refused it",
        ),
    }
}

/// A socket error shown in Windows' own plain words (question 22 a); Python's full text
/// (`full`) goes to the log.
pub(crate) fn socket_reason(code: i32, full: &str) -> String {
    plain_net_reason(&io::Error::from_raw_os_error(code), full)
}

/// [`socket_reason`] for an error already in hand: Windows' plain words are returned, `full`
/// goes to the log.
pub(crate) fn plain_net_reason(e: &io::Error, full: &str) -> String {
    log::info!(target: "system", "The connection failed: {full}");
    plain_reason(e).into_owned()
}

/// OpenSSL's words for a certificate problem (`ssl.SSLCertVerificationError`).
fn ssl_reason(flags: u32, host: &str, chain: Option<Chain>) -> String {
    // OpenSSL reports the chain before the date and the name.
    let detail = if flags & wh::WINHTTP_CALLBACK_STATUS_FLAG_INVALID_CA != 0 {
        match chain {
            Some(Chain::SelfSigned) => "self-signed certificate",
            Some(Chain::SelfSignedInChain) => "self-signed certificate in certificate chain",
            Some(Chain::UnknownIssuer) | None => "unable to get local issuer certificate",
        }
        .to_owned()
    } else if flags & wh::WINHTTP_CALLBACK_STATUS_FLAG_CERT_DATE_INVALID != 0 {
        "certificate has expired".to_owned()
    } else if flags & wh::WINHTTP_CALLBACK_STATUS_FLAG_CERT_CN_INVALID != 0 {
        format!("Hostname mismatch, certificate isn't valid for '{host}'.")
    } else if flags & wh::WINHTTP_CALLBACK_STATUS_FLAG_CERT_REVOKED != 0 {
        "certificate revoked".to_owned()
    } else {
        return "[SSL] the secure connection failed".to_owned();
    };
    format!("[SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed: {detail} (_ssl.c:1032)")
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

// --- the Internet Settings ------------------------------------------------------------------

/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`: `ProxyEnable`,
/// `ProxyServer` and `ProxyOverride`, each None when missing.
fn read_internet_settings() -> RegistryProxy {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
        REG_VALUE_TYPE,
    };

    let mut key = HKEY::default();
    let path = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings");
    // SAFETY: `key` is a valid out pointer; the path lives for the call.
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_READ, &mut key) };
    if rc != ERROR_SUCCESS {
        return RegistryProxy::default();
    }
    let read = |name: &str| -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
        let wname = HSTRING::from(name);
        let mut kind = REG_VALUE_TYPE(0);
        let mut size = 0_u32;
        // SAFETY: asks for the type and size only.
        let rc =
            unsafe { RegQueryValueExW(key, &wname, None, Some(&mut kind), None, Some(&mut size)) };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0_u8; size as usize + 2];
        let mut got = size;
        // SAFETY: `data` has `size` + 2 bytes; `got` says how many may be written.
        let rc = unsafe {
            RegQueryValueExW(
                key,
                &wname,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut got),
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        data.truncate(got as usize);
        Some((kind, data))
    };
    let text = |v: Option<(REG_VALUE_TYPE, Vec<u8>)>| -> Option<String> {
        v.map(|(kind, data)| gremlin_core::py_repr::winreg_text(kind.0, &data).0)
    };
    let enable = read("ProxyEnable").map(|(kind, data)| {
        if kind == REG_DWORD && data.len() >= 4 {
            u32::from_le_bytes([data[0], data[1], data[2], data[3]])
        } else {
            // Python takes the value's truthiness.
            u32::from(data.iter().any(|b| *b != 0))
        }
    });
    let server = text(read("ProxyServer"));
    let override_list = text(read("ProxyOverride"));
    // SAFETY: the key is closed once.
    let _ = unsafe { RegCloseKey(key) };
    RegistryProxy {
        enable,
        server,
        override_list,
    }
}
