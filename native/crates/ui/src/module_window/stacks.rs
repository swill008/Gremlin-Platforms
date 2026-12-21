// SPDX-License-Identifier: GPL-3.0-only

//! Home's stacks: the saved and showing stacks, the piles, drag and drop, stacking, unstacking.

use super::*;

impl Home {
    /// Every saved stack, with the cards that are not showing.
    pub fn saved_stacks(&self, st: &dyn Status) -> Vec<Vec<String>> {
        saved_stacks(&text_or_empty(&st.value(CFG_STACKS)))
    }

    /// The stacks as Home shows them, only cards that are showing.
    pub fn stacks(&self, st: &dyn Status) -> Vec<Vec<String>> {
        let visible: BTreeSet<&str> = self.rows.iter().map(|r| r.slug.as_str()).collect();
        self.saved_stacks(st)
            .into_iter()
            .map(|saved| {
                saved
                    .into_iter()
                    .filter(|s| visible.contains(s.as_str()))
                    .collect::<Vec<_>>()
            })
            .filter(|g| g.len() > 1)
            .collect()
    }

    fn set_stacks(&self, st: &dyn Status, groups: &[Vec<String>]) {
        st.write(CFG_STACKS, Value::String(pack_stacks(groups)));
    }

    fn leaders_and_members(
        &self,
        st: &dyn Status,
    ) -> (BTreeMap<String, Vec<String>>, BTreeSet<String>) {
        // `groups` is built first (a repeated leader overwrites) and takes `stacked`
        // from what is left in it, so cards of an overwritten stack are not stacked.
        let mut groups = BTreeMap::new();
        for g in self.stacks(st) {
            groups.insert(g[0].clone(), g);
        }
        let stacked = groups.values().flatten().cloned().collect();
        (groups, stacked)
    }

    /// `pileLeaders`: the cards that lead a pile or stand alone, optionally of one direction.
    pub fn pile_leaders(&self, st: &dyn Status, direction: &str) -> Vec<String> {
        let (groups, stacked) = self.leaders_and_members(st);
        self.rows
            .iter()
            .filter(|row| direction.is_empty() || row.direction == direction)
            .filter(|row| !(stacked.contains(&row.slug) && !groups.contains_key(&row.slug)))
            .map(|row| row.slug.clone())
            .collect()
    }

    /// `pileMembers`.
    pub fn pile_members(&self, st: &dyn Status, leader: &str) -> Vec<String> {
        for group in self.stacks(st) {
            if group.iter().any(|s| s == leader) {
                return group;
            }
        }
        if leader.is_empty() {
            Vec::new()
        } else {
            vec![leader.to_string()]
        }
    }

    /// `dropSlugBefore`: a card dragged to a new place, out of its stack, one step.
    pub fn drop_slug_before(&mut self, st: &dyn Status, slug: &str, before_slug: &str) {
        self.step(st, "Move Card", false, None, |h| {
            h.unstack_slug(st, slug);
            h.move_slug_before(st, slug, before_slug);
        });
    }

