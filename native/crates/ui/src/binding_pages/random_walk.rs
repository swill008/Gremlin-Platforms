// SPDX-License-Identifier: GPL-3.0-only

//! Random walks over the control pages' row model (journey j11, moved to Rust: user 2026-12-12,
//! D-RUST-J-WINDOW-TOOLS item 3). One seeded walk calls the same slots j11 called, in a random
//! order, straight into [`ControlLayout`] over a page's fake backend, and checks after every
//! step that nothing raised, the rows are consistent and Undo / Redo on the profile's one list
//! give the state back. The action pane's steps of j11 are the row menu's Insert and Edit in
//! Flow Editor now (16 S124, S134, S149).
//!
//! Seeds: 1..=5 by default (fixed, like j11's). `GREMLIN_WALK_SEED=<n>` runs only that seed (to
//! replay a failure); `GREMLIN_WALK_SEEDS=<a>,<b>,...` runs those seeds instead of the default.
//! A failure names the page, the seed, the step, the check and the last steps. No clock, no
//! threads, no files: the walk is bounded by `STEPS` per seed.

use super::control_layout::{ControlLayout, Page, Res, Row};

/// Steps per seed (j11 used 40).
pub(crate) const STEPS: usize = 60;

/// A tiny seeded xorshift64* generator (no random-number crate is in the workspace).
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        // splitmix64 step, so seeds 1, 2, 3 start far apart and never at zero.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self(if z == 0 { 1 } else { z })
    }

    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0..n (n > 0).
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n.max(1)
    }

    pub(crate) fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            items.get(self.below(items.len()))
        }
    }
}

/// The seeds to walk: the environment's, else the fixed set.
pub(crate) fn seeds() -> Vec<u64> {
    if let Ok(one) = std::env::var("GREMLIN_WALK_SEED") {
        return one.trim().parse().ok().into_iter().collect();
    }
    if let Ok(list) = std::env::var("GREMLIN_WALK_SEEDS") {
        return list
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
    }
    vec![1, 2, 3, 4, 5]
}

const NAMES: [&str; 8] = [
    "Fire",
    "Gear",
    "Flaps",
    "Trim",
    "Zoom",
    "",
    "\u{dc}n\u{ef}",
    "A b",
];
const GROUPS: [&str; 4] = ["G1", "G2", "Stick", "Panel"];
const CHOICES: [&str; 22] = [
    "add",
    "add",
    "insert",
    "edit_in_flow",
    "rename",
    "clear_name",
    "undo_redo",
    "undo",
    "redo",
    "add_group",
    "move_to_group",
    "rename_group",
    "delete_group",
    "reorder",
    "sort",
    "switch_mode",
    "delete_input",
    "insert",
    "add_group",
    "rename",
    "reorder",
    "add",
];

/// What a walk counted, so a test can say the seeds reached every kind of step.
#[derive(Default, Debug)]
pub(crate) struct Counts {
    pub(crate) steps: usize,
    pub(crate) by_op: std::collections::BTreeMap<String, usize>,
    pub(crate) undone_steps: usize,
}

/// The first place two JSON values differ, as a path.
fn first_diff(path: &str, a: &serde_json::Value, b: &serde_json::Value) -> Option<String> {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Array(x), Array(y)) => {
            for i in 0..x.len().max(y.len()) {
                match (x.get(i), y.get(i)) {
                    (Some(p), Some(q)) => {
                        if let Some(d) = first_diff(&format!("{path}[{i}]"), p, q) {
                            return Some(d);
                        }
                    }
                    (p, q) => return Some(format!("{path}[{i}]: {p:?} vs {q:?}")),
                }
            }
            None
        }
        (Object(x), Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                if let Some(d) = first_diff(
                    &format!("{path}.{k}"),
                    x.get(k).unwrap_or(&serde_json::Value::Null),
                    y.get(k).unwrap_or(&serde_json::Value::Null),
                ) {
                    return Some(d);
                }
            }
            None
        }
        _ if a == b => None,
        _ => Some(format!("{path}: {a} vs {b}")),
    }
}

