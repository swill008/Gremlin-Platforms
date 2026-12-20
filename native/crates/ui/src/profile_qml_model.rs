// SPDX-License-Identifier: GPL-3.0-only

//! The QML module `Gremlin.Profile` (Python `gremlin/ui/profile.py`): 12 Qt objects registered under their Python names by
//! [`register_types`] (`profile_qml.cpp`), thin shells over the rules in
//! [`crate::profile_qml`]. The open profile and the program around it come through the
//! installed [`ProfilePort`]; the program's notices reach the models through
//! [`install_notices`] (one hub subscription per topic, delivered to every live model in
//! creation order, as Python's per-model connections ran).
//!
//! Made by: `ModelFactory.create` for the six that need only a parent ([`make`]); the
//! program for the rest ([`new_input_item`], [`new_selection`], [`new_hat_directions`];
//! the binding and virtual button models are an input model's children, the initial value
//! models the vJoy list's).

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
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("gremlin_ui_profile_qml.h");

        #[cxx_name = "gremlin_ui_profile_register_types"]
        fn profile_register_types();
        #[cxx_name = "gremlin_ui_profile_make"]
        fn profile_make(name: &QString, parent: &QObject) -> *mut QObject;
        #[cxx_name = "gremlin_ui_profile_make_at"]
        fn profile_make_at(name: &QString, parent: usize) -> usize;
        #[cxx_name = "gremlin_ui_profile_object"]
        fn profile_object_variant(address: usize) -> QVariant;
        /// The address of the QObject a QVariant holds (0: none).
        #[cxx_name = "gremlin_ui_profile_address"]
        fn profile_object_address(value: &QVariant) -> usize;
    }

    // Lists each followed model (`gremlin_ui_profile_follow<T>`) and gives a model's address
    // as a QObject (`gremlin_ui_profile_address_of<T>`): the list models' QObject base is not
    // reachable through cxx-qt's casts.
    unsafe extern "C++" {
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_mode_list(model: &ModeListModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_mode_hierarchy(model: &ModeHierarchyModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_startup(model: &StartupModeModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_settings(model: &ProfileSettingsModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_vjoy_modes(model: &VJoyInputOrOutputModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_vjoy_outputs(model: &OutputVJoyListModel);
        #[cxx_name = "gremlin_ui_profile_follow"]
        fn profile_follow_binding(model: &InputItemBindingModel);
        #[cxx_name = "gremlin_ui_profile_address_of"]
        fn profile_address_vjoy_outputs(model: &OutputVJoyListModel) -> usize;
        #[cxx_name = "gremlin_ui_profile_address_of"]
        fn profile_address_input_item(model: &InputItemModel) -> usize;
        #[cxx_name = "gremlin_ui_profile_address_of"]
        fn profile_address_binding(model: &InputItemBindingModel) -> usize;
        #[cxx_name = "gremlin_ui_profile_notice"]
        fn profile_notice(name: &QString, index: i32) -> bool;
        #[cxx_name = "gremlin_ui_profile_qml_check"]
        fn profile_qml_check(
            qml: &QString,
            names: &QStringList,
            objects: &QList_QVariant,
        ) -> QString;
    }

    // ---- ModeListModel ----------------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        type ModeListModel = super::ModeListModelRust;

        #[cxx_override]
        fn row_count(self: &ModeListModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &ModeListModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &ModeListModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut ModeListModel>, name: &QString, index: i32);
    }

    // ---- ModeHierarchyModel -----------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(QString, undo_tip, READ = get_undo_tip, NOTIFY = modes_changed)]
        #[qproperty(QString, redo_tip, READ = get_redo_tip, NOTIFY = modes_changed)]
        #[qproperty(QString, last_change, READ = get_last_change, NOTIFY = modes_changed)]
        #[qproperty(QString, undone, READ = get_undone, NOTIFY = modes_changed)]
        type ModeHierarchyModel = super::ModeHierarchyModelRust;

        #[qsignal]
        fn modes_changed(self: Pin<&mut ModeHierarchyModel>);
        fn get_undo_tip(self: &ModeHierarchyModel) -> QString;
        fn get_redo_tip(self: &ModeHierarchyModel) -> QString;
        fn get_last_change(self: &ModeHierarchyModel) -> QString;
        fn get_undone(self: &ModeHierarchyModel) -> QString;
        #[qinvokable]
        fn name_taken(self: &ModeHierarchyModel, name: &QString, ignore: &QString) -> bool;
        #[qinvokable]
        fn new_mode(self: Pin<&mut ModeHierarchyModel>, name: &QString);
        #[qinvokable]
        fn rename_mode(self: Pin<&mut ModeHierarchyModel>, old_name: &QString, new_name: &QString);
        #[qinvokable]
        fn binding_count(self: &ModeHierarchyModel, name: &QString) -> i32;
        #[qinvokable]
        fn delete_mode(self: Pin<&mut ModeHierarchyModel>, name: &QString);
        #[qinvokable]
        fn undo(self: Pin<&mut ModeHierarchyModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut ModeHierarchyModel>);
        #[qinvokable]
        #[cxx_name = "setParent"]
        fn set_mode_parent(self: Pin<&mut ModeHierarchyModel>, mode: &QString, parent: &QString);
        #[qinvokable]
        fn valid_parents(self: &ModeHierarchyModel, name: &QString) -> QList_QVariant;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut ModeHierarchyModel>, name: &QString, index: i32);
    }

    // ---- StartupModeModel -------------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qproperty(i32, current_selection_index, READ = get_current_selection_index, WRITE = set_current_selection_index, NOTIFY = selection_changed)]
        type StartupModeModel = super::StartupModeModelRust;

        #[qsignal]
        fn selection_changed(self: Pin<&mut StartupModeModel>);
        fn get_current_selection_index(self: &StartupModeModel) -> i32;
        fn set_current_selection_index(self: Pin<&mut StartupModeModel>, index: i32);
        #[cxx_override]
        fn row_count(self: &StartupModeModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &StartupModeModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &StartupModeModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut StartupModeModel>, name: &QString, index: i32);
    }

    // ---- ProfileSettingsModel ---------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(f64, macro_default_delay, READ = get_macro_default_delay, WRITE = set_macro_default_delay, NOTIFY = settings_changed)]
        #[qproperty(bool, macro_delay_from_options, READ = get_macro_delay_from_options, WRITE = set_macro_delay_from_options, NOTIFY = settings_changed)]
        type ProfileSettingsModel = super::ProfileSettingsModelRust;

        #[qsignal]
        fn settings_changed(self: Pin<&mut ProfileSettingsModel>);
        fn get_macro_default_delay(self: &ProfileSettingsModel) -> f64;
        fn set_macro_default_delay(self: Pin<&mut ProfileSettingsModel>, delay: f64);
        fn get_macro_delay_from_options(self: &ProfileSettingsModel) -> bool;
        fn set_macro_delay_from_options(self: Pin<&mut ProfileSettingsModel>, follow: bool);
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut ProfileSettingsModel>, name: &QString, index: i32);
    }

    // ---- VJoyInputOrOutputModel -------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        type VJoyInputOrOutputModel = super::VJoyInputOrOutputModelRust;

        #[cxx_override]
        fn row_count(self: &VJoyInputOrOutputModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &VJoyInputOrOutputModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn set_data(
            self: Pin<&mut VJoyInputOrOutputModel>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;
        #[cxx_override]
        fn role_names(self: &VJoyInputOrOutputModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut VJoyInputOrOutputModel>, name: &QString, index: i32);
    }

    // ---- OutputVJoyListModel ----------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        type OutputVJoyListModel = super::OutputVJoyListModelRust;

        #[cxx_override]
        fn row_count(self: &OutputVJoyListModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &OutputVJoyListModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &OutputVJoyListModel) -> QHash_i32_QByteArray;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut OutputVJoyListModel>, name: &QString, index: i32);
    }

    // ---- OutputVJoyInitialValuesModel -------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        type OutputVJoyInitialValuesModel = super::OutputVJoyInitialValuesModelRust;

        #[cxx_override]
        fn row_count(self: &OutputVJoyInitialValuesModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &OutputVJoyInitialValuesModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn set_data(
            self: Pin<&mut OutputVJoyInitialValuesModel>,
            index: &QModelIndex,
            value: &QVariant,
            role: i32,
        ) -> bool;
        #[cxx_override]
        fn role_names(self: &OutputVJoyInitialValuesModel) -> QHash_i32_QByteArray;
    }

    // ---- LabelValueSelectionModel -----------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qproperty(QString, current_value, READ = get_current_value, WRITE = set_current_value, NOTIFY = selection_changed)]
        #[qproperty(i32, current_selection_index, READ = get_current_selection_index, NOTIFY = selection_changed)]
        type LabelValueSelectionModel = super::LabelValueSelectionModelRust;

        #[qsignal]
        fn selection_changed(self: Pin<&mut LabelValueSelectionModel>);
        fn get_current_value(self: &LabelValueSelectionModel) -> QString;
        fn set_current_value(self: Pin<&mut LabelValueSelectionModel>, value: &QString);
        fn get_current_selection_index(self: &LabelValueSelectionModel) -> i32;
        #[cxx_override]
        fn row_count(self: &LabelValueSelectionModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &LabelValueSelectionModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &LabelValueSelectionModel) -> QHash_i32_QByteArray;
    }

    // ---- VirtualButtonModel -----------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(f64, lower_limit, READ = get_lower_limit, WRITE = set_lower_limit, NOTIFY = lower_limit_changed)]
        #[qproperty(f64, upper_limit, READ = get_upper_limit, WRITE = set_upper_limit, NOTIFY = upper_limit_changed)]
        #[qproperty(QString, direction, READ = get_direction, WRITE = set_direction, NOTIFY = direction_changed)]
        #[qproperty(bool, hat_north, READ = get_hat_north, WRITE = set_hat_north, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_north_east, READ = get_hat_north_east, WRITE = set_hat_north_east, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_east, READ = get_hat_east, WRITE = set_hat_east, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_south_east, READ = get_hat_south_east, WRITE = set_hat_south_east, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_south, READ = get_hat_south, WRITE = set_hat_south, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_south_west, READ = get_hat_south_west, WRITE = set_hat_south_west, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_west, READ = get_hat_west, WRITE = set_hat_west, NOTIFY = hat_direction_changed)]
        #[qproperty(bool, hat_north_west, READ = get_hat_north_west, WRITE = set_hat_north_west, NOTIFY = hat_direction_changed)]
        type VirtualButtonModel = super::VirtualButtonModelRust;

        #[qsignal]
        fn lower_limit_changed(self: Pin<&mut VirtualButtonModel>);
        #[qsignal]
        fn upper_limit_changed(self: Pin<&mut VirtualButtonModel>);
        #[qsignal]
        fn direction_changed(self: Pin<&mut VirtualButtonModel>);
        #[qsignal]
        fn hat_direction_changed(self: Pin<&mut VirtualButtonModel>);
        fn get_lower_limit(self: &VirtualButtonModel) -> f64;
        fn set_lower_limit(self: Pin<&mut VirtualButtonModel>, value: f64);
        fn get_upper_limit(self: &VirtualButtonModel) -> f64;
        fn set_upper_limit(self: Pin<&mut VirtualButtonModel>, value: f64);
        fn get_direction(self: &VirtualButtonModel) -> QString;
        fn set_direction(self: Pin<&mut VirtualButtonModel>, value: &QString);
        fn get_hat_north(self: &VirtualButtonModel) -> bool;
        fn set_hat_north(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_north_east(self: &VirtualButtonModel) -> bool;
        fn set_hat_north_east(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_east(self: &VirtualButtonModel) -> bool;
        fn set_hat_east(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_south_east(self: &VirtualButtonModel) -> bool;
        fn set_hat_south_east(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_south(self: &VirtualButtonModel) -> bool;
        fn set_hat_south(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_south_west(self: &VirtualButtonModel) -> bool;
        fn set_hat_south_west(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_west(self: &VirtualButtonModel) -> bool;
        fn set_hat_west(self: Pin<&mut VirtualButtonModel>, on: bool);
        fn get_hat_north_west(self: &VirtualButtonModel) -> bool;
        fn set_hat_north_west(self: Pin<&mut VirtualButtonModel>, on: bool);
    }

    // ---- HatDirectionModel ------------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(bool, hat_north, READ = get_hat_north, WRITE = set_hat_north, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_north_east, READ = get_hat_north_east, WRITE = set_hat_north_east, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_east, READ = get_hat_east, WRITE = set_hat_east, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south_east, READ = get_hat_south_east, WRITE = set_hat_south_east, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south, READ = get_hat_south, WRITE = set_hat_south, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south_west, READ = get_hat_south_west, WRITE = set_hat_south_west, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_west, READ = get_hat_west, WRITE = set_hat_west, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_north_west, READ = get_hat_north_west, WRITE = set_hat_north_west, NOTIFY = directions_changed)]
        type HatDirectionModel = super::HatDirectionModelRust;

        #[qsignal]
        fn directions_changed(self: Pin<&mut HatDirectionModel>);
        fn get_hat_north(self: &HatDirectionModel) -> bool;
        fn set_hat_north(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_north_east(self: &HatDirectionModel) -> bool;
        fn set_hat_north_east(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_east(self: &HatDirectionModel) -> bool;
        fn set_hat_east(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_south_east(self: &HatDirectionModel) -> bool;
        fn set_hat_south_east(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_south(self: &HatDirectionModel) -> bool;
        fn set_hat_south(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_south_west(self: &HatDirectionModel) -> bool;
        fn set_hat_south_west(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_west(self: &HatDirectionModel) -> bool;
        fn set_hat_west(self: Pin<&mut HatDirectionModel>, on: bool);
        fn get_hat_north_west(self: &HatDirectionModel) -> bool;
        fn set_hat_north_west(self: Pin<&mut HatDirectionModel>, on: bool);
    }

    // ---- InputItemModel ---------------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        type InputItemModel = super::InputItemModelRust;

        #[cxx_override]
        fn row_count(self: &InputItemModel, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &InputItemModel, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &InputItemModel) -> QHash_i32_QByteArray;
        /// `deleteActionSequnce(binding)` (Python's spelling, kept for the QML).
        #[qinvokable]
        #[cxx_name = "deleteActionSequnce"]
        fn delete_action_sequence(self: Pin<&mut InputItemModel>, binding: &QVariant);
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut InputItemModel>,
            source: &QString,
            target: &QString,
            method: &QString,
        );
    }

    // ---- InputItemBindingModel --------------------------------------------------------
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(QString, behavior, READ = get_behavior, WRITE = set_behavior, NOTIFY = behavior_changed)]
        #[qproperty(QString, input_type, READ = get_input_type, NOTIFY = input_type_changed)]
        #[qproperty(*mut QObject, virtual_button, READ = get_virtual_button, NOTIFY = virtual_button_changed)]
        #[qproperty(*mut QObject, root_action, READ = get_root_action, NOTIFY = root_action_changed)]
        #[qproperty(QList_QVariant, user_feedback, READ = get_user_feedback, NOTIFY = user_feedback_changed)]
        type InputItemBindingModel = super::InputItemBindingModelRust;

        #[qsignal]
        fn behavior_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn virtual_button_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn root_action_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn input_type_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn user_feedback_changed(self: Pin<&mut InputItemBindingModel>);
        fn get_behavior(self: &InputItemBindingModel) -> QString;
        fn set_behavior(self: Pin<&mut InputItemBindingModel>, text: &QString);
        fn get_input_type(self: &InputItemBindingModel) -> QString;
        fn get_virtual_button(self: &InputItemBindingModel) -> *mut QObject;
        fn get_root_action(self: &InputItemBindingModel) -> *mut QObject;
        fn get_user_feedback(self: &InputItemBindingModel) -> QList_QVariant;
        #[qinvokable]
        fn action_count(self: &InputItemBindingModel) -> i32;
        #[qinvokable]
        #[cxx_name = "_onProfileNotice"]
        fn on_profile_notice(self: Pin<&mut InputItemBindingModel>, name: &QString, index: i32);
    }

    impl cxx_qt::Initialize for ModeListModel {}
    impl cxx_qt::Initialize for ModeHierarchyModel {}
    impl cxx_qt::Initialize for StartupModeModel {}
    impl cxx_qt::Initialize for ProfileSettingsModel {}
    impl cxx_qt::Initialize for VJoyInputOrOutputModel {}
    impl cxx_qt::Initialize for OutputVJoyListModel {}
    impl cxx_qt::Initialize for OutputVJoyInitialValuesModel {}
    impl cxx_qt::Initialize for LabelValueSelectionModel {}
    impl cxx_qt::Initialize for VirtualButtonModel {}
    impl cxx_qt::Initialize for HatDirectionModel {}
    impl cxx_qt::Initialize for InputItemModel {}
    impl cxx_qt::Initialize for InputItemBindingModel {}

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut ModeListModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut ModeListModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut StartupModeModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut StartupModeModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut VJoyInputOrOutputModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut VJoyInputOrOutputModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut OutputVJoyListModel>);
        #[inherit]
        fn end_reset_model(self: Pin<&mut OutputVJoyListModel>);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut InputItemModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_remove_rows(self: Pin<&mut InputItemModel>);
        #[inherit]
        fn begin_move_rows(
            self: Pin<&mut InputItemModel>,
            source_parent: &QModelIndex,
            source_first: i32,
            source_last: i32,
            destination_parent: &QModelIndex,
            destination_child: i32,
        ) -> bool;
        #[inherit]
        fn end_move_rows(self: Pin<&mut InputItemModel>);
    }
}

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::Arc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};
use gremlin_core::event::HatDirection;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, SubscriptionId, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;

use crate::profile_qml::bindings::{BindingAt, InputItem, ItemBinding};
use crate::profile_qml::buttons::{HatDirections, VirtualButton};
use crate::profile_qml::modes::{ModeHierarchy, ModeList};
use crate::profile_qml::selection::Selection;
use crate::profile_qml::settings::{
    InitialValues, OutputVjoys, ProfileSettings, StartupModes, VjoyDevice, VjoyModes,
};
use crate::profile_qml::{self as rules, Out, ProfilePort, SlotError};

const USER_ROLE: i32 = 0x0100;

type QHashRoles = QHash<QHashPair_i32_QByteArray>;
type VariantMap = QMap<QMapPair_QString_QVariant>;

fn roles(names: &[&str]) -> QHashRoles {
    let mut out = QHashRoles::default();
    for (i, name) in names.iter().enumerate() {
        out.insert(USER_ROLE + 1 + i as i32, QByteArray::from(*name));
    }
    out
}

fn role_of(names: &[&'static str], role: i32) -> Option<&'static str> {
    usize::try_from(role - USER_ROLE - 1)
        .ok()
        .and_then(|i| names.get(i).copied())
}

fn row_of(index: &QModelIndex) -> Option<usize> {
    if !index.is_valid() {
        return None;
    }
    usize::try_from(index.row()).ok()
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn text(s: &str) -> QVariant {
    QVariant::from(&QString::from(s))
}

/// The installed port (None: no profile, every answer empty).
fn port() -> Option<Arc<dyn ProfilePort>> {
    rules::port()
}

/// Logs a slot's failure as `<slot> raised: <class>: <text>` (RUST-H8-SLOT-RAISE).
fn raised(slot: &str, e: &SlotError) {
    log::error!(target: "system", "{slot} raised: {e}");
}

/// Sends the notices among `outs` through the port, in order, and calls `signal` for the
/// model's own signals, in their place.
fn replay(outs: Vec<Out>, mut signal: impl FnMut(&'static str)) {
    let port = port();
    for out in outs {
        match out {
            Out::Signal(name) => signal(name),
            Out::Notice(n) => {
                if let Some(p) = &port {
                    p.send(n);
                }
            }
            // Row events are made by the shells themselves, around their changes.
            Out::Reset | Out::RowsRemoved(..) | Out::RowsMoved { .. } => {}
        }
    }
}

/// What a model made by the program starts from (set just before it is made; its
/// `initialize` takes it).
enum Init {
    InitialValues(VjoyDevice),
    Selection(Selection),
    VirtualButton(BindingAt),
    Hat(Vec<HatDirection>),
    InputItem(ItemRef, i32),
    Binding(BindingAt, Option<i32>),
}

thread_local! {
    static NEXT: RefCell<Option<Init>> = const { RefCell::new(None) };
}

fn make_child(name: &str, parent: usize, init: Init) -> usize {
    NEXT.with(|n| *n.borrow_mut() = Some(init));
    let made = qobject::profile_make_at(&QString::from(name), parent);
    NEXT.with(|n| n.borrow_mut().take());
    made
}

fn take_init() -> Option<Init> {
    NEXT.with(|n| n.borrow_mut().take())
}

// ---- the program's entry points --------------------------------------------------------

/// Registers the 12 types in `Gremlin.Profile` 1.0 (before the main window's QML loads).
pub fn register_types() {
    qobject::profile_register_types();
}

/// The six types `ModelFactory.create` makes (MAIN-HOSTS: each is put in the factory's list
/// by `program_types::install`).
pub const FACTORY_MADE: [&str; 6] = [
    "ModeListModel",
    "ModeHierarchyModel",
    "StartupModeModel",
    "ProfileSettingsModel",
    "VJoyInputOrOutputModel",
    "OutputVJoyListModel",
];

/// `ModelFactory.create(name, parent)` by the parent's address, for [`FACTORY_MADE`]'s
/// types: the new object's address, 0 for any other name.
pub fn make_at(name: &str, parent: usize) -> usize {
    if FACTORY_MADE.contains(&name) {
        qobject::profile_make_at(&QString::from(name), parent)
    } else {
        0
    }
}

/// `ModelFactory.create(name, parent)` for this module's types that need only a parent;
/// None for any other name.
pub fn make(name: &str, parent: &cxx_qt::QObject) -> Option<usize> {
    let made = qobject::profile_make(&QString::from(name), parent);
    (!made.is_null()).then_some(made as usize)
}

/// An `InputItemModel` over an input or a pane's copy of one, a child of `parent`
/// (Backend's `getInputItem`, the binding pages' pane).
pub fn new_input_item(parent: usize, item: ItemRef, enumeration_index: i32) -> usize {
    make_child(
        "InputItemModel",
        parent,
        Init::InputItem(item, enumeration_index),
    )
}

/// A `LabelValueSelectionModel`, a child of `parent` (the action editors' pick lists).
pub fn new_selection(parent: usize, selection: Selection) -> usize {
    make_child(
        "LabelValueSelectionModel",
        parent,
        Init::Selection(selection),
    )
}

/// A `HatDirectionModel` over `directions`, a child of `parent`.
pub fn new_hat_directions(parent: usize, directions: Vec<HatDirection>) -> usize {
    make_child("HatDirectionModel", parent, Init::Hat(directions))
}

/// The topics the models follow.
const FOLLOWED: [Topic; 4] = [
    Topic::ProfileChanged,
    Topic::ModesChanged,
    Topic::ConfigChanged,
    Topic::InputItemChanged,
];

/// The program's wiring: one hub subscription per followed topic, delivered to every live
/// model on the main thread, in creation order. Queued (page 14, J1-D2 follow-up rule): the
/// models read the open profile when a notice comes, so they run after the sender has let
/// go of it (Python's slots ran at once; a model now catches up when the main thread is
/// next free).
pub fn install_notices(hub: &Arc<dyn NoticeHub>) -> Vec<SubscriptionId> {
    FOLLOWED
        .into_iter()
        .map(|topic| {
            hub.subscribe(
                topic,
                Delivery::Queued,
                Arc::new(move |n: &Notice| {
                    let index = match n {
                        Notice::InputItemChanged(i) => *i,
                        _ => 0,
                    };
                    qobject::profile_notice(&QString::from(topic.python_name()), index);
                }),
            )
        })
        .collect()
}

/// Tests: loads QML text in a new engine on the off-screen application (refused on any
/// other platform), with the objects at `objects` as context properties, and answers its
/// root's `result`.
#[cfg(test)]
pub fn qml_check(qml: &str, objects: &[(&str, usize)]) -> String {
    let qml = with_style_properties(qml);
    let mut names = cxx_qt_lib::QStringList::default();
    let mut list = QList::<QVariant>::default();
    for (name, address) in objects {
        names.append(QString::from(*name));
        list.append(qobject::profile_object_variant(*address));
    }
    qobject::profile_qml_check(&QString::from(qml.as_str()), &names, &list).to_string()
}

/// The controls the program's style (`theme/GremlinStyle`) gives properties of its own
/// (`actionId`, `noAction`, 13 S119/S127), with their style files.
#[cfg(test)]
const STYLE_CONTROLS: [(&str, &str); 9] = [
    (
        "Button",
        include_str!("../../../../theme/GremlinStyle/Button.qml"),
    ),
    (
        "CheckBox",
        include_str!("../../../../theme/GremlinStyle/CheckBox.qml"),
    ),
    (
        "ItemDelegate",
        include_str!("../../../../theme/GremlinStyle/ItemDelegate.qml"),
    ),
    (
        "MenuItem",
        include_str!("../../../../theme/GremlinStyle/MenuItem.qml"),
    ),
    (
        "RadioButton",
        include_str!("../../../../theme/GremlinStyle/RadioButton.qml"),
    ),
    (
        "RoundButton",
        include_str!("../../../../theme/GremlinStyle/RoundButton.qml"),
    ),
    (
        "Switch",
        include_str!("../../../../theme/GremlinStyle/Switch.qml"),
    ),
    (
        "TabButton",
        include_str!("../../../../theme/GremlinStyle/TabButton.qml"),
    ),
    (
        "ToolButton",
        include_str!("../../../../theme/GremlinStyle/ToolButton.qml"),
    ),
];

/// Test QML loads the stock controls (no style, no `Gremlin.Style`), which lack the
/// properties the program's style adds. When the text imports `QtQuick.Controls`, this
/// shadows each styled control with an inline component of the stock one carrying the
/// style file's own top-level `property` lines, so window text that sets them loads as in
/// the program. Text with no such import, no plain root line or its own stand-ins is kept.
#[cfg(test)]
fn with_style_properties(qml: &str) -> String {
    const STOCK: &str = "QcStock";
    if !qml.lines().any(|l| l.trim() == "import QtQuick.Controls")
        || qml.contains(&format!("as {STOCK}"))
        || STYLE_CONTROLS
            .iter()
            .any(|(name, _)| qml.contains(&format!("component {name}:")))
    {
        return qml.to_owned();
    }
    // The root object's line: the first at column 0 that opens a type, e.g. `Item {`.
    let mut at = 0;
    let mut root_end = None;
    for line in qml.split_inclusive('\n') {
        let t = line.trim_end();
        if t.starts_with(|c: char| c.is_ascii_uppercase()) && t.ends_with('{') {
            root_end = Some(at + line.len());
            break;
        }
        at += line.len();
    }
    let Some(root_end) = root_end else {
        return qml.to_owned();
    };
    let mut stand_ins = String::new();
    for (name, file) in STYLE_CONTROLS {
        let props: Vec<&str> = file
            .lines()
            .filter(|l| l.starts_with("    property "))
            .map(str::trim)
            .collect();
        stand_ins.push_str(&format!(
            "    component {name}: {STOCK}.{name} {{ {} }}\n",
            props.join("; ")
        ));
    }
    let mut out = String::with_capacity(qml.len() + stand_ins.len() + 40);
    out.push_str(&format!("import QtQuick.Controls as {STOCK}\n"));
    out.push_str(&qml[..root_end]);
    if !qml[..root_end].ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&stand_ins);
    out.push_str(&qml[root_end..]);
    out
}

/// Makes any of the 12 types with no parent (tests; the program's own makers set what a
/// model starts from).
#[cfg(test)]
fn make_bare(name: &str) -> usize {
    qobject::profile_make_at(&QString::from(name), 0)
}

#[cfg(test)]
mod tests; // QML-PROFILE: the types load in QML and follow the program, off-screen

// ---- ModeListModel ------------------------------------------------------------------------

/// Rust state behind `ModeListModel`.
#[derive(Default)]
pub struct ModeListModelRust {
    st: ModeList,
}

const MODE_ROLES: [&str; 3] = ["name", "parentName", "depth"];

impl cxx_qt::Initialize for qobject::ModeListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = ModeList::new(p.as_ref());
        }
        qobject::profile_follow_mode_list(&self);
    }
}

impl qobject::ModeListModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.rows().len())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&MODE_ROLES, role)) else {
            return QVariant::default();
        };
        let Some(r) = self.st.rows().get(row) else {
            return QVariant::default();
        };
        match role {
            "name" => text(&r.name),
            "parentName" => text(&r.parent_name),
            _ => QVariant::from(&r.depth),
        }
    }

    fn role_names(&self) -> QHashRoles {
        roles(&MODE_ROLES)
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name != "profileChanged" && name != "modesChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
    }
}

