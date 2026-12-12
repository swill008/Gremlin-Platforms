// SPDX-License-Identifier: GPL-3.0-only

//! The Options window's list models, made by QML (`import Gremlin.Backend`):
//! `ConfigSectionModel`, `ConfigGroupModel` (made by its section model), `ConfigEntryModel`
//! (made by its group model), `ActionSequenceOrdering`, `ProfileAutoLoadingModel`,
//! `TTSVoiceSelectionModel` and `ProcessListModel`. Moved from `gremlin/ui/option.py` and
//! `gremlin/ui/util.py` under the same QML names and roles; the rules are in
//! [`crate::options_window`]. The nested models are made in C++
//! (`src/options_window.cpp`) with the model above as their Qt parent, so Qt frees them with
//! it, as the Python models did.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("gremlin_ui_options_window.h");

        /// A `ConfigGroupModel` for the section model's next row, made in C++ with the
        /// section model as its parent, as a `QVariant` holding its `QObject*`.
        #[cxx_name = "gremlin_ui_group_variant"]
        fn group_variant(parent: &ConfigSectionModel) -> QVariant;

        /// A `ConfigEntryModel` made the same way for a group model.
        #[cxx_name = "gremlin_ui_entry_variant"]
        fn entry_variant(parent: &ConfigGroupModel) -> QVariant;

        /// New parentless models, made in C++; the caller owns them.
        #[cxx_name = "gremlin_ui_new_config_section_model"]
        fn new_config_section_model() -> *mut ConfigSectionModel;
        #[cxx_name = "gremlin_ui_new_config_group_model"]
        fn new_config_group_model() -> *mut ConfigGroupModel;
        #[cxx_name = "gremlin_ui_new_config_entry_model"]
        fn new_config_entry_model() -> *mut ConfigEntryModel;
        #[cxx_name = "gremlin_ui_new_action_sequence_ordering"]
        fn new_action_sequence_ordering() -> *mut ActionSequenceOrdering;
        #[cxx_name = "gremlin_ui_new_profile_auto_loading_model"]
        fn new_profile_auto_loading_model() -> *mut ProfileAutoLoadingModel;
        #[cxx_name = "gremlin_ui_new_tts_voice_selection_model"]
        fn new_tts_voice_selection_model() -> *mut TTSVoiceSelectionModel;
        #[cxx_name = "gremlin_ui_new_process_list_model"]
        fn new_process_list_model() -> *mut ProcessListModel;

        /// `layoutAboutToBeChanged()` and `layoutChanged()` with their default arguments.
        #[cxx_name = "gremlin_ui_layout_about_to_change"]
        fn layout_about_to_change(model: Pin<&mut ActionSequenceOrdering>);
        #[cxx_name = "gremlin_ui_layout_changed"]
        fn layout_changed_signal(model: Pin<&mut ActionSequenceOrdering>);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type ConfigSectionModel = super::ConfigSectionModelRust;

        #[cxx_override]
        fn row_count(self: &ConfigSectionModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ConfigSectionModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ConfigSectionModel) -> QHash_i32_QByteArray;

        /// Rows of the sections with a setting the search text finds.
        #[qinvokable]
        fn matching_sections(self: &ConfigSectionModel, text: &QString) -> QList_QVariant;

        /// Every setting's on-screen label, once each, in page order.
        #[qinvokable]
        fn setting_labels(self: &ConfigSectionModel) -> QList_QVariant;

        /// `[section row, group title, on-screen label]` of the setting with this label,
        /// else `[]`.
        #[qinvokable]
        fn find_setting(self: &ConfigSectionModel, label: &QString) -> QList_QVariant;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qml_uncreatable]
        type ConfigGroupModel = super::ConfigGroupModelRust;

        #[cxx_override]
        fn row_count(self: &ConfigGroupModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ConfigGroupModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &ConfigGroupModel) -> QHash_i32_QByteArray;

        /// Some setting of the page has the (trimmed, lower case) text in its heading, name
        /// or description. Used by the Options page's own search and by tests.
        #[qinvokable]
        fn matches(self: &ConfigGroupModel, needle: &QString) -> bool;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qml_uncreatable]
        type ConfigEntryModel = super::ConfigEntryModelRust;

        #[cxx_override]
        fn row_count(self: &ConfigEntryModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ConfigEntryModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn set_data(
            self: Pin<&mut ConfigEntryModel>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;

        #[cxx_override]
        fn role_names(self: &ConfigEntryModel) -> QHash_i32_QByteArray;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type ActionSequenceOrdering = super::ActionSequenceOrderingRust;

        #[cxx_override]
        fn row_count(self: &ActionSequenceOrdering, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ActionSequenceOrdering, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn set_data(
            self: Pin<&mut ActionSequenceOrdering>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;

        #[cxx_override]
        fn role_names(self: &ActionSequenceOrdering) -> QHash_i32_QByteArray;

        /// Moves the row to sit just before `target_index` (as shown before the move).
        #[cxx_name = "move"]
        #[qinvokable]
        fn move_row(self: Pin<&mut ActionSequenceOrdering>, source_index: i32, target_index: i32);

        /// Offers the action in the Add Action menu, or not.
        #[qinvokable]
        fn set_shown(self: Pin<&mut ActionSequenceOrdering>, row: i32, shown: bool);

        /// Reorders one kind of action among its own rows: `source` goes just before the row
        /// `before` (-1: after the last); every other action keeps its place.
        #[qinvokable]
        fn move_among(
            self: Pin<&mut ActionSequenceOrdering>,
            rows: &QList_QVariant,
            source: i32,
            before: i32,
        );

        /// The order and choice a new install starts with.
        #[qinvokable]
        fn reset_defaults(self: Pin<&mut ActionSequenceOrdering>);

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type ProfileAutoLoadingModel = super::ProfileAutoLoadingModelRust;

        #[cxx_override]
        fn row_count(self: &ProfileAutoLoadingModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ProfileAutoLoadingModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn set_data(
            self: Pin<&mut ProfileAutoLoadingModel>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;

        #[cxx_override]
        fn role_names(self: &ProfileAutoLoadingModel) -> QHash_i32_QByteArray;

        /// Adds a new empty auto-load entry.
        #[qinvokable]
        fn new_entry(self: Pin<&mut ProfileAutoLoadingModel>);

        #[qinvokable]
        fn remove_entry(self: Pin<&mut ProfileAutoLoadingModel>, index: i32);

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, current_index, READ = get_current_index, WRITE = set_current_index, NOTIFY = current_index_changed)]
        type TTSVoiceSelectionModel = super::TTSVoiceSelectionModelRust;

        #[qsignal]
        fn current_index_changed(self: Pin<&mut TTSVoiceSelectionModel>);

        fn get_current_index(self: &TTSVoiceSelectionModel) -> i32;

        fn set_current_index(self: Pin<&mut TTSVoiceSelectionModel>, index: i32);

        #[cxx_override]
        fn row_count(self: &TTSVoiceSelectionModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &TTSVoiceSelectionModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &TTSVoiceSelectionModel) -> QHash_i32_QByteArray;

        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        type ProcessListModel = super::ProcessListModelRust;

        #[cxx_override]
        fn row_count(self: &ProcessListModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &ProcessListModel, index: &QModelIndex, role: i32) -> QVariant;

        /// Refreshes the list of running processes.
        #[qinvokable]
        fn refresh(self: Pin<&mut ProcessListModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn index(
            self: &ConfigEntryModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut ConfigEntryModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );

        #[inherit]
        fn index(
            self: &ActionSequenceOrdering,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut ActionSequenceOrdering>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );

        #[inherit]
        fn begin_reset_model(self: Pin<&mut ActionSequenceOrdering>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ActionSequenceOrdering>);

        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut ProfileAutoLoadingModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_insert_rows(self: Pin<&mut ProfileAutoLoadingModel>);

        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut ProfileAutoLoadingModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[inherit]
        fn end_remove_rows(self: Pin<&mut ProfileAutoLoadingModel>);

        #[inherit]
        fn begin_reset_model(self: Pin<&mut ProcessListModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut ProcessListModel>);
    }
}

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};

use crate::options_window::{
    self as rules, backend, DisplayGroup, EntryRole, Key, Section, Value, DEFAULT_VOICE, USER_ROLE,
};

type VariantMap = QMap<QMapPair_QString_QVariant>;
type RoleHash = QHash<QHashPair_i32_QByteArray>;

fn roles_of(names: &[(i32, &str)]) -> RoleHash {
    let mut roles = RoleHash::default();
    for (id, name) in names {
        roles.insert(*id, QByteArray::from(*name));
    }
    roles
}

fn text(value: &str) -> QVariant {
    QVariant::from(&QString::from(value))
}

fn row_of(row: i32) -> Option<usize> {
    usize::try_from(row).ok()
}

/// A Python value as the `QVariant` QML reads (what PySide6 made of it).
fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::None => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Int(n) => match i32::try_from(*n) {
            Ok(small) => QVariant::from(&small),
            Err(_) => QVariant::from(n),
        },
        Value::Float(f) => QVariant::from(f),
        Value::Text(t) => text(t),
        Value::List(items) => {
            let mut list = QList::<QVariant>::default();
            for item in items {
                list.append(variant_of(item));
            }
            QVariant::from(&list)
        }
        Value::Map(pairs) => {
            let mut map = VariantMap::default();
            for (key, item) in pairs {
                map.insert(QString::from(key.as_str()), variant_of(item));
            }
            QVariant::from(&map)
        }
    }
}

