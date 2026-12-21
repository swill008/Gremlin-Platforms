// SPDX-License-Identifier: GPL-3.0-only

//! What a Home slot asks the model to do ([`Effect`]), what Home reads and writes outside the
//! rules ([`Status`]), the layout option readers and writers, and the view-setting follow.

use super::*;

/// What a slot asks the model to do, in the order they are asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Reloads the card list.
    Reload,
    /// `self.panesChanged.emit()`.
    PanesChanged,
    /// `signal.configChanged.emit()`.
    ConfigChanged,
    /// `self.stepsChanged.emit()`.
    StepsChanged,
    /// Sets the photo of the card `slug`.
    SetCardPhoto(String),
    /// `persist_log(line)`: the whole line.
    PersistLog(String),
    /// `dataChanged.emit(index(first), index(last), roles)` (role ids, `UserRole + n`).
    DataChanged {
        first: usize,
        last: usize,
        roles: Vec<i32>,
    },
    /// `beginResetModel()`.
    BeginReset,
    /// `endResetModel()`.
    EndReset,
    /// `focusChanged.emit()`.
    FocusChanged,
    /// `targetsChanged.emit()`.
    TargetsChanged,
    /// `namesChanged.emit()`.
    NamesChanged,
    /// `cantSendChanged.emit()`.
    CantSendChanged,
    /// `claimsChanged.emit()`.
    ClaimsChanged,
    /// `lastChanged.emit()`.
    LastChanged,
    /// `_dest_targets = {}` and `_source_claims = {}`: the backend drops its cached claims.
    ClearClaimCaches,
}

/// What Home reads and writes outside the rules (see the module note).
pub trait Status {
    /// `config.Configuration().value("display", "status", key)`.
    fn value(&self, key: &str) -> Value;
    /// `_write_status(key, value)`.
    fn write(&self, key: &str, value: Value);
    /// `window_placement.split_ratio("home", old)`.
    fn split_ratio(&self, old: f64) -> f64;
    /// `window_placement.save_split("home", ratio)`; `Err` where it failed.
    fn save_split(&self, ratio: f64) -> Result<(), String>;
    /// `_logical_picture()`.
    fn logical_picture(&self) -> Value;
    /// `_image_state(name, guid)`.
    fn image_state(&self, device_name: &str, guid: &str) -> Value;
    /// `_put_logical_picture(saved)`; `Err` is the failure as the Persist log shows a value
    /// (its plain words in quotes).
    fn put_logical_picture(&self, saved: &Value) -> Result<(), String>;
    /// `_put_image_state(saved)`; `Err` is the failure as the Persist log shows a value
    /// (its plain words in quotes).
    fn put_image_state(&self, saved: &Value) -> Result<(), String>;
}

/// One Undo step: its label, what Undo puts back and what Redo does.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub label: String,
    pub undo: Map<String, Value>,
    pub redo: Map<String, Value>,
}

/// The layout options as the model reads them (the hidden slugs and the like).
pub fn hidden_slugs(st: &dyn Status) -> BTreeSet<String> {
    slug_set(&text_or_empty(&st.value(CFG_HIDDEN)))
}

pub fn kept_stubs(st: &dyn Status) -> BTreeSet<String> {
    slug_set(&text_or_empty(&st.value(CFG_KEPT_STUBS)))
}

pub fn order_slugs(st: &dyn Status) -> Vec<String> {
    slug_list(&text_or_empty(&st.value(CFG_ORDER)))
}

pub fn sizes(st: &dyn Status) -> Sizes {
    parse_sizes(&text_or_empty(&st.value(CFG_SIZES)))
}

pub fn show_stubs(st: &dyn Status) -> bool {
    truthy(&st.value(CFG_SHOW_STUBS))
}

/// Whether Home also shows a card for each device seen before that isn't plugged in. On
/// unless the user turned it off: a setting never written reads on (03 S96).
pub fn show_disconnected(st: &dyn Status) -> bool {
    match st.value(CFG_SHOW_DISCONNECTED) {
        Value::Null => true,
        other => truthy(&other),
    }
}

/// The three Home view settings as Home last showed them (gripe 18: Options changes them too,
/// and Home follows at once, 01 S44).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSnap {
    compact: bool,
    show_disconnected: bool,
    show_stubs: bool,
}

/// What Home does when the settings change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewFollow {
    /// Compact view or Show disconnected changed: the page re-reads them (its tick boxes, card
    /// sizes and spacing).
    pub panes: bool,
    /// Show disconnected or Show devices without a module changed: the card list is built again.
    pub reload: bool,
}

impl ViewSnap {
    /// The settings now.
    pub fn read(st: &dyn Status) -> Self {
        Self {
            compact: truthy(&st.value(CFG_COMPACT)),
            show_disconnected: show_disconnected(st),
            show_stubs: show_stubs(st),
        }
    }

    /// What changed since `self` (an unknown start follows nothing: the first reload reads it).
    pub fn follow(prev: Option<Self>, now: Self) -> ViewFollow {
        let Some(prev) = prev else {
            return ViewFollow {
                panes: false,
                reload: false,
            };
        };
        ViewFollow {
            panes: prev.compact != now.compact || prev.show_disconnected != now.show_disconnected,
            reload: prev.show_disconnected != now.show_disconnected
                || prev.show_stubs != now.show_stubs,
        }
    }
}

pub(super) fn set_hidden(st: &dyn Status, slugs: &BTreeSet<String>) {
    st.write(CFG_HIDDEN, Value::String(pack_slug_set(slugs)));
}

/// Saves the set of kept stub cards.
pub fn set_kept_stubs(st: &dyn Status, slugs: &BTreeSet<String>) {
    st.write(CFG_KEPT_STUBS, Value::String(pack_slug_set(slugs)));
}

/// Adds a slug to the kept stub cards (an empty slug is ignored).
pub fn remember_stub(st: &dyn Status, slug: &str) {
    if slug.is_empty() {
        return;
    }
    let mut kept = kept_stubs(st);
    if kept.contains(slug) {
        return;
    }
    kept.insert(slug.to_string());
    set_kept_stubs(st, &kept);
}

/// Saves the card order as a comma-separated list of slugs.
pub fn set_order(st: &dyn Status, slugs: &[String]) {
    st.write(CFG_ORDER, Value::String(slugs.join(",")));
}

pub(super) fn set_sizes(st: &dyn Status, value: &Sizes) {
    st.write(CFG_SIZES, Value::String(pack_sizes(value)));
}

/// `reset_all_card_sizes`: back to the default size for every card.
pub fn reset_all_card_sizes(st: &dyn Status) -> Vec<Effect> {
    set_sizes(st, &Sizes::default());
    vec![Effect::ConfigChanged]
}

/// A renamed stick's layout carried over, read and written through the options.
pub fn carry_renamed(st: &dyn Status, renamed: &[(String, String)]) {
    if renamed.is_empty() {
        return;
    }
    let carried = carry_renamed_layout(
        renamed,
        &text_or_empty(&st.value(CFG_SIZES)),
        &text_or_empty(&st.value(CFG_STACKS)),
    );
    if let Some(packed) = carried.sizes {
        st.write(CFG_SIZES, Value::String(packed));
    }
    if let Some(packed) = carried.stacks {
        st.write(CFG_STACKS, Value::String(packed));
    }
}

pub(super) fn csv_slugs(csv: &str) -> Vec<String> {
    csv.split(',')
        .map(pytext::strip)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn strings(list: &[String]) -> Value {
    Value::Array(list.iter().cloned().map(Value::String).collect())
}

pub(super) fn value_strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect(),
        _ => Vec::new(),
    }
}
