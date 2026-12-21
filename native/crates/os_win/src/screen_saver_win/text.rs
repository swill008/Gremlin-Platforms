// SPDX-License-Identifier: GPL-3.0-only

//! Text helpers: `expand_vars` (Python `os.path.expandvars`) and the wide-string and handle conversions.

use std::ffi::c_void;
use windows::Win32::Foundation::HANDLE;

/// Python `os.path.expandvars` on Windows (`ntpath.expandvars`): `%NAME%`, `$NAME`,
/// `${NAME}`, `%%` and `$$` for the sign itself, a single-quoted run left as it is; a
/// name that is not set stays as typed.
pub fn expand_vars(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let var = |name: &str| std::env::var(name).ok();
    let mut out = String::new();
    let mut i = 0;
    let find = |from: usize, c: char| chars[from..].iter().position(|x| *x == c).map(|p| p + from);
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\'' => match find(i + 1, '\'') {
                Some(end) => {
                    out.extend(&chars[i..=end]);
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '%' if next == Some('%') => {
                out.push('%');
                i += 1;
            }
            '%' => match find(i + 1, '%') {
                Some(end) => {
                    let name: String = chars[i + 1..end].iter().collect();
                    match var(&name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push('%');
                            out.push_str(&name);
                            out.push('%');
                        }
                    }
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '$' if next == Some('$') => {
                out.push('$');
                i += 1;
            }
            '$' if next == Some('{') => match find(i + 2, '}') {
                Some(end) => {
                    let name: String = chars[i + 2..end].iter().collect();
                    match var(&name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push_str("${");
                            out.push_str(&name);
                            out.push('}');
                        }
                    }
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '$' => {
                let mut end = i + 1;
                while end < chars.len()
                    && (chars[end].is_ascii_alphanumeric() || "_-".contains(chars[end]))
                {
                    end += 1;
                }
                let name: String = chars[i + 1..end].iter().collect();
                match var(&name) {
                    Some(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('$');
                        out.push_str(&name);
                    }
                }
                i = end - 1;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn from_wide(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

pub(super) fn handle_of(handle: u64) -> HANDLE {
    HANDLE(handle as usize as *mut c_void)
}
