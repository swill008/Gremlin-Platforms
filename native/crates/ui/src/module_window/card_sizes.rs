// SPDX-License-Identifier: GPL-3.0-only

//! Home's card sizes: reading, setting and resetting them, clearing a card's settings.

use super::*;

impl Home {
    /// `cardWidth`.
    pub fn card_width(&self, st: &dyn Status, slug: &str) -> i64 {
        // Beyond 64 bits (a hand-edited option) reads as 0 here; Python's slot raised.
        sizes(st).get(slug).map_or(0, |d| d.0.as_i64().unwrap_or(0))
    }

    /// `cardHeight`.
    pub fn card_height(&self, st: &dyn Status, slug: &str) -> i64 {
        sizes(st).get(slug).map_or(0, |d| d.1.as_i64().unwrap_or(0))
    }

    /// `setPileSize`: a card's size, once its corner is let go (one step).
    pub fn set_pile_size(&mut self, st: &dyn Status, slug: &str, width: i64, height: i64) {
        let (w, h) = clamp_size(width, height);
        self.step(st, "Resize Card", false, None, |home| {
            let mut all = sizes(st);
            for member in home.pile_members(st, slug) {
                all.set(&member, dim(w, h));
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::PanesChanged);
    }

    /// `resetCardSize`.
    pub fn reset_card_size(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Reset Size", false, None, |home| {
            let mut all = sizes(st);
            for member in home.pile_members(st, slug) {
                all.remove(&member);
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `resetSelectedSizes`: each listed card and its stack, one step.
    pub fn reset_selected_sizes(&mut self, st: &dyn Status, slugs_csv: &str) {
        let slugs = csv_slugs(slugs_csv);
        if slugs.is_empty() {
            return;
        }
        self.step(st, "Reset Size of Selected Cards", false, None, |home| {
            let mut all = sizes(st);
            for slug in &slugs {
                for member in home.pile_members(st, slug) {
                    all.remove(&member);
                }
            }
            set_sizes(st, &all);
        });
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `clearCardSettings`: Reset Card Layout, one step.
    pub fn clear_card_settings(&mut self, st: &dyn Status, slug: &str) {
        self.step(st, "Reset Card Layout", false, None, |h| {
            h.clear_card_settings_inner(st, slug);
        });
    }

    /// `_clear_card_settings`: the card's size and stack go (Reset Card Layout, Delete
    /// Device: only the first is a Home step).
    pub fn clear_card_settings_inner(&mut self, st: &dyn Status, slug: &str) {
        let mut all = sizes(st);
        all.remove(slug);
        set_sizes(st, &all);
        self.unstack_slug_inner(st, slug);
        self.fx(Effect::ConfigChanged);
        self.fx(Effect::PanesChanged);
    }

    /// `resetAllCardSizes`.
    pub fn reset_all_card_sizes(&mut self, st: &dyn Status) {
        self.step(st, "Reset All Card Sizes", false, None, |h| {
            for effect in reset_all_card_sizes(st) {
                h.fx(effect);
            }
        });
        self.fx(Effect::PanesChanged);
    }
}