/// Rows as compared after Undo / Redo. The Logical page needs [`writers_by_count`].
pub(crate) type Norm = fn(Vec<Row>) -> Vec<Row>;

pub(crate) fn exact(rows: Vec<Row>) -> Vec<Row> {
    rows
}

/// Undo of a delete makes the control's writers again: new ids, at the end of the profile's
/// list (so another one may be named in the subtitle). Writers compare by count only.
pub(crate) fn writers_by_count(rows: Vec<Row>) -> Vec<Row> {
    rows.into_iter()
        .map(|mut r| {
            if r.row_kind == "writer" || r.row_kind == "parent" {
                if r.row_kind == "writer" {
                    r.key = "writer".into();
                    r.title = String::new();
                }
                r.subtitle = String::new();
                r.writer_id = String::new();
                r.axis_mode = String::new();
                r.axis_scale = 0.0;
                r.inverted = false;
                r.can_invert = false;
            }
            r
        })
        .collect()
}

/// What differs between two states, short enough to read in a failure.
fn diff(
    mem_a: &serde_json::Value,
    mem_b: &serde_json::Value,
    rows_a: &[Row],
    rows_b: &[Row],
) -> String {
    let mut out = String::new();
    if mem_a != mem_b {
        out += &format!(
            "store differs at {}; ",
            first_diff("memento", mem_a, mem_b).unwrap_or_default()
        );
    }
    if rows_a != rows_b {
        let keys = |r: &[Row]| r.iter().map(|x| x.key.clone()).collect::<Vec<_>>();
        let (ka, kb) = (keys(rows_a), keys(rows_b));
        if ka != kb {
            out += &format!("row keys before {ka:?} / after {kb:?}");
        } else if let Some((a, b)) = rows_a.iter().zip(rows_b).find(|(a, b)| a != b) {
            out += &format!("row {} differs: {a:?} / {b:?}", a.key);
        }
    }
    out.chars().take(1500).collect()
}

struct Walk<'a, P: Page> {
    label: &'a str,
    seed: u64,
    trail: Vec<String>,
    m: &'a mut ControlLayout<P>,
    norm: Norm,
}