// ---- ModeHierarchyModel -------------------------------------------------------------------

/// Rust state behind `ModeHierarchyModel` (none: the Undo steps are the open profile's).
#[derive(Default)]
pub struct ModeHierarchyModelRust;

impl cxx_qt::Initialize for qobject::ModeHierarchyModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::profile_follow_mode_hierarchy(&self);
    }
}

impl qobject::ModeHierarchyModel {
    fn emit(mut self: Pin<&mut Self>, outs: Vec<Out>) {
        replay(outs, |_| self.as_mut().modes_changed());
    }

    fn emit_result(self: Pin<&mut Self>, slot: &str, outs: Result<Vec<Out>, SlotError>) {
        match outs {
            Ok(outs) => self.emit(outs),
            Err(e) => raised(slot, &e),
        }
    }

    fn get_undo_tip(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.undo_tip(p.as_ref()).as_str())
        })
    }

    fn get_redo_tip(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.redo_tip(p.as_ref()).as_str())
        })
    }

    fn get_last_change(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.last_change(p.as_ref()).as_str())
        })
    }

    fn get_undone(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.undone(p.as_ref()).as_str())
        })
    }

    fn name_taken(&self, name: &QString, ignore: &QString) -> bool {
        port().is_some_and(|p| {
            ModeHierarchy.name_taken(p.as_ref(), &name.to_string(), &ignore.to_string())
        })
    }

    fn new_mode(self: Pin<&mut Self>, name: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.new_mode(p.as_ref(), &name.to_string());
        self.emit_result("newMode", outs);
    }

    fn rename_mode(self: Pin<&mut Self>, old_name: &QString, new_name: &QString) {
        let Some(p) = port() else { return };
        let outs =
            ModeHierarchy.rename_mode(p.as_ref(), &old_name.to_string(), &new_name.to_string());
        self.emit_result("renameMode", outs);
    }

    fn binding_count(&self, name: &QString) -> i32 {
        port().map_or(0, |p| {
            ModeHierarchy.binding_count(p.as_ref(), &name.to_string())
        })
    }

    fn delete_mode(self: Pin<&mut Self>, name: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.delete_mode(p.as_ref(), &name.to_string());
        self.emit_result("deleteMode", outs);
    }

    fn undo(self: Pin<&mut Self>) {
        let Some(p) = port() else { return };
        self.emit(ModeHierarchy.undo(p.as_ref()));
    }

    fn redo(self: Pin<&mut Self>) {
        let Some(p) = port() else { return };
        self.emit(ModeHierarchy.redo(p.as_ref()));
    }

    fn set_mode_parent(self: Pin<&mut Self>, mode: &QString, parent: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.set_parent(p.as_ref(), &mode.to_string(), &parent.to_string());
        self.emit_result("setParent", outs);
    }

    fn valid_parents(&self, name: &QString) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        let Some(p) = port() else { return out };
        match ModeHierarchy.valid_parents(p.as_ref(), &name.to_string()) {
            Ok(names) => {
                for value in names {
                    let mut map = VariantMap::default();
                    map.insert(QString::from("value"), text(&value));
                    out.append(QVariant::from(&map));
                }
            }
            Err(e) => raised("validParents", &e),
        }
        out
    }

    fn on_profile_notice(self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() == "profileChanged" {
            self.emit(ModeHierarchy.on_profile_changed());
        }
    }
}

