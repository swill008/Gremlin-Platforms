// SPDX-License-Identifier: GPL-3.0-only

//! `ControlLayoutModel`: the binding pages' shared base `QAbstractListModel` (05 S142; moved
//! from `gremlin/ui/control_layout.py`'s Qt side). Every QML-facing name of the Python base is
//! kept: the roles (`ROLES` order, `UserRole + 1 + index`, then the page's own), the signals
//! `revisionChanged`, `groupsChanged`, `selectionChanged`, `paneModelChanged`, `paneLost`,
//! the properties `canUndo`, `canRedo`, `lastChange`, `undone`, `undoTip`, `redoTip`,
//! `paneModel`, `parentCount`, `parentTitles`, `selectionLabel`, `groups` and the 30 slots.
//! The page models (Logical, Keyboard, Device Bindings) are cxx-qt subclasses
//! (`#[base = ControlLayoutModel]`) that [`install`](qobject::ControlLayoutModel::install)
//! their page's [`LayoutDriver`]; the rules and the contract are in
//! [`crate::binding_pages::qt_base`]. This file is the Qt shell: it turns QML's values into
//! [`BaseCall`]s and performs the driver's [`QtSink`] calls.
//!
//! `rowCount()` and `data()` read the model's own copy of the shown rows, kept in step with
//! the begin/end brackets; a step's signals reach QML after the engine is released, before
//! the slot returns.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// the hand-written FFI calls are the C++ helpers (no pointers cross into Rust).
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;
        include!(<QtCore/QObject>);
        type QObject;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

        include!("gremlin_ui_binding_pages.h");

        /// A new parentless `ControlLayoutModel`, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_control_layout_model"]
        fn new_control_layout_model() -> *mut ControlLayoutModel;

        /// Emits the model's (or its subclass's) argument-less signal `name`, directly.
        #[cxx_name = "gremlin_ui_layout_emit"]
        fn layout_emit(model: Pin<&mut ControlLayoutModel>, name: &QString) -> bool;

        /// Emits the model's (or its subclass's) signal `name` with one text argument, directly.
        #[cxx_name = "gremlin_ui_layout_emit_text"]
        fn layout_emit_text(
            model: Pin<&mut ControlLayoutModel>,
            name: &QString,
            text: &QString,
        ) -> bool;

        /// Lists a page model so the program's change notices reach it (`install`).
        #[cxx_name = "gremlin_ui_layout_register"]
        fn layout_register(model: &ControlLayoutModel);

        /// Calls `onProgramNotice` on every listed model, in listing order, now; false when
        /// this is not the models' thread.
        #[cxx_name = "gremlin_ui_layout_notice"]
        fn layout_notice(name: &QString, a: &QString, b: &QString) -> bool;

        /// The model's `QObject*` (the pane model's parent).
        #[cxx_name = "gremlin_ui_layout_pane"]
        fn layout_pane(address: usize) -> *mut QObject;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = revision_changed)]
        #[qproperty(bool, can_redo, READ = get_can_redo, NOTIFY = revision_changed)]
        #[qproperty(i32, parent_count, READ = get_parent_count, NOTIFY = revision_changed)]
        #[qproperty(QList_QVariant, parent_titles, READ = get_parent_titles, NOTIFY = revision_changed)]
        #[qproperty(QString, last_change, READ = get_last_change, NOTIFY = revision_changed)]
        #[qproperty(QString, undone, READ = get_undone, NOTIFY = revision_changed)]
        #[qproperty(QString, undo_tip, READ = get_undo_tip, NOTIFY = revision_changed)]
        #[qproperty(QString, redo_tip, READ = get_redo_tip, NOTIFY = revision_changed)]
        #[qproperty(QString, selection_label, READ = get_selection_label, NOTIFY = selection_changed)]
        #[qproperty(QList_QVariant, groups, READ = get_groups, NOTIFY = groups_changed)]
        #[qproperty(*mut QObject, pane_model, READ = get_pane_model, NOTIFY = pane_model_changed)]
        type ControlLayoutModel = super::ControlLayoutModelRust;

        #[qsignal]
        fn revision_changed(self: Pin<&mut ControlLayoutModel>);
        #[qsignal]
        fn groups_changed(self: Pin<&mut ControlLayoutModel>);
        #[qsignal]
        fn selection_changed(self: Pin<&mut ControlLayoutModel>);
        #[qsignal]
        fn pane_model_changed(self: Pin<&mut ControlLayoutModel>);
        #[qsignal]
        fn pane_lost(self: Pin<&mut ControlLayoutModel>);

        fn get_can_undo(self: &ControlLayoutModel) -> bool;
        fn get_can_redo(self: &ControlLayoutModel) -> bool;
        fn get_parent_count(self: &ControlLayoutModel) -> i32;
        fn get_parent_titles(self: &ControlLayoutModel) -> QList_QVariant;
        fn get_last_change(self: &ControlLayoutModel) -> QString;
        fn get_undone(self: &ControlLayoutModel) -> QString;
        fn get_undo_tip(self: &ControlLayoutModel) -> QString;
        fn get_redo_tip(self: &ControlLayoutModel) -> QString;
        fn get_selection_label(self: &ControlLayoutModel) -> QString;
        fn get_groups(self: &ControlLayoutModel) -> QList_QVariant;
        fn get_pane_model(self: &ControlLayoutModel) -> *mut QObject;

        #[cxx_override]
        fn row_count(self: &ControlLayoutModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &ControlLayoutModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &ControlLayoutModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn undo(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn find_query(self: Pin<&mut ControlLayoutModel>, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_mode(self: Pin<&mut ControlLayoutModel>, mode: &QString);
        #[qinvokable]
        fn delete_action(
            self: Pin<&mut ControlLayoutModel>,
            parent_key: &QString,
            sequence_index: i32,
        ) -> bool;
        #[qinvokable]
        fn add_group(self: Pin<&mut ControlLayoutModel>, name: &QString);
        #[qinvokable]
        fn rename_group(self: Pin<&mut ControlLayoutModel>, old_name: &QString, new_name: &QString);
        #[qinvokable]
        fn remove_group(self: Pin<&mut ControlLayoutModel>, name: &QString);
        #[qinvokable]
        fn set_user_name(self: Pin<&mut ControlLayoutModel>, key: &QString, name: &QString);
        #[qinvokable]
        fn hides_system(self: Pin<&mut ControlLayoutModel>, key: &QString) -> bool;
        #[qinvokable]
        fn set_row_label(
            self: Pin<&mut ControlLayoutModel>,
            key: &QString,
            name: &QString,
            hide_system: bool,
        );
        #[qinvokable]
        fn move_selected(self: Pin<&mut ControlLayoutModel>, group: &QString);
        #[qinvokable]
        fn delete_parents(self: Pin<&mut ControlLayoutModel>, keys: &QStringList);
        #[qinvokable]
        fn move_row(self: Pin<&mut ControlLayoutModel>, source: &QString, target: &QString);
        #[qinvokable]
        fn move_parent(
            self: Pin<&mut ControlLayoutModel>,
            source: &QString,
            target: &QString,
            method: &QString,
        );
        #[qinvokable]
        fn sort_by_system(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn sort_by_name(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn sort_group_names(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn move_group_up(self: Pin<&mut ControlLayoutModel>, name: &QString);
        #[qinvokable]
        fn move_group_down(self: Pin<&mut ControlLayoutModel>, name: &QString);
        #[qinvokable]
        fn set_filter(
            self: Pin<&mut ControlLayoutModel>,
            search: &QString,
            type_name: &QString,
            ungrouped: bool,
            no_writer: bool,
            no_actions: bool,
        );
        #[qinvokable]
        fn set_cant_send_only(self: Pin<&mut ControlLayoutModel>, on: bool);
        #[qinvokable]
        fn set_selection(self: Pin<&mut ControlLayoutModel>, keys: &QStringList);
        #[qinvokable]
        fn begin_pane(
            self: Pin<&mut ControlLayoutModel>,
            parent_key: &QString,
            sequence_index: i32,
        ) -> i32;
        #[qinvokable]
        fn begin_new_action(self: Pin<&mut ControlLayoutModel>, parent_key: &QString) -> i32;
        #[qinvokable]
        fn pane_dirty(self: Pin<&mut ControlLayoutModel>) -> bool;
        #[qinvokable]
        fn commit_pane(self: Pin<&mut ControlLayoutModel>) -> i32;
        #[qinvokable]
        fn discard_pane(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn end_pane(self: Pin<&mut ControlLayoutModel>);
        #[qinvokable]
        fn key_at(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString;

        /// The engine's state as JSON text, for the test helper (`test/rust_layout.py`).
        #[qinvokable]
        fn layout_state(self: &ControlLayoutModel) -> QString;
        /// A notice from the program (`_rebuild`, `_on_external`, `_on_reloaded`,
        /// `_on_profile`, `_on_cant_send`); skipped while a step runs.
        #[qinvokable]
        fn notice(self: Pin<&mut ControlLayoutModel>, name: &QString);
        /// One of the program's change notices, as the signal hub's Python signals sent them
        /// to every page model (`_on_profile`, `_on_mode_renamed(old, new)`,
        /// `_on_mode_deleted(mode)`, `_on_cant_send`); called for every live model, in creation
        /// order, by [`deliver_notice`].
        #[qinvokable]
        fn on_program_notice(
            self: Pin<&mut ControlLayoutModel>,
            name: &QString,
            a: &QString,
            b: &QString,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ControlLayoutModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut ControlLayoutModel>);
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut ControlLayoutModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_insert_rows(self: Pin<&mut ControlLayoutModel>);
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut ControlLayoutModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_remove_rows(self: Pin<&mut ControlLayoutModel>);
        #[inherit]
        fn index(
            self: &ControlLayoutModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;
        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut ControlLayoutModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Initialize for ControlLayoutModel {}
}

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QStringList, QVariant,
};
use serde_json::{Map, Value};

use crate::binding_pages::qt_base::{
    BaseCall, BaseProperty, BaseSignal, LayoutDriver, LayoutHost, QtSink,
};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// The Rust side of `ControlLayoutModel`: the page's driver and the program's side.
#[derive(Default)]
pub struct ControlLayoutModelRust {
    driver: Option<Rc<dyn LayoutDriver>>,
    host: Option<Arc<dyn LayoutHost>>,
}

/// A page's driver and the program's side, as a model is given them.
type Installed = (Rc<dyn LayoutDriver>, Arc<dyn LayoutHost>);

thread_local! {
    /// What the next model made by [`new_address`] installs.
    static NEXT: RefCell<Option<Installed>> = const { RefCell::new(None) };
}

/// A new parentless model over `driver` (rebuilt once), its `QObject*` address (Python wraps
/// it). The smoke test's page and any page made from Python.
pub fn new_address(driver: Rc<dyn LayoutDriver>, host: Arc<dyn LayoutHost>) -> usize {
    NEXT.with(|next| *next.borrow_mut() = Some((driver, host)));
    let made = qobject::new_control_layout_model() as usize;
    NEXT.with(|next| next.borrow_mut().take());
    made
}

impl cxx_qt::Initialize for qobject::ControlLayoutModel {
    fn initialize(self: Pin<&mut Self>) {
        if let Some((driver, host)) = NEXT.with(|next| next.borrow_mut().take()) {
            self.install(driver, host);
        }
    }
}

/// The base model as the driver's [`QtSink`].
pub struct ModelSink<'a> {
    model: Pin<&'a mut qobject::ControlLayoutModel>,
    host: Option<Arc<dyn LayoutHost>>,
}

fn row(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

impl QtSink for ModelSink<'_> {
    fn begin_insert_rows(&mut self, first: usize, last: usize) {
        self.model
            .as_mut()
            .begin_insert_rows(&QModelIndex::default(), row(first), row(last));
    }
    fn end_insert_rows(&mut self) {
        self.model.as_mut().end_insert_rows();
    }
    fn begin_remove_rows(&mut self, first: usize, last: usize) {
        self.model
            .as_mut()
            .begin_remove_rows(&QModelIndex::default(), row(first), row(last));
    }
    fn end_remove_rows(&mut self) {
        self.model.as_mut().end_remove_rows();
    }
    fn data_changed(&mut self, first: usize, last: usize) {
        let top = self.model.index(row(first), 0, &QModelIndex::default());
        let bottom = self.model.index(row(last), 0, &QModelIndex::default());
        self.model
            .as_mut()
            .data_changed(&top, &bottom, &QList::<i32>::default());
    }
    fn data_changed_roles(&mut self, first: usize, last: usize, roles: &[i32]) {
        let top = self.model.index(row(first), 0, &QModelIndex::default());
        let bottom = self.model.index(row(last), 0, &QModelIndex::default());
        let mut list = QList::<i32>::default();
        for r in roles {
            list.append(*r);
        }
        self.model.as_mut().data_changed(&top, &bottom, &list);
    }
    fn begin_reset(&mut self) {
        self.model.as_mut().begin_reset_model();
    }
    fn end_reset(&mut self) {
        self.model.as_mut().end_reset_model();
    }
    fn signal(&mut self, signal: BaseSignal) {
        let model = self.model.as_mut();
        match signal {
            BaseSignal::Revision => model.revision_changed(),
            BaseSignal::Groups => model.groups_changed(),
            BaseSignal::Selection => model.selection_changed(),
            BaseSignal::PaneModel => model.pane_model_changed(),
            BaseSignal::PaneLost => model.pane_lost(),
        }
    }
    fn page_signal(&mut self, name: &str) {
        let sent = match name.split_once(crate::binding_pages::qt_base::TEXT_SEPARATOR) {
            Some((name, text)) => qobject::layout_emit_text(
                self.model.as_mut(),
                &QString::from(name),
                &QString::from(text),
            ),
            None => qobject::layout_emit(self.model.as_mut(), &QString::from(name)),
        };
        if !sent {
            log::error!("ControlLayoutModel: no signal {name}");
        }
    }
    fn notify(&mut self, title: &str, text: &str) {
        if let Some(host) = &self.host {
            host.notify(title, text);
        }
    }
    fn actions_changed(&mut self) {
        if let Some(host) = &self.host {
            host.actions_changed();
        }
    }
    fn make_pane_model(&mut self) -> usize {
        let address = std::ptr::from_ref::<qobject::ControlLayoutModel>(&self.model) as usize;
        self.host
            .as_ref()
            .map_or(0, |host| host.make_pane_model(address))
    }
    fn drop_pane_model(&mut self, model: usize) {
        if let Some(host) = &self.host {
            host.drop_pane_model(model);
        }
    }
}

impl qobject::ControlLayoutModel {
    /// Gives the model its page's driver and the program's side (a subclass's `Initialize`).
    pub fn install(
        mut self: Pin<&mut Self>,
        driver: Rc<dyn LayoutDriver>,
        host: Arc<dyn LayoutHost>,
    ) {
        // PLG-PANE-CHECK: a plugin's add is refused while any live model's pane has edits.
        static CHECK: std::sync::Once = std::sync::Once::new();
        CHECK.call_once(|| {
            crate::plugins_port::install_pane_check(Arc::new(
                crate::binding_pages::qt_base::any_pane_has_edits,
            ));
        });
        crate::binding_pages::qt_base::register_live(&driver);
        {
            let mut rust = self.as_mut().rust_mut();
            rust.driver = Some(driver);
            rust.host = Some(host);
        }
        qobject::layout_register(&self);
        self.call(BaseCall::Rebuild);
    }

    /// The driver's sink over this model, for a subclass's own steps (`driver.step(...)`).
    pub fn sink(self: Pin<&mut Self>) -> ModelSink<'_> {
        let host = self.rust().host.clone();
        ModelSink { model: self, host }
    }

    /// A base slot or notice as one step (nothing before `install`).
    pub fn call(self: Pin<&mut Self>, call: BaseCall) -> Value {
        let Some(driver) = self.rust().driver.clone() else {
            return Value::Null;
        };
        let renamed = match &call {
            BaseCall::OnModeRenamed(old, new) => Some((old.clone(), new.clone())),
            _ => None,
        };
        let host = self.rust().host.clone();
        let mut sink = self.sink();
        let out = driver.call(call, &mut sink);
        if let (Some((old, new)), Some(host)) = (renamed, host) {
            host.mode_renamed(&old, &new);
        }
        out
    }

    fn property(&self, property: BaseProperty) -> Value {
        self.rust()
            .driver
            .as_ref()
            .map_or(Value::Null, |d| d.property(property))
    }

    fn text_property(&self, property: BaseProperty) -> QString {
        QString::from(self.property(property).as_str().unwrap_or(""))
    }

    fn get_can_undo(&self) -> bool {
        self.property(BaseProperty::CanUndo)
            .as_bool()
            .unwrap_or(false)
    }
    fn get_can_redo(&self) -> bool {
        self.property(BaseProperty::CanRedo)
            .as_bool()
            .unwrap_or(false)
    }
    fn get_parent_count(&self) -> i32 {
        self.property(BaseProperty::ParentCount)
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0)
    }
    fn get_parent_titles(&self) -> QList<QVariant> {
        list_value(&self.property(BaseProperty::ParentTitles))
    }
    fn get_last_change(&self) -> QString {
        self.text_property(BaseProperty::LastChange)
    }
    fn get_undone(&self) -> QString {
        self.text_property(BaseProperty::Undone)
    }
    fn get_undo_tip(&self) -> QString {
        self.text_property(BaseProperty::UndoTip)
    }
    fn get_redo_tip(&self) -> QString {
        self.text_property(BaseProperty::RedoTip)
    }
    fn get_selection_label(&self) -> QString {
        self.text_property(BaseProperty::SelectionLabel)
    }
    fn get_groups(&self) -> QList<QVariant> {
        list_value(&self.property(BaseProperty::Groups))
    }
    fn get_pane_model(&self) -> *mut qobject::QObject {
        let pane = self.rust().driver.as_ref().map_or(0, |d| d.pane_model());
        qobject::layout_pane(pane)
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        row(self.rust().driver.as_ref().map_or(0, |d| d.row_count()))
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        if !index.is_valid() {
            return QVariant::default();
        }
        self.rust()
            .driver
            .as_ref()
            .and_then(|d| d.data(i64::from(index.row()), role))
            .map_or_else(QVariant::default, |v| variant_of(&v))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = self
            .rust()
            .driver
            .as_ref()
            .map(|d| d.role_names())
            .unwrap_or_default();
        for (i, name) in names.iter().enumerate() {
            roles.insert(
                crate::binding_pages::control_layout::USER_ROLE + 1 + row(i),
                QByteArray::from(name.as_str()),
            );
        }
        roles
    }

    fn undo(self: Pin<&mut Self>) {
        self.call(BaseCall::Undo);
    }
    fn redo(self: Pin<&mut Self>) {
        self.call(BaseCall::Redo);
    }
    fn find_query(self: Pin<&mut Self>, key: &QString) -> VariantMap {
        match self.call(BaseCall::FindQuery(key.to_string())) {
            Value::Object(map) => map_of(&map),
            _ => VariantMap::default(),
        }
    }
    fn set_mode(self: Pin<&mut Self>, mode: &QString) {
        self.call(BaseCall::SetMode(mode.to_string()));
    }
    fn delete_action(self: Pin<&mut Self>, parent_key: &QString, sequence_index: i32) -> bool {
        self.call(BaseCall::DeleteAction(
            parent_key.to_string(),
            i64::from(sequence_index),
        ))
        .as_bool()
        .unwrap_or(false)
    }
    fn add_group(self: Pin<&mut Self>, name: &QString) {
        self.call(BaseCall::AddGroup(name.to_string()));
    }
    fn rename_group(self: Pin<&mut Self>, old_name: &QString, new_name: &QString) {
        self.call(BaseCall::RenameGroup(
            old_name.to_string(),
            new_name.to_string(),
        ));
    }
    fn remove_group(self: Pin<&mut Self>, name: &QString) {
        self.call(BaseCall::RemoveGroup(name.to_string()));
    }
    fn set_user_name(self: Pin<&mut Self>, key: &QString, name: &QString) {
        self.call(BaseCall::SetUserName(key.to_string(), name.to_string()));
    }
    fn hides_system(self: Pin<&mut Self>, key: &QString) -> bool {
        self.call(BaseCall::HidesSystem(key.to_string()))
            .as_bool()
            .unwrap_or(false)
    }
    fn set_row_label(self: Pin<&mut Self>, key: &QString, name: &QString, hide_system: bool) {
        self.call(BaseCall::SetRowLabel(
            key.to_string(),
            name.to_string(),
            hide_system,
        ));
    }
    fn move_selected(self: Pin<&mut Self>, group: &QString) {
        self.call(BaseCall::MoveSelected(group.to_string()));
    }
    fn delete_parents(self: Pin<&mut Self>, keys: &QStringList) {
        self.call(BaseCall::DeleteParents(strings_of(keys)));
    }
    fn move_row(self: Pin<&mut Self>, source: &QString, target: &QString) {
        self.call(BaseCall::MoveRow(source.to_string(), target.to_string()));
    }
    fn move_parent(self: Pin<&mut Self>, source: &QString, target: &QString, method: &QString) {
        self.call(BaseCall::MoveParent(
            source.to_string(),
            target.to_string(),
            method.to_string(),
        ));
    }
    fn sort_by_system(self: Pin<&mut Self>) {
        self.call(BaseCall::SortBySystem);
    }
    fn sort_by_name(self: Pin<&mut Self>) {
        self.call(BaseCall::SortByName);
    }
    fn sort_group_names(self: Pin<&mut Self>) {
        self.call(BaseCall::SortGroupNames);
    }
    fn move_group_up(self: Pin<&mut Self>, name: &QString) {
        self.call(BaseCall::MoveGroupUp(name.to_string()));
    }
    fn move_group_down(self: Pin<&mut Self>, name: &QString) {
        self.call(BaseCall::MoveGroupDown(name.to_string()));
    }
    fn set_filter(
        self: Pin<&mut Self>,
        search: &QString,
        type_name: &QString,
        ungrouped: bool,
        no_writer: bool,
        no_actions: bool,
    ) {
        self.call(BaseCall::SetFilter(
            search.to_string(),
            type_name.to_string(),
            ungrouped,
            no_writer,
            no_actions,
        ));
    }
    fn set_cant_send_only(self: Pin<&mut Self>, on: bool) {
        self.call(BaseCall::SetCantSendOnly(on));
    }
    fn set_selection(self: Pin<&mut Self>, keys: &QStringList) {
        self.call(BaseCall::SetSelection(strings_of(keys)));
    }
    fn begin_pane(self: Pin<&mut Self>, parent_key: &QString, sequence_index: i32) -> i32 {
        int_of(&self.call(BaseCall::BeginPane(
            parent_key.to_string(),
            i64::from(sequence_index),
        )))
    }
    fn begin_new_action(self: Pin<&mut Self>, parent_key: &QString) -> i32 {
        int_of(&self.call(BaseCall::BeginNewAction(parent_key.to_string())))
    }
    fn pane_dirty(self: Pin<&mut Self>) -> bool {
        self.call(BaseCall::PaneDirty).as_bool().unwrap_or(false)
    }
    fn commit_pane(self: Pin<&mut Self>) -> i32 {
        int_of(&self.call(BaseCall::CommitPane))
    }
    fn discard_pane(self: Pin<&mut Self>) {
        self.call(BaseCall::DiscardPane);
    }
    fn end_pane(self: Pin<&mut Self>) {
        self.call(BaseCall::EndPane);
    }
    fn key_at(self: Pin<&mut Self>, row: i32) -> QString {
        QString::from(
            self.call(BaseCall::KeyAt(i64::from(row)))
                .as_str()
                .unwrap_or(""),
        )
    }

    fn layout_state(&self) -> QString {
        let state = self
            .rust()
            .driver
            .as_ref()
            .map_or(Value::Null, |d| d.layout_state());
        QString::from(state.to_string().as_str())
    }

    fn on_program_notice(self: Pin<&mut Self>, name: &QString, a: &QString, b: &QString) {
        let (a, b) = (a.to_string(), b.to_string());
        let call = match name.to_string().as_str() {
            "_on_profile" => BaseCall::OnProfile,
            "_on_mode_renamed" => BaseCall::OnModeRenamed(a, b),
            "_on_mode_deleted" => BaseCall::OnModeDeleted(a),
            "_on_cant_send" => BaseCall::OnCantSend,
            other => {
                log::error!("ControlLayoutModel: no notice {other}");
                return;
            }
        };
        self.call(call);
    }

    pub(crate) fn notice(self: Pin<&mut Self>, name: &QString) {
        let call = match name.to_string().as_str() {
            "_on_external" => BaseCall::OnExternal,
            "_on_reloaded" => BaseCall::OnReloaded,
            "_on_profile" => BaseCall::OnProfile,
            "_on_cant_send" => BaseCall::OnCantSend,
            _ => BaseCall::Rebuild,
        };
        self.call(call);
    }
}

pub(crate) fn int_of(value: &Value) -> i32 {
    value
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
}

pub(crate) fn strings_of(list: &QStringList) -> Vec<String> {
    let list: &QList<QString> = list;
    list.iter().map(ToString::to_string).collect()
}

// ---- JSON and QVariant ---------------------------------------------------------------------

/// A JSON value as Python's value reached QML (an int fits 32 bits where it can).
pub(crate) fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        Value::String(t) => QVariant::from(&QString::from(t.as_str())),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

pub(crate) fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

pub(crate) fn list_value(value: &Value) -> QList<QVariant> {
    value
        .as_array()
        .map_or_else(QList::default, |items| list_of(items))
}

pub(crate) fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

/// One of the program's change notices for every live page model, in creation order, now (the
/// signal hub's `profileChanged`, `modeRenamed`, `modeDeleted`, `cantSendChanged`): `name` is
/// the Python hook's name, `a` and `b` its arguments. From another thread it is queued to the
/// main thread. A page's own notice (the Device Bindings page's `_on_config_changed`,
/// `_on_devices_changed`, `_on_input_changed`, `_on_pending`) goes to that page's `_onNotice`.
pub fn deliver_notice(name: &str, a: &str, b: &str) {
    if !qobject::layout_notice(&QString::from(name), &QString::from(a), &QString::from(b)) {
        log::error!("ControlLayoutModel: a notice with no application");
    }
}
