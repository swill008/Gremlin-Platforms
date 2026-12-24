// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Mutex;

use gremlin_core::sync::lock;

use super::*;

#[derive(Default)]
struct Calls(Mutex<Vec<String>>);

impl Calls {
    fn note(&self, text: &str) {
        lock(&self.0).push(text.to_owned());
    }
}

struct Window(Arc<Calls>);

impl TrayProgram for Window {
    fn gremlin_active(&self) -> bool {
        true
    }
    fn toggle_active_state(&self) {
        self.0.note("toggle");
    }
    fn quit_requested(&self) {
        self.0.note("quit");
    }
    fn save_window(&self) {
        self.0.note("save");
    }
    fn enter_tray(&self) -> bool {
        true
    }
    fn leave_tray(&self) -> bool {
        true
    }
    fn release_graphics(&self) {}
}

struct Ssm(Arc<Calls>, Mutex<bool>);

impl TraySsm for Ssm {
    fn enabled(&self) -> bool {
        *lock(&self.1)
    }
    fn set_enabled(&self, on: bool) {
        *lock(&self.1) = on;
        self.0.note(&format!("ssm {on}"));
    }
    fn turn_off_now(&self) {
        self.0.note("off now");
    }
}

struct Startup(Mutex<(Option<bool>, bool)>, Arc<Calls>);

impl StartupEntry for Startup {
    fn read(&self) -> Option<bool> {
        lock(&self.0).0
    }
    fn note(&self) -> Option<String> {
        lock(&self.0).1.then(|| "off in Windows".to_owned())
    }
    fn write(&self, on: bool) -> bool {
        self.1.note(&format!("startup {on}"));
        true
    }
}

fn make(
    minimize: Option<bool>,
    notice: Option<bool>,
    startup: (Option<bool>, bool),
) -> (Arc<TrayHost>, Arc<Calls>) {
    let dir = std::env::temp_dir().join(format!("gremlin-tray-host-{}", std::process::id()));
    let clock: Arc<dyn gremlin_core::clock::Clock> = Arc::new(gremlin_core::clock::SystemClock);
    // The file is never written: the options are registered in memory and no save is waited for.
    let config = Arc::new(Config::open(dir.join("config.json"), clock));
    let register = |group: &str, name: &str, on: bool| {
        config
            .register(
                "global",
                group,
                name,
                gremlin_core::config::PropertyType::Bool,
                Value::Bool(on),
                "test",
                serde_json::Map::new(),
                false,
            )
            .unwrap();
    };
    if let Some(on) = minimize {
        register("general", "minimize-to-tray", on);
    }
    if let Some(on) = notice {
        register("internal", "tray-notice-shown", on);
    }
    let calls = Arc::new(Calls::default());
    let host = TrayHost::new(
        config,
        Arc::new(Window(Arc::clone(&calls))),
        Some(Arc::new(Ssm(Arc::clone(&calls), Mutex::new(false)))),
        Arc::new(Startup(Mutex::new(startup), Arc::clone(&calls))),
        std::path::PathBuf::from("C:/app"),
    );
    (host, calls)
}

#[test]
fn the_options_read_as_the_python_backend_read_them() {
    let (host, _) = make(None, None, (None, false));
    // Unregistered options: no minimize to tray, no notice due.
    assert!(!host.minimize_to_tray().unwrap());
    assert!(!host.notice_due().unwrap());
    let (host, _) = make(Some(true), Some(false), (None, false));
    assert!(host.minimize_to_tray().unwrap());
    assert!(host.notice_due().unwrap());
    host.notice_shown().unwrap();
    assert!(!host.notice_due().unwrap());
}

#[test]
fn start_with_windows_reads_on_off_and_off_in_windows() {
    let (host, calls) = make(None, None, (Some(true), false));
    assert_eq!(host.startup_state().unwrap(), "on");
    let (host2, _) = make(None, None, (Some(false), false));
    assert_eq!(host2.startup_state().unwrap(), "off");
    let (host3, calls3) = make(None, None, (Some(false), true));
    assert_eq!(host3.startup_state().unwrap(), "off_in_windows");
    // The settings page is opened by switching it on.
    assert!(host3.startup_open().unwrap());
    assert_eq!(*lock(&calls3.0), vec!["startup true".to_owned()]);
    assert!(host.startup_set(false).unwrap());
    assert_eq!(*lock(&calls.0), vec!["startup false".to_owned()]);
}