// ---- StartupModeModel ---------------------------------------------------------------------

/// Rust state behind `StartupModeModel`.
#[derive(Default)]
pub struct StartupModeModelRust {
    st: StartupModes,
}

const LABEL_VALUE: [&str; 2] = ["label", "value"];

impl cxx_qt::Initialize for qobject::StartupModeModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = StartupModes::new(p.as_ref());
        }
        qobject::profile_follow_startup(&self);
    }
}

impl qobject::StartupModeModel {
    fn get_current_selection_index(&self) -> i32 {
        port().map_or(0, |p| self.st.current_index(p.as_ref()))
    }

    fn set_current_selection_index(mut self: Pin<&mut Self>, index: i32) {
        let Some(p) = port() else { return };
        match self.st.set_current_index(p.as_ref(), index) {
            Ok(outs) => replay(outs, |_| self.as_mut().selection_changed()),
            Err(e) => raised("currentSelectionIndex", &e),
        }
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.names().len())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&LABEL_VALUE, role)) else {
            return QVariant::default();
        };
        match (role, self.st.names().get(row)) {
            ("label", Some(name)) => text(name),
            ("value", Some(_)) => QVariant::from(&count(row)),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHashRoles {
        roles(&LABEL_VALUE)
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name != "profileChanged" && name != "modesChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let outs = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
        replay(outs, |_| self.as_mut().selection_changed());
    }
}

