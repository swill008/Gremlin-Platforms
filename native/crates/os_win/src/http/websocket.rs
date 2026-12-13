// SPDX-License-Identifier: GPL-3.0-only

//! A WebSocket over WinHTTP (for the Microsoft online voices, 09 S189-S191): the same
//! client rules as the rest of [`super`]: the proxy choice, the offline flag, the real-mode
//! guard, the TLS of Schannel and the Windows certificate store, and every wait bounded by
//! the [`Guard`] time limit (WinHTTP's own timeouts are only a backstop).
//!
//! The handshake is WinHTTP's (`WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET`, then
//! `WinHttpWebSocketCompleteUpgrade` on a `101` answer; Windows 8 and later); WinHTTP writes
//! the upgrade headers (`Upgrade`, `Connection`, `Sec-WebSocket-Key`,
//! `Sec-WebSocket-Version`) itself. Redirects are not followed: a WebSocket answers `101` or
//! fails.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp as wh;

use super::proxy::Choice;
use super::{
    chain_of, failure_now, map_receive_failure, map_send_failure, parse_raw_headers,
    query_raw_headers, set_dword, status_callback, wide, win_code, Guard, Handle, NetError,
    Request, SecureContext, WireFailure, FLAG_REQUEST_SENT,
};

/// One received message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Binary(Vec<u8>),
    /// The server closed the connection (a close frame).
    Closed,
}

/// How much one receive call asks for; a longer message arrives in fragments.
const BUFFER: usize = 64 * 1024;
/// How long closing may wait for the close frame to go out.
const CLOSE_LIMIT: Duration = Duration::from_secs(1);

/// An open WebSocket. Dropping it sends a close frame (bounded) and closes every handle.
///
/// Field order is drop order: the time limit stops, then the socket, connection and session
/// close, before the callback context goes.
pub struct WebSocket {
    guard: Guard,
    socket: Arc<Handle>,
    /// A time limit closed the socket, or the server closed it: nothing more can be read.
    broken: bool,
    _connect: Handle,
    _session: Handle,
    _context: Box<SecureContext>,
}

impl WebSocket {
    /// Sends one text message; waits at most `limit`.
    pub fn send_text(&mut self, text: &str, limit: Duration) -> Result<(), NetError> {
        if self.broken {
            return Err(NetError::Text("the connection is closed".to_owned()));
        }
        self.guard.arm(limit);
        // SAFETY: the socket handle is valid until closed (a handle closed by the time limit
        // makes the call fail, not misbehave); the text lives for the call.
        let rc = unsafe {
            wh::WinHttpWebSocketSend(
                self.socket.get(),
                wh::WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
                Some(text.as_bytes()),
            )
        };
        self.guard.disarm();
        if rc == 0 {
            return Ok(());
        }
        self.broken = true;
        Err(self.failure(rc))
    }

    /// The next whole message (fragments joined); waits at most `limit` for all of it.
    pub fn receive(&mut self, limit: Duration) -> Result<Message, NetError> {
        if self.broken {
            return Ok(Message::Closed);
        }
        let clock = SystemClock;
        let deadline = clock.monotonic() + limit;
        let mut message: Vec<u8> = Vec::new();
        let mut chunk = vec![0_u8; BUFFER];
        loop {
            let left = deadline.saturating_sub(clock.monotonic());
            if left.is_zero() {
                self.broken = true;
                self.socket.close();
                return Err(NetError::Text("timed out".to_owned()));
            }
            let mut read = 0_u32;
            let mut kind = wh::WINHTTP_WEB_SOCKET_BUFFER_TYPE(0);
            self.guard.arm(left);
            // SAFETY: `chunk` is writable for its length and outlives the call; the out
            // pointers are valid; a handle closed by the time limit makes the call fail.
            let rc = unsafe {
                wh::WinHttpWebSocketReceive(
                    self.socket.get(),
                    chunk.as_mut_ptr().cast::<c_void>(),
                    u32::try_from(chunk.len()).unwrap_or(u32::MAX),
                    &raw mut read,
                    &raw mut kind,
                )
            };
            self.guard.disarm();
            if rc != 0 {
                self.broken = true;
                return Err(self.failure(rc));
            }
            message.extend_from_slice(&chunk[..read as usize]);
            match kind {
                k if k == wh::WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE => {
                    return Ok(Message::Binary(message))
                }
                k if k == wh::WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE => {
                    return Ok(Message::Text(
                        String::from_utf8_lossy(&message).into_owned(),
                    ))
                }
                k if k == wh::WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE => {
                    self.broken = true;
                    return Ok(Message::Closed);
                }
                // A fragment: the rest follows.
                _ => {}
            }
        }
    }

    fn failure(&self, rc: u32) -> NetError {
        if self.guard.expired() || rc == wh::ERROR_WINHTTP_TIMEOUT {
            NetError::Text("timed out".to_owned())
        } else {
            NetError::Text(format!("WebSocket error {rc}"))
        }
    }
}

impl Drop for WebSocket {
    fn drop(&mut self) {
        if !self.broken {
            self.guard.arm(CLOSE_LIMIT);
            // SAFETY: the socket handle is valid or already closed (then the call fails).
            let _ = unsafe {
                wh::WinHttpWebSocketShutdown(
                    self.socket.get(),
                    wh::WINHTTP_WEB_SOCKET_SUCCESS_CLOSE_STATUS.0 as u16,
                    None,
                    0,
                )
            };
            self.guard.disarm();
        }
        self.socket.close();
    }
}