#[test]
fn the_program_calls_reach_the_program() {
    let (host, calls) = make(None, None, (None, false));
    assert!(host.gremlin_active().unwrap());
    host.toggle_active_state().unwrap();
    host.save_window().unwrap();
    host.quit_requested().unwrap();
    assert!(host.ssm_available().unwrap());
    assert!(!host.ssm_enabled().unwrap());
    host.ssm_set(true).unwrap();
    assert!(host.ssm_enabled().unwrap());
    host.ssm_off_now().unwrap();
    assert_eq!(
        *lock(&calls.0),
        ["toggle", "save", "quit", "ssm true", "off now"]
    );
}

#[test]
fn icons_are_below_the_program_folder_and_connecting_remembers_the_tray() {
    let (host, _) = make(None, None, (None, false));
    let (idle, active) = host.icon_paths().unwrap();
    assert!(
        idle.ends_with("gfx/icon.ico") || idle.ends_with("gfx\\icon.ico"),
        "{idle}"
    );
    assert!(active.contains("icon_active.ico"));
    assert_eq!(host.tray(), 0);
    host.connect_activity(77).unwrap();
    assert_eq!(host.tray(), 77);
}

#[test]
fn windows_errors_read_like_pywin32s() {
    let (host, _) = make(None, None, (None, false));
    let error = host.win_error("Shell_NotifyIcon", 5);
    assert!(
        error.text.starts_with("(5, 'Shell_NotifyIcon', '"),
        "{error}"
    );
    // An error with no text.
    assert!(!host.strerror(0).is_empty());
}

/// A fake window memory release that records what the tray asked of it.
#[derive(Default)]
struct FakeMemory {
    calls: Mutex<Vec<String>>,
    told: bool,
}

impl TrayMemory for FakeMemory {
    fn enter(&self, window: u64, engine: u64) -> bool {
        lock(&self.calls).push(format!("enter {window} {engine}"));
        self.told
    }
    fn leave(&self, window: u64) -> bool {
        lock(&self.calls).push(format!("leave {window}"));
        self.told
    }
    fn release_graphics(&self, window: u64) {
        lock(&self.calls).push(format!("graphics {window}"));
    }
}

fn window_calls(window: usize, told: bool) -> (WindowCalls, Arc<FakeMemory>) {
    let memory = Arc::new(FakeMemory {
        told,
        ..FakeMemory::default()
    });
    let nothing: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let calls = WindowCalls {
        active: Arc::new(|| false),
        toggle: Arc::clone(&nothing),
        quit: Arc::clone(&nothing),
        save_window: nothing,
        window: Arc::new(AtomicUsize::new(window)),
        engine: 0x2000,
        memory: Arc::clone(&memory) as Arc<dyn TrayMemory>,
    };
    (calls, memory)
}

// Fails on the old code: `WindowCalls::enter_tray`, `leave_tray` and `release_graphics` answered
// true and did nothing (TMP-400), so the memory port was never called and a hidden window
// kept every page loaded.
#[test]
fn hiding_to_the_tray_releases_the_windows_memory_and_showing_restores_it() {
    let (calls, memory) = window_calls(0x1000, true);
    // The tray's setup lets the hidden window drop its graphics, then it hides and shows.
    calls.release_graphics();
    assert!(calls.enter_tray());
    assert!(calls.leave_tray());
    assert_eq!(
        *lock(&memory.calls),
        ["graphics 4096", "enter 4096 8192", "leave 4096"]
    );
}

// Fails on the old code: the old calls always answered true, so a window that could not be told
// still counted as trayed (and a failed enter never warned).
#[test]
fn a_window_that_could_not_be_told_answers_false() {
    let (calls, _) = window_calls(0x1000, false);
    assert!(!calls.enter_tray());
    assert!(!calls.leave_tray());
}

// Fails on the old code: the window is read when the call is made, not when the calls are built
// (the address is stored after Main.qml loads); the old calls read no window at all.
#[test]
fn the_window_address_is_read_at_each_call() {
    let (calls, memory) = window_calls(0, true);
    calls.enter_tray();
    calls.window.store(0x3000, Ordering::SeqCst);
    calls.leave_tray();
    assert_eq!(*lock(&memory.calls), ["enter 0 8192", "leave 12288"]);
}

