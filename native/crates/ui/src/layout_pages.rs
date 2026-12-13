// SPDX-License-Identifier: GPL-3.0-only

//! The four binding pages' makers (J3 WIRE-PAGES): a model made by QML asks the program for its
//! page's backend here. The program installs one [`LayoutPageMakers`] at start (the app's
//! `layout_pages::install_program`); each call builds one backend for one new model on the
//! main thread, over the owners the program holds, with the page's own profile questions
//! ([`RustLayoutProfile`], PG-P) shared with the model as its [`LayoutHost`].
//!
//! Python: `rust_install.install_hardware_layout` / `install_keyboard` / `install_osc_layout` /
//! `install_logical_layout` (`set_*_backend(factory)`); the factories are these makers.

use std::sync::{Arc, RwLock};

use crate::backends::hardware_layout::{AnnouncedInputs, RustHardwareBackend};
use crate::backends::keyboard_layout::RustKeyboardBackend;
use crate::backends::layout_profile::{PaneModels, RustLayoutProfile};
use crate::backends::logical_layout::RustLogicalBackend;
use crate::backends::osc_layout::{Notices, RustOscBackend};
use crate::binding_pages::qt_base::{EventQueue, LayoutHost};

/// A new Device Bindings model's backend and its host.
pub struct HardwareMade {
    pub backend: RustHardwareBackend<RustLayoutProfile>,
    pub host: Arc<dyn LayoutHost>,
}

/// A new Keyboard model's backend and its host.
pub struct KeyboardMade {
    pub backend: RustKeyboardBackend<RustLayoutProfile>,
    pub host: Arc<dyn LayoutHost>,
}

/// A new Logical Device model's backend and its host.
pub struct LogicalMade {
    pub backend: RustLogicalBackend<RustLayoutProfile>,
    pub host: Arc<dyn LayoutHost>,
}

/// A new OSC model's backend and its host.
pub struct OscMade {
    pub backend: RustOscBackend<RustLayoutProfile>,
    pub host: Arc<dyn LayoutHost>,
}

/// What the program makes for a new page model (each on the main thread, one per model: the
/// pane's draft is the page's own).
pub trait LayoutPageMakers: Send + Sync {
    /// `queue` is the model's event queue, `inputs` its announced input indices.
    fn hardware(&self, queue: EventQueue, inputs: AnnouncedInputs) -> HardwareMade;
    fn keyboard(&self, queue: EventQueue) -> KeyboardMade;
    fn logical(&self, queue: EventQueue) -> LogicalMade;
    /// `notices` is the list the model keeps a notice in while a step runs.
    fn osc(&self, queue: EventQueue, notices: Notices) -> OscMade;
}

static MAKERS: RwLock<Option<Arc<dyn LayoutPageMakers>>> = RwLock::new(None);

/// Installs the program's makers (replaces an earlier set).
pub fn install(makers: Arc<dyn LayoutPageMakers>) {
    *MAKERS.write().unwrap_or_else(|e| e.into_inner()) = Some(makers);
}

/// Takes the makers away (program end, tests).
pub fn uninstall() {
    *MAKERS.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed makers; `None` (logged by the model) before the program installs them.
pub fn makers() -> Option<Arc<dyn LayoutPageMakers>> {
    MAKERS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The pane's `InputItemModel` over a draft of the open profile (QML-PROFILE's model), a child
/// of the page model; dropped with `deleteLater()` (Python's `make_pane_model` /
/// `drop_pane_model`).
pub struct QtPaneModels;

impl PaneModels for QtPaneModels {
    fn make(&self, page_model: usize, draft: gremlin_core::profile_model::DraftId) -> usize {
        crate::profile_qml_model::new_input_item(
            page_model,
            gremlin_core::profile_model::library_ops::ItemRef::Draft(draft),
            0,
        )
    }

    fn drop_model(&self, pane: usize) {
        crate::action_editor_models::delete_later(pane);
    }
}