/// The handshake: one GET with the upgrade option and `headers`, `101` expected. Each wait
/// is limited to `timeout`. `request` and `choice` are as [`super::HttpClient`] made them.
pub(super) fn open(
    request: &Request,
    choice: &Choice,
    headers: &[(String, String)],
    timeout: Duration,
) -> Result<WebSocket, NetError> {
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
    let ms = i32::try_from((timeout + Duration::from_secs(8)).as_millis()).unwrap_or(i32::MAX);
    // SAFETY: the session handle is valid.
    let _ = unsafe { wh::WinHttpSetTimeouts(session.get(), ms, ms, ms, ms) };
    // The WebSocket upgrade is HTTP/1.1.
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
    let request_guard = Guard::start(Arc::clone(&request_handle));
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
    // No cookie store: the caller's own `Cookie` header is sent as given.
    set_dword(
        request_handle.get(),
        wh::WINHTTP_OPTION_DISABLE_FEATURE,
        wh::WINHTTP_DISABLE_COOKIES | wh::WINHTTP_DISABLE_AUTHENTICATION,
    );
    // SAFETY: the request handle is valid; this option takes no buffer.
    let upgrade = unsafe {
        wh::WinHttpSetOption(
            Some(request_handle.get()),
            wh::WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
            None,
        )
    };
    if upgrade.is_err() {
        return Err(NetError::Url(
            "this Windows has no WebSocket support in WinHTTP".to_owned(),
        ));
    }
    if let Choice::Proxy {
        user: Some(user),
        password: Some(password),
        ..
    } = choice
    {
        // A tunnelled request: the proxy asks for them on the CONNECT (wss is always one).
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
    }
    let header_text = header_block(headers);
    let header_wide: Vec<u16> = header_text.encode_utf16().collect();
    // An empty, non-null header buffer of length 0 would be read as NUL-terminated text.
    let header_arg: Option<&[u16]> = if header_wide.is_empty() {
        None
    } else {
        Some(&header_wide)
    };
    request_guard.arm(timeout);
    // SAFETY: the request handle is valid (a handle closed by the time limit makes the call
    // fail); the header text lives for the call.
    let sent = unsafe {
        wh::WinHttpSendRequest(request_handle.get(), header_arg, None, 0, 0, context_addr)
    };
    request_guard.disarm();
    if let Err(e) = sent {
        let code = if request_guard.expired() {
            wh::ERROR_WINHTTP_TIMEOUT
        } else {
            win_code(&e)
        };
        let failure = WireFailure {
            code,
            secure_flags: context.flags.load(Ordering::SeqCst),
            chain: chain_of(code, request_handle.get()),
        };
        if context.sent.load(Ordering::SeqCst) {
            return Err(map_receive_failure(&failure));
        }
        return Err(map_send_failure(&failure, request, choice, timeout));
    }
    request_guard.arm(timeout);
    // SAFETY: as above.
    let received =
        unsafe { wh::WinHttpReceiveResponse(request_handle.get(), std::ptr::null_mut()) };
    request_guard.disarm();
    if let Err(e) = received {
        let code = if request_guard.expired() {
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
    let (status, reason, _) = parse_raw_headers(&query_raw_headers(request_handle.get()));
    if status != 101 {
        return Err(NetError::Http {
            code: status,
            msg: reason,
        });
    }
    // SAFETY: the request handle is valid and its answer was a 101.
    let raw_socket = unsafe { wh::WinHttpWebSocketCompleteUpgrade(request_handle.get(), None) };
    // The request handle is no longer needed once the socket exists (or failed).
    drop(request_guard);
    request_handle.close();
    if raw_socket.is_null() {
        return Err(NetError::Text(format!(
            "WebSocket error {}",
            failure_now().code
        )));
    }
    let socket = Arc::new(Handle::new(raw_socket));
    Ok(WebSocket {
        guard: Guard::start(Arc::clone(&socket)),
        socket,
        broken: false,
        _connect: connect,
        _session: session,
        _context: context,
    })
}

/// The extra request headers as WinHTTP takes them: "Name: value\r\n" each. A name or value
/// with a line break is left out (it would split the header block).
pub fn header_block(headers: &[(String, String)]) -> String {
    headers
        .iter()
        .filter(|(k, v)| !(k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n'])))
        .map(|(k, v)| format!("{k}: {v}\r\n"))
        .collect()
}

/// The address WinHTTP opens for a WebSocket one: `wss` is `https`, `ws` is `http`; None for
/// any other scheme.
pub fn http_address(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    match scheme.to_ascii_lowercase().as_str() {
        "wss" => Some(format!("https://{rest}")),
        "ws" => Some(format!("http://{rest}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn websocket_addresses_open_as_http() {
        assert_eq!(
            http_address("wss://host.example/a?b=c").as_deref(),
            Some("https://host.example/a?b=c")
        );
        assert_eq!(http_address("WS://h/x").as_deref(), Some("http://h/x"));
        assert_eq!(http_address("https://h/x"), None);
        assert_eq!(http_address("no scheme"), None);
    }

    #[test]
    fn headers_are_one_line_each_and_never_split() {
        let h = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        assert_eq!(
            header_block(&[h("Pragma", "no-cache"), h("Cookie", "muid=AB;")]),
            "Pragma: no-cache\r\nCookie: muid=AB;\r\n"
        );
        assert_eq!(
            header_block(&[h("Bad", "a\r\nInjected: 1"), h("Ba:d", "x"), h("Ok", "y")]),
            "Ok: y\r\n"
        );
    }
}