/// The value QML wrote, as Python gets it (a switch's bool, a field's text, a slider's
/// number).
fn value_of(variant: &QVariant) -> Value {
    match variant.type_name() {
        "bool" => variant.value::<bool>().map_or(Value::None, Value::Bool),
        "int" | "short" | "qlonglong" | "uint" | "qulonglong" | "ushort" => {
            variant.value::<i64>().map_or(Value::None, Value::Int)
        }
        "double" | "float" => variant.value::<f64>().map_or(Value::None, Value::Float),
        "QString" => variant
            .value::<QString>()
            .map_or(Value::None, |t| Value::Text(t.to_string())),
        _ => Value::None,
    }
}

fn variant_list(items: impl IntoIterator<Item = QVariant>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(item);
    }
    list
}

// ---- ConfigSectionModel ------------------------------------------------------------------

/// Rust state behind `ConfigSectionModel`.
#[derive(Default)]
pub struct ConfigSectionModelRust {
    /// `main_layout()`, worked out once per model (Qt asks for the sections many times
    /// while the window opens; a new model is made each time an Options window opens).
    sections: OnceCell<Vec<Section>>,
    /// One group model per row, owned by this model: Qt asks again and again, and a
    /// parentless model handed to QML is never freed.
    groups: RefCell<HashMap<usize, QVariant>>,
}

