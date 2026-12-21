// SPDX-License-Identifier: GPL-3.0-only

//! What the Find bar and the filters hold ([`Filter`]) and the rules every page shares for matching
//! an input, showing a parent and telling whether a filter is on.

use gremlin_core::search_tags;

use super::rows::{kind_word, Item};

/// What the Find bar and the filters hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub search: String,
    pub type_filter: String,
    pub ungrouped_only: bool,
    pub no_writer: bool,
    pub no_actions: bool,
    pub cant_send_only: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            search: String::new(),
            type_filter: "all".into(),
            ungrouped_only: false,
            no_writer: false,
            no_actions: false,
            cant_send_only: false,
        }
    }
}

/// `_matches`.
pub fn default_matches(item: &Item, search: &str, type_filter: &str) -> bool {
    if !matches!(type_filter, "" | "all") && kind_word(item.kind) != type_filter {
        return false;
    }
    if search.is_empty() {
        return true;
    }
    let hay = [
        item.system_name.as_str(),
        item.second_name.as_str(),
        item.group_str(),
        item.label.as_str(),
    ]
    .join(" ");
    search_tags::finds(search, &hay)
}

/// `_visible_parent`.
pub fn default_visible_parent(
    filter: &Filter,
    item: &Item,
    extra_count: usize,
    action_count: usize,
) -> bool {
    if filter.ungrouped_only && !item.group_str().is_empty() {
        return false;
    }
    if filter.no_writer && extra_count > 0 {
        return false;
    }
    if filter.no_actions && action_count > 0 {
        return false;
    }
    default_matches(item, &filter.search, &filter.type_filter)
}

/// `_filtering`.
pub fn default_filtering(filter: &Filter) -> bool {
    !filter.search.is_empty()
        || !matches!(filter.type_filter.as_str(), "" | "all")
        || filter.ungrouped_only
        || filter.no_writer
        || filter.no_actions
        || filter.cant_send_only
}