// Fails on the old code: the hidden-window release reached the tray's backend as nothing.
#[test]
fn the_tray_host_passes_the_window_memory_calls_to_the_program() {
    let dir = std::env::temp_dir().join(format!("gremlin-tray-host-mem-{}", std::process::id()));
    let clock: Arc<dyn gremlin_core::clock::Clock> = Arc::new(gremlin_core::clock::SystemClock);
    let config = Arc::new(Config::open(dir.join("config.json"), clock));
    let (calls, memory) = window_calls(0x1000, true);
    let host = TrayHost::new(
        config,
        Arc::new(calls),
        None,
        Arc::new(Startup(
            Mutex::new((None, false)),
            Arc::new(Calls::default()),
        )),
        std::path::PathBuf::from("C:/app"),
    );
    host.release_graphics().unwrap();
    assert!(host.enter_tray().unwrap());
    assert!(host.leave_tray().unwrap());
    assert_eq!(
        *lock(&memory.calls),
        ["graphics 4096", "enter 4096 8192", "leave 4096"]
    );
}

// Not with the Qt side: the reader there asks a real tray object, and 7 is no address.
#[cfg(not(feature = "qt"))]
#[test]
fn the_tray_gives_the_window_state_its_trayed_flag() {
    // The old program: `window_state.set_tray_state_reader(lambda: self._trayed)` at the tray's install.
    let (host, _) = make(None, None, (None, false));
    window_state::global().set_tray_state_reader(None);
    assert_eq!(window_state::global().tray_says(), None);
    host.set_tray_reader(7).unwrap();
    assert_eq!(window_state::global().tray_says(), Some(false));
    window_state::global().set_tray_state_reader(None);
}

struct FixedProcess;

impl gremlin_core::trace_memory::MemorySource for FixedProcess {
    fn process(&self) -> Result<gremlin_core::trace_memory::ProcessMemory, String> {
        Ok(gremlin_core::trace_memory::ProcessMemory {
            private_bytes: 1 << 20,
            private_ram_bytes: 1 << 20,
            working_set_bytes: 1 << 20,
            graphics: Vec::new(),
            threads: 1,
            handles: 1,
            drivers: Vec::new(),
            cpu_seconds: 0.0,
            cpu_count: 1,
            uptime_s: 1.0,
        })
    }
    fn breakdown(
        &self,
        _top_files: usize,
    ) -> Result<gremlin_core::trace_memory::Breakdown, String> {
        Err("not asked".to_owned())
    }
    fn screen_cards(&self) -> Vec<gremlin_core::trace_memory::ScreenCard> {
        Vec::new()
    }
}

// Fails on the old code: showing the window again wrote no "tray out" line to the Memory row, and
// a leave the window could not be told about must write none. One test: it uses the one global
// tracer. The sampler writes the line at its next tick (one second, the real clock): bounded wait.
#[test]
fn showing_the_window_from_the_tray_writes_a_tray_out_memory_line() {
    use gremlin_core::clock::{Clock, SystemClock};
    use gremlin_core::trace_memory::{MemoryPart, MemorySources};
    // The drills' tests turn the program's one tracer on and off: not while this one runs.
    let _lock = crate::test_mode::tests::GLOBAL_TRACER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let count = |tracer: &Tracer| {
        tracer
            .memory_lines(50)
            .iter()
            .filter(|line| line.detail.contains("tray out"))
            .count()
    };
    let tracer = trace::global();
    tracer.set_memory_sources(MemorySources {
        process: Some(Arc::new(FixedProcess)),
        windows: None,
        census: None,
        graphics: None,
    });
    tracer.set_enabled(true);
    tracer.set_memory(MemoryPart::Process, true);
    let (calls, _memory) = window_calls(0x1000, true);
    assert!(calls.leave_tray());
    let mut written = 0;
    for _ in 0..40 {
        written = count(tracer);
        if written > 0 {
            break;
        }
        SystemClock.sleep(std::time::Duration::from_millis(250));
    }
    let (refused, _memory) = window_calls(0x1000, false);
    assert!(!refused.leave_tray());
    SystemClock.sleep(std::time::Duration::from_millis(1500));
    let after = count(tracer);
    tracer.set_memory(MemoryPart::Process, false);
    tracer.set_enabled(false);
    assert!(written > 0, "no tray out line in the Memory row");
    assert_eq!(after, written, "a refused leave wrote a tray out line");
}

