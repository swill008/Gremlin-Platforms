// SPDX-License-Identifier: GPL-3.0-only

//! `whatsnew.list` and `whatsnew.get`: the shipped release notes and found releases.

use super::{bad, flag, Parts, NOTES_DEFAULT};
use gremlin_core::control::{CallError, Code};
use gremlin_ui::{notes, whats_new};
use serde_json::{json, Map, Value};

/// Every listed version, newest first: the shipped notes files and the newer releases a check
/// found (a found release wins when both exist).
fn notes_versions(p: &Parts) -> Vec<(String, Option<gremlin_core::updater::FoundRelease>)> {
    let found = gremlin_ui::update::found_releases();
    let mut all: Vec<(String, Option<gremlin_core::updater::FoundRelease>)> = found
        .into_iter()
        .map(|r| (r.version.clone(), Some(r)))
        .collect();
    for version in whats_new::available_versions(&p.notes_dir) {
        if !all.iter().any(|(v, _)| *v == version) {
            all.push((version, None));
        }
    }
    all.sort_by_key(|(v, _)| std::cmp::Reverse(whats_new::version_key(v)));
    all
}

pub(super) fn whatsnew_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let all = notes_versions(p);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(NOTES_DEFAULT);
    let offset = args
        .get("offset")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0);
    let running = whats_new::version_key(&p.version);
    let shipped_list = whats_new::available_versions(&p.notes_dir);
    let rows: Vec<Value> = all
        .iter()
        .enumerate()
        .skip(offset)
        .take(limit)
        .map(|(index, (version, found))| {
            let shipped = shipped_list.contains(version);
            let date = match found {
                Some(release) => release.date.clone(),
                None => {
                    notes::released_date(&whats_new::read_notes(&p.notes_dir, version), version)
                }
            };
            json!({
                "version": version,
                "date": date.unwrap_or_default(),
                "latest": index == 0,
                "installed": *version == p.version,
                "newer_found": found.is_some()
                    && whats_new::version_key(version).is_some_and(|k| Some(&k) > running.as_ref()),
                "has_notes": shipped || found.as_ref().is_some_and(|r| !r.notes.is_empty()),
            })
        })
        .collect();
    let banner = (p.banner)().unwrap_or_default();
    Ok(json!({
        "current": p.version,
        "versions": rows,
        "total": all.len(),
        "banner": {"shown": !banner.is_empty(), "versions": banner},
    }))
}

pub(super) fn whatsnew_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let version = args
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if whats_new::version_key(version).is_none() {
        return Err(bad("version is dotted numbers, e.g. 2.0.6."));
    }
    let found = gremlin_ui::update::found_releases()
        .into_iter()
        .find(|r| r.version == version);
    let shipped = whats_new::available_versions(&p.notes_dir).contains(&version.to_owned());
    let (text, date) = match (found, shipped) {
        (Some(release), _) => (release.notes.clone(), release.date.clone()),
        (None, true) => {
            let text = whats_new::read_notes(&p.notes_dir, version);
            let date = notes::released_date(&text, version);
            (text, date)
        }
        (None, false) => {
            return Err(CallError::new(
                format!("There are no release notes for {version} (whatsnew.list lists them)."),
                Code::NotFound,
            ))
        }
    };
    let mut answer = json!({
        "version": version,
        "date": date.unwrap_or_default(),
        "text": text,
    });
    if flag(args, "html") {
        answer["html"] = json!(notes::version_html(&text, version));
    }
    Ok(answer)
}