impl ConfigSectionModelRust {
    fn sections_list(&self) -> &[Section] {
        self.sections
            .get_or_init(|| backend().map(|b| b.sections()).unwrap_or_default())
    }
}

impl qobject::ConfigSectionModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.sections_list().len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let name = USER_ROLE + 1;
        let group_model = USER_ROLE + 2;
        if role != name && role != group_model {
            return QVariant::default();
        }
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        let Some(section) = self.sections_list().get(row) else {
            return QVariant::default();
        };
        if role == name {
            return text(&section.title);
        }
        if let Some(model) = self.groups.borrow().get(&row) {
            return model.clone();
        }
        PENDING_GROUP.with(|p| {
            *p.borrow_mut() = Some(GroupSpec {
                section: String::new(),
                groups: section.groups.clone(),
            });
        });
        let model = qobject::group_variant(self);
        self.groups.borrow_mut().insert(row, model.clone());
        model
    }

    fn role_names(&self) -> RoleHash {
        roles_of(&[(USER_ROLE + 1, "name"), (USER_ROLE + 2, "groupModel")])
    }

    fn matching_sections(&self, text: &QString) -> QList<QVariant> {
        let Some(b) = backend() else {
            return QList::default();
        };
        let rows = rules::matching_sections(&*b, self.sections_list(), &text.to_string());
        variant_list(rows.iter().map(QVariant::from))
    }

    fn setting_labels(&self) -> QList<QVariant> {
        let Some(b) = backend() else {
            return QList::default();
        };
        let labels = rules::setting_labels(&*b, self.sections_list());
        variant_list(labels.iter().map(|l| text(l)))
    }

    fn find_setting(&self, label: &QString) -> QList<QVariant> {
        let Some(b) = backend() else {
            return QList::default();
        };
        match rules::find_setting(&*b, self.sections_list(), &label.to_string()) {
            Some((row, group, shown)) => {
                variant_list([QVariant::from(&(row as i32)), text(&group), text(&shown)])
            }
            None => QList::default(),
        }
    }
}