/// 13 S153: with no tray made, the control API's view of it answers "no icon, not trayed" and a
/// request is not handed on (so `tray.set in` has nothing to hide to).
#[cfg(feature = "qt")]
#[test]
fn the_control_view_of_a_missing_tray_shows_no_icon_and_takes_no_request() {
    static NONE_GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let none = QtTrayControl {
        address: || 0,
        gate: &NONE_GATE,
    };
    assert_eq!(none.shown(), Ok(false));
    assert_eq!(none.trayed(), Ok(false));
    assert_eq!(none.tooltip(), Ok(String::new()));
    assert!(!none.request(true));
    assert!(!none.request(false));
}

// 13 S153, 16 S281, 01 S264: a real icon records no tip in the glue, so `tray.state` answered
// the program's name while the update window waited. Fails on the old code: the answer was
// always the name (the update tip could not be read back).
#[cfg(feature = "qt")]
#[test]
fn the_icon_tip_is_the_one_the_program_set() {
    assert_eq!(icon_tip(None, true), "Your files need updating.");
    assert_eq!(icon_tip(None, false), "Gremlin-Platforms");
    assert_eq!(
        icon_tip(Some(String::new()), true),
        "Your files need updating."
    );
    assert_eq!(icon_tip(Some("recorded".into()), true), "recorded");
}

#[cfg(feature = "qt")]
const RELEASED_NAME: &str = "tray_host::tests::the_tray_readers_never_read_a_released_tray";
#[cfg(feature = "qt")]
const CHILD: &str = "GREMLIN_TRAY_HOST_CHILD";

/// The address reads of the request in the test below (it waits for the first).
#[cfg(feature = "qt")]
static ADDRESS_READS: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "qt")]
fn counted_address() -> u64 {
    ADDRESS_READS.fetch_add(1, Ordering::SeqCst);
    CURRENT_TRAY.load(Ordering::SeqCst)
}

