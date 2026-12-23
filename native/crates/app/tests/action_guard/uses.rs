// SPDX-License-Identifier: GPL-3.0-only

//! The action guard's second half (13 S124, 01 S146): ids that are USED but not declared, spec
//! ids that break the naming pattern, and ids built at run time. It reads the sources only.
//!
//! * `every_used_action_id_is_declared`: the QML and JS of `qml/` and `theme/Gremlin/` run an
//!   action by a literal id (`<window>.act("a.b")`, `Commands.runOwn(owner, "a.b")`, or a literal
//!   that starts with a window's own id prefix such as `"deviceMap."`). Each must be declared: in
//!   the pinned list, built by a computed prefix, or relative to a window's prefix. An id used
//!   but never declared is run by nothing (the control API answers "not found").
//! * `every_spec_id_follows_the_pattern`: a quoted `id:` / `actionId:` / helper-call literal that
//!   is clearly meant as an action id (a dot inside, no blanks) but breaks the pattern is a
//!   failure; before, it was dropped from the declared set without a word.
//! * `every_computed_id_site_names_a_window`: `"prefix." + x` sites (the ids are built at run
//!   time, so the scanner cannot list them). The prefix part is checked: its first part must be a
//!   window with declared ids, or a prefix a declared id contains (a plugin window's relative
//!   ids), or a `_c(...)` id (relative to `deviceMap.`). The suffix part cannot be checked: it
//!   comes from run-time data (a model's rows, the plugin list, the tab list), not from a literal.
//!
//! List the computed sites: `cargo test -p gremlin_app --test action_guard print_computed_id_sites
//! -- --ignored --nocapture`.

use super::*;

/// A literal that was meant as an action id: a dot inside (not last), no blank, quote or `+`.
fn attempts_an_id(lit: &str) -> bool {
    !lit.starts_with('.')
        && !lit.ends_with('.')
        && lit.contains('.')
        && !lit
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '+' | ':' | '(' | ')'))
}

/// Quoted id literals of masked text that are meant as action ids but break the pattern: the
/// `id: "..."` entries of an action list, `actionId: "..."` options and helper-call ids.
fn malformed_ids(masked: &str) -> Vec<(usize, String)> {
    let mut all = spec_ids_all(masked);
    all.extend(option_ids_all(masked));
    all.extend(helper_ids_all(masked));
    all.into_iter()
        .filter(|(_, id)| attempts_an_id(id) && !id_matches_pattern(id))
        .collect()
}

