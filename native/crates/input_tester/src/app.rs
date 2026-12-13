// SPDX-License-Identifier: GPL-3.0-only

//! Starts the Input Tester window (Python `input_tester.py`): the application object, the
//! QML engine with `Gremlin.Style` registered, the model as the context property `tester`
//! (and `backend` as null, which `Style.qml` reads), and `qml/tester/InputTester.qml`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::threads;

use crate::args;
use crate::devices::{RealHardware, SystemReader};
use crate::qt_model::{self, outside};
use crate::state::{Deps, TesterCore};
use crate::timefmt;

const WINDOW_QML: &str = "qml/tester/InputTester.qml";
const STYLE_QML: &str = "qml/Style.qml";

/// The program folder: the one that holds `qml/tester/InputTester.qml` (the install folder;
/// from a build folder, the nearest parent that has it).
pub fn resource_root(exe: &Path) -> Option<PathBuf> {
    // A build run from a folder away from the sources names them (development).
    if let Some(folder) = std::env::var_os("GREMLIN_RESOURCE_DIR").map(PathBuf::from) {
        return folder.join(WINDOW_QML).is_file().then_some(folder);
    }
    let mut folder = exe.parent();
    for _ in 0..8 {
        let here = folder?;
        if here.join(WINDOW_QML).is_file() {
            return Some(here.to_path_buf());
        }
        folder = here.parent();
    }
    None
}

/// Where dill.dll is: beside the exe, or in the resource folder's `dill` folder.
pub fn dill_path(exe_dir: &Path, root: &Path) -> PathBuf {
    [
        exe_dir.join("dill.dll"),
        root.join("dill").join("dill.dll"),
        root.join("dill.dll"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .unwrap_or_else(|| exe_dir.join("dill.dll"))
}

/// The core over the real drivers and Windows.
pub fn real_core(gremlin_dir: Option<&str>, exe: &Path, root: &Path) -> TesterCore {
    let exe_dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let hardware = RealHardware::load(&dill_path(&exe_dir, root));
    let clock = Arc::new(SystemClock);
    let monotonic = Arc::clone(&clock);
    let deps = Deps {
        reader: Box::new(SystemReader::new(hardware)),
        clock: Box::new(move || monotonic.monotonic().as_secs_f64()),
        now: timefmt::now_fn(clock),
        offset_at_utc: Arc::new(timefmt::system_offset_at),
        starter: Box::new(start_detached),
        quit_app: Box::new(outside::quit),
        open_folder: Box::new(|path| outside::open_folder(&path.display().to_string())),
        clipboard: Box::new(|text| {
            outside::set_clipboard(text);
        }),
        argv: std::env::args().collect(),
        exe: exe.display().to_string(),
        exe_dir,
        cwd: std::env::current_dir().unwrap_or_default(),
        from_source: false,
    };
    TesterCore::new(gremlin_dir, deps)
}

/// Starts `args[0]` with the rest, detached from this process.
fn start_detached(args: &[String]) -> std::io::Result<()> {
    let Some((program, rest)) = args.split_first() else {
        return Err(std::io::Error::other("nothing to start"));
    };
    if gremlin_core::real_mode::refused() {
        return Err(std::io::Error::other(gremlin_core::real_mode::REFUSED_TEXT));
    }
    let mut command = std::process::Command::new(program);
    command.args(rest);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        command.creation_flags(0x0000_0008 | 0x0000_0200);
    }
    command.spawn().map(|_child| ())
}

fn address<T>(object: &cxx::UniquePtr<T>) -> usize
where
    T: cxx::memory::UniquePtrTarget,
{
    object.as_ptr() as usize
}

/// A loaded window: the application, the engine and the model (kept alive by the caller).
pub struct Window {
    // Fields drop in this order: the engine must go before the application object.
    pub engine: cxx::UniquePtr<QQmlApplicationEngine>,
    pub app: cxx::UniquePtr<QGuiApplication>,
}

impl Window {
    /// Starts Qt, registers the style, sets `backend` and `tester`, loads the window QML.
    /// The core must have been made already (`install_core` is called here).
    pub fn open(core: TesterCore, root: &Path) -> Option<Self> {
        Self::open_qml(core, root, &root.join(WINDOW_QML))
    }

    /// [`Window::open`] with another window file (tests).
    pub fn open_qml(core: TesterCore, root: &Path, qml: &Path) -> Option<Self> {
        std::env::set_var(
            "QT_QUICK_CONTROLS_STYLE",
            std::env::var("QT_QUICK_CONTROLS_STYLE").unwrap_or_else(|_| "GremlinStyle".to_owned()),
        );
        let selectors = std::env::var("QT_FILE_SELECTORS").unwrap_or_default();
        let selectors = [selectors.as_str(), "Universal"]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(",");
        std::env::set_var("QT_FILE_SELECTORS", selectors);
        qt_model::install_message_handler();
        cxx_qt::init_crate!(gremlin_input_tester);

        let mut app = QGuiApplication::new();
        if let Some(app) = app.as_mut() {
            app.set_application_name(&QString::from("Gremlin Input Tester"));
        }
        let mut engine = QQmlApplicationEngine::new();
        if let Some(engine) = engine.as_mut() {
            engine.add_import_path(&QString::from(root.join("theme").display().to_string()));
        }
        qt_model::register_style(&root.join(STYLE_QML).display().to_string());
        qt_model::install_core(core);
        let model = qt_model::new_model_address();
        let engine_address = address(&engine);
        // Style.qml reads `backend ? backend.uiScale : 100`.
        qt_model::set_context_property(engine_address, "backend", 0);
        qt_model::set_context_property(engine_address, "tester", model);
        qt_model::load_window(engine_address, &qml.display().to_string());
        if qt_model::root_object_count(engine_address) == 0 {
            log::error!(target: "input_tester", "{} did not load:
{}", qml.display(), qt_model::take_messages());
            return None;
        }
        Some(Self { engine, app })
    }

    pub fn engine_address(&self) -> usize {
        address(&self.engine)
    }
}

/// `main`: returns the exit code.
pub fn run(argv: Vec<String>) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return 1;
    };
    let Some(root) = resource_root(&exe) else {
        log::error!(target: "input_tester", "{WINDOW_QML} not found beside {}", exe.display());
        return 1;
    };
    let gremlin_dir = args::gremlin_dir(argv.get(1..).unwrap_or_default());
    let core = real_core(gremlin_dir.as_deref(), &exe, &root);
    let Some(mut window) = Window::open(core, &root) else {
        return 1;
    };
    let code = window.app.as_mut().map_or(1, QGuiApplication::exec);
    threads::shutdown(std::time::Duration::from_secs(2));
    code
}

#[cfg(test)]
mod tests;