// ---- ProfileSettingsModel -----------------------------------------------------------------

/// Rust state behind `ProfileSettingsModel` (none: every answer reads the profile).
#[derive(Default)]
pub struct ProfileSettingsModelRust;

impl cxx_qt::Initialize for qobject::ProfileSettingsModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::profile_follow_settings(&self);
    }
}

impl qobject::ProfileSettingsModel {
    fn get_macro_default_delay(&self) -> f64 {
        port().map_or(0.0, |p| ProfileSettings.macro_default_delay(p.as_ref()))
    }

    fn set_macro_default_delay(mut self: Pin<&mut Self>, delay: f64) {
        let Some(p) = port() else { return };
        let outs = ProfileSettings.set_macro_default_delay(p.as_ref(), delay);
        replay(outs, |_| self.as_mut().settings_changed());
    }

    fn get_macro_delay_from_options(&self) -> bool {
        port().is_none_or(|p| ProfileSettings.macro_delay_from_options(p.as_ref()))
    }

    fn set_macro_delay_from_options(mut self: Pin<&mut Self>, follow: bool) {
        let Some(p) = port() else { return };
        let outs = ProfileSettings.set_macro_delay_from_options(p.as_ref(), follow);
        replay(outs, |_| self.as_mut().settings_changed());
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name == "profileChanged" || name == "configChanged" {
            replay(ProfileSettings.changed(), |_| {
                self.as_mut().settings_changed()
            });
        }
    }
}