/// Every string literal of masked text, with its line (a literal that ends its line unclosed is
/// skipped).
fn literals(masked: &str) -> Vec<(usize, String)> {
    let b = masked.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if matches!(b[i], b'"' | b'\'' | b'`') {
            let end = string_end(b, i);
            if end > i + 1 && b[end - 1] == b[i] {
                out.push((line_of(masked, i), masked[i + 1..end - 1].to_owned()));
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// Prefix literals that are followed by `+`: `"library.tab." + name`. The flag says the literal
/// is the first argument of `_c(` (a `deviceMap` command id, relative to `deviceMap.`).
fn computed_prefixes(masked: &str) -> Vec<(usize, String, bool)> {
    let b = masked.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'"' {
            i += 1;
            continue;
        }
        let end = string_end(b, i);
        if end > i + 1 && b[end - 1] == b'"' {
            let lit = &masked[i + 1..end - 1];
            let next = masked[end..].trim_start().chars().next();
            let parts_ok = lit.len() > 1
                && lit.ends_with('.')
                && lit[..lit.len() - 1]
                    .split('.')
                    .all(|p| id_matches_pattern(&format!("{p}.x")));
            if parts_ok && next == Some('+') {
                let relative = masked[..i].trim_end().ends_with("_c(");
                out.push((line_of(masked, i), lit.to_owned(), relative));
            }
        }
        i = end.max(i + 1);
    }
    out
}

/// The string literal that is argument number `n` (0 is the first) of every call of `name(`, when
/// the literal stands alone (`"a.b"` followed by `,` or `)`, not `"a." + x`).
fn call_literals(masked: &str, name: &str, n: usize) -> Vec<(usize, String)> {
    let b = masked.as_bytes();
    let call = format!("{name}(");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find(&call) {
        let at = from + p;
        from = at + call.len();
        let before = masked[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let mut i = from;
        let mut depth = 0usize;
        let mut arg = 0usize;
        let mut open = None;
        while i < b.len() {
            match b[i] {
                b'"' | b'\'' | b'`' => {
                    if arg == n && depth == 0 && open.is_none() && b[i] == b'"' {
                        open = Some(i);
                    }
                    i = string_end(b, i).max(i + 1);
                    continue;
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                b',' if depth == 0 => {
                    arg += 1;
                    if arg > n {
                        break;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let Some(q) = open else {
            continue;
        };
        let end = string_end(b, q);
        if end > q + 1 && b[end - 1] == b'"' {
            let next = masked[end..].trim_start().chars().next();
            if matches!(next, Some(',') | Some(')')) {
                out.push((line_of(masked, q), masked[q + 1..end - 1].to_owned()));
            }
        }
    }
    out
}

/// What a program source runs by a literal id, with the line: `act("..")`, `runOwn(owner, "..")`,
/// and (given `own_prefixes`, the window prefixes such as `deviceMap.`) a whole literal that starts
/// with one.
fn used_ids(masked: &str, own_prefixes: &[String]) -> Vec<(usize, String)> {
    let mut out = call_literals(masked, "act", 0);
    out.extend(call_literals(masked, "runOwn", 1));
    for (line, lit) in literals(masked) {
        if own_prefixes.iter().any(|p| lit.starts_with(p.as_str())) {
            out.push((line, lit));
        }
    }
    out.retain(|(_, id)| id_matches_pattern(id));
    out.sort();
    out.dedup();
    out
}

/// The program's own sources (`qml/` and `theme/Gremlin/`), not the plugins' and the action
/// editors': a plugin window's acts are relative to its own `plugin.<name>.` key.
fn own_sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for ext in ["qml", "js"] {
        for f in files(ext) {
            let rel = shown(&f);
            if rel.starts_with("qml/") || rel.starts_with("theme/") {
                let text = fs::read_to_string(&f).unwrap_or_default();
                out.push((rel, mask_comments(&text)));
            }
        }
    }
    out
}

/// The first parts of the declared ids: the windows.
fn windows(declared: &BTreeSet<String>) -> BTreeSet<String> {
    declared
        .iter()
        .filter_map(|i| i.split('.').next())
        .map(str::to_owned)
        .collect()
}

/// Window prefixes a window builds its ids from: `"deviceMap."` and the like (one part).
fn own_prefixes(sites: &[(usize, String, bool)], windows: &BTreeSet<String>) -> Vec<String> {
    let mut out: Vec<String> = sites
        .iter()
        .filter(|(_, p, rel)| {
            !rel && p.matches('.').count() == 1 && windows.contains(&p[..p.len() - 1])
        })
        .map(|(_, p, _)| p.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Is a used id declared? Declared literally; or built by a computed prefix of two or more parts
/// (`library.tab.` + name); or a window prefix plus a declared rest (the guard pins some
/// `deviceMap.` ids without the prefix, as the helper adds it); or relative to a window prefix
/// (`act("edit.copy")` in a `deviceMap` window); or a `_c("...")` command id.
fn is_declared(
    id: &str,
    declared: &BTreeSet<String>,
    prefixes: &[String],
    deep: &[String],
    commands: &BTreeSet<String>,
) -> bool {
    if declared.contains(id)
        || commands.contains(id)
        || deep.iter().any(|p| id.starts_with(p.as_str()))
    {
        return true;
    }
    prefixes.iter().any(|p| {
        id.strip_prefix(p.as_str())
            .is_some_and(|rest| declared.contains(rest) || commands.contains(rest))
            || declared.contains(&format!("{p}{id}"))
    })
}

/// The used ids that nothing declares: (file:line, id).
fn undeclared_uses(
    sources: &[(String, String)],
    declared: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let wins = windows(declared);
    let mut sites = Vec::new();
    let mut commands = BTreeSet::new();
    for (_, masked) in sources {
        sites.extend(computed_prefixes(masked));
        commands.extend(call_literals(masked, "_c", 0).into_iter().map(|(_, id)| id));
    }
    let prefixes = own_prefixes(&sites, &wins);
    let deep: Vec<String> = sites
        .iter()
        .filter(|(_, p, rel)| !rel && p.matches('.').count() > 1)
        .map(|(_, p, _)| p.clone())
        .collect();
    let mut bad = Vec::new();
    for (rel, masked) in sources {
        for (line, id) in used_ids(masked, &prefixes) {
            if !is_declared(&id, declared, &prefixes, &deep, &commands) {
                bad.push((format!("{rel}:{line}"), id));
            }
        }
    }
    bad
}

/// Computed sites whose prefix names nothing: (file:line, prefix).
fn unnamed_prefix_sites(
    sources: &[(String, String)],
    declared: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let wins = windows(declared);
    let mut bad = Vec::new();
    for (rel, masked) in sources {
        for (line, prefix, relative) in computed_prefixes(masked) {
            let first = prefix.split('.').next().unwrap_or("");
            let named = if relative {
                wins.contains("deviceMap")
            } else {
                wins.contains(first)
                    || declared
                        .iter()
                        .any(|d| d.starts_with(&prefix) || d.contains(&format!(".{prefix}")))
            };
            if !named {
                bad.push((format!("{rel}:{line}"), prefix));
            }
        }
    }
    bad
}

#[test]
fn every_used_action_id_is_declared() {
    let bad = undeclared_uses(&own_sources(), &declared_ids());
    assert!(
        bad.is_empty(),
        "{} action id(s) are run by a literal id that no window declares (13 S124). Declare \
         the id in the window's action list, or correct the name:\n{}",
        bad.len(),
        bad.iter()
            .map(|(at, id)| format!("{at} '{id}'"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_spec_id_follows_the_pattern() {
    let mut bad = Vec::new();
    for ext in ["qml", "js"] {
        for f in files(ext) {
            let text = fs::read_to_string(&f).unwrap_or_default();
            for (line, id) in malformed_ids(&mask_comments(&text)) {
                bad.push(format!("{}:{line} '{id}'", shown(&f)));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "action ids must be <window>.<verb>[.<object>] in lower camelCase (13 S120); these \
         were dropped from the declared set unseen:\n{}",
        bad.join("\n")
    );
}

#[test]
fn every_computed_id_site_names_a_window() {
    let mut sources = own_sources();
    for ext in ["qml", "js"] {
        for f in files(ext) {
            let rel = shown(&f);
            if !(rel.starts_with("qml/") || rel.starts_with("theme/")) {
                let text = fs::read_to_string(&f).unwrap_or_default();
                sources.push((rel, mask_comments(&text)));
            }
        }
    }
    let bad = unnamed_prefix_sites(&sources, &declared_ids());
    assert!(
        bad.is_empty(),
        "an action id is built from a prefix that names no window (13 S124); the suffix part \
         comes from run-time data and is not checked:\n{}",
        bad.iter()
            .map(|(at, p)| format!("{at} '{p}'"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Prints every computed-id site: file:line and the prefix.
#[test]
#[ignore = "a tool: prints the computed action id sites"]
fn print_computed_id_sites() {
    for ext in ["qml", "js"] {
        for f in files(ext) {
            let text = fs::read_to_string(&f).unwrap_or_default();
            for (line, prefix, relative) in computed_prefixes(&mask_comments(&text)) {
                let tag = if relative {
                    " (relative to deviceMap.)"
                } else {
                    ""
                };
                println!("{}:{line} {prefix}{tag}", shown(&f));
            }
        }
    }
}

// ---- Self-tests: each check fails on a planted bad case --------------------------------------

#[cfg(test)]
mod fixtures {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| (*s).to_owned()).collect()
    }

    fn src(text: &str) -> Vec<(String, String)> {
        vec![("qml/A.qml".to_owned(), mask_comments(text))]
    }

    /// Fails on the old code: an id used but never declared passed unseen.
    #[test]
    fn a_used_id_nobody_declares_is_found() {
        let declared = set(&["library.add", "library.delete"]);
        let bad = undeclared_uses(&src("Item { onX: win.act(\"library.remove\") }"), &declared);
        assert_eq!(
            bad,
            vec![("qml/A.qml:1".to_owned(), "library.remove".to_owned())]
        );
        let bad = undeclared_uses(
            &src("Item { onX: Commands.runOwn(_actions, \"library.remove\", {}) }"),
            &declared,
        );
        assert_eq!(bad.len(), 1);
        assert!(
            undeclared_uses(&src("Item { onX: win.act(\"library.add\") }"), &declared).is_empty()
        );
    }

    #[test]
    fn a_used_id_with_a_window_prefix_is_found_and_a_relative_one_resolves() {
        let declared = set(&["deviceMap.edit.copy", "item.set"]);
        let text = "Item {\n a: \"deviceMap.\" + id\n b: \"deviceMap.item.set\"\n c: \"deviceMap.item.nope\"\n d: ed.act(\"edit.copy\")\n}";
        let bad = undeclared_uses(&src(text), &declared);
        assert_eq!(
            bad,
            vec![("qml/A.qml:4".to_owned(), "deviceMap.item.nope".to_owned())]
        );
    }

    #[test]
    fn a_computed_prefix_of_two_parts_declares_what_it_builds_and_a_command_id_resolves() {
        let declared = set(&["library.add"]);
        let text = "Item { a: \"library.tab.\" + n\n b: act(\"library.tab.compare\")\n c: x.act(\"leader.go\")\n d: _c(\"leader.go\", 1) }";
        let bad = undeclared_uses(&src(text), &declared);
        assert!(bad.is_empty(), "{bad:?}");
    }

    /// Fails on the old code: a spec id that broke the pattern was dropped without a word.
    #[test]
    fn a_malformed_spec_id_is_found() {
        let t = "[ { id: \"library.Add-x\", text: 1 }, { id: \"library.ok\" } ]";
        let bad = malformed_ids(&mask_comments(t));
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].1, "library.Add-x");
        let opt = malformed_ids("{ actionId: \"main.bad_id\" }");
        assert_eq!(opt.len(), 1);
        let helper =
            "function a(id, text) { return {} }\n a(\"main.Bad\", 1)\n a(\"main.good\", 1)";
        let bad = malformed_ids(&mask_comments(helper));
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].1, "main.Bad");
        // a prefix, a plain word and a sentence are not ids
        assert!(
            malformed_ids("{ id: \"main\" } { id: \"deviceMap.\" } { id: \"a b.c\" }").is_empty()
        );
    }

    /// Fails on the old code: a computed prefix was never looked at.
    #[test]
    fn a_computed_prefix_that_names_no_window_is_found() {
        let declared = set(&[
            "library.add",
            "plugin.x.keybinds.menu.a",
            "deviceMap.edit.copy",
        ]);
        let text = "Item { a: \"libary.tab.\" + n\n b: \"library.tab.\" + n\n c: act(\"keybinds.menu.\" + k)\n d: _c(\"align.\" + k) }";
        let bad = unnamed_prefix_sites(&src(text), &declared);
        assert_eq!(
            bad,
            vec![("qml/A.qml:1".to_owned(), "libary.tab.".to_owned())]
        );
    }

    #[test]
    fn computed_prefixes_are_listed_with_their_lines() {
        let sites = computed_prefixes(
            "a\n x: \"deviceMap.\" + id\n y: \"plain.id\"\n z: _c(\"draw.\" + k)",
        );
        assert_eq!(
            sites,
            vec![
                (2, "deviceMap.".to_owned(), false),
                (4, "draw.".to_owned(), true)
            ]
        );
    }
}
