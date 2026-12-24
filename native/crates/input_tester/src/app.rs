// SPDX-License-Identifier: GPL-3.0-only

//! Starts the Input Tester window: the application object, the
//! QML engine with `Gremlin.Style` registered, the model as the context property `tester`
//! (and `backend` as null, which `Style.qml` reads), and `qml/tester/InputTester.qml`.
//!
//! The start flags it shares with the program (02 S155, [`Tools`]): `--qml-debug*` starts the QML
//! debug server and `--qml-census` the QML object census before the engine is made
//! (`gremlin_qt_tools`, the program's own code); `--memory-lines` writes the memory lines at the
//! window's open (after it loads) and close. Their lines go to tester.log (with a tester root;
//! without one, tester.log is not a file and the start's notes go to stderr). Without a flag
//! nothing changes.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::lock;
use gremlin_core::threads;
use gremlin_core::tool_flags::ToolFlags;
use gremlin_core::trace_memory::{MemorySource, WindowSource, WindowsRead, CENSUS_TOP, TOP_TYPES};
use gremlin_os_win::process_env;
use gremlin_qt_tools::memory_walk::QtWindowWalk;
use gremlin_qt_tools::{qml_census, qml_debug, qml_debug_lines};

use crate::args::TesterArgs;
use crate::devices::{RealHardware, SystemReader};
use crate::log::{log_path, TesterLog};
use crate::memory_lines::Start;
use crate::qt_model::{self, outside};
use crate::state::{valid_gremlin_dir, Deps, TesterCore};
use crate::timefmt::{self, NowFn};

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

/// The core over the real drivers and Windows, with the user folder and the tester root
/// ([`TesterCore::new`]).
pub fn real_core(
    user_folder: Option<&str>,
    tester_root: Option<&str>,
    exe: &Path,
    root: &Path,
) -> TesterCore {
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
    };
    TesterCore::new(user_folder, tester_root, deps)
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
    /// Starts Qt, registers the style, sets `backend` and `tester`, loads the window file `qml`.
    /// The core must have been made already (`install_core` is called here).
    /// `before_engine` runs with the application made and before the QML engine (the shared start flags' Qt parts, [`Tools`]).
    pub fn open_qml(
        core: TesterCore,
        root: &Path,
        qml: &Path,
        before_engine: impl FnOnce(),
    ) -> Option<Self> {
        process_env::set_or_warn(
            "QT_QUICK_CONTROLS_STYLE",
            &std::env::var("QT_QUICK_CONTROLS_STYLE").unwrap_or_else(|_| "GremlinStyle".to_owned()),
        );
        let selectors = std::env::var("QT_FILE_SELECTORS").unwrap_or_default();
        let selectors = [selectors.as_str(), "Universal"]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(",");
        process_env::set_or_warn("QT_FILE_SELECTORS", &selectors);
        qt_model::install_message_handler();
        cxx_qt::init_crate!(gremlin_input_tester);

        let mut app = QGuiApplication::new();
        if let Some(app) = app.as_mut() {
            app.set_application_name(&QString::from("Gremlin Input Tester"));
        }
        before_engine();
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
    let args = TesterArgs::read(argv.get(1..).unwrap_or_default());
    let (user_folder, tester_root) = (args.user_folder(), args.tester_root());
    let core = real_core(user_folder.as_deref(), tester_root.as_deref(), &exe, &root);
    let now = timefmt::now_fn(Arc::new(SystemClock));
    let mut tools = Tools::at_start(
        args.tools,
        user_folder.as_deref(),
        tester_root.as_deref(),
        now,
    );
    let opened = Window::open_qml(core, &root, &root.join(WINDOW_QML), || {
        tools.before_engine();
    });
    let Some(mut window) = opened else {
        return 1;
    };
    let title = qt_model::root_text_property(window.engine_address(), "title");
    // The open's lines are written while the window runs (not waited for).
    let _ = tools.window_opened(&title);
    let code = window.app.as_mut().map_or(1, QGuiApplication::exec);
    tools.window_closed(&title);
    threads::shutdown(Duration::from_secs(2));
    code
}

/// The QML debug server's line while it is on in this tester (02 S155, setting 36: the window's
/// "QML debug server on" sign reads it); None while it is off.
pub fn qml_debug_server_on() -> Option<&'static str> {
    QML_DEBUG_ON.get().map(String::as_str)
}

static QML_DEBUG_ON: OnceLock<String> = OnceLock::new();

/// How long the window's close waits for its memory lines to be written.
const CLOSE_LINES_LIMIT: Duration = Duration::from_secs(2);

/// The start flags the tester shares with the program (02 S155) and where their lines go.
pub struct Tools {
    flags: ToolFlags,
    /// tester.log for the tools' lines: with a tester root and a flag that writes; else None.
    log: Option<Arc<Mutex<TesterLog>>>,
    /// `--memory-lines`.
    memory: Arc<Start>,
    /// The census started (`--qml-census`).
    census: bool,
}