// ---- VJoyInputOrOutputModel ---------------------------------------------------------------

/// Rust state behind `VJoyInputOrOutputModel`.
#[derive(Default)]
pub struct VJoyInputOrOutputModelRust {
    st: VjoyModes,
}

const VJOY_ROLES: [&str; 2] = ["vid", "isInput"];

impl cxx_qt::Initialize for qobject::VJoyInputOrOutputModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = VjoyModes::new(p.as_ref());
        }
        qobject::profile_follow_vjoy_modes(&self);
    }
}

impl qobject::VJoyInputOrOutputModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.devices().len())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&VJOY_ROLES, role)) else {
            return QVariant::default();
        };
        let Some(d) = self.st.devices().get(row) else {
            return QVariant::default();
        };
        match role {
            "vid" => QVariant::from(&i32::try_from(d.vjoy_id).unwrap_or(0)),
            _ => port()
                .and_then(|p| self.st.is_input(p.as_ref(), row))
                .map_or_else(QVariant::default, |b| QVariant::from(&b)),
        }
    }

    fn set_data(self: Pin<&mut Self>, index: &QModelIndex, value: &QVariant, role: i32) -> bool {
        if role_of(&VJOY_ROLES, role) != Some("isInput") {
            return false;
        }
        let (Some(row), Some(p)) = (row_of(index), port()) else {
            return false;
        };
        let on = value.value::<bool>().unwrap_or(false);
        match self.st.set_is_input(p.as_ref(), row, on) {
            Ok(outs) => {
                // The notices come back here (profileChanged resets this model too).
                replay(outs, |_| {});
                true
            }
            Err(e) => {
                raised("setData", &e);
                false
            }
        }
    }

    fn role_names(&self) -> QHashRoles {
        roles(&VJOY_ROLES)
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() != "profileChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
    }
}