// ---- ConfigGroupModel --------------------------------------------------------------------

/// What a `ConfigGroupModel` is made for (set just before it is made in C++).
#[derive(Default)]
struct GroupSpec {
    section: String,
    groups: Option<Vec<DisplayGroup>>,
}

/// What a `ConfigEntryModel` is made for.
#[derive(Default)]
struct EntrySpec {
    section: String,
    group: String,
    keys: Option<Vec<Key>>,
}

thread_local! {
    static PENDING_GROUP: RefCell<Option<GroupSpec>> = const { RefCell::new(None) };
    static PENDING_ENTRY: RefCell<Option<EntrySpec>> = const { RefCell::new(None) };
}

/// What tells entry models apart: heading, stored group name, the keys listed.
type EntryCacheKey = (String, String, Option<Vec<Key>>);

/// Rust state behind `ConfigGroupModel`.
pub struct ConfigGroupModelRust {
    section: String,
    groups: Option<Vec<DisplayGroup>>,
    /// One entry model per group, owned by this model; untitled groups (Folders) differ
    /// only by their keys.
    entries: RefCell<HashMap<EntryCacheKey, QVariant>>,
}

impl Default for ConfigGroupModelRust {
    fn default() -> Self {
        let spec = PENDING_GROUP
            .with(|p| p.borrow_mut().take())
            .unwrap_or_default();
        Self {
            section: spec.section,
            groups: spec.groups,
            entries: RefCell::default(),
        }
    }
}

impl ConfigGroupModelRust {
    fn rows(&self) -> Vec<rules::GroupRow> {
        backend()
            .map(|b| b.group_rows(&self.section, self.groups.as_deref()))
            .unwrap_or_default()
    }
}

impl qobject::ConfigGroupModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows().len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let group_name = USER_ROLE + 1;
        let entry_model = USER_ROLE + 2;
        if role != group_name && role != entry_model {
            return QVariant::default();
        }
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        let rows = self.rows();
        let Some(group) = rows.get(row) else {
            return QVariant::default();
        };
        if role == group_name {
            return text(&group.heading);
        }
        let cache_key = (
            group.heading.clone(),
            group.stored.clone(),
            group.keys.clone().filter(|k| !k.is_empty()),
        );
        if let Some(model) = self.entries.borrow().get(&cache_key) {
            return model.clone();
        }
        PENDING_ENTRY.with(|p| {
            *p.borrow_mut() = Some(EntrySpec {
                section: self.section.clone(),
                group: group.stored.clone(),
                keys: group.keys.clone(),
            });
        });
        let model = qobject::entry_variant(self);
        self.entries.borrow_mut().insert(cache_key, model.clone());
        model
    }

    fn role_names(&self) -> RoleHash {
        roles_of(&[(USER_ROLE + 1, "groupName"), (USER_ROLE + 2, "entryModel")])
    }

    fn matches(&self, needle: &QString) -> bool {
        backend().is_some_and(|b| {
            rules::group_matches(&*b, &self.section, &self.rows(), &needle.to_string())
        })
    }
}

// ---- ConfigEntryModel --------------------------------------------------------------------

/// Rust state behind `ConfigEntryModel`.
pub struct ConfigEntryModelRust {
    keys: Vec<Key>,
}

impl Default for ConfigEntryModelRust {
    fn default() -> Self {
        let spec = PENDING_ENTRY
            .with(|p| p.borrow_mut().take())
            .unwrap_or_default();
        let keys = backend()
            .map(|b| b.entry_keys(&spec.section, &spec.group, spec.keys.as_deref()))
            .unwrap_or_default();
        Self { keys }
    }
}