impl Tools {
    /// Reads nothing and starts nothing: makes the process reader only for `--memory-lines`
    /// with a tester root (where tester.log is a file, rotating by the user folder's log
    /// settings), and says on stderr when the flag can write nothing.
    pub fn at_start(
        flags: ToolFlags,
        user_folder: Option<&str>,
        tester_root: Option<&str>,
        now: NowFn,
    ) -> Self {
        let memory = Start::at_start(flags.memory_lines, tester_root, || {
            Arc::new(gremlin_os_win::memory::WindowsMemory::new()) as Arc<dyn MemorySource>
        });
        if let Some(note) = memory.note() {
            say_on_stderr(note);
        }
        let writes = flags.qml_debug.is_some() || flags.qml_census || memory.lines().is_some();
        let user_folder = valid_gremlin_dir(user_folder);
        let log = valid_gremlin_dir(tester_root)
            .filter(|_| writes)
            .map(|dir| {
                let log =
                    TesterLog::new(Some(log_path(&dir)), now).following(user_folder.as_deref());
                Arc::new(Mutex::new(log))
            });
        Self {
            flags,
            log,
            memory: Arc::new(memory),
            census: false,
        }
    }

    /// The flags' Qt parts, with the application made and before the QML engine: the QML debug
    /// server (01 S220) with its warning line, and the QML object census (01 S218).
    fn before_engine(&mut self) {
        if let Some(ask) = &self.flags.qml_debug {
            let transport = ask.transport.text();
            let address = qml_debug::start(&ask.services.qt_keys(), &transport);
            let line = if address.is_empty() {
                qml_debug_lines::failed_text(&transport)
            } else {
                let on = qml_debug_lines::on_text(&ask.services.names(), &address);
                let _ = QML_DEBUG_ON.set(on.clone());
                on
            };
            self.say(&line);
        }
        if self.flags.qml_census {
            self.census = qml_census::start_now();
            if !self.census {
                self.say(qml_census::CANNOT_START);
            }
        }
    }

    /// One warning line in tester.log, else on stderr (tester.log is not a file).
    fn say(&self, text: &str) {
        match &self.log {
            Some(log) => {
                lock(log).warn(text);
            }
            None => say_on_stderr(text),
        }
    }

    /// `--memory-lines` at the window's open: the walk now (window thread), the lines on a
    /// helper thread (the process read costs milliseconds), whose handle is returned.
    fn window_opened(&self, title: &str) -> Option<threads::ThreadHandle> {
        let log = self.log.clone().filter(|_| self.memory.lines().is_some())?;
        let clock = SystemClock;
        let began = clock.monotonic();
        let walk = QtWindowWalk.windows(TOP_TYPES).map(|windows| WindowsRead {
            windows,
            took_ms: clock.monotonic().saturating_sub(began).as_secs_f64() * 1000.0,
        });
        let memory = Arc::clone(&self.memory);
        let title = title.to_owned();
        write_on_helper(&log, move || {
            memory
                .lines()
                .map(|lines| lines.opened(&title, walk))
                .unwrap_or_default()
        })
    }

    /// `--memory-lines` at the window's close (after the event loop): the census read now
    /// (window thread), the lines on a helper thread, waited for up to [`CLOSE_LINES_LIMIT`].
    fn window_closed(&self, title: &str) {
        let Some(log) = self.log.clone().filter(|_| self.memory.lines().is_some()) else {
            return;
        };
        let census = self.census.then(|| qml_census::read(CENSUS_TOP));
        let memory = Arc::clone(&self.memory);
        let title = title.to_owned();
        if let Some(writing) = write_on_helper(&log, move || {
            memory
                .lines()
                .map(|lines| lines.closed(&title, census))
                .unwrap_or_default()
        }) {
            writing.wait(CLOSE_LINES_LIMIT);
        }
    }
}

/// Writes the lines `make` gives to `log` on a helper thread; None (and a warning line) when the
/// thread could not start.
fn write_on_helper(
    log: &Arc<Mutex<TesterLog>>,
    make: impl FnOnce() -> Vec<(String, bool)> + Send + 'static,
) -> Option<threads::ThreadHandle> {
    let to = Arc::clone(log);
    let started = threads::start(
        "input tester memory lines",
        move || {
            let lines = make();
            let mut log = lock(&to);
            for (text, warning) in lines {
                log.add(&text, warning);
            }
        },
        None,
    );
    match started {
        Ok(handle) => Some(handle),
        Err(error) => {
            lock(log).warn(&format!("Memory lines not written: {error}"));
            None
        }
    }
}

#[allow(clippy::print_stderr)] // the tester's start notes without a tester.log file
fn say_on_stderr(text: &str) {
    eprintln!("{text}");
}

#[cfg(test)]
mod tests;
