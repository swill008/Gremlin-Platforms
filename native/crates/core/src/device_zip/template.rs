// SPDX-License-Identifier: GPL-3.0-only

//! Reading a shared template (`.gtemplate`, or an old plain `.json` one): `device_zip.py`
//! `_read_template_doc`, `_old_picture`, `_free_template_name` and `import_gtemplate`; and
//! writing one: `build_gtemplate` (RUST-GTEMPLATE-BUILD).
//!
//! What differs in the written zip: Python's `zipfile` stamps each member with the time of
//! the call and Rust's writer with its own; names, order, contents and the compression
//! method (deflated) are the same. The pictures follow `template.json` in sorted order of
//! the refs they were named by (Python iterates a set, so its order varies between runs).
//!
//! Like Python's, the import answers the template's name, or "" when the file is not a
//! template (every failure is the same "": no error text exists to port). The program's
//! store is behind [`TemplateEnv`]: what is read from the module store and written to it.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{
    dumps_indent, named_refs_with, normal_doc_with, normal_ref, picture_name, replace_strings,
    truthy, TEMPLATE_JSON,
};
use crate::py_repr::value_str;
use crate::stores::{pack_safe_member, PackMembers};

/// What the template import reads and writes outside the file itself.
pub trait TemplateEnv {
    /// `store.makes_device_photo(doc)`.
    fn makes_device_photo(&self, doc: &Value) -> bool;
    /// `store.folder()`: the modules folder.
    fn modules_folder(&self) -> PathBuf;
    /// `store.template_dir(name)`: a template's folder (it may not exist yet).
    fn template_dir(&self, name: &str) -> PathBuf;
    /// `module_file.write_bytes`: the whole file, safely (parents made). An error is
    /// Python's `OSError`.
    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()>;
}

/// `_read_template_doc`: the template's document, None when it is not one (not UTF-8 JSON,
/// not an object, no non-empty `nodes` list).
pub fn read_template_doc(data: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(data).ok()?;
    let doc: Value = crate::pyjson::parse(text).ok()?;
    match doc.get("nodes") {
        Some(Value::Array(nodes)) if !nodes.is_empty() => Some(doc),
        _ => None,
    }
}

/// `store._local_path`: a `file:` URL (or a plain path) as a local path (Windows
/// `url2pathname`); an empty path when it names no local file.
pub fn local_path(text: &str) -> PathBuf {
    let text = text.trim();
    if !text
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("file:"))
    {
        return PathBuf::from(text);
    }
    let rest = &text[5..];
    let rest = rest.split(['#']).next().unwrap_or("");
    let rest = rest.split(['?']).next().unwrap_or("");
    let (netloc, path) = match rest.strip_prefix("//") {
        Some(after) => match after.find('/') {
            Some(i) => (&after[..i], &after[i..]),
            None => (after, ""),
        },
        None => ("", rest),
    };
    if !netloc.is_empty() && !netloc.eq_ignore_ascii_case("localhost") {
        return PathBuf::from(url2pathname(&format!("//{netloc}{path}")));
    }
    if path.is_empty() {
        return PathBuf::new();
    }
    let local = url2pathname(&unquote(path));
    PathBuf::from(local)
}

