// SPDX-License-Identifier: GPL-3.0-only

//! The pieces of `urllib.parse` that `urllib.request` uses to open a web address and
//! to follow a redirect (`urlsplit`, `urlparse`'s parameters, `urlunparse`, `urljoin`,
//! `quote`), ported for the schemes http, https and ftp (the only ones a redirect may name).

/// `urlparse(url)`: (scheme, netloc, path, params, query, fragment).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parts {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub params: String,
    pub query: String,
    pub fragment: String,
}

/// Schemes whose last path segment may carry `;params` (`uses_params`, the ones used here).
fn uses_params(scheme: &str) -> bool {
    matches!(scheme, "" | "ftp" | "http" | "https")
}

/// `urlsplit` then the params split (`urlparse`), with `default_scheme` for a url without one.
pub fn urlparse(url: &str, default_scheme: &str) -> Parts {
    // The WHATWG C0 control characters and space are stripped at the left; tab, CR and LF are removed.
    let trimmed = url.trim_start_matches(|c: char| c <= ' ');
    let cleaned: String = trimmed
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let mut rest = cleaned.as_str();
    let mut scheme = default_scheme.to_owned();
    if let Some(i) = rest.find(':') {
        let head = &rest[..i];
        let first_ok = head.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if i > 0
            && first_ok
            && head
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            scheme = head.to_ascii_lowercase();
            rest = &rest[i + 1..];
        }
    }
    let mut netloc = String::new();
    if let Some(after) = rest.strip_prefix("//") {
        let end = after.find(['/', '?', '#']).unwrap_or(after.len());
        netloc = after[..end].to_owned();
        rest = &after[end..];
    }
    let mut fragment = String::new();
    if let Some(i) = rest.find('#') {
        fragment = rest[i + 1..].to_owned();
        rest = &rest[..i];
    }
    let mut query = String::new();
    if let Some(i) = rest.find('?') {
        query = rest[i + 1..].to_owned();
        rest = &rest[..i];
    }
    let (path, params) = if uses_params(&scheme) && rest.contains(';') {
        split_params(rest)
    } else {
        (rest.to_owned(), String::new())
    };
    Parts {
        scheme,
        netloc,
        path,
        params,
        query,
        fragment,
    }
}

/// Splits the `;params` off the last path segment.
fn split_params(url: &str) -> (String, String) {
    let i = if url.contains('/') {
        let slash = url.rfind('/').unwrap_or(0);
        match url[slash..].find(';') {
            Some(j) => slash + j,
            None => return (url.to_owned(), String::new()),
        }
    } else {
        url.find(';').unwrap_or(0)
    };
    (url[..i].to_owned(), url[i + 1..].to_owned())
}

/// `urlunparse`.
pub fn urlunparse(p: &Parts) -> String {
    let mut url = p.path.clone();
    if !p.params.is_empty() {
        url = format!("{url};{}", p.params);
    }
    if !p.netloc.is_empty() {
        if !url.is_empty() && !url.starts_with('/') {
            url.insert(0, '/');
        }
        url = format!("//{}{url}", p.netloc);
    } else if url.starts_with("//")
        || (matches!(p.scheme.as_str(), "ftp" | "http" | "https")
            && (url.is_empty() || url.starts_with('/')))
    {
        url = format!("//{url}");
    }
    if !p.scheme.is_empty() {
        url = format!("{}:{url}", p.scheme);
    }
    if !p.query.is_empty() {
        url = format!("{url}?{}", p.query);
    }
    if !p.fragment.is_empty() {
        url = format!("{url}#{}", p.fragment);
    }
    url
}

/// `urljoin(base, url)`.
pub fn urljoin(base: &str, url: &str) -> String {
    if base.is_empty() {
        return url.to_owned();
    }
    if url.is_empty() {
        return base.to_owned();
    }
    let b = urlparse(base, "");
    let mut u = urlparse(url, &b.scheme);
    let relative = matches!(u.scheme.as_str(), "" | "ftp" | "http" | "https");
    if u.scheme != b.scheme || !relative {
        return url.to_owned();
    }
    if !u.netloc.is_empty() {
        return urlunparse(&u);
    }
    u.netloc.clone_from(&b.netloc);
    if u.path.is_empty() && u.params.is_empty() {
        u.path.clone_from(&b.path);
        u.params.clone_from(&b.params);
        if u.query.is_empty() {
            u.query.clone_from(&b.query);
        }
        return urlunparse(&u);
    }
    let mut base_parts: Vec<&str> = b.path.split('/').collect();
    if base_parts.last().is_some_and(|s| !s.is_empty()) {
        base_parts.pop();
    }
    let mut segments: Vec<String> = if u.path.starts_with('/') {
        u.path.split('/').map(str::to_owned).collect()
    } else {
        let mut all: Vec<String> = base_parts.iter().map(|s| (*s).to_owned()).collect();
        all.extend(u.path.split('/').map(str::to_owned));
        // `segments[1:-1] = filter(None, segments[1:-1])`
        if all.len() > 2 {
            let last = all.pop().unwrap_or_default();
            let first = all.remove(0);
            let mut middle: Vec<String> = all.into_iter().filter(|s| !s.is_empty()).collect();
            let mut joined = vec![first];
            joined.append(&mut middle);
            joined.push(last);
            all = joined;
        }
        all
    };
    if segments.is_empty() {
        segments.push(String::new());
    }
    let mut resolved: Vec<String> = Vec::new();
    for seg in &segments {
        match seg.as_str() {
            ".." => {
                resolved.pop();
            }
            "." => {}
            _ => resolved.push(seg.clone()),
        }
    }
    if matches!(segments.last().map(String::as_str), Some("." | "..")) {
        resolved.push(String::new());
    }
    let joined = resolved.join("/");
    u.path = if joined.is_empty() {
        "/".into()
    } else {
        joined
    };
    urlunparse(&u)
}

/// `quote(text, encoding="iso-8859-1", safe=string.punctuation)`: every ASCII letter, digit
/// and punctuation mark stays; anything else (space, controls, bytes above 127) becomes
/// `%XX` per byte. A character above U+00FF is taken as its UTF-8 bytes.
pub fn quote_latin1(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || (c.is_ascii_punctuation()) {
            out.push(c);
        } else if (c as u32) < 256 {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            let mut buf = [0_u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Splits the port: `(.*):([0-9]*)` over the whole text. A port gives (host, Some(port));
/// a trailing colon with no port gives the host without it; anything else is returned as is.
pub fn splitport(host: &str) -> (&str, Option<&str>) {
    if let Some(i) = host.rfind(':') {
        let port = &host[i + 1..];
        if port.bytes().all(|b| b.is_ascii_digit()) {
            return (&host[..i], if port.is_empty() { None } else { Some(port) });
        }
    }
    (host, None)
}