impl qobject::ConfigEntryModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.keys.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (true, Some(row), Some(role)) = (
            index.is_valid(),
            row_of(index.row()),
            EntryRole::from_id(role),
        ) else {
            return QVariant::default();
        };
        let (Some(key), Some(b)) = (self.keys.get(row), backend()) else {
            return QVariant::default();
        };
        variant_of(&b.entry_value(key, role))
    }

    fn set_data(
        mut self: Pin<&mut Self>,
        index: &QModelIndex,
        value: &QVariant,
        role: i32,
    ) -> bool {
        let Some(row) = row_of(index.row()).filter(|_| index.is_valid()) else {
            return false;
        };
        let (Some(key), Some(b)) = (self.keys.get(row).cloned(), backend()) else {
            return false;
        };
        if role != EntryRole::Value.id() {
            return false;
        }
        // Python raised for a setting that is not stored: nothing changes.
        let Some(done) = b.set_entry(&key, value_of(value)) else {
            return false;
        };
        let roles = QList::<i32>::from_iter([role]);
        self.as_mut().data_changed(index, index, &roles);
        // Rows that depend on this one turn usable or greyed out.
        let enabled = QList::<i32>::from_iter([EntryRole::Enabled.id()]);
        let dependents: Vec<usize> = self
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| b.depends_on(k, &key))
            .map(|(r, _)| r)
            .collect();
        for r in dependents {
            let dependent = self.index(r as i32, 0, &QModelIndex::default());
            self.as_mut().data_changed(&dependent, &dependent, &enabled);
        }
        done
    }

    fn role_names(&self) -> RoleHash {
        let ids: Vec<(i32, &str)> = EntryRole::ALL.iter().map(|(r, n)| (r.id(), *n)).collect();
        roles_of(&ids)
    }
}

// ---- ActionSequenceOrdering --------------------------------------------------------------

/// Rust state behind `ActionSequenceOrdering`.
#[derive(Default)]
pub struct ActionSequenceOrderingRust;

const ORDER_NAME: i32 = USER_ROLE + 1;
const ORDER_VISIBLE: i32 = USER_ROLE + 2;
const ORDER_INDEX: i32 = USER_ROLE + 3;

fn priorities() -> Vec<(String, bool)> {
    backend().map(|b| b.action_priorities()).unwrap_or_default()
}

impl qobject::ActionSequenceOrdering {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        priorities().len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        let rows = priorities();
        match (role, rows.get(row)) {
            (ORDER_NAME, Some((name, _))) => text(name),
            (ORDER_VISIBLE, Some((_, shown))) => QVariant::from(shown),
            (ORDER_INDEX, Some(_)) => QVariant::from(&(row as i32)),
            _ => QVariant::default(),
        }
    }

    fn set_data(
        mut self: Pin<&mut Self>,
        index: &QModelIndex,
        value: &QVariant,
        role: i32,
    ) -> bool {
        if role != ORDER_VISIBLE {
            return false;
        }
        let (Some(row), Some(b)) = (row_of(index.row()), backend()) else {
            return false;
        };
        let mut rows = b.action_priorities();
        let Some(entry) = rows.get_mut(row) else {
            return false;
        };
        entry.1 = value.value::<bool>().unwrap_or(false);
        b.set_action_priorities(&rows);
        let roles = QList::<i32>::from_iter([role]);
        self.as_mut().data_changed(index, index, &roles);
        true
    }

    fn role_names(&self) -> RoleHash {
        roles_of(&[
            (ORDER_NAME, "name"),
            (ORDER_VISIBLE, "visible"),
            (ORDER_INDEX, "index"),
        ])
    }

    fn move_row(mut self: Pin<&mut Self>, source_index: i32, target_index: i32) {
        let Some(b) = backend() else { return };
        let Some(order) = rules::moved(&b.action_priorities(), source_index, target_index) else {
            return;
        };
        qobject::layout_about_to_change(self.as_mut());
        b.set_action_priorities(&order);
        qobject::layout_changed_signal(self.as_mut());
    }

    fn set_shown(self: Pin<&mut Self>, row: i32, shown: bool) {
        let index = self.index(row, 0, &QModelIndex::default());
        self.set_data(&index, &QVariant::from(&shown), ORDER_VISIBLE);
    }

    fn move_among(mut self: Pin<&mut Self>, rows: &QList<QVariant>, source: i32, before: i32) {
        let Some(b) = backend() else { return };
        let kind: Vec<i32> = rows
            .iter()
            .map(|r| r.value::<i32>().unwrap_or_default())
            .collect();
        let Some(order) = rules::moved_among(&b.action_priorities(), &kind, source, before) else {
            return;
        };
        qobject::layout_about_to_change(self.as_mut());
        b.set_action_priorities(&order);
        qobject::layout_changed_signal(self.as_mut());
    }

    fn reset_defaults(mut self: Pin<&mut Self>) {
        let Some(b) = backend() else { return };
        let order = rules::default_order(&b.action_priorities());
        self.as_mut().begin_reset_model();
        b.set_action_priorities(&order);
        self.as_mut().end_reset_model();
    }
}