// ---- OutputVJoyListModel ------------------------------------------------------------------

/// Rust state behind `OutputVJoyListModel`: one initial values model per row, made again
/// only on a reset (upstream 9602a510).
#[derive(Default)]
pub struct OutputVJoyListModelRust {
    st: OutputVjoys,
    children: Vec<usize>,
}

const OUTPUT_ROLES: [&str; 2] = ["vjoyId", "initialValuesModel"];

impl qobject::OutputVJoyListModel {
    fn make_children(mut self: Pin<&mut Self>) {
        let me = qobject::profile_address_vjoy_outputs(&self);
        let devices = self.st.devices().to_vec();
        let made: Vec<usize> = devices
            .into_iter()
            .map(|d| make_child("OutputVJoyInitialValuesModel", me, Init::InitialValues(d)))
            .collect();
        self.as_mut().rust_mut().children = made;
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.devices().len())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&OUTPUT_ROLES, role)) else {
            return QVariant::default();
        };
        match role {
            "vjoyId" => self
                .st
                .devices()
                .get(row)
                .map_or_else(QVariant::default, |d| {
                    QVariant::from(&i32::try_from(d.vjoy_id).unwrap_or(0))
                }),
            _ => self
                .children
                .get(row)
                .map_or_else(QVariant::default, |a| qobject::profile_object_variant(*a)),
        }
    }

    fn role_names(&self) -> QHashRoles {
        roles(&OUTPUT_ROLES)
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() != "profileChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        for old in std::mem::take(&mut self.as_mut().rust_mut().children) {
            gremlin_ui_shim::app_ffi::app_shim::object_delete_later(old);
        }
        self.as_mut().make_children();
        self.as_mut().end_reset_model();
    }
}

impl cxx_qt::Initialize for qobject::OutputVJoyListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = OutputVjoys::new(p.as_ref());
        }
        self.as_mut().make_children();
        qobject::profile_follow_vjoy_outputs(&self);
    }
}

// ---- OutputVJoyInitialValuesModel ---------------------------------------------------------

/// Rust state behind `OutputVJoyInitialValuesModel`.
#[derive(Default)]
pub struct OutputVJoyInitialValuesModelRust {
    st: InitialValues,
}

impl cxx_qt::Initialize for qobject::OutputVJoyInitialValuesModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::InitialValues(d)) = take_init() {
            self.as_mut().rust_mut().st = InitialValues::new(d);
        }
    }
}

impl qobject::OutputVJoyInitialValuesModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.row_count())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&LABEL_VALUE, role)) else {
            return QVariant::default();
        };
        match role {
            "label" => self
                .st
                .label(row)
                .map_or_else(QVariant::default, |l| text(&l)),
            _ => port()
                .and_then(|p| self.st.value(p.as_ref(), row))
                .map_or_else(QVariant::default, |v| QVariant::from(&v)),
        }
    }

    fn set_data(self: Pin<&mut Self>, index: &QModelIndex, value: &QVariant, role: i32) -> bool {
        if role_of(&LABEL_VALUE, role) != Some("value") {
            return false;
        }
        let (Some(row), Some(p), Some(v)) = (row_of(index), port(), value.value::<f64>()) else {
            return false;
        };
        self.st.set_value(p.as_ref(), row, v)
    }

    fn role_names(&self) -> QHashRoles {
        roles(&LABEL_VALUE)
    }
}

