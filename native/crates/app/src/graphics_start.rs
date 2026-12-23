// SPDX-License-Identifier: GPL-3.0-only

//! The graphics choices made at start (01 S221-S223, S246): Options' **Draw with the processor
//! (software)** (`ui/general/software-drawing`) and **Draw text with Windows GDI (uses less
//! memory)** (`ui/general/gdi-text`), each read once here, so a change counts from the next
//! start, and the start switches `--release-hidden-graphics` and `--shared-graphics-device`
//! (test switches, read by [`StartFlags`], never saved). [`before_qt`] runs before the
//! application is made (the render loop the shared device needs), [`text_drawing_qt_args`]
//! gives Qt's argument list the GDI text platform, [`after_qt`] runs right after the
//! application is made, before the first window. The Qt side is `gremlin_ui::graphics_options`.

use gremlin_core::config::{Config, Value};

use crate::shell::startup::{platform_argument, running_offscreen};
use crate::start_flags::StartFlags;

/// The setting of 01 S223 (section, group, name).
pub(crate) const SOFTWARE_DRAWING: (&str, &str, &str) = ("ui", "general", "software-drawing");

/// The setting of 01 S246 (section, group, name).
pub(crate) const GDI_TEXT: (&str, &str, &str) = ("ui", "general", "gdi-text");

/// The Qt platform 01 S246 asks for: the Windows platform with its GDI font database.
pub(crate) const GDI_TEXT_PLATFORM: &str = "windows:fontengine=gdi";

/// The variable Qt reads its platform from (when no `-platform` argument names one).
const PLATFORM_VARIABLE: &str = "QT_QPA_PLATFORM";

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

/// Whether Options' Draw text with Windows GDI is on; on when unset or unreadable (its default).
pub(crate) fn gdi_text(config: Option<&Config>) -> bool {
    let (section, group, name) = GDI_TEXT;
    !config.is_some_and(|c| matches!(c.value(section, group, name), Ok(Value::Bool(false))))
}

/// How this start draws its text (01 S246).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextDrawing {
    /// The setting is off: Qt's DirectWrite font database, as before.
    DirectWrite,
    /// Qt's argument list gets `-platform windows:fontengine=gdi`.
    Gdi,
    /// The setting is on, but the program runs off-screen (a test copy with no screen, or
    /// `offscreen` named outside): the off-screen platform stays as it is.
    OffScreen,
    /// The setting is on, but a `-platform` argument names Qt's platform (its value) and wins.
    PlatformArgument(String),
    /// The setting is on, but `QT_QPA_PLATFORM` was set outside the program (its value) and wins.
    Outside(String),
}

impl TextDrawing {
    /// What Qt's argument list gets.
    pub(crate) fn qt_args(&self) -> Vec<String> {
        match self {
            TextDrawing::Gdi => vec!["-platform".to_owned(), GDI_TEXT_PLATFORM.to_owned()],
            _ => Vec::new(),
        }
    }
}

/// 01 S246's choice for this start. `on`: the setting; `argv`: the program's command line
/// (program first); `env_platform`: `QT_QPA_PLATFORM` as this start has it (a test copy with
/// no screen named set it to `offscreen`, 13 S136; `--qt-env` cannot set it, as it is not on
/// the 13 S135 list). A platform named anywhere else wins. The GDI platform goes into Qt's own
/// argument list, not the environment, so a restart and the programs this one starts (the Input
/// Tester) never inherit it: a restart reads the setting afresh.
pub(crate) fn text_drawing(on: bool, argv: &[String], env_platform: Option<&str>) -> TextDrawing {
    if !on {
        return TextDrawing::DirectWrite;
    }
    // Qt ignores an empty variable.
    let env_platform = env_platform.filter(|value| !value.is_empty());
    if running_offscreen(argv, env_platform, None) {
        return TextDrawing::OffScreen;
    }
    if let Some(given) = platform_argument(argv) {
        return TextDrawing::PlatformArgument(given.to_owned());
    }
    match env_platform {
        Some(given) => TextDrawing::Outside(given.to_owned()),
        None => TextDrawing::Gdi,
    }
}

/// The choice's line in system.log: GDI text as Info, a platform named elsewhere that wins as a
/// Warning (an off-screen copy as Info); nothing while the setting is off.
pub(crate) fn log_text_drawing(choice: &TextDrawing) {
    const NAME: &str = "Draw text with Windows GDI (uses less memory)";
    match choice {
        TextDrawing::DirectWrite => {}
        TextDrawing::Gdi => ::log::info!(
            target: "system",
            "Drawing text with Windows GDI: Options \u{203a} Interface \u{203a} {NAME} is on (Qt \
             platform {GDI_TEXT_PLATFORM})"
        ),
        TextDrawing::OffScreen => ::log::info!(
            target: "system",
            "{NAME} not used: the program runs off-screen"
        ),
        TextDrawing::PlatformArgument(given) => ::log::warn!(
            target: "system",
            "{NAME} not used: the -platform argument ({given}) names Qt's platform and wins"
        ),
        TextDrawing::Outside(given) => ::log::warn!(
            target: "system",
            "{NAME} not used: {PLATFORM_VARIABLE}={given} is set outside the program and wins"
        ),
    }
}

/// Before the application is made (01 S246): what Qt's argument list gets for this start's text
/// drawing, after the choice's line in system.log.
pub(crate) fn text_drawing_qt_args(config: Option<&Config>, argv: &[String]) -> Vec<String> {
    let env_platform = std::env::var(PLATFORM_VARIABLE).ok();
    let choice = text_drawing(gdi_text(config), argv, env_platform.as_deref());
    log_text_drawing(&choice);
    choice.qt_args()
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
    gremlin_os_win::process_env::set_or_warn("QSG_RENDER_LOOP", name);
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
