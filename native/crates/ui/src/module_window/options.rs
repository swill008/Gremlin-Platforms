// SPDX-License-Identifier: GPL-3.0-only

//! Home's saved option strings and the small rules they use: Python's own text and number
//! rules, the hidden / order / stack / size options, and carrying a renamed card's layout.

use super::*;

/// `str(value or "")` for an option's value.
pub(super) fn text_or_empty(value: &Value) -> String {
    if !truthy(value) {
        return String::new();
    }
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(_) => "True".to_string(),
        other => other.to_string(),
    }
}

/// `text.split()`.
fn py_split(text: &str) -> Vec<&str> {
    text.split(pytext::is_space)
        .filter(|part| !part.is_empty())
        .collect()
}

/// `" ".join(text.split())`.
pub(super) fn squeeze(text: &str) -> String {
    py_split(text).join(" ")
}

/// Python `int(text)` for a str, of any size (the core reader): white space around, a sign,
/// digits of any script with single underscores between them. `None` where Python raises
/// `ValueError`.
pub fn py_int(text: &str) -> Option<PyInt> {
    PyInt::parse(text)
}

/// `n > 0` for a Python int of any size.
fn positive(n: &PyInt) -> bool {
    let text = n.text();
    !text.starts_with('-') && text != "0"
}

/// A card's size as saved: width and height, Python ints of any size.
pub type Dim = (PyInt, PyInt);

/// A size from two small ints (a clamped size, the tests).
pub fn dim(w: i64, h: i64) -> Dim {
    (PyInt::from_i64(w), PyInt::from_i64(h))
}

/// A comma separated list as a set (`_hidden_slugs`, `_kept_stubs`).
pub fn slug_set(raw: &str) -> BTreeSet<String> {
    slug_list(raw).into_iter().collect()
}

/// A comma separated list in order (`_order_slugs`).
pub fn slug_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(pytext::strip)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The set as it is saved: sorted, comma separated.
pub fn pack_slug_set(slugs: &BTreeSet<String>) -> String {
    slugs.iter().cloned().collect::<Vec<_>>().join(",")
}

/// Whether a device's card shows (`_show_unconfigured`). A kept card whose device has a
/// module again goes into `released`.
pub fn show_unconfigured(
    slug: &str,
    saved: bool,
    show_stubs: bool,
    kept: &BTreeSet<String>,
    released: &mut BTreeSet<String>,
) -> bool {
    if saved {
        if kept.contains(slug) {
            released.insert(slug.to_string());
        }
        return true;
    }
    show_stubs || kept.contains(slug)
}

/// The card order to save (`_merged_order`): the showing cards in their given order, each
/// saved card that is not showing kept in its saved place, new showing cards last.
pub fn merged_order(saved: &[String], showing: &[String]) -> Vec<String> {
    let here: BTreeSet<&String> = showing.iter().collect();
    let mut queue = showing.iter();
    let mut out: Vec<String> = Vec::new();
    let mut seen: BTreeSet<&String> = BTreeSet::new();
    for slug in saved {
        if !seen.insert(slug) {
            continue;
        }
        if !here.contains(slug) {
            out.push(slug.clone());
            continue;
        }
        // Never empty here: the saved list holds each showing card once at most.
        out.push(queue.next().unwrap_or(slug).clone());
    }
    out.extend(queue.cloned());
    out
}

/// A card's key in the order after its stick was renamed (`_renamed_into_order`).
pub fn renamed_into_order(order: &[String], renamed: &[(String, String)]) -> Vec<String> {
    order
        .iter()
        .map(|slug| {
            renamed
                .iter()
                .find(|(old, _)| old == slug)
                .map_or_else(|| slug.clone(), |(_, new)| new.clone())
        })
        .collect()
}

/// The card sizes, in the order they are saved (a Python dict's insertion order).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sizes(pub Vec<(String, Dim)>);

impl Sizes {
    pub fn get(&self, slug: &str) -> Option<Dim> {
        self.0
            .iter()
            .find(|(s, _)| s == slug)
            .map(|(_, d)| d.clone())
    }
    /// `sizes[slug] = dim`: an existing key keeps its place.
    pub fn set(&mut self, slug: &str, dim: Dim) {
        match self.0.iter_mut().find(|(s, _)| s == slug) {
            Some(entry) => entry.1 = dim,
            None => self.0.push((slug.to_string(), dim)),
        }
    }
    pub fn remove(&mut self, slug: &str) {
        self.0.retain(|(s, _)| s != slug);
    }
    /// Dict equality: the same pairs in any order.
    pub fn same_as(&self, other: &Sizes) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(s, d)| other.get(s).as_ref() == Some(d))
    }
}

