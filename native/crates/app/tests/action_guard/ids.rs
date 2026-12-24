// SPDX-License-Identifier: GPL-3.0-only

//! The action guard's id readers (13 S120, S124, S127): how a declared action id is found in the
//! QML and JS sources, and the naming pattern. Moved out of `action_guard.rs` (the size limit,
//! 1,500 lines) with the readers of the ids that a helper, a command table or a page key builds:
//!
//! * `option_ids`: `{ actionId: "a.b" }` object literals (menu rows built in code).
//! * `helper_ids`: `NAME("a.b", ...)` calls of a helper `function NAME(id, ...)`; a helper that adds
//!   a window prefix (`a(id)` writes `id: "deviceMap." + id`) declares the prefixed id.
//! * `spec_ids`: `id: "a.b"` spec literals; `js_ids` adds a command table's ids (`row_list_ids`).
//! * `key_ids`: the specs `standardActions(page, key, o)` writes for each page key it is given.
//! * `bound_ids`: the literals of a `...ActionId` property that chooses between ids.

use super::*;

/// Ids named in a code object literal, `{ actionId: "a.b.c", ... }`: the options of a
/// `MenuModel.action(...)` row built in code (15 S51's keybinds menu rows, the command menu).
pub fn option_ids_all(masked: &str) -> Vec<(usize, String)> {
    let key = "actionId:";
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find(key) {
        let at = from + p;
        from = at + key.len();
        let before = masked[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let Some(body) = masked[from..].trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some(end) = body.find('"') {
            let id = &body[..end];
            out.push((line_of(masked, at), id.to_owned()));
        }
    }
    out
}

/// The ids of `option_ids_all` that follow the pattern (a clearly malformed one is reported by
/// `every_spec_id_follows_the_pattern`).
pub fn option_ids(masked: &str) -> Vec<(usize, String)> {
    option_ids_all(masked)
        .into_iter()
        .filter(|(_, id)| id_matches_pattern(id))
        .collect()
}

/// The ids of `helper_ids_all` that follow the pattern (a clearly malformed one is reported by
/// `every_spec_id_follows_the_pattern`).
pub fn helper_ids(masked: &str) -> Vec<(usize, String)> {
    helper_ids_all(masked)
        .into_iter()
        .filter(|(_, id)| id_matches_pattern(id))
        .collect()
}

/// S120: `<window>.<verb>[.<object>]`, every part lower camelCase (`^[a-z][A-Za-z0-9]*$`), at
/// least two parts.
pub fn id_matches_pattern(id: &str) -> bool {
    let parts: Vec<&str> = id.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            p.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && p.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// JS spec ids: `id: "a.b.c"` string literals that follow the pattern, and the ids of a command
/// table (`row_list_ids`).
pub fn js_ids(text: &str) -> Vec<String> {
    let masked = mask_comments(text);
    let mut ids: Vec<String> = spec_ids(&masked).into_iter().map(|(_, id)| id).collect();
    ids.extend(row_list_ids(&masked).into_iter().map(|(_, id)| id));
    ids.extend(press_ids(&masked).into_iter().map(|(_, id)| id));
    ids
}

/// `id: "a.b.c"` literals of already masked text, with their lines. A QML window declares
/// its actions as a list of these (`Commands.defineActions(_actions, [ { id: "x.y", ... } ])`);
/// an action no control carries (a text box, set by the control API only) has no `actionId`.
pub fn spec_ids_all(masked: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find("id") {
        let at = from + p;
        from = at + 2;
        let before = masked[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let rest = masked[from..].trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        let rest = rest.trim_start();
        if let Some(body) = rest.strip_prefix('"') {
            if let Some(end) = body.find('"') {
                if !is_spec_object(masked, at) {
                    continue;
                }
                out.push((line_of(masked, at), body[..end].to_owned()));
            }
        }
    }
    out
}

/// `ActionKinds.press("a.b.c", ...)` first-argument literals: the declaration of an action a form
/// registers in code (`ActionKinds.attach(item, key, [ ... ])`).
pub fn press_ids(masked: &str) -> Vec<(usize, String)> {
    call_literals(masked, "ActionKinds.press", 0)
        .into_iter()
        .filter(|(_, id)| id_matches_pattern(id))
        .collect()
}

/// Does the object literal around the `id:` at `at` have the form of a spec? A spec (a declared
/// action or a registry row) has `text`, `run` or `kind` as a key of its own; a call to run
/// (`{ id: "box.add", args: { ... } }`, what a drag answers to `act`) has only `id` and `args`.
fn is_spec_object(masked: &str, at: usize) -> bool {
    let b = masked.as_bytes();
    let mut depth = 0usize;
    let mut open = None;
    for i in (0..at).rev() {
        match b[i] {
            b'}' | b']' | b')' => depth += 1,
            b'{' | b'[' | b'(' => {
                if depth == 0 {
                    open = (b[i] == b'{').then_some(i);
                    break;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    let Some(open) = open else {
        return true; // not in an object literal: not a call descriptor
    };
    let Some(close) = match_brace(b, open) else {
        return true;
    };
    let mut depth = 0usize;
    let mut i = open;
    while i < close {
        match b[i] {
            b'"' | b'\'' | b'`' => {
                i = string_end(b, i).max(i + 1);
                continue;
            }
            b'{' | b'[' | b'(' => depth += 1,
            b'}' | b']' | b')' => depth = depth.saturating_sub(1),
            c if depth == 1 && c.is_ascii_lowercase() && !is_word_byte(b[i - 1]) => {
                let w = i + masked[i..]
                    .bytes()
                    .take_while(|x| x.is_ascii_alphanumeric())
                    .count();
                let key = &masked[i..w];
                if masked[w..].starts_with(':') && ["text", "run", "kind"].contains(&key) {
                    return true;
                }
                i = w;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'.'
}

/// The ids of `spec_ids_all` that follow the pattern (a clearly malformed one is reported by
/// `every_spec_id_follows_the_pattern`).
pub fn spec_ids(masked: &str) -> Vec<(usize, String)> {
    spec_ids_all(masked)
        .into_iter()
        .filter(|(_, id)| id_matches_pattern(id))
        .collect()
}

/// The string literal that is argument number `n` (0 is the first) of every call of `name(`, when
/// the literal stands alone (`"a.b"` followed by `,` or `)`, not `"a." + x`).
pub fn call_literals(masked: &str, name: &str, n: usize) -> Vec<(usize, String)> {
    let b = masked.as_bytes();
    let call = format!("{name}(");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find(&call) {
        let at = from + p;
        from = at + call.len();
        // `xact(` and `_act(` are not `act(`. A name that starts with `_` (`_act`) may follow `_`.
        let before = masked[..at].chars().next_back();
        let joins = |c: char| c.is_alphanumeric() || (c == '_' && !name.starts_with('_'));
        if before.is_some_and(joins) {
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

// ---- Ids built by a helper, a command table or a page key (13 S120, S124, S127) ---------------

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_word)
}

/// A JS function found in masked text: its name, its parameters (as written) and its body.
pub struct Func {
    pub name: String,
    pub params: Vec<String>,
    pub body: String,
}

impl Func {
    /// The first parameter as written (empty when there is none).
    pub fn first(&self) -> &str {
        self.params.first().map_or("", String::as_str)
    }
}

/// Every `function NAME(params) { body }` of masked text, nested ones too (an anonymous
/// function has no name and is skipped).
pub fn functions(masked: &str) -> Vec<Func> {
    let b = masked.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find("function ") {
        let at = from + p + 9;
        from = at;
        let mut i = at;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        let name = &masked[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if name.is_empty() || b.get(i) != Some(&b'(') {
            continue;
        }
        let Some(rel) = masked[i..].find(')') else {
            continue;
        };
        let close = i + rel;
        let params: Vec<String> = masked[i + 1..close]
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect();
        let mut j = close + 1;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        let body = if b.get(j) == Some(&b'{') {
            match_brace(b, j)
                .map(|e| masked[j + 1..e].to_owned())
                .unwrap_or_default()
        } else {
            String::new()
        };
        out.push(Func {
            name: name.to_owned(),
            params,
            body,
        });
    }
    out
}

/// The `"prefix." + param` a function body builds (the prefix parts follow the id pattern), and
/// the text before the opening quote.
fn param_prefix<'a>(body: &'a str, param: &str) -> Option<(String, &'a str)> {
    let mut from = 0;
    while let Some(p) = body[from..].find('+') {
        let at = from + p;
        from = at + 1;
        let Some(after) = body[from..].trim_start().strip_prefix(param) else {
            continue;
        };
        if after.chars().next().is_some_and(|c| is_word(c) || c == '.') {
            continue;
        }
        let Some(left) = body[..at].trim_end().strip_suffix('"') else {
            continue;
        };
        let Some(open) = left.rfind('"') else {
            continue;
        };
        let lit = &left[open + 1..];
        let parts_ok = lit.len() > 1
            && lit.ends_with('.')
            && lit[..lit.len() - 1]
                .split('.')
                .all(|q| id_matches_pattern(&format!("{q}.x")));
        if parts_ok {
            return Some((lit.to_owned(), left[..open].trim_end()));
        }
    }
    None
}

/// A helper that declares ids under a window prefix.
pub struct Prefixed {
    pub name: String,
    pub prefix: String,
    /// The helper writes the spec itself (`{ id: "deviceMap." + id }`); not only passes the
    /// prefixed id on to a plain helper.
    pub direct: bool,
}

/// The helpers of `fns` that declare ids under a prefix: `function a(id, ...)` whose body builds
/// `id: "deviceMap." + id` (the call `a("item.set")` declares `deviceMap.item.set`), or whose body
/// passes `"library.tab." + name` to a plain helper (`function _plain(id, ...)`). A function that
/// only RUNS an id (`act(id)` calling `runOwn(owner, "printExport." + id)`) is neither.
pub fn prefixed_helpers(fns: &[Func]) -> Vec<Prefixed> {
    let plain: Vec<&str> = fns
        .iter()
        .filter(|f| f.first() == "id" && param_prefix(&f.body, "id").is_none())
        .map(|f| f.name.as_str())
        .collect();
    let mut out = Vec::new();
    for f in fns {
        let param = f.first();
        if !is_name(param) {
            continue;
        }
        let Some((prefix, before)) = param_prefix(&f.body, param) else {
            continue;
        };
        let direct = before.ends_with("id:");
        let via = before.strip_suffix('(').is_some_and(|head| {
            let tail: String = head
                .chars()
                .rev()
                .take_while(|c| is_word(*c))
                .collect::<Vec<char>>()
                .into_iter()
                .rev()
                .collect();
            plain.contains(&tail.as_str())
        });
        if direct || via {
            out.push(Prefixed {
                name: f.name.clone(),
                prefix,
                direct,
            });
        }
    }
    out
}

/// A function body that hands its `id` on to a runner (`canvas.act(id, args)`): a runner declares
/// nothing, its calls are uses (the window adds its prefix when it runs them).
fn runs_id(body: &str) -> bool {
    ["act(id", "_act(id", "runAction(id", "_do(id"]
        .iter()
        .any(|k| body.contains(k))
}

/// Ids declared through a helper function (to-do 219): a file defines `function NAME(id, ...)`
/// that builds an action spec, and its calls pass the id as a literal first argument
/// (`NAME("library.page.accept", ...)`). The helper's own id parameter is not a literal. A helper
/// that adds a window prefix (`prefixed_helpers`) declares the prefixed id: `a("item.set")` in
/// the Device Map's action list declares `deviceMap.item.set`.
pub fn helper_ids_all(masked: &str) -> Vec<(usize, String)> {
    let fns = functions(masked);
    let mut helpers: Vec<(String, String)> = prefixed_helpers(&fns)
        .into_iter()
        .map(|h| (h.name, h.prefix))
        .collect();
    for f in &fns {
        if f.first() == "id" && param_prefix(&f.body, "id").is_none() && !runs_id(&f.body) {
            helpers.push((f.name.clone(), String::new()));
        }
    }
    let mut out = Vec::new();
    for (name, prefix) in helpers {
        let mut from = 0;
        while let Some(p) = masked[from..].find(&name) {
            let at = from + p;
            from = at + name.len();
            let before = masked[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let Some(args) = masked[from..].strip_prefix('(') else {
                continue;
            };
            let Some(body) = args.trim_start().strip_prefix('"') else {
                continue;
            };
            if let Some(end) = body.find('"') {
                let id = &body[..end];
                out.push((line_of(masked, at), format!("{prefix}{id}")));
            }
        }
    }
    out
}

/// The first argument of every call of `name(`, in the three forms a command table uses: a whole
/// literal (`"stopDrawing"`), a literal and a list row (`"draw." + _SHAPES[i][0]`), or a list row
/// alone (`_EDIT[j][0]`): (line, literal part, list name).
fn first_arg_forms(masked: &str, name: &str) -> Vec<(usize, String, Option<String>)> {
    let call = format!("{name}(");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find(&call) {
        let at = from + p;
        from = at + call.len();
        if masked[..at]
            .chars()
            .next_back()
            .is_some_and(|c| is_word(c) || c == '.')
        {
            continue;
        }
        let args = masked[from..].trim_start();
        let (lit, rest) = match args.strip_prefix('"') {
            Some(body) => {
                let Some(end) = body.find('"') else {
                    continue;
                };
                let rest = body[end + 1..].trim_start();
                match rest.strip_prefix('+') {
                    Some(r) => (body[..end].to_owned(), r.trim_start()),
                    None if rest.starts_with(',') || rest.starts_with(')') => {
                        out.push((line_of(masked, at), body[..end].to_owned(), None));
                        continue;
                    }
                    None => continue,
                }
            }
            None => (String::new(), args),
        };
        let list: String = rest.chars().take_while(|c| is_word(*c)).collect();
        if !list.is_empty() && rest[list.len()..].starts_with('[') {
            out.push((line_of(masked, at), lit, Some(list)));
        }
    }
    out
}

/// The first element of each row of `var NAME = [[...], [...]]` (the strings the table is built
/// from).
fn list_firsts(masked: &str, name: &str) -> Vec<String> {
    let key = format!("var {name} =");
    let Some(p) = masked.find(&key) else {
        return Vec::new();
    };
    let start = p + key.len();
    let rest = &masked[start..];
    let lead = rest.len() - rest.trim_start().len();
    if !rest[lead..].starts_with('[') {
        return Vec::new();
    }
    let b = masked.as_bytes();
    let mut i = start + lead;
    let mut depth = 0usize;
    let mut out = Vec::new();
    while i < b.len() {
        match b[i] {
            b'"' | b'\'' | b'`' => {
                i = string_end(b, i).max(i + 1);
                continue;
            }
            b'[' => {
                depth += 1;
                if depth == 2 {
                    if let Some(body) = masked[i + 1..].trim_start().strip_prefix('"') {
                        if let Some(end) = body.find('"') {
                            out.push(body[..end].to_owned());
                        }
                    }
                }
            }
            b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The ids of a command table (`qml/rig_commands.js`): a file with a helper that writes the
/// specs under a prefix (`add(id, ...)`: `id: "deviceMap." + id`) and row builders
/// (`function _c(id, ...)` returning `{ id: id, ... }`) feeds each row through that helper. The
/// ids are the prefix plus the rows' ids: `_c("stopDrawing", ...)`, `_c("draw." + _SHAPES[i][0],
/// ...)` (one per row of the `_SHAPES` list) and `add(_EDIT[j][0], ...)` (one per row of `_EDIT`).
/// The suffixes are read from the lists in the file itself.
pub fn row_list_ids(masked: &str) -> Vec<(usize, String)> {
    let fns = functions(masked);
    let helpers = prefixed_helpers(&fns);
    let Some(adder) = helpers.iter().find(|h| h.direct) else {
        return Vec::new();
    };
    let mut names: Vec<&str> = fns
        .iter()
        .filter(|f| is_name(f.first()) && f.body.contains(&format!("id: {}", f.first())))
        .map(|f| f.name.as_str())
        .collect();
    names.push(adder.name.as_str());
    let mut out = Vec::new();
    for name in names {
        for (line, lit, list) in first_arg_forms(masked, name) {
            let rows: Vec<String> = match list {
                Some(l) => list_firsts(masked, &l)
                    .into_iter()
                    .map(|f| format!("{lit}{f}"))
                    .collect(),
                None => vec![lit],
            };
            for row in rows {
                let id = format!("{}{row}", adder.prefix);
                if id_matches_pattern(&id) {
                    out.push((line, id));
                }
            }
        }
    }
    out
}

/// What a function body declares for its parameter `param`: the suffixes of `id: param + ".x"`.
fn param_suffixes(body: &str, param: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = body[from..].find("id") {
        let at = from + p;
        from = at + 2;
        if body[..at]
            .chars()
            .next_back()
            .is_some_and(|c| is_word(c) || c == '.')
        {
            continue;
        }
        let Some(rest) = body[from..].trim_start().strip_prefix(':') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix(param) else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('+') else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some(end) = rest.find('"') {
            let suffix = &rest[..end];
            if suffix.starts_with('.') && id_matches_pattern(&format!("k{suffix}")) {
                out.push(suffix.to_owned());
            }
        }
    }
    out
}

/// The functions that declare specs under a key they are given: (name, the key's parameter
/// number, the suffixes). `standardActions(page, key, o)` and `findActions(key, bar)` of
/// `qml/control_menu.js` write `id: key + ".select"` and the like for each list page.
pub fn key_functions(masked: &str) -> Vec<(String, usize, Vec<String>)> {
    let mut out = Vec::new();
    for f in functions(masked) {
        for (n, param) in f.params.iter().enumerate() {
            if !is_name(param) {
                continue;
            }
            let suffixes = param_suffixes(&f.body, param);
            if !suffixes.is_empty() {
                out.push((f.name.clone(), n, suffixes));
            }
        }
    }
    out
}

/// The ids those functions declare: each call anywhere in `sources` (masked texts) that passes the
/// key as a literal (`ControlMenu.standardActions(_root, "bindings", {...})`) declares the key
/// plus every suffix (`bindings.select`, `bindings.row.toggle` ...).
pub fn key_ids(sources: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for masked in sources {
        for (name, n, suffixes) in key_functions(masked) {
            for other in sources {
                for (_, key) in call_literals(other, &name, n) {
                    for s in &suffixes {
                        let id = format!("{key}{s}");
                        if id_matches_pattern(&id) {
                            out.push(id);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Ids a QML property holds as a choice: `property string _confirmActionId: _mode === "ask" ?
/// "message.save" : ... "message.ok"` (the property's name ends in `ActionId`; its value may run
/// on over lines that start with `?`, `:` or `+`). Every literal of the value that follows the
/// pattern is a declared id.
pub fn bound_ids(masked: &str) -> Vec<(usize, String)> {
    let key = "ActionId:";
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = masked[from..].find(key) {
        let at = from + p;
        from = at + key.len();
        let line_start = masked[..at].rfind('\n').map_or(0, |n| n + 1);
        let head = &masked[line_start..at];
        if !head.contains("property string ") || head.ends_with(' ') {
            continue;
        }
        let mut expr = String::new();
        let mut rest = &masked[from..];
        loop {
            let (line, tail) = rest.split_once('\n').unwrap_or((rest, ""));
            expr.push_str(line);
            expr.push(' ');
            if !tail.trim_start().starts_with(['?', ':', '+']) {
                break;
            }
            rest = tail;
        }
        let b = expr.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'"' {
                let end = string_end(b, i);
                if end > i + 1 && b[end - 1] == b'"' {
                    let lit = &expr[i + 1..end - 1];
                    if id_matches_pattern(lit) {
                        out.push((line_of(masked, at), lit.to_owned()));
                    }
                }
                i = end.max(i + 1);
            } else {
                i += 1;
            }
        }
    }
    out
}

// ---- Self-tests: each fails on the old reader ---------------------------------------------------

#[cfg(test)]
mod fixtures {
    use super::*;

    fn ids(found: Vec<(usize, String)>) -> Vec<String> {
        let mut v: Vec<String> = found.into_iter().map(|(_, id)| id).collect();
        v.sort();
        v
    }

    /// Fails on the old reader: `a("item.set")` was pinned as the bare `item.set`, a false
    /// window `item`; the control API's id is `deviceMap.item.set`.
    #[test]
    fn a_helper_that_adds_a_window_prefix_declares_the_prefixed_id() {
        let t = "function a(id, text) { var s = { id: \"deviceMap.\" + id, text: text }\n return s }\n a(\"item.set\", 1)\n a(\"edit.pasteHere\", 2)";
        assert_eq!(
            ids(helper_ids(&mask_comments(t))),
            vec!["deviceMap.edit.pasteHere", "deviceMap.item.set"]
        );
        // a helper without a prefix still declares the id as written
        let plain = "function a(id, text) { return { id: id } }\n a(\"main.go\", 1)";
        assert_eq!(ids(helper_ids(&mask_comments(plain))), vec!["main.go"]);
    }

    /// Fails on the old reader: `_tabAction("map")` (a prefix handed to a plain helper) declared
    /// nothing.
    #[test]
    fn a_prefix_handed_to_a_plain_helper_declares_the_prefixed_id() {
        let t = "function _plain(id, text) { return { id: id } }\nfunction _tab(name, text) { return _plain(\"library.tab.\" + name, text) }\n_tab(\"overview\", 1)\n_tab(\"map\", 2)";
        assert_eq!(
            ids(helper_ids(&mask_comments(t))),
            vec!["library.tab.map", "library.tab.overview"]
        );
    }

    /// A function that only RUNS an id adds a prefix too, but declares nothing.
    #[test]
    fn a_function_that_runs_a_prefixed_id_declares_nothing() {
        let t = "function act(id, args) { return Commands.runOwn(_actions, \"printExport.\" + id, args) }\n act(\"area.move\")";
        assert!(helper_ids(&mask_comments(t)).is_empty());
        assert!(prefixed_helpers(&functions(&mask_comments(t))).is_empty());
    }

    /// Fails on the old reader: the ids of a command table (`rig_commands.js`) were not found.
    #[test]
    fn a_command_table_declares_its_literal_and_listed_ids() {
        let t = "var _L = [[\"rect\", \"R\"], [\"ellipse\", \"E\"]]\nvar _E = [[\"edit.cut\", \"Cut\", \"Ctrl+X\"]]\nfunction _c(id, menu) { return { id: id, menu: menu } }\nfunction list() { var o = []\n o.push(_c(\"stopDrawing\", \"I\"))\n o.push(_c(\"draw.\" + _L[i][0], \"I\"))\n o.push(_c(\"-\", \"I\"))\n return o }\nfunction actions() { function add(id, text) { var s = { id: \"deviceMap.\" + id, text: text }\n return s }\n add(_E[j][0], 1) }";
        assert_eq!(
            ids(row_list_ids(&mask_comments(t))),
            vec![
                "deviceMap.draw.ellipse",
                "deviceMap.draw.rect",
                "deviceMap.edit.cut",
                "deviceMap.stopDrawing"
            ]
        );
        assert_eq!(
            js_ids(t).len(),
            4,
            "js_ids carries the table's ids to the pinned list"
        );
        // no helper that writes the specs under a prefix: not a command table
        let no_table = "function _c(id, m) { return { id: id } }\n _c(\"a.b\", 1)";
        assert!(row_list_ids(&mask_comments(no_table)).is_empty());
    }

    /// Fails on the old reader: `bindings.select` (tests and the API reference use it) was
    /// built as `key + ".select"` and never pinned.
    #[test]
    fn a_function_that_declares_specs_under_a_key_declares_them_for_every_key_it_is_given() {
        let def = "function std(page, key, o) { return [ { id: key + \".select\", text: 1 },\n { id: key + \".row.toggle\", text: 2 } ] }";
        let calls = "var s = std(_root, \"bindings\", {})\nvar t = std(_r, \"osc\", {})\nvar u = std(_r, name, {})";
        let sources = vec![mask_comments(def), mask_comments(calls)];
        let mut found = key_ids(&sources);
        found.sort();
        assert_eq!(
            found,
            vec![
                "bindings.row.toggle",
                "bindings.select",
                "osc.row.toggle",
                "osc.select"
            ]
        );
        // a key that is a variable is not a literal: nothing is declared for it
        assert!(key_ids(&[mask_comments(def), mask_comments("std(_r, name, {})")]).is_empty());
    }

    /// Fails on the old reader: a form that declares its action only in `ActionKinds.attach(...)`
    /// (no control carries the id) dropped the id from the pinned list.
    #[test]
    fn an_action_kinds_press_declares_its_id() {
        let t = "Component.onCompleted: ActionKinds.attach(_root, \"mergeAxis\", [\n    ActionKinds.press(\"editor.mergeAxis.set.axis.first\", \"First axis\",\n        function(n, a) { n.go() },\n        { args: _root.axisArgs }),\n])";
        assert_eq!(
            ids(press_ids(&mask_comments(t))),
            vec!["editor.mergeAxis.set.axis.first"]
        );
        // also through the scanner's own list: a form with no control that carries the id
        assert!(js_ids(t).contains(&"editor.mergeAxis.set.axis.first".to_owned()));
    }

    /// Fails on the old reader: a call to run, `{ id: "box.add", args: { ... } }` (what a drag
    /// answers to `act`), and a runner, `_run("box.delete", ...)` (the window adds `flowEditor.`
    /// when it runs them), were read as declared bare ids.
    #[test]
    fn a_call_to_run_and_a_runner_declare_nothing() {
        let t = "function _run(id, args) { return function() { _menu.canvas.act(id, args) } }\n_run(\"box.delete\", { box: 1 })\nvar c = { id: \"box.add\", args: { kind: tag } }";
        let m = mask_comments(t);
        assert!(
            helper_ids(&m).is_empty() && spec_ids(&m).is_empty(),
            "{:?} {:?}",
            helper_ids(&m),
            spec_ids(&m)
        );
    }

    /// The rule above keys on the form of the object, not on `args:`: a real spec still declares
    /// its id with object args, with list args, or in a list passed to `defineActions`; a plain
    /// helper that writes its id into a spec still declares the ids of its calls.
    #[test]
    fn a_spec_with_object_args_and_a_spec_building_helper_still_declare() {
        let t = "Commands.defineActions(_a, [\n  { id: \"x.one\", text: \"One\", args: { n: 1 } },\n  { args: { n: 2 }, id: \"x.two\", run: f },\n  { id: \"page.home\", kind: \"page\", args: [] },\n  { id: \"x.three\", args: { n: 3 }, text: \"Three\" } ])";
        assert_eq!(
            ids(spec_ids(&mask_comments(t))),
            vec!["page.home", "x.one", "x.three", "x.two"]
        );
        let h = "function _plain(id, text) { return { id: id, text: text } }\n_plain(\"a.b\", 1)";
        assert_eq!(ids(helper_ids(&mask_comments(h))), vec!["a.b"]);
    }

    /// Fails on the old reader: `message.save` sat in a conditional the guard never read.
    #[test]
    fn a_property_that_chooses_between_ids_declares_each() {
        let t = "Item {\n    readonly property string _confirmActionId: _mode === \"ask\" ? \"message.save\"\n        : _mode === \"result\" ? \"message.ok\" : \"message.yes\"\n    property string undoActionId: \"\"\n    property string label: \"a.b\"\n}";
        assert_eq!(
            ids(bound_ids(&mask_comments(t))),
            vec!["message.ok", "message.save", "message.yes"]
        );
    }
}
