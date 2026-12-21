// SPDX-License-Identifier: GPL-3.0-only

//! Home's cards, effects and hidden cards: [`Home::new`], the recorded effects, hide and show.

use super::*;

impl Home {
    pub fn new() -> Self {
        Self::default()
    }

    /// The effects recorded since the last call, in order.
    /// How many effects are recorded and not yet taken (where a notice comes among them).
    pub fn effect_count(&self) -> usize {
        self.effects.len()
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub(super) fn fx(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    /// `ignoreSlug`.
    pub fn ignore_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut hidden = hidden_slugs(st);
        hidden.insert(slug.to_string());
        set_hidden(st, &hidden);
        if self.focus == slug {
            self.focus.clear();
        }
        self.fx(Effect::Reload);
    }

    /// `hideSelected`: the listed cards, one step.
    pub fn hide_selected(&mut self, st: &dyn Status, slugs_csv: &str) {
        let slugs: BTreeSet<String> = csv_slugs(slugs_csv).into_iter().collect();
        let hidden = hidden_slugs(st);
        let added: Vec<String> = slugs.difference(&hidden).cloned().collect();
        if added.is_empty() {
            return;
        }
        let all: BTreeSet<String> = hidden.union(&slugs).cloned().collect();
        set_hidden(st, &all);
        let mut undo = Map::new();
        undo.insert("show".into(), strings(&added));
        let mut redo = Map::new();
        redo.insert("hide".into(), strings(&added));
        self.add_step("Hide Selected Cards", undo, redo);
        if slugs.contains(&self.focus) {
            self.focus.clear();
        }
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `unignoreSlug`.
    pub fn unignore_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut hidden = hidden_slugs(st);
        hidden.remove(slug);
        set_hidden(st, &hidden);
        self.fx(Effect::Reload);
    }

    /// `unignoreAll`.
    pub fn unignore_all(&mut self, st: &dyn Status) {
        if hidden_slugs(st).is_empty() {
            return;
        }
        set_hidden(st, &BTreeSet::new());
        self.fx(Effect::Reload);
    }

    /// `hiddenList`.
    pub fn hidden_list(&self, st: &dyn Status) -> Vec<String> {
        hidden_slugs(st).into_iter().collect()
    }

    /// `hiddenCards`: each hidden card as (slug, name), by name; a card whose device is not
    /// here now shows its stored id. Equal names keep slug order (Python's set order there
    /// is unspecified).
    pub fn hidden_cards(&self, st: &dyn Status) -> Vec<(String, String)> {
        let mut cards: Vec<(String, String)> = hidden_slugs(st)
            .into_iter()
            .map(|s| {
                let name = self
                    .hidden_names
                    .get(&s)
                    .cloned()
                    .unwrap_or_else(|| s.clone());
                (s, name)
            })
            .collect();
        cards.sort_by_key(|c| pytext::lower(&c.1));
        cards
    }

    /// `visibleCount`.
    pub fn visible_count(&self) -> usize {
        self.rows.len()
    }
}
