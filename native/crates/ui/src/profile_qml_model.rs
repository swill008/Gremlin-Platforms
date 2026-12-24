// SPDX-License-Identifier: GPL-3.0-only

//! The QML module `Gremlin.Profile` (the profile's QML types): 12 Qt objects registered under their
//! QML names by [`register_types`] (`profile_qml.cpp`), thin shells over the rules in
//! [`crate::profile_qml`]. The open profile and the program around it come through the installed
//! [`ProfilePort`]; the program's notices reach the models through [`install_notices`] (one hub
//! subscription per topic, delivered to every live model in creation order).
//!
//! Made by: `ModelFactory.create` for the six that need only a parent ([`make`]); the program for
//! the rest ([`new_input_item`], [`new_selection`], [`new_hat_directions`]; the binding and virtual
//! button models are an input model's children, the initial value models the vJoy list's).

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
        #[qproperty(QString, note, READ = get_note, WRITE = set_note, NOTIFY = note_changed)]
        #[qproperty(QList_QVariant, user_feedback, READ = get_user_feedback, NOTIFY = user_feedback_changed)]
        type InputItemBindingModel = super::InputItemBindingModelRust;

        #[qsignal]
        fn behavior_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn virtual_button_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn note_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn input_type_changed(self: Pin<&mut InputItemBindingModel>);
        #[qsignal]
        fn user_feedback_changed(self: Pin<&mut InputItemBindingModel>);
        fn get_behavior(self: &InputItemBindingModel) -> QString;
        fn set_behavior(self: Pin<&mut InputItemBindingModel>, text: &QString);
        fn get_input_type(self: &InputItemBindingModel) -> QString;
        fn get_virtual_button(self: &InputItemBindingModel) -> *mut QObject;
        fn get_note(self: &InputItemBindingModel) -> QString;
        fn set_note(self: Pin<&mut InputItemBindingModel>, text: &QString);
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
use std::sync::atomic::{AtomicBool, Ordering};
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

/// Logs a slot's failure as `<slot> raised: <what>: <detail>` (RUST-H8-SLOT-RAISE).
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
    /// The control box dialog's binding model: its edits are held until OK ([`new_binding`]).
    HeldBinding(BindingAt, Option<i32>),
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

/// What the control box dialog holds until OK (`None`: unchanged; the virtual button's
/// `Some(None)` is "none"). EDBACK's `box_ok(0)` reads it and writes it in one Undo step.
pub use crate::profile_qml::bindings::HeldEdits as HeldBindingEdits;

thread_local! {
    /// The control box dialog models made by [`new_binding`]: address to start id.
    static HELD_MODELS: RefCell<Vec<HeldModel>> = const { RefCell::new(Vec::new()) };
}

/// One dialog model: its address, its start and the editor's flag (true while it holds an edit).
struct HeldModel {
    address: usize,
    start: String,
    flag: Option<Arc<AtomicBool>>,
}

/// Gives the dialog model at `address` the editor's flag: the model stores `true` into it while it
/// holds an edit and `false` when nothing is held (or it is gone). Call it right after
/// [`new_binding`]; `delete_later` drops the model's clone.
pub fn set_edits_flag(address: usize, has_edits: Arc<AtomicBool>) {
    HELD_MODELS.with(|h| {
        if let Some(m) = h.borrow_mut().iter_mut().find(|m| m.address == address) {
            m.flag = Some(has_edits);
        }
    });
}

/// Stores into the flags of the dialog models of `start` whether they hold an edit.
pub(crate) fn report_held(start: &str) {
    let on = crate::profile_qml::bindings::held(start).is_some_and(|e| !e.is_empty());
    HELD_MODELS.with(|h| {
        for m in h.borrow().iter().filter(|m| m.start == start) {
            if let Some(flag) = &m.flag {
                flag.store(on, Ordering::SeqCst);
            }
        }
    });
}

/// The `InputItemBindingModel` of the control box's settings dialog (16 S85; USER 1 a)): a child
/// of `parent` over one binding, which holds its Treat as, virtual button and Note edits until the
/// editor's OK writes them ([`held_binding_edits`]) and drops the model (`delete_later`).
pub fn new_binding(parent: usize, at: BindingAt, enumeration_index: i32) -> usize {
    let start = at.root.clone();
    let made = make_child(
        "InputItemBindingModel",
        parent,
        Init::HeldBinding(at, Some(enumeration_index)),
    );
    if made != 0 {
        HELD_MODELS.with(|h| {
            h.borrow_mut().push(HeldModel {
                address: made,
                start,
                flag: None,
            });
        });
    }
    made
}

/// What the dialog model at `address` holds (Qt thread). None for an address `new_binding` did not
/// make, or when nothing is held.
pub fn held_binding_edits(address: usize) -> Option<HeldBindingEdits> {
    let start = HELD_MODELS.with(|h| {
        h.borrow()
            .iter()
            .find(|m| m.address == address)
            .map(|m| m.start.clone())
    })?;
    crate::profile_qml::bindings::held(&start).filter(|e| !e.is_empty())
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
/// model on the main thread, in creation order. Queued (page 14, follow-up rule): the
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
                    qobject::profile_notice(&QString::from(topic.name()), index);
                }),
            )
        })
        .collect()
}

/// Makes any of the 12 types with no parent (tests; the program's own makers set what a
/// model starts from).
#[cfg(test)]
fn make_bare(name: &str) -> usize {
    qobject::profile_make_at(&QString::from(name), 0)
}

#[cfg(test)]
mod tests; // QML-PROFILE: the types load in QML and follow the program, off-screen

// The models' Rust side, one file per subject (the bridge above stays in this file).
mod bindings; // InputItemModel, InputItemBindingModel
mod buttons; // VirtualButtonModel, HatDirectionModel
mod modes; // ModeListModel, ModeHierarchyModel
mod selection; // LabelValueSelectionModel
mod settings; // startup mode, profile settings, vJoy input/output, initial values
#[cfg(test)]
mod test_qml; // tests: QML text in an off-screen engine

pub use bindings::{InputItemBindingModelRust, InputItemModelRust};
pub use buttons::{HatDirectionModelRust, VirtualButtonModelRust};
pub use modes::{ModeHierarchyModelRust, ModeListModelRust};
pub use selection::LabelValueSelectionModelRust;
pub use settings::{
    OutputVJoyInitialValuesModelRust, OutputVJoyListModelRust, ProfileSettingsModelRust,
    StartupModeModelRust, VJoyInputOrOutputModelRust,
};
#[cfg(test)]
pub use test_qml::qml_check;