// ---- ProfileAutoLoadingModel -------------------------------------------------------------

/// Rust state behind `ProfileAutoLoadingModel`.
#[derive(Default)]
pub struct ProfileAutoLoadingModelRust;

const AUTO_PROFILE: i32 = USER_ROLE + 1;
const AUTO_EXECUTABLE: i32 = USER_ROLE + 2;
const AUTO_ENABLED: i32 = USER_ROLE + 3;

fn auto_rows() -> Vec<rules::AutoLoad> {
    backend().map(|b| b.auto_loading()).unwrap_or_default()
}

impl qobject::ProfileAutoLoadingModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        auto_rows().len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        let rows = auto_rows();
        match (role, rows.get(row)) {
            (AUTO_PROFILE, Some((profile, _, _))) => text(profile),
            (AUTO_EXECUTABLE, Some((_, executable, _))) => text(executable),
            (AUTO_ENABLED, Some((_, _, enabled))) => QVariant::from(enabled),
            _ => QVariant::default(),
        }
    }

    fn set_data(self: Pin<&mut Self>, index: &QModelIndex, value: &QVariant, role: i32) -> bool {
        let (Some(row), Some(b)) = (row_of(index.row()), backend()) else {
            return false;
        };
        let mut rows = b.auto_loading();
        let Some(entry) = rows.get_mut(row) else {
            return false;
        };
        let as_text = || value.value::<QString>().unwrap_or_default().to_string();
        match role {
            AUTO_PROFILE => entry.0 = as_text(),
            AUTO_EXECUTABLE => entry.1 = as_text(),
            AUTO_ENABLED => entry.2 = value.value::<bool>().unwrap_or(false),
            _ => return false,
        }
        // As the Python model: the views read the row again themselves, no dataChanged.
        b.set_auto_loading(&rows);
        true
    }

    fn role_names(&self) -> RoleHash {
        roles_of(&[
            (AUTO_PROFILE, "profile"),
            (AUTO_EXECUTABLE, "executable"),
            (AUTO_ENABLED, "isEnabled"),
        ])
    }

    fn new_entry(mut self: Pin<&mut Self>) {
        let Some(b) = backend() else { return };
        let mut rows = b.auto_loading();
        let at = rows.len() as i32;
        self.as_mut()
            .begin_insert_rows(&QModelIndex::default(), at, at);
        rows.push((String::new(), String::new(), false));
        b.set_auto_loading(&rows);
        self.as_mut().end_insert_rows();
    }

    fn remove_entry(mut self: Pin<&mut Self>, index: i32) {
        let Some(b) = backend() else { return };
        let mut rows = b.auto_loading();
        let Some(at) = row_of(index).filter(|r| *r < rows.len()) else {
            return;
        };
        self.as_mut()
            .begin_remove_rows(&QModelIndex::default(), index, index);
        rows.remove(at);
        b.set_auto_loading(&rows);
        self.as_mut().end_remove_rows();
    }
}

// ---- TTSVoiceSelectionModel --------------------------------------------------------------

