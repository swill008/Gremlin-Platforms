// SPDX-License-Identifier: GPL-3.0-only

//! The graphics choices made at start (01 S221-S223): Options' **Draw with the processor
//! (software)** (`ui/general/software-drawing`, read once here, so a change counts from the next
//! start) and the start switches `--release-hidden-graphics` and `--shared-graphics-device`
//! (test switches, read by [`StartFlags`], never saved). [`before_qt`] runs before the
//! application is made (the render loop the shared device needs), [`after_qt`] right after it,
//! before the first window. The Qt side is `gremlin_ui::graphics_options`.

use gremlin_core::config::{Config, Value};

use crate::start_flags::StartFlags;

/// The setting of 01 S223 (section, group, name).
pub(crate) const SOFTWARE_DRAWING: (&str, &str, &str) = ("ui", "general", "software-drawing");

/// The render loop the shared device needs: a Direct3D 11 device context is safe on one thread
/// only, and Qt's threaded loop draws each window on a thread of its own.
pub(crate) const SHARED_DEVICE_LOOP: &str = "basic";

/// What this start asks of Qt's drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plan {
    /// 01 S223: Qt's software scene graph for every window.
    pub software: bool,
    /// 01 S221: a hidden tool window lets go of its graphics.
    pub release_hidden: bool,
    /// 01 S222: one graphics device for every window; off while software drawing is on
    /// (software drawing wins).
    pub shared_device: bool,
}

/// Whether Options' Draw with the processor (software) is on; off when unset or unreadable.
pub(crate) fn software_drawing(config: Option<&Config>) -> bool {
    let (section, group, name) = SOFTWARE_DRAWING;
    config.is_some_and(|c| matches!(c.value(section, group, name), Ok(Value::Bool(true))))
}

/// The plan for this start from the saved setting and the start switches.
pub(crate) fn plan(config: Option<&Config>, flags: &StartFlags) -> Plan {
    let software = software_drawing(config);
    Plan {
        software,
        release_hidden: flags.release_hidden_graphics,
        shared_device: flags.shared_graphics_device && !software,
    }
}

/// The value `QSG_RENDER_LOOP` gets before the application is made, if any.
pub(crate) fn render_loop(flags: &StartFlags) -> Option<&'static str> {
    flags.shared_graphics_device.then_some(SHARED_DEVICE_LOOP)
}

/// The Qt calls a plan makes (the program's are `gremlin_ui::graphics_options`).
pub(crate) trait GraphicsQt {
    fn use_software(&self);
    fn follow_windows(&self, release_hidden: bool, shared_device: bool);
}

/// Makes the plan's Qt calls: software drawing first (before any window), then the window
/// filter, only when a switch is on (off means off: no filter is installed).
pub(crate) fn apply(plan: &Plan, qt: &dyn GraphicsQt) {
    if plan.software {
        qt.use_software();
    }
    if plan.release_hidden || plan.shared_device {
        qt.follow_windows(plan.release_hidden, plan.shared_device);
    }
}

/// One system.log line for each choice in force (the switches as Warnings, as other start
/// switches are).
pub(crate) fn log_plan(plan: &Plan, flags: &StartFlags) {
    if plan.software {
        ::log::info!(
            target: "system",
            "Drawing with the processor (software): Options \u{203a} Interface \u{203a} Draw with \
             the processor (software) is on"
        );
    }
    if plan.release_hidden {
        ::log::warn!(
            target: "system",
            "Start flag --release-hidden-graphics: a hidden tool window gives its graphics \
             memory back (test switch)"
        );
    }
    if plan.shared_device {
        ::log::warn!(
            target: "system",
            "Start flag --shared-graphics-device: every window draws through one shared \
             graphics device (experiment)"
        );
    } else if flags.shared_graphics_device {
        ::log::warn!(
            target: "system",
            "Start flag --shared-graphics-device not used: Draw with the processor (software) \
             is on"
        );
    }
}

/// Before the application is made: the shared device's render loop, replacing a value set
/// outside the program (said in system.log).
#[cfg(feature = "qt")]
pub(crate) fn before_qt(flags: &StartFlags) {
    let Some(name) = render_loop(flags) else {
        return;
    };
    let outside = std::env::var("QSG_RENDER_LOOP")
        .ok()
        .filter(|was| was != name);
    gremlin_ui_shim::app_ffi::app_shim::env_set("QSG_RENDER_LOOP", name);
    match outside {
        Some(was) => ::log::warn!(
            target: "system",
            "Start flag --shared-graphics-device: QSG_RENDER_LOOP={name} for this start (was {was})"
        ),
        None => ::log::warn!(
            target: "system",
            "Start flag --shared-graphics-device: QSG_RENDER_LOOP={name} for this start"
        ),
    }
}

/// Right after the application is made, before the first window: the plan's Qt calls.
#[cfg(feature = "qt")]
pub(crate) fn after_qt(config: Option<&Config>, flags: &StartFlags) {
    let plan = plan(config, flags);
    log_plan(&plan, flags);
    apply(&plan, &QtGraphics);
}

/// The program's Qt calls.
#[cfg(feature = "qt")]
struct QtGraphics;

#[cfg(feature = "qt")]
impl GraphicsQt for QtGraphics {
    fn use_software(&self) {
        gremlin_ui::graphics_options::use_software();
    }

    fn follow_windows(&self, release_hidden: bool, shared_device: bool) {
        gremlin_ui::graphics_options::follow_windows(release_hidden, shared_device);
    }
}

#[cfg(test)]
mod tests;