/// Runs one test again in its own child process (Qt allows one application per process).
#[cfg(feature = "qt")]
fn in_own_process(name: &str) {
    use gremlin_core::clock::{Clock, SystemClock};
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", name, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let deadline = SystemClock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if SystemClock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        SystemClock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

// TRAY-READER (01 S87, S100's dump; 13 S153): the window state's tray reader (Save Window State,
// the Not responding dump's thread) and a `tray.set` request posted to Qt's thread both hold the
// tray's address. A second thread reads the tray without a pause while Qt's thread takes the
// window to the tray and back and then quits (`release_tray`). Fails on the old code: the
// reader read the released tray (it still said "trayed") and the request posted before the
// release still asked it (answered true).
#[cfg(feature = "qt")]
#[test]
fn the_tray_readers_never_read_a_released_tray() {
    use gremlin_core::clock::{Clock, SystemClock};
    use gremlin_ui::window_plumbing::tray::{ID_SHOW, WM_COMMAND};
    use gremlin_ui_shim::app_ffi::app_shim;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    if std::env::var_os(CHILD).is_none() {
        in_own_process(RELEASED_NAME);
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    let args = vec!["gremlin_app_tray_host_test.exe".to_owned()];
    assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    let file = std::env::temp_dir().join(format!("gremlin-tray-host-{}.qml", std::process::id()));
    std::fs::write(
        &file,
        "import QtQuick\nimport QtQuick.Window\nWindow { width: 50; height: 50; visible: true; title: \"tray host test\" }\n",
    )
    .unwrap();
    let mut errors = String::new();
    assert_eq!(
        app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors),
        1,
        "{errors}"
    );
    let window = app_shim::engine_root_window(engine) as u64;
    assert_ne!(window, 0);
    let (host, _calls) = make(None, None, (None, false));
    // Without `native`: no tray window or icon reaches Windows.
    let tray = make_tray(window, false, &host).expect("the tray starts");
    assert_eq!(CURRENT_TRAY.load(Ordering::SeqCst), tray);
    let turn = || {
        for _ in 0..4 {
            app_shim::app_events_turn();
        }
    };

    // The reading thread: the reader as the dump calls it, and the reader it took before the
    // release (a dump that began before quit).
    let stop = Arc::new(AtomicBool::new(false));
    let released = Arc::new(AtomicBool::new(false));
    let reader = {
        let (stop, released) = (Arc::clone(&stop), Arc::clone(&released));
        std::thread::spawn(move || {
            let (mut reads, mut after) = (0_u64, 0_u64);
            while !stop.load(Ordering::SeqCst) {
                let _ = window_state::global().tray_says();
                // Read before the reader: set, the release had ended before the read began.
                let was_released = released.load(Ordering::SeqCst);
                let trayed = tray_trayed(tray);
                if was_released {
                    assert_ne!(trayed, Some(true), "the reader read the released tray");
                    after += 1;
                }
                reads += 1;
            }
            (reads, after)
        })
    };

    // Qt's thread: the menu's Show/Hide, then the queued steps.
    let (mut went_in, mut came_out) = (0, 0);
    for _ in 0..60 {
        let before = gremlin_ui::system_tray::system_tray_get(tray, "trayed");
        let answer =
            gremlin_ui::system_tray::system_tray_dispatch(tray, WM_COMMAND, u64::from(ID_SHOW), 0);
        assert!(answer.is_some());
        turn();
        match (
            before,
            gremlin_ui::system_tray::system_tray_get(tray, "trayed"),
        ) {
            (0, 1) => went_in += 1,
            (1, 0) => came_out += 1,
            _ => {}
        }
    }
    assert!(went_in > 5 && came_out > 5, "in {went_in}, out {came_out}");

    // `tray.set in` from the API's thread: the request is posted, then the program quits
    // before Qt's thread runs it.
    let requester = std::thread::spawn(|| {
        QtTrayControl {
            address: counted_address,
            gate: &TRAY_GATE,
        }
        .request(true)
    });
    let clock = SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(5);
    while ADDRESS_READS.load(Ordering::SeqCst) == 0 && clock.monotonic() < deadline {
        clock.sleep(Duration::from_millis(1));
    }
    assert!(ADDRESS_READS.load(Ordering::SeqCst) > 0, "the request ran");
    // The request posts right after its address read.
    clock.sleep(Duration::from_millis(100));
    // The tray says "trayed" as it is let go: a read of it after that would say so too.
    gremlin_ui::system_tray::system_tray_poke(tray, "trayed", 1);
    release_tray(tray);
    released.store(true, Ordering::SeqCst);
    for _ in 0..5 {
        turn();
    }
    let handled = requester
        .join()
        .expect("the requesting thread ran to the end");
    assert!(
        !handled,
        "a request posted before the release asked the released tray"
    );

    clock.sleep(Duration::from_millis(50));
    stop.store(true, Ordering::SeqCst);
    let (reads, after) = reader.join().expect("the reading thread ran to the end");
    assert!(
        reads > 0 && after > 0,
        "reads {reads}, after the release {after}"
    );
    assert_ne!(tray_trayed(tray), Some(true));
    assert_eq!(window_state::global().tray_says(), None);
    let _ = std::fs::remove_file(&file);
}

/// Runs `work` on its own thread and gives its answer, or fails when it has not answered within
/// 10 s (a read that hangs on a held gate): the hard limit that old code runs into.
#[cfg(feature = "qt")]
fn answers_within_limit<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> (T, std::time::Duration) {
    use gremlin_core::clock::{Clock, SystemClock};
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let began = SystemClock.monotonic();
        let value = work();
        let _ = send.send((value, SystemClock.monotonic().saturating_sub(began)));
    });
    answer
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the tray read hung on the held gate")
}

// XTHREAD-2 (13 S153): `tray.state` and `tray.set`'s polls read the tray under its gate. A gate
// held by a stuck tray call must not hang them: each answers busy within the bound. Fails on the
// old code: the reads waited on the gate for as long as it was held (a hang past the limit).
#[cfg(feature = "qt")]
#[test]
fn the_api_tray_reads_answer_busy_while_the_gate_is_held() {
    static HELD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _held = HELD.lock().unwrap();
    let ((shown, trayed, tip), took) = answers_within_limit(|| {
        let control = QtTrayControl {
            address: || 0,
            gate: &HELD,
        };
        (control.shown(), control.trayed(), control.tooltip())
    });
    assert_eq!(shown, Err(TrayBusy));
    assert_eq!(trayed, Err(TrayBusy));
    assert_eq!(tip, Err(TrayBusy));
    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

/// A call that blocks until `release` is sent, and tells `entered` it began.
#[cfg(feature = "qt")]
fn blocking_call(
    entered: std::sync::mpsc::Sender<()>,
    release: std::sync::mpsc::Receiver<()>,
) -> impl FnOnce() + Send + 'static {
    move || {
        entered.send(()).unwrap();
        let _ = release.recv_timeout(std::time::Duration::from_secs(30));
    }
}