/// `_sizes`: "slug=WxH,..." as the sizes; a part that does not read is skipped.
pub fn parse_sizes(raw: &str) -> Sizes {
    let mut out = Sizes::default();
    for part in raw.split(',') {
        let part = pytext::strip(part);
        if !part.contains('=') || !part.contains('x') {
            continue;
        }
        let Some((slug, dim)) = part.split_once('=') else {
            continue;
        };
        let dim = pytext::lower(dim);
        let Some((w, h)) = dim.split_once('x') else {
            continue;
        };
        let (Some(w), Some(h)) = (py_int(w), py_int(h)) else {
            continue;
        };
        let slug = pytext::strip(slug);
        if !slug.is_empty() && positive(&w) && positive(&h) {
            out.set(slug, (w, h));
        }
    }
    out
}

/// `_set_sizes`: the sizes as they are saved.
pub fn pack_sizes(sizes: &Sizes) -> String {
    sizes
        .0
        .iter()
        .map(|(slug, (w, h))| format!("{slug}={}x{}", w.text(), h.text()))
        .collect::<Vec<_>>()
        .join(",")
}

/// `_clamp_size`: a card's size kept within what Home can draw.
pub fn clamp_size(w: i64, h: i64) -> (i64, i64) {
    (w.clamp(220, 1080), h.clamp(140, 780))
}

fn stack_groups(raw: &str) -> Vec<Vec<String>> {
    raw.split('|')
        .map(|part| {
            part.split('+')
                .map(pytext::strip)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `_saved_stacks`: every saved stack of two or more.
pub fn saved_stacks(raw: &str) -> Vec<Vec<String>> {
    stack_groups(raw)
        .into_iter()
        .filter(|group| group.len() > 1)
        .collect()
}

/// `_set_stacks`: the stacks as saved.
pub fn pack_stacks(groups: &[Vec<String>]) -> String {
    groups
        .iter()
        .filter(|g| g.len() > 1)
        .map(|g| g.join("+"))
        .collect::<Vec<_>>()
        .join("|")
}

/// Each renamed stick's old card key and its new one (`_renamed_cards`), in the order the
/// cards were found. `old_key_of(guid)` is the card key the stick's module folder was saved
/// under: `None` where Python skipped the card (no folder, or a read that raised).
pub fn renamed_cards(
    order: &[String],
    rows: &[Card],
    hidden: &BTreeSet<String>,
    old_key_of: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let showing: BTreeSet<&str> = rows.iter().map(|r| r.slug.as_str()).collect();
    let mut out: Vec<(String, String)> = Vec::new();
    for row in rows {
        if row.direction != "source" || row.tab != "physical" || order.contains(&row.slug) {
            continue;
        }
        if row.guid.is_empty() {
            continue;
        }
        let Some(old) = old_key_of(&row.guid) else {
            continue;
        };
        if old.is_empty() || old == row.slug || !order.contains(&old) {
            continue;
        }
        if showing.contains(old.as_str())
            || hidden.contains(&old)
            || out.iter().any(|(o, _)| *o == old)
        {
            continue;
        }
        out.push((old, row.slug.clone()));
    }
    out
}

/// What `_carry_renamed_layout` writes: the new sizes and the new stacks, each only when
/// something moved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Carried {
    pub sizes: Option<String>,
    pub stacks: Option<String>,
}

/// `_carry_renamed_layout`: a renamed stick keeps its old card's size and stack.
pub fn carry_renamed_layout(
    renamed: &[(String, String)],
    sizes_raw: &str,
    stacks_raw: &str,
) -> Carried {
    if renamed.is_empty() {
        return Carried::default();
    }
    let rename = |slug: &str| -> String {
        renamed
            .iter()
            .find(|(old, _)| old == slug)
            .map_or_else(|| slug.to_string(), |(_, new)| new.clone())
    };
    let sizes = parse_sizes(sizes_raw);
    let mut moved = Sizes::default();
    for (slug, dim) in &sizes.0 {
        moved.set(&rename(slug), dim.clone());
    }
    for (old, new) in renamed {
        if let (Some(_), Some(kept)) = (sizes.get(old), sizes.get(new)) {
            moved.set(new, kept);
        }
    }
    let mut out = Carried::default();
    if !moved.same_as(&sizes) {
        out.sizes = Some(pack_sizes(&moved));
    }
    let groups: Vec<Vec<String>> = stack_groups(stacks_raw)
        .into_iter()
        .filter(|g| !g.is_empty())
        .collect();
    let carried: Vec<Vec<String>> = groups
        .iter()
        .map(|g| g.iter().map(|s| rename(s)).collect())
        .collect();
    if carried != groups {
        out.stacks = Some(
            carried
                .iter()
                .map(|g| g.join("+"))
                .collect::<Vec<_>>()
                .join("|"),
        );
    }
    out
}