/// Rust state behind `TTSVoiceSelectionModel`.
pub struct TTSVoiceSelectionModelRust {
    /// Row 0 is the system's default voice: shown when none is saved or the saved one is no
    /// longer installed (09 Q12, S59).
    voices: Vec<String>,
}

impl Default for TTSVoiceSelectionModelRust {
    fn default() -> Self {
        let mut voices = vec![DEFAULT_VOICE.to_string()];
        if let Some(b) = backend() {
            voices.extend(b.voices());
        }
        Self { voices }
    }
}

impl qobject::TTSVoiceSelectionModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.voices.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if role != USER_ROLE + 1 {
            return QVariant::default();
        }
        row_of(index.row())
            .and_then(|r| self.voices.get(r))
            .map_or_else(QVariant::default, |v| text(v))
    }

    fn role_names(&self) -> RoleHash {
        roles_of(&[(USER_ROLE + 1, "name")])
    }

    fn get_current_index(&self) -> i32 {
        let saved = backend().map(|b| b.saved_voice()).unwrap_or_default();
        rules::voice_row(&self.voices, &saved) as i32
    }

    fn set_current_index(self: Pin<&mut Self>, index: i32) {
        let Some(row) = row_of(index).filter(|r| *r < self.voices.len()) else {
            return;
        };
        let name = if row > 0 {
            self.voices[row].clone()
        } else {
            String::new()
        };
        if let Some(b) = backend() {
            b.set_voice(&name);
        }
        self.current_index_changed();
    }
}

// ---- ProcessListModel --------------------------------------------------------------------

/// Rust state behind `ProcessListModel`.
pub struct ProcessListModelRust {
    processes: Vec<String>,
}

fn sorted_processes() -> Vec<String> {
    let mut processes = backend().map(|b| b.processes()).unwrap_or_default();
    processes.sort();
    processes
}

impl Default for ProcessListModelRust {
    fn default() -> Self {
        Self {
            processes: sorted_processes(),
        }
    }
}

impl qobject::ProcessListModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.processes.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        // The display role (0) is the process name; anything else, and a bad row, is "".
        let shown = if index.is_valid() && role == 0 {
            row_of(index.row()).and_then(|r| self.processes.get(r))
        } else {
            None
        };
        text(shown.map_or("", String::as_str))
    }

    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().processes = sorted_processes();
        self.as_mut().end_reset_model();
    }
}

// ---- making models for Python ------------------------------------------------------------

/// A new parentless `ConfigSectionModel`; its `QObject*` address (the caller owns it).
pub fn new_section_address() -> usize {
    qobject::new_config_section_model() as usize
}

/// A new parentless `ConfigGroupModel` for `section` (the display groups given, or the
/// stored groups of the section); its `QObject*` address.
pub fn new_group_address(section: &str, groups: Option<Vec<DisplayGroup>>) -> usize {
    PENDING_GROUP.with(|p| {
        *p.borrow_mut() = Some(GroupSpec {
            section: section.to_string(),
            groups,
        });
    });
    qobject::new_config_group_model() as usize
}

/// A new parentless `ConfigEntryModel` for a group (exactly `keys` when given); its
/// `QObject*` address.
pub fn new_entry_address(section: &str, group: &str, keys: Option<Vec<Key>>) -> usize {
    PENDING_ENTRY.with(|p| {
        *p.borrow_mut() = Some(EntrySpec {
            section: section.to_string(),
            group: group.to_string(),
            keys,
        });
    });
    qobject::new_config_entry_model() as usize
}

/// A new parentless `ActionSequenceOrdering`; its `QObject*` address.
pub fn new_ordering_address() -> usize {
    qobject::new_action_sequence_ordering() as usize
}

/// A new parentless `ProfileAutoLoadingModel`; its `QObject*` address.
pub fn new_auto_loading_address() -> usize {
    qobject::new_profile_auto_loading_model() as usize
}

/// A new parentless `TTSVoiceSelectionModel`; its `QObject*` address.
pub fn new_voice_address() -> usize {
    qobject::new_tts_voice_selection_model() as usize
}

/// A new parentless `ProcessListModel`; its `QObject*` address.
pub fn new_process_list_address() -> usize {
    qobject::new_process_list_model() as usize
}
