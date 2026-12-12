// SPDX-License-Identifier: GPL-3.0-only

//! Which proxy a request uses, decided as Python's `urllib.request` does (3.13, Windows):
//! `getproxies_environment`, `getproxies_registry`, `proxy_bypass_environment`,
//! `_proxy_bypass_winreg_override` and `ProxyHandler.proxy_open`. Pure functions over the
//! environment and the Internet Settings values given, so tests need neither.
//!
//! On Windows `os.environ` names are upper case, so only the first pass of
//! `getproxies_environment` can match (every `*_PROXY` variable with a value); the
//! "lower-case names only" pass never fires.

use gremlin_core::py_repr::str_repr;

use super::url::splitport;

/// The values of `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` that
/// urllib reads; None where the value is missing (an `OSError` in Python).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryProxy {
    pub enable: Option<u32>,
    pub server: Option<String>,
    pub override_list: Option<String>,
}

/// What a request does about a proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Straight to the server.
    Direct,
    /// Through this proxy (`host:port`, percent-decoded) with the credentials, if any.
    Proxy {
        hostport: String,
        user: Option<String>,
        password: Option<String>,
    },
}

/// Why the choice is not an answer: Python raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyError {
    /// A `ValueError` (the text).
    Value(String),
    /// A `URLError` reason (`unknown url type: socks4`).
    Url(String),
    /// A proxy kind urllib would use that this client does not speak (an `https://` proxy for
    /// an http address).
    Unsupported(String),
}

fn get<'a>(map: &'a [(String, String)], key: &str) -> Option<&'a str> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn set(map: &mut Vec<(String, String)>, key: &str, value: &str) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some((_, v)) => value.clone_into(v),
        None => map.push((key.to_owned(), value.to_owned())),
    }
}

/// `getproxies_environment()` for Windows names (upper case): scheme to proxy URL.
pub fn from_environment(env: &[(String, String)]) -> Vec<(String, String)> {
    let mut proxies: Vec<(String, String)> = Vec::new();
    for (raw, value) in env {
        let name = raw.to_uppercase();
        let units: Vec<char> = name.chars().collect();
        if units.len() > 5
            && units[units.len() - 6] == '_'
            && name.to_lowercase().ends_with("proxy")
        {
            let proxy_name: String = units[..units.len() - 6]
                .iter()
                .collect::<String>()
                .to_lowercase();
            if !value.is_empty() {
                set(&mut proxies, &proxy_name, value);
            }
        }
    }
    // CVE-2016-1000110: running as a CGI script forgets HTTP_PROXY.
    if env
        .iter()
        .any(|(k, _)| k.to_uppercase() == "REQUEST_METHOD")
    {
        proxies.retain(|(k, _)| k != "http");
    }
    proxies
}

/// `getproxies_registry()`.
pub fn from_registry(reg: &RegistryProxy) -> Vec<(String, String)> {
    let mut proxies: Vec<(String, String)> = Vec::new();
    let Some(enable) = reg.enable else {
        return proxies;
    };
    if enable == 0 {
        return proxies;
    }
    let Some(server) = &reg.server else {
        return proxies;
    };
    let server = if !server.contains('=') && !server.contains(';') {
        format!("http={server};https={server};ftp={server}")
    } else {
        server.clone()
    };
    for p in server.split(';') {
        let Some((protocol, address)) = p.split_once('=') else {
            // `ValueError` from the unpacking: what was filled so far stays, the rest is skipped.
            return proxies;
        };
        let has_scheme = address
            .find("://")
            .is_some_and(|i| i > 0 && !address[..i].contains(['/', ':']));
        let address = if has_scheme {
            address.to_owned()
        } else if matches!(protocol, "http" | "https" | "ftp") {
            format!("http://{address}")
        } else if protocol == "socks" {
            format!("socks://{address}")
        } else {
            address.to_owned()
        };
        set(&mut proxies, protocol, &address);
    }
    if let Some(socks) = get(&proxies, "socks")
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
    {
        let address = socks
            .strip_prefix("socks://")
            .map_or(socks.clone(), |r| format!("socks4://{r}"));
        for key in ["http", "https"] {
            let keep = get(&proxies, key).filter(|v| !v.is_empty()).is_some();
            if !keep {
                set(&mut proxies, key, &address);
            }
        }
    }
    proxies
}