// ---- LabelValueSelectionModel -------------------------------------------------------------

/// Rust state behind `LabelValueSelectionModel`.
#[derive(Default)]
pub struct LabelValueSelectionModelRust {
    st: Selection,
}

const SELECTION_ROLES: [&str; 4] = ["label", "value", "bootstrap", "imageIcon"];

impl cxx_qt::Initialize for qobject::LabelValueSelectionModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Selection(s)) = take_init() {
            self.as_mut().rust_mut().st = s;
        }
    }
}

impl qobject::LabelValueSelectionModel {
    fn get_current_value(&self) -> QString {
        QString::from(self.st.current_value().as_str())
    }

    fn set_current_value(mut self: Pin<&mut Self>, value: &QString) {
        let outs = self
            .as_mut()
            .rust_mut()
            .st
            .set_current_value(&value.to_string());
        replay(outs, |_| self.as_mut().selection_changed());
    }

    fn get_current_selection_index(&self) -> i32 {
        self.st.current_index()
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.row_count())
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&SELECTION_ROLES, role)) else {
            return QVariant::default();
        };
        let Some((label, value, bootstrap, icon)) = self.st.row(row) else {
            return QVariant::default();
        };
        text(match role {
            "label" => label,
            "value" => value,
            "bootstrap" => bootstrap,
            _ => icon,
        })
    }

    fn role_names(&self) -> QHashRoles {
        roles(&SELECTION_ROLES)
    }
}

// ---- VirtualButtonModel -------------------------------------------------------------------

/// Rust state behind `VirtualButtonModel`.
#[derive(Default)]
pub struct VirtualButtonModelRust {
    st: Option<VirtualButton>,
}

impl cxx_qt::Initialize for qobject::VirtualButtonModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::VirtualButton(at)) = take_init() {
            self.as_mut().rust_mut().st = Some(VirtualButton::new(at));
        }
    }
}

macro_rules! hat_property {
    ($model:ty, $get:ident, $set:ident, $dir:expr) => {
        impl $model {
            fn $get(&self) -> bool {
                self.hat($dir)
            }

            fn $set(self: Pin<&mut Self>, on: bool) {
                self.set_hat($dir, on);
            }
        }
    };
}

impl qobject::VirtualButtonModel {
    fn with<T: Default>(&self, f: impl FnOnce(&VirtualButton, &dyn ProfilePort) -> T) -> T {
        match (&self.st, port()) {
            (Some(vb), Some(p)) => f(vb, p.as_ref()),
            _ => T::default(),
        }
    }

    fn edit(
        mut self: Pin<&mut Self>,
        slot: &str,
        f: impl FnOnce(&VirtualButton, &dyn ProfilePort) -> Result<Vec<Out>, SlotError>,
    ) {
        let outs = match (&self.st, port()) {
            (Some(vb), Some(p)) => f(vb, p.as_ref()),
            _ => return,
        };
        match outs {
            Ok(outs) => replay(outs, |name| match name {
                "lowerLimitChanged" => self.as_mut().lower_limit_changed(),
                "upperLimitChanged" => self.as_mut().upper_limit_changed(),
                "directionChanged" => self.as_mut().direction_changed(),
                _ => self.as_mut().hat_direction_changed(),
            }),
            Err(e) => raised(slot, &e),
        }
    }

    fn get_lower_limit(&self) -> f64 {
        self.with(|vb, p| vb.lower_limit(p))
    }

    fn set_lower_limit(self: Pin<&mut Self>, value: f64) {
        self.edit("lowerLimit", |vb, p| vb.set_lower_limit(p, value));
    }

    fn get_upper_limit(&self) -> f64 {
        self.with(|vb, p| vb.upper_limit(p))
    }

    fn set_upper_limit(self: Pin<&mut Self>, value: f64) {
        self.edit("upperLimit", |vb, p| vb.set_upper_limit(p, value));
    }

    fn get_direction(&self) -> QString {
        QString::from(self.with(|vb, p| vb.direction(p)).as_str())
    }

    fn set_direction(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.edit("direction", |vb, p| vb.set_direction(p, &value));
    }

    fn hat(&self, direction: HatDirection) -> bool {
        self.with(|vb, p| vb.hat_state(p, direction))
    }

    fn set_hat(self: Pin<&mut Self>, direction: HatDirection, on: bool) {
        self.edit("hat direction", |vb, p| vb.set_hat_state(p, direction, on));
    }
}

hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north,
    set_hat_north,
    HatDirection::North
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north_east,
    set_hat_north_east,
    HatDirection::NorthEast
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_east,
    set_hat_east,
    HatDirection::East
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south_east,
    set_hat_south_east,
    HatDirection::SouthEast
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south,
    set_hat_south,
    HatDirection::South
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_south_west,
    set_hat_south_west,
    HatDirection::SouthWest
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_west,
    set_hat_west,
    HatDirection::West
);
hat_property!(
    qobject::VirtualButtonModel,
    get_hat_north_west,
    set_hat_north_west,
    HatDirection::NorthWest
);

// ---- HatDirectionModel --------------------------------------------------------------------

/// Rust state behind `HatDirectionModel`.
#[derive(Default)]
pub struct HatDirectionModelRust {
    st: HatDirections,
}

impl cxx_qt::Initialize for qobject::HatDirectionModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Hat(directions)) = take_init() {
            self.as_mut().rust_mut().st = HatDirections { directions };
        }
    }
}

impl qobject::HatDirectionModel {
    fn hat(&self, direction: HatDirection) -> bool {
        self.st.state(direction)
    }

    fn set_hat(mut self: Pin<&mut Self>, direction: HatDirection, on: bool) {
        let outs = self.as_mut().rust_mut().st.set_state(direction, on);
        replay(outs, |_| self.as_mut().directions_changed());
    }
}

hat_property!(
    qobject::HatDirectionModel,
    get_hat_north,
    set_hat_north,
    HatDirection::North
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_north_east,
    set_hat_north_east,
    HatDirection::NorthEast
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_east,
    set_hat_east,
    HatDirection::East
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south_east,
    set_hat_south_east,
    HatDirection::SouthEast
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south,
    set_hat_south,
    HatDirection::South
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_south_west,
    set_hat_south_west,
    HatDirection::SouthWest
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_west,
    set_hat_west,
    HatDirection::West
);
hat_property!(
    qobject::HatDirectionModel,
    get_hat_north_west,
    set_hat_north_west,
    HatDirection::NorthWest
);

// ---- InputItemModel -----------------------------------------------------------------------