fn unquote(text: &str) -> String {
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                if hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `nturl2path.url2pathname` (the drive form `/C:/dir/file`, else "/" becomes "\").
fn url2pathname(url: &str) -> String {
    let url = url
        .strip_prefix("////")
        .map_or_else(|| url.to_owned(), |rest| format!("//{rest}"));
    if !url.contains(':') && !url.contains('|') {
        return unquote(&url.replace('/', "\\"));
    }
    let url = url.replace('|', ":");
    let parts: Vec<&str> = url.split(':').collect();
    if parts.len() > 2 || parts[0].is_empty() && parts.len() > 2 {
        return url;
    }
    let drive = parts[0].chars().last().map(|c| c.to_ascii_uppercase());
    match drive {
        Some(d) if d.is_ascii_alphabetic() => {
            let rest = unquote(&parts[1].replace('/', "\\"));
            format!("{d}:{rest}")
        }
        _ => url,
    }
}

fn is_file(path: &Path) -> bool {
    path.is_file()
}

/// `_old_picture`: where an old plain template's picture is, if it still exists: a `file:`
/// URL or absolute path as it is, else the modules folder or the template's own folder.
fn old_picture(env: &dyn TemplateEnv, reference: &str, near: &Path) -> Option<PathBuf> {
    let text = reference.trim();
    if text.is_empty() {
        return None;
    }
    let candidates: Vec<PathBuf> = if text
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("file:"))
    {
        vec![local_path(text)]
    } else if is_absolute(text) {
        vec![PathBuf::from(text)]
    } else {
        vec![env.modules_folder().join(text), near.join(text)]
    };
    candidates.into_iter().find(|c| is_file(c))
}

/// Windows `Path(text).is_absolute()`: a drive and a root, or a UNC path.
fn is_absolute(text: &str) -> bool {
    let b = text.as_bytes();
    if text.starts_with("\\\\") || text.starts_with("//") {
        return true;
    }
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// `_free_template_name`: `base_name`, or the name with the first free number from 2.
fn free_template_name(env: &dyn TemplateEnv, base_name: &str) -> String {
    let taken = |name: &str| env.template_dir(name).join(TEMPLATE_JSON).exists();
    let mut name = base_name.to_owned();
    let mut number = 2;
    while taken(&name) {
        name = format!("{base_name} {number}");
        number += 1;
    }
    name
}

/// Python `str.strip()` (Unicode whitespace).
fn py_strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

/// `Path(path).stem`.
fn stem(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => name[..i].to_owned(),
        _ => name,
    }
}

/// `import_gtemplate`: adds a shared template (.gtemplate, or an old plain .json one) to the
/// saved templates; its name, or "" when the file is not a template. A taken name gets a
/// number. An old .json template brings whichever of its pictures still exist; the rest stay
/// named (shown as missing).
pub fn import_gtemplate(path: &Path, env: &dyn TemplateEnv) -> String {
    let Ok(bytes) = std::fs::read(path) else {
        return String::new();
    };
    let makes_photo = |d: &Value| env.makes_device_photo(d);
    let mut pictures: Vec<(String, Vec<u8>)> = Vec::new();
    let put = |pictures: &mut Vec<(String, Vec<u8>)>, file: String, data: Vec<u8>| match pictures
        .iter_mut()
        .find(|(f, _)| *f == file)
    {
        Some(slot) => slot.1 = data,
        None => pictures.push((file, data)),
    };
    let mut doc: Value;
    let is_zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.as_slice())).is_ok();
    if is_zip {
        let Ok(members) = PackMembers::read(&bytes) else {
            return String::new();
        };
        let Some(raw) = members.get(TEMPLATE_JSON) else {
            return String::new();
        };
        let Some(found) = read_template_doc(raw) else {
            return String::new();
        };
        for (member, data) in &members.members {
            let file = pack_safe_member(member);
            if !file.is_empty() {
                put(&mut pictures, file.to_owned(), data.clone());
            }
        }
        doc = normal_doc_with(&found, &makes_photo).0;
    } else {
        let Some(found) = read_template_doc(&bytes) else {
            return String::new();
        };
        let near = path.parent().unwrap_or_else(|| Path::new(""));
        let mut mapping: HashMap<String, String> = HashMap::new();
        for reference in named_refs_with(&found, &makes_photo) {
            let new_ref = normal_ref(&reference);
            mapping.insert(reference.clone(), new_ref.clone());
            let file = picture_name(&new_ref);
            if file.is_empty() || pictures.iter().any(|(f, _)| *f == file) {
                continue;
            }
            if let Some(source) = old_picture(env, &reference, near) {
                match std::fs::read(&source) {
                    Ok(data) => put(&mut pictures, file, data),
                    Err(_) => return String::new(),
                }
            }
        }
        doc = match replace_strings(&found, &mapping) {
            replaced @ Value::Object(_) => replaced,
            _ => found,
        };
    }
    let named = doc.get("name").filter(|v| truthy(Some(v))).map(value_str);
    let base_name = py_strip(&named.unwrap_or_else(|| stem(path))).to_owned();
    let base_name = if base_name.is_empty() {
        "Template".to_owned()
    } else {
        base_name
    };
    let name = free_template_name(env, &base_name);
    if let Some(map) = doc.as_object_mut() {
        map.insert("name".into(), Value::String(name.clone()));
    }
    let base = env.template_dir(&name);
    for (file, data) in &pictures {
        if env
            .write_file(&base.join("pictures").join(file), data)
            .is_err()
        {
            return String::new();
        }
    }
    if env
        .write_file(&base.join(TEMPLATE_JSON), dumps_indent(&doc, 1).as_bytes())
        .is_err()
    {
        return String::new();
    }
    name
}

/// `build_gtemplate`: the `.gtemplate` of a saved template: `template.json` (`indent=1`, a
/// final newline) and the pictures it names that exist in the template's `pictures/`.
/// The error is Python's `OSError`: the template could not be read, or is not a template.
pub fn build_gtemplate(name: &str, env: &dyn TemplateEnv) -> io::Result<Vec<u8>> {
    let base = env.template_dir(name);
    let path = base.join(TEMPLATE_JSON);
    let bytes = std::fs::read(&path)?;
    let Some(doc) = read_template_doc(&bytes) else {
        return Err(io::Error::other(format!(
            "{} is not a template",
            path.display()
        )));
    };
    let (doc, refs) = normal_doc_with(&doc, &|d| env.makes_device_photo(d));
    let mut members: Vec<(String, Vec<u8>)> = vec![(
        TEMPLATE_JSON.to_owned(),
        format!(
            "{}
",
            dumps_indent(&doc, 1)
        )
        .into_bytes(),
    )];
    for reference in refs {
        let file = picture_name(&reference);
        if file.is_empty() {
            continue;
        }
        let source = base.join("pictures").join(&file);
        if source.is_file() {
            members.push((format!("pictures/{file}"), std::fs::read(&source)?));
        }
    }
    PackMembers { members }
        .write()
        .map_err(|e| io::Error::other(e.to_string()))
}
