// SPDX-License-Identifier: GPL-3.0-only

//! The auto-load helpers (Python `get_profile`, `get_profile_with_regex`).

use super::*;

// --- the auto-load helpers (Python `get_profile`, `get_profile_with_regex`) ---

const AUTO_LOADING: (&str, &str, &str) = ("profile", "automation", "entries-auto-loading");

/// The rows of "Auto-load profiles": `(profile path, program or pattern, ticked)`.
fn auto_loading_rows(config: &Config) -> Result<Vec<(String, String, bool)>> {
    let Value::Json(Json::Array(rows)) =
        config.value(AUTO_LOADING.0, AUTO_LOADING.1, AUTO_LOADING.2)?
    else {
        return Err(plumbing("entries-auto-loading is not a list"));
    };
    rows.iter()
        .map(|row| match row.as_array().map(Vec::as_slice) {
            Some([profile, program, ticked, ..]) => {
                Ok((json_text(profile), json_text(program), truthy(ticked)))
            }
            _ => Err(plumbing(
                "an entry of entries-auto-loading has fewer than three items",
            )),
        })
        .collect()
}

fn json_text(value: &Json) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// The profile ticked for exactly this program (Python `get_profile`), or none.
pub fn get_profile(config: &Config, exec_path: &str) -> Result<Option<String>> {
    Ok(auto_loading_rows(config)?
        .into_iter()
        .find(|(_, program, ticked)| *ticked && same_program(program, exec_path))
        .map(|(profile, _, _)| profile))
}

/// The profile for this program: the exact one first, then the first ticked pattern (rows sorted
/// by the pattern in lower case) that matches anywhere in the path, ignoring case (Python
/// `get_profile_with_regex`). A blank row, one that names a real file (exact only) and a pattern
/// that is not valid match nothing.
pub fn get_profile_with_regex(config: &Config, exec_path: &str) -> Result<Option<String>> {
    if let Some(profile) = get_profile(config, exec_path)? {
        log::info!(target: "system", "Found exact match for {exec_path}, returning {profile}");
        return Ok(Some(profile));
    }
    let mut rows = auto_loading_rows(config)?;
    rows.sort_by_key(|(_, program, _)| program.to_lowercase());
    for (profile, pattern, ticked) in rows {
        if !ticked || pattern.trim().is_empty() || Path::new(&pattern).exists() {
            continue;
        }
        let found = match fancy_regex::RegexBuilder::new(&pattern)
            .case_insensitive(true)
            .build()
        {
            Ok(re) => re.is_match(exec_path).unwrap_or(false),
            Err(_) => {
                log::warn!(target: "system", "Auto-load pattern {pattern:?} is not a valid pattern");
                continue;
            }
        };
        if found {
            log::info!(
                target: "system",
                "Found regex match in {pattern} for {exec_path}, returning {profile}"
            );
            return Ok(Some(profile));
        }
    }
    Ok(None)
}