/// `getproxies()`: the environment when it names any proxy, else the registry.
pub fn getproxies(env: &[(String, String)], reg: &RegistryProxy) -> Vec<(String, String)> {
    let from_env = from_environment(env);
    if from_env.is_empty() {
        from_registry(reg)
    } else {
        from_env
    }
}

/// `proxy_bypass_environment(host, proxies)`.
fn bypass_environment(host: &str, proxies: &[(String, String)]) -> bool {
    let Some(no_proxy) = get(proxies, "no") else {
        return false;
    };
    if no_proxy == "*" {
        return true;
    }
    let host = host.to_lowercase();
    let (hostonly, _) = splitport(&host);
    for name in no_proxy.split(',') {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let name = name.trim_start_matches('.').to_lowercase();
        if hostonly == name || host == name {
            return true;
        }
        let dotted = format!(".{name}");
        if hostonly.ends_with(&dotted) || host.ends_with(&dotted) {
            return true;
        }
    }
    false
}

/// `proxy_bypass(host)` (Windows): the environment's `no_proxy` when the environment names a
/// proxy, else the registry's override list.
pub fn bypass(host: &str, env: &[(String, String)], reg: &RegistryProxy) -> bool {
    let from_env = from_environment(env);
    if !from_env.is_empty() {
        return bypass_environment(host, &from_env);
    }
    let (Some(enable), Some(over)) = (reg.enable, &reg.override_list) else {
        return false;
    };
    if enable == 0 || over.is_empty() {
        return false;
    }
    bypass_override(host, over)
}

/// `_proxy_bypass_winreg_override(host, override)`.
pub fn bypass_override(host: &str, over: &str) -> bool {
    let (host, _) = splitport(host);
    for test in over.split(';') {
        let test = test.trim();
        if test == "<local>" {
            if !host.contains('.') {
                return true;
            }
        } else if fnmatch_windows(host, test) {
            return true;
        }
    }
    false
}

/// `fnmatch.fnmatch(name, pat)` on Windows: both sides lower-cased with `/` as `\`.
pub fn fnmatch_windows(name: &str, pat: &str) -> bool {
    let norm = |s: &str| -> Vec<char> {
        s.to_lowercase()
            .chars()
            .map(|c| if c == '/' { '\\' } else { c })
            .collect()
    };
    glob(&norm(pat), &norm(name))
}