impl<P: Page> Walk<'_, P> {
    fn fail(&self, check: &str, detail: &str) -> ! {
        let tail: Vec<&String> = self.trail.iter().rev().take(8).collect();
        panic!(
            "random walk FAILED: page {} seed {} step {}: {check}: {detail}\n  last steps (newest first): {tail:?}\n  replay: GREMLIN_WALK_SEED={} cargo test -p gremlin_ui --lib random_walk",
            self.label,
            self.seed,
            self.trail.len(),
            self.seed
        );
    }

    fn rows(&self) -> Vec<Row> {
        (self.norm)(self.m.rows().to_vec())
    }

    fn parents(&self) -> Vec<String> {
        self.m
            .rows()
            .iter()
            .filter(|r| r.row_kind == "parent")
            .map(|r| r.key.clone())
            .collect()
    }

    /// The row index of a parent key.
    fn row_of(&self, key: &str) -> Option<usize> {
        self.m.rows().iter().position(|r| r.key == key)
    }

    fn ok<T>(&self, op: &str, result: Res<T>) {
        if let Err(e) = result {
            self.fail("slot raised", &format!("{op}: {e}"));
        }
    }

    /// The row model's own consistency after any step.
    fn check_rows(&self) {
        let rows = self.m.rows();
        if self.m.row_count() != rows.len() {
            self.fail("row count", "row_count() differs from the rows");
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, r) in rows.iter().enumerate() {
            if !seen.insert(r.key.clone()) {
                self.fail("duplicate row key", &r.key);
            }
            if self.m.key_at(i as i64) != r.key {
                self.fail(
                    "key_at",
                    &format!("row {i} is {} not {}", r.key, self.m.key_at(i as i64)),
                );
            }
        }
        let parents: Vec<&Row> = rows.iter().filter(|r| r.row_kind == "parent").collect();
        let parent_keys: std::collections::BTreeSet<&str> =
            parents.iter().map(|r| r.key.as_str()).collect();
        for r in rows
            .iter()
            .filter(|r| r.parent_key.starts_with("parent:") && r.row_kind != "parent")
        {
            if !parent_keys.contains(r.parent_key.as_str()) {
                self.fail(
                    "orphan row",
                    &format!("{} under missing {}", r.key, r.parent_key),
                );
            }
        }
        if self.m.parent_count() != parents.len() {
            self.fail(
                "parent count",
                &format!("{} vs {} rows", self.m.parent_count(), parents.len()),
            );
        }
        // Every control the store lists is shown once (no filter is set in a walk).
        let listed = self.m.page.ordered().len();
        if listed != parents.len() {
            self.fail(
                "store vs rows",
                &format!("{listed} controls listed, {} parent rows", parents.len()),
            );
        }
        // Every parent row carries its small paths and its hover picture (16 S116-S121).
        for r in &parents {
            if !r.paths["paths"].is_array() || !r.hover["bindings"].is_array() {
                self.fail(
                    "paths and hover",
                    &format!("{}: {} / {}", r.key, r.paths, r.hover),
                );
            }
        }
        if !self.m.can_undo() && !self.m.undo_tip().is_empty() {
            self.fail(
                "undo flags",
                "an Undo tip with Undo greyed while nothing runs",
            );
        }
        let groups = self.m.groups();
        let names: Vec<&str> = groups
            .as_array()
            .map(|a| a.iter().filter_map(|g| g["name"].as_str()).collect())
            .unwrap_or_default();
        if names.first() != Some(&"") {
            self.fail("groups", "Ungrouped is not first");
        }
        let unique: std::collections::BTreeSet<&&str> = names.iter().collect();
        if unique.len() != names.len() {
            self.fail("groups", &format!("a name twice: {names:?}"));
        }
    }

    fn gen_and_do(
        &mut self,
        rng: &mut Rng,
        add: &mut dyn FnMut(&mut ControlLayout<P>, &mut Rng) -> Res<()>,
    ) -> String {
        let op = *rng.pick(&CHOICES).unwrap();
        let parents = self.parents();
        let groups = self.m.page.group_names();
        let p = rng.pick(&parents).cloned().unwrap_or_default();
        let note = match op {
            "add" => {
                let r = add(self.m, rng);
                self.ok(op, r);
                String::new()
            }
            "insert" => {
                // The row menu's Insert: "" or a refusal sentence, never a raise.
                if let Some(row) = self.row_of(&p) {
                    let _said = self.m.insert_item(row, "tempo");
                }
                p.clone()
            }
            "edit_in_flow" => {
                if let Some(row) = self.row_of(&p) {
                    let text = self.m.edit_in_flow(row);
                    let shown: serde_json::Value =
                        serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
                    if shown["mode"] != self.m.mode() || !shown["control"].is_string() {
                        self.fail("edit in flow", &format!("{p}: {text}"));
                    }
                }
                p.clone()
            }
            "rename" => {
                let name = *rng.pick(&NAMES).unwrap();
                if !p.is_empty() {
                    let r = self.m.set_user_name(&p, name);
                    self.ok(op, r);
                }
                format!("{p} {name:?}")
            }
            "clear_name" => {
                if !p.is_empty() {
                    let r = self.m.set_user_name(&p, "");
                    self.ok(op, r);
                }
                p.clone()
            }
            "undo" => {
                let r = self.m.undo();
                self.ok(op, r);
                String::new()
            }
            "redo" => {
                let r = self.m.redo();
                self.ok(op, r);
                String::new()
            }
            "undo_redo" => {
                // j11's check: Undo then Redo gives the same rows and the same store.
                if self.m.can_undo() {
                    let (rows, mem) = (self.rows(), self.m.page.memento());
                    let r1 = self.m.undo();
                    self.ok(op, r1);
                    let r = self.m.redo();
                    self.ok(op, r);
                    let (mem2, rows2) = (self.m.page.memento(), self.rows());
                    if mem2 != mem || rows2 != rows {
                        self.fail("undo then redo", &diff(&mem, &mem2, &rows, &rows2));
                    }
                }
                String::new()
            }
            "add_group" => {
                let g = *rng.pick(&GROUPS).unwrap();
                let r = self.m.add_group(g);
                self.ok(op, r);
                g.into()
            }
            "move_to_group" => {
                let count = parents.len().min(1 + rng.below(3));
                let mut keys = Vec::new();
                while keys.len() < count {
                    let k = rng.pick(&parents).cloned().unwrap_or_default();
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
                let mut choices = groups.clone();
                choices.push(String::new());
                let g = rng.pick(&choices).cloned().unwrap_or_default();
                if !keys.is_empty() {
                    self.m.set_selection(&keys);
                    let r = self.m.move_selected(&g);
                    self.ok(op, r);
                }
                format!("{keys:?} -> {g:?}")
            }
            "rename_group" => {
                let old = rng.pick(&groups).cloned().unwrap_or_default();
                let new = format!(
                    "{}{}",
                    rng.pick(&GROUPS).unwrap(),
                    rng.pick(&["", "x"]).unwrap()
                );
                if !old.is_empty() {
                    let r = self.m.rename_group(&old, &new);
                    self.ok(op, r);
                }
                format!("{old:?} -> {new:?}")
            }
            "delete_group" => {
                let g = rng.pick(&groups).cloned().unwrap_or_default();
                if !g.is_empty() {
                    let r = self.m.remove_group(&g);
                    self.ok(op, r);
                }
                g
            }
            "reorder" => {
                let dst = rng.pick(&parents).cloned().unwrap_or_default();
                let how = *rng.pick(&["before", "after", "into", "row"]).unwrap();
                if !p.is_empty() && !dst.is_empty() {
                    let r = match how {
                        "row" => self.m.move_row(&p, &dst),
                        // "into": onto a group row, as the drop on a group header does.
                        "into" => match rng.pick(&groups) {
                            Some(g) => self.m.move_parent(&p, &format!("group:{g}"), "into"),
                            None => Ok(()),
                        },
                        _ => self.m.move_parent(&p, &dst, how),
                    };
                    self.ok(op, r);
                }
                format!("{p} {how} {dst}")
            }
            "sort" => {
                let how = *rng
                    .pick(&["name", "system", "groups", "up", "down"])
                    .unwrap();
                let g = rng.pick(&groups).cloned().unwrap_or_default();
                let r = match how {
                    "name" => self.m.sort_by_name(),
                    "system" => self.m.sort_by_system(),
                    "groups" => self.m.sort_group_names(),
                    "up" if !g.is_empty() => self.m.move_group_up(&g),
                    "down" if !g.is_empty() => self.m.move_group_down(&g),
                    _ => Ok(()),
                };
                self.ok(op, r);
                format!("{how} {g:?}")
            }
            "switch_mode" => {
                let modes = self.m.page.mode_names();
                let mode = rng.pick(&modes).cloned().unwrap_or_default();
                self.m.set_mode(&mode);
                mode
            }
            "delete_input" => {
                if !p.is_empty() {
                    let r = self.m.delete_parents(std::slice::from_ref(&p));
                    self.ok(op, r);
                }
                p.clone()
            }
            other => self.fail("unknown op", other),
        };
        format!("{op} {note}").trim().to_owned()
    }
}