/// A reader of a gate while a Windows tray call hangs outside it answers at once, not busy.
#[cfg(feature = "qt")]
fn reader_answers_while_call_hangs(
    gate: &'static std::sync::Mutex<()>,
    run_call: impl FnOnce(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>) + Send + 'static,
) {
    let (entered, entered_rx) = std::sync::mpsc::channel();
    let (release, release_rx) = std::sync::mpsc::channel();
    let hung = std::thread::spawn(move || run_call(entered, release_rx));
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the hung call began");
    let (answer, took) = answers_within_limit(move || {
        QtTrayControl {
            address: || 0,
            gate,
        }
        .trayed()
    });
    release.send(()).unwrap();
    hung.join().unwrap();
    assert_eq!(answer, Ok(false), "a reader waited on the hung call");
    assert!(
        took < std::time::Duration::from_millis(400),
        "took {took:?}"
    );
}

// XTHREAD-2: the tool tip's Windows call runs outside the gate. Fails on the old code: the job
// held the gate across `system_tray_set_tip`, so a reader answered busy (and, with the old
// unbounded wait, hung) until Explorer came back.
#[cfg(feature = "qt")]
#[test]
fn a_hung_tool_tip_call_holds_no_reader() {
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    reader_answers_while_call_hangs(&GATE, |entered, release| {
        let hang = blocking_call(entered, release);
        set_tip_job(
            || 7,
            &GATE,
            "tip",
            move |tray, tip| {
                assert_eq!((tray, tip), (7, "tip"));
                hang();
            },
        );
    });
}

/// `release_with` and the dump test both change `CURRENT_TRAY` and the window state's reader,
/// which are process globals: they take this so they never overlap.
#[cfg(feature = "qt")]
static GLOBAL_READER: Mutex<()> = Mutex::new(());

// XTHREAD-2: the same for `release_tray`: the Windows release runs outside the gate, after the
// address is cleared.
#[cfg(feature = "qt")]
#[test]
fn a_hung_tray_release_holds_no_reader() {
    let _globals = lock(&GLOBAL_READER);
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let before = CURRENT_TRAY.load(Ordering::SeqCst);
    reader_answers_while_call_hangs(&GATE, |entered, release| {
        let hang = blocking_call(entered, release);
        release_with(&GATE, 7, move |tray| {
            assert_eq!(tray, 7);
            assert_eq!(
                CURRENT_TRAY.load(Ordering::SeqCst),
                0,
                "address cleared first"
            );
            hang();
        });
    });
    CURRENT_TRAY.store(before, Ordering::SeqCst);
}

// XTHREAD-2 (01 S100's dump): the tray reader that could not take the gate in time answers
// unknown (None), and the dump's remembered value is unknown too, not "no". Fails on the old
// code: the reader answered false when the gate stayed held.
#[cfg(feature = "qt")]
#[test]
fn the_dump_reads_the_tray_as_unknown_when_the_gate_stays_held() {
    use gremlin_ui::window_plumbing::trace::RememberValue;

    let _globals = lock(&GLOBAL_READER);
    let gate = TRAY_GATE.lock().unwrap();
    assert_eq!(tray_trayed(7), None);
    window_state::global().set_tray_state_reader(Some(Arc::new(|| tray_trayed(7))));
    let says = window_state::global().tray_says();
    let known = window_state::global().last_known()["tray_says_trayed"].clone();
    window_state::global().set_tray_state_reader(None);
    drop(gate);
    assert_eq!(says, None);
    assert_eq!(known, RememberValue::Bool(None));
    // Free again: an answer, a released tray's is "no".
    assert_eq!(tray_trayed(0), Some(false));
}