fn glob(pat: &[char], name: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while n < name.len() {
        if p < pat.len() {
            match pat[p] {
                '*' => {
                    star = Some(p);
                    mark = n;
                    p += 1;
                    continue;
                }
                '?' => {
                    p += 1;
                    n += 1;
                    continue;
                }
                '[' => {
                    if let Some((matched, next)) = class(pat, p, name[n]) {
                        if matched {
                            p = next;
                            n += 1;
                            continue;
                        }
                    } else if name[n] == '[' {
                        p += 1;
                        n += 1;
                        continue;
                    }
                }
                c if c == name[n] => {
                    p += 1;
                    n += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star {
            Some(s) => {
                mark += 1;
                n = mark;
                p = s + 1;
            }
            None => return false,
        }
    }
    while p < pat.len() && pat[p] == '*' {
        p += 1;
    }
    p == pat.len()
}

/// A `[...]` set at `pat[start]`: (does `c` match, index after the set); None when there is
/// no closing bracket (the `[` is then a plain character).
fn class(pat: &[char], start: usize, c: char) -> Option<(bool, usize)> {
    let mut j = start + 1;
    if j < pat.len() && pat[j] == '!' {
        j += 1;
    }
    if j < pat.len() && pat[j] == ']' {
        j += 1;
    }
    while j < pat.len() && pat[j] != ']' {
        j += 1;
    }
    if j >= pat.len() {
        return None;
    }
    let mut body = &pat[start + 1..j];
    let negate = body.first() == Some(&'!');
    if negate {
        body = &body[1..];
    }
    let mut hit = false;
    let mut i = 0;
    while i < body.len() {
        if i + 2 < body.len() && body[i + 1] == '-' {
            if body[i] <= c && c <= body[i + 2] {
                hit = true;
            }
            i += 3;
        } else {
            if body[i] == c {
                hit = true;
            }
            i += 1;
        }
    }
    Some((hit != negate, j + 1))
}

/// `urllib.parse.unquote` (UTF-8, bad bytes replaced).
pub fn unquote(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `_parse_proxy(proxy)`: (scheme, user, password, hostport).
type ParsedProxy = (Option<String>, Option<String>, Option<String>, String);

fn parse_proxy(proxy: &str) -> Result<ParsedProxy, ProxyError> {
    // `_splittype`: `^([^/:]+):(.*)` (DOTALL), scheme lower-cased.
    let (scheme, r_scheme) = match proxy.find(':') {
        Some(i) if i > 0 && !proxy[..i].contains('/') => {
            (Some(proxy[..i].to_lowercase()), &proxy[i + 1..])
        }
        _ => (None, proxy),
    };
    let (scheme, authority) = if r_scheme.starts_with('/') {
        if !r_scheme.starts_with("//") {
            return Err(ProxyError::Value(format!(
                "proxy URL with no authority: {}",
                str_repr(proxy)
            )));
        }
        let end = match r_scheme.find('@') {
            Some(at) => r_scheme[at..].find('/').map(|k| at + k),
            None => r_scheme[2..].find('/').map(|k| 2 + k),
        };
        (scheme, &r_scheme[2..end.unwrap_or(r_scheme.len())])
    } else {
        (None, proxy)
    };
    // `_splituser`: `(.*)@(.*)` greedy, the last @.
    let (userinfo, hostport) = match authority.rfind('@') {
        Some(i) => (Some(&authority[..i]), &authority[i + 1..]),
        None => (None, authority),
    };
    let (user, password) = match userinfo {
        Some(info) => match info.find(':') {
            Some(i) => (Some(info[..i].to_owned()), Some(info[i + 1..].to_owned())),
            None => (Some(info.to_owned()), None),
        },
        None => (None, None),
    };
    Ok((scheme, user, password, hostport.to_owned()))
}

/// What `ProxyHandler.proxy_open` does for a request of `scheme` ("http" or "https") to `host`
/// (`host[:port]` as `req.host`).
pub fn choose(
    scheme: &str,
    host: &str,
    env: &[(String, String)],
    reg: &RegistryProxy,
) -> Result<Choice, ProxyError> {
    let proxies = getproxies(env, reg);
    let Some(proxy) = get(&proxies, scheme) else {
        return Ok(Choice::Direct);
    };
    let (proxy_type, user, password, hostport) = parse_proxy(proxy)?;
    let proxy_type = proxy_type.unwrap_or_else(|| scheme.to_owned());
    if !host.is_empty() && bypass(host, env, reg) {
        return Ok(Choice::Direct);
    }
    // `if user and password`: both present and non-empty.
    let (user, password) = match (user, password) {
        (Some(u), Some(p)) if !u.is_empty() && !p.is_empty() => {
            (Some(unquote(&u)), Some(unquote(&p)))
        }
        _ => (None, None),
    };
    let hostport = unquote(&hostport);
    if proxy_type == scheme || scheme == "https" {
        return Ok(Choice::Proxy {
            hostport,
            user,
            password,
        });
    }
    // An http address through a proxy of another type: urllib starts over as that type.
    match proxy_type.as_str() {
        "https" | "ftp" | "file" | "data" => Err(ProxyError::Unsupported(proxy_type)),
        other => Err(ProxyError::Url(format!("unknown url type: {other}"))),
    }
}