/// Rust state behind `InputItemModel`: one binding model per binding (by its root action),
/// reused while the binding stays (GL-254, 05 RB18).
#[derive(Default)]
pub struct InputItemModelRust {
    st: Option<InputItem>,
    children: RefCell<Vec<(String, usize)>>,
}

impl cxx_qt::Initialize for qobject::InputItemModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::InputItem(item, index)) = take_init() {
            self.as_mut().rust_mut().st = Some(InputItem::new(item, index));
        }
    }
}

impl qobject::InputItemModel {
    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        match (&self.st, port()) {
            (Some(item), Some(p)) => count(item.row_count(p.as_ref())),
            _ => 0,
        }
    }

    /// The binding model of a row (`_binding_model`): made once per binding.
    fn data(&self, index: &QModelIndex, _role: i32) -> QVariant {
        let (Some(row), Some(p), Some(item)) = (row_of(index), port(), self.st.as_ref()) else {
            return QVariant::default();
        };
        let roots = item.roots(p.as_ref());
        let Some(root) = roots.get(row).cloned() else {
            return QVariant::default();
        };
        if let Some((_, address)) = self.children.borrow().iter().find(|(r, _)| *r == root) {
            return qobject::profile_object_variant(*address);
        }
        let me = qobject::profile_address_input_item(self);
        let at = BindingAt {
            item: item.item().clone(),
            root: root.clone(),
        };
        let made = make_child(
            "InputItemBindingModel",
            me,
            Init::Binding(at, Some(item.enumeration_index())),
        );
        let mut children = self.children.borrow_mut();
        // Bindings no longer on this input let go of their models (they stay children).
        children.retain(|(r, _)| roots.contains(r));
        children.push((root, made));
        qobject::profile_object_variant(made)
    }

    fn role_names(&self) -> QHashRoles {
        // A fake role so the delegate has `modelData`.
        roles(&["fake"])
    }

    fn delete_action_sequence(mut self: Pin<&mut Self>, binding: &QVariant) {
        let (Some(item), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        let address = qobject::profile_object_address(binding);
        let Some(root) = self
            .children
            .borrow()
            .iter()
            .find(|(_, a)| *a == address)
            .map(|(r, _)| r.clone())
        else {
            return;
        };
        let Some(row) = item.delete_row(p.as_ref(), &root) else {
            return;
        };
        let at = count(row);
        self.as_mut()
            .begin_remove_rows(&QModelIndex::default(), at, at);
        let result = item.delete(p.as_ref(), row);
        self.as_mut().end_remove_rows();
        match result {
            Ok(outs) => replay(outs, |_| {}),
            Err(e) => raised("deleteActionSequnce", &e),
        }
    }

    fn drop_action(mut self: Pin<&mut Self>, source: &QString, target: &QString, method: &QString) {
        let (Some(item), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        let Some(mv) = item.plan_drop(
            p.as_ref(),
            &source.to_string(),
            &target.to_string(),
            &method.to_string(),
        ) else {
            return;
        };
        let none = QModelIndex::default();
        if !self.as_mut().begin_move_rows(
            &none,
            count(mv.source),
            count(mv.source),
            &none,
            count(mv.destination),
        ) {
            return;
        }
        let result = item.apply_drop(p.as_ref(), mv);
        self.as_mut().end_move_rows();
        if let Err(e) = result {
            raised("dropAction", &e);
        }
    }
}

// ---- InputItemBindingModel ----------------------------------------------------------------

/// Rust state behind `InputItemBindingModel`.
#[derive(Default)]
pub struct InputItemBindingModelRust {
    st: Option<ItemBinding>,
    virtual_button: usize,
    /// This model's own address (its action-tree editors are its children).
    me: usize,
}

impl Drop for InputItemBindingModelRust {
    fn drop(&mut self) {
        if self.me != 0 {
            crate::action_tree_editors::detach(self.me);
        }
    }
}

impl cxx_qt::Initialize for qobject::InputItemBindingModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Binding(at, index)) = take_init() {
            let me = qobject::profile_address_binding(&self);
            let vb = make_child("VirtualButtonModel", me, Init::VirtualButton(at.clone()));
            crate::action_tree_editors::attach(me, at.clone(), i64::from(index.unwrap_or(0)));
            let mut state = self.as_mut().rust_mut();
            state.st = Some(ItemBinding::new(at, index));
            state.virtual_button = vb;
            state.me = me;
        }
        qobject::profile_follow_binding(&self);
    }
}

impl qobject::InputItemBindingModel {
    fn get_behavior(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.behavior(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    fn set_behavior(mut self: Pin<&mut Self>, value: &QString) {
        let (Some(b), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        match b.set_behavior(p.as_ref(), &value.to_string()) {
            Ok(outs) => {
                if !outs.is_empty() {
                    // The tree changed: its editors are made again first (Python
                    // `_create_action_models` ran before the signals).
                    if let Some(backend) = crate::action_editor_backend::installed() {
                        backend.sync_tree(b.at());
                    }
                    crate::action_tree_editors::remake(self.me);
                }
                replay(outs, |name| match name {
                    "behaviorChanged" => self.as_mut().behavior_changed(),
                    _ => self.as_mut().root_action_changed(),
                })
            }
            Err(e) => raised("behavior", &e),
        }
    }

    fn get_input_type(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.input_type(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    fn get_virtual_button(&self) -> *mut cxx_qt::QObject {
        self.virtual_button as *mut cxx_qt::QObject
    }

    /// The root action's editor object (`action_tree_editors`: one editor per node of the
    /// binding's tree, made on first read; null without an editor backend).
    fn get_root_action(&self) -> *mut cxx_qt::QObject {
        crate::action_tree_editors::root_editor(self.me) as *mut cxx_qt::QObject
    }

    fn get_user_feedback(&self) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        if let (Some(b), Some(p)) = (&self.st, port()) {
            for f in b.user_feedback(p.as_ref()) {
                let mut map = VariantMap::default();
                map.insert(
                    QString::from("type"),
                    QVariant::from(&i32::try_from(f.kind.value()).unwrap_or(0)),
                );
                map.insert(QString::from("message"), text(&f.message));
                out.append(QVariant::from(&map));
            }
        }
        out
    }

    fn action_count(&self) -> i32 {
        match (&self.st, port()) {
            (Some(b), Some(_)) => port().map_or(0, |p| b.action_count(p.as_ref())),
            _ => 0,
        }
    }

    fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, index: i32) {
        if name.to_string() != "inputItemChanged" {
            return;
        }
        let now = gremlin_core::clock::program().monotonic();
        let outs = match self.as_mut().rust_mut().st.as_mut() {
            Some(b) => b.on_input_item_changed(index, now),
            None => return,
        };
        replay(outs, |_| self.as_mut().user_feedback_changed());
    }
}