    /// Moves the card with `slug` (with its stack) in front of `before_slug`.
    pub fn move_slug_before(&mut self, st: &dyn Status, slug: &str, before_slug: &str) {
        let (groups, stacked) = self.leaders_and_members(st);
        let mut leaders: Vec<String> = Vec::new();
        for row in &self.rows {
            if stacked.contains(&row.slug) && !groups.contains_key(&row.slug) {
                continue;
            }
            leaders.push(row.slug.clone());
        }
        if !leaders.iter().any(|s| s == slug) {
            leaders.push(slug.to_string());
        }
        leaders.retain(|s| s != slug);
        match leaders.iter().position(|s| s == before_slug) {
            Some(at) if !before_slug.is_empty() => leaders.insert(at, slug.to_string()),
            _ => leaders.push(slug.to_string()),
        }
        let mut expanded: Vec<String> = Vec::new();
        for lead in &leaders {
            match groups.get(lead) {
                Some(group) => expanded.extend(group.iter().cloned()),
                None => expanded.push(lead.clone()),
            }
        }
        // Hidden cards keep their places: `merged_order` keeps every card not showing.
        set_order(st, &merged_order(&order_slugs(st), &expanded));
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `stackSelected`: the listed slugs onto the leader, one step.
    pub fn stack_selected(&mut self, st: &dyn Status, leader: &str, slugs_csv: &str) {
        self.step(st, "Stack Selected Cards", false, None, |h| {
            h.stack_selected_inner(st, leader, slugs_csv);
        });
    }

    fn stack_selected_inner(&mut self, st: &dyn Status, leader: &str, slugs_csv: &str) {
        if leader.is_empty() {
            return;
        }
        let mut names: Vec<String> = Vec::new();
        let mut candidates = vec![leader.to_string()];
        candidates.extend(slugs_csv.split(',').map(|p| pytext::strip(p).to_string()));
        for raw in candidates {
            if !raw.is_empty() && !names.contains(&raw) {
                names.push(raw);
            }
        }
        let mut dirs: BTreeMap<&str, &str> = BTreeMap::new();
        for row in &self.rows {
            dirs.insert(row.slug.as_str(), row.direction.as_str());
        }
        let lead_dir = dirs.get(leader).copied().unwrap_or("");
        names.retain(|s| {
            dirs.contains_key(s.as_str())
                && (lead_dir.is_empty() || dirs.get(s.as_str()) == Some(&lead_dir))
        });
        if !names.iter().any(|s| s == leader) || names.len() < 2 {
            return;
        }
        let mut groups: Vec<Vec<String>> = Vec::new();
        for group in self.saved_stacks(st) {
            let rest: Vec<String> = group.into_iter().filter(|s| !names.contains(s)).collect();
            if rest.len() > 1 {
                groups.push(rest);
            }
        }
        let mut merged = vec![leader.to_string()];
        merged.extend(names.iter().filter(|s| *s != leader).cloned());
        groups.push(merged.clone());
        self.set_stacks(st, &groups);
        let mut all = sizes(st);
        let mut shared = all.get(leader);
        if shared.is_none() {
            shared = names.iter().find_map(|s| all.get(s));
        }
        if let Some(dim) = shared {
            for member in &merged {
                all.set(member, dim.clone());
            }
            set_sizes(st, &all);
        }
        self.fx(Effect::Reload);
        self.fx(Effect::PanesChanged);
    }

    /// `unstackSlug`.
    pub fn unstack_slug(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Unstack", false, None, |h| {
            h.unstack_slug_inner(st, slug);
        });
    }

    pub(super) fn unstack_slug_inner(&mut self, st: &dyn Status, slug: &str) {
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut changed = false;
        for group in self.saved_stacks(st) {
            if group.iter().any(|s| s == slug) {
                let rest: Vec<String> = group.into_iter().filter(|s| s != slug).collect();
                if rest.len() > 1 {
                    groups.push(rest);
                }
                changed = true;
            } else {
                groups.push(group);
            }
        }
        if changed {
            self.set_stacks(st, &groups);
            self.fx(Effect::Reload);
            self.fx(Effect::PanesChanged);
        }
    }

    /// `unstackAll`.
    pub fn unstack_all(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Unstack All", false, None, |h| {
            let mut groups: Vec<Vec<String>> = Vec::new();
            let mut changed = false;
            for group in h.saved_stacks(st) {
                if group.iter().any(|s| s == slug) {
                    changed = true;
                    continue;
                }
                groups.push(group);
            }
            if changed {
                h.set_stacks(st, &groups);
                h.fx(Effect::Reload);
                h.fx(Effect::PanesChanged);
            }
        });
    }

    /// `raiseSlug`: a stacked card to the front of its stack (not a step).
    pub fn raise_slug(&mut self, st: &dyn Status, slug: &str) {
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut changed = false;
        for mut group in self.saved_stacks(st) {
            if group.iter().any(|s| s == slug) && group.last().map(String::as_str) != Some(slug) {
                group.retain(|s| s != slug);
                group.push(slug.to_string());
                changed = true;
            }
            groups.push(group);
        }
        if changed {
            self.set_stacks(st, &groups);
            self.fx(Effect::Reload);
            self.fx(Effect::PanesChanged);
        }
    }
}