/// One seed's walk. `add` is the page's own way to add a control (or does nothing).
pub(crate) fn walk<P: Page>(
    label: &str,
    seed: u64,
    m: &mut ControlLayout<P>,
    add: &mut dyn FnMut(&mut ControlLayout<P>, &mut Rng) -> Res<()>,
    counts: &mut Counts,
    norm: Norm,
) {
    let mut rng = Rng::new(seed);
    m.rebuild();
    let mut w = Walk {
        label,
        seed,
        trail: Vec::new(),
        m,
        norm,
    };
    w.check_rows();
    for _ in 0..STEPS {
        let (mem0, rows0) = (w.m.page.memento(), w.rows());
        let note = w.gen_and_do(&mut rng, add);
        let op = note.split(' ').next().unwrap_or("").to_owned();
        w.trail.push(note);
        *counts.by_op.entry(op.clone()).or_default() += 1;
        counts.steps += 1;
        w.check_rows();
        // A step that changed the store or the profile made one step on the one list: it is
        // undone and redone, and the store and the rows come back exactly (the undo-redo check
        // j11 made, on every step). A mode switch and Edit in Flow Editor change nothing.
        let plain = !matches!(
            op.as_str(),
            "undo" | "redo" | "undo_redo" | "switch_mode" | "edit_in_flow"
        );
        if plain && (w.m.page.memento() != mem0 || w.rows() != rows0) {
            // B1: a step's layout is the place's saved layout. The page reads it back whenever it
            // loads or hears the redraw notice, and after every Undo and Redo (16 S88), so the
            // rows it shows come back the same, and Undo and Redo are measured against it.
            let rows = w.rows();
            let r = w.m.redraw_saved();
            w.ok("reload", r);
            let again = w.rows();
            if again != rows {
                w.fail(
                    "the saved layout gives the rows shown",
                    &diff(
                        &serde_json::Value::Null,
                        &serde_json::Value::Null,
                        &rows,
                        &again,
                    ),
                );
            }
        }
        let (mem1, rows1) = (w.m.page.memento(), w.rows());
        if plain && (mem1 != mem0 || rows1 != rows0) && w.m.can_undo() {
            let tip = w.m.undo_tip();
            let r = w.m.undo();
            w.ok("undo", r);
            let (mem2, rows2) = (w.m.page.memento(), w.rows());
            if mem2 != mem0 || rows2 != rows0 {
                w.fail(
                    "undo gives the state before",
                    &format!("step {tip:?}: {}", diff(&mem0, &mem2, &rows0, &rows2)),
                );
            }
            let r = w.m.redo();
            w.ok("redo", r);
            let (mem3, rows3) = (w.m.page.memento(), w.rows());
            if mem3 != mem1 || rows3 != rows1 {
                w.fail(
                    "redo gives the state after",
                    &format!("step {tip:?}: {}", diff(&mem1, &mem3, &rows1, &rows3)),
                );
            }
            counts.undone_steps += 1;
            w.check_rows();
        }
    }
}

/// Runs every seed with a fresh model from `make`, and checks the seeds reached the kinds of
/// step j11's did.
pub(crate) fn run_all<P: Page>(
    label: &str,
    mut make: impl FnMut() -> ControlLayout<P>,
    mut add: impl FnMut(&mut ControlLayout<P>, &mut Rng) -> Res<()>,
    norm: Norm,
) -> Counts {
    let mut counts = Counts::default();
    let all = seeds();
    assert!(!all.is_empty(), "no usable seed in GREMLIN_WALK_SEED(S)");
    for seed in &all {
        let mut m = make();
        walk(label, *seed, &mut m, &mut add, &mut counts, norm);
    }
    if all.len() >= 5 {
        for op in [
            "undo_redo",
            "rename",
            "reorder",
            "move_to_group",
            "add_group",
            "sort",
        ] {
            assert!(
                counts.by_op.get(op).copied().unwrap_or(0) > 0,
                "{label}: the seeds never ran {op}: {:?}",
                counts.by_op
            );
        }
        assert!(
            counts.undone_steps >= 10,
            "{label}: few undone steps: {counts:?}"
        );
    }
    counts
}
