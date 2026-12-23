// SPDX-License-Identifier: GPL-3.0-only

//! MH-WIN (`qt_base`): the QML context properties `memoryRelease` (01 S199) and
//! `windowTrace` (01 S175-S178). The rules are [`crate::window_plumbing::trace`]; the taps and
//! timers are Qt's (`src/window_trace.cpp`); what each needs from the program is a host trait
//! ([`MemoryReleaseHost`], [`WindowTraceHost`]), set once: the program's is
//! `backends::window_trace` (the window state store and the tracer).
//!
//! `MemoryRelease` is one per engine, a child of it, with one single-shot timer that each
//! `request()` restarts; `WindowTrace` is the one object the main window's taps call. A slot
//! that finds no host does nothing.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use std::sync::{Arc, Mutex};

use cxx_qt_lib::QString;
use gremlin_core::trace_response::Part as ResponsePart;

mod memory_events;
mod opens;
mod trim;

use crate::window_plumbing::state::Snapshot;
use crate::window_plumbing::trace::{
    self, ActiveGate, ActiveStep, RememberValue, StateInputs, WindowRead,
};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_window_trace.h");

        /// The engine's MemoryRelease, made (a child of it, with its single-shot timer of
        /// `delay_ms`) when it has none; its address.
        #[cxx_name = "gremlin_ui_mr_expose"]
        fn mr_expose(engine: u64, delay_ms: i32) -> u64;
        #[cxx_name = "gremlin_ui_mr_start"]
        fn mr_start(release: &MemoryRelease);
        #[cxx_name = "gremlin_ui_mr_stop"]
        fn mr_stop(release: &MemoryRelease);
        #[cxx_name = "gremlin_ui_mr_pending"]
        fn mr_pending(release: &MemoryRelease) -> bool;
        /// The engine's MemoryRelease address, 0 when none.
        #[cxx_name = "gremlin_ui_mr_of"]
        fn mr_of(engine: u64) -> u64;
        /// `release_unused(engine)`.
        #[cxx_name = "gremlin_ui_mr_release"]
        fn mr_release(engine: u64) -> bool;
        /// The QObject address of a MemoryRelease's parent (its engine), 0 when none.
        #[cxx_name = "gremlin_ui_mr_engine"]
        fn mr_engine(release: &MemoryRelease) -> u64;
        /// Window tracing (01 S175-S178): see the header.
        #[cxx_name = "gremlin_ui_wt_bridge"]
        fn wt_bridge() -> u64;
        #[cxx_name = "gremlin_ui_wt_attach"]
        fn wt_attach(window: u64, engine: u64);
        #[cxx_name = "gremlin_ui_wt_read"]
        fn wt_read() -> QString;
        #[cxx_name = "gremlin_ui_wt_ui_state"]
        fn wt_ui_state() -> QString;
        #[cxx_name = "gremlin_ui_wt_timer_start"]
        fn wt_timer_start(which: i32, ms: i32);
        #[cxx_name = "gremlin_ui_wt_timer_active"]
        fn wt_timer_active(which: i32) -> bool;
        /// Tray memory (01 S87, S199): see the header.
        #[cxx_name = "gremlin_ui_tray_enter"]
        fn tray_enter(
            window: u64,
            engine: u64,
            delay_ms: i32,
            window_type: &QString,
            engine_type: &QString,
        ) -> bool;
        #[cxx_name = "gremlin_ui_tray_leave"]
        fn tray_leave(window: u64) -> bool;
        #[cxx_name = "gremlin_ui_tray_release"]
        fn tray_release(window: u64, engine: u64);
        #[cxx_name = "gremlin_ui_trim_working_set"]
        fn trim_working_set();
        #[cxx_name = "gremlin_ui_release_hidden_graphics"]
        fn release_hidden_graphics(window: u64);
    }

    extern "RustQt" {
        /// The QML context property `memoryRelease` (01 S199): `request()` after a page
        /// unloads or a window closes. One per engine, a child of it, with one single-shot
        /// timer that each request restarts.
        #[qobject]
        type MemoryRelease = super::MemoryReleaseRust;

        /// A page unloaded or a window closed: release DELAY_MS after the last request.
        #[qinvokable]
        fn request(self: &MemoryRelease);
        #[qinvokable]
        fn cancel(self: &MemoryRelease);
        #[qinvokable]
        fn pending(self: &MemoryRelease) -> bool;
        /// The timer ran out.
        #[qinvokable]
        #[cxx_name = "_run"]
        fn run(self: &MemoryRelease);
    }

    extern "RustQt" {
        /// The QML context property `windowTrace` (01 S175-S178): `page()` from
        /// PageLoader.qml, `saveWindowState()` from Debug > Save Window State; the other
        /// slots are the C++ taps'.
        #[qobject]
        type WindowTrace = super::WindowTraceRust;

        /// A page Loader's report: loaded, unloaded, failed to load.
        #[qinvokable]
        fn page(self: &WindowTrace, name: &QString, what: &QString);
        /// A Memory row event (01 S215) from QML: `kind` is a `MemoryEvent` key (window opened
        /// or closed, page loaded or unloaded), `label` the window's or page's name.
        #[qinvokable]
        #[cxx_name = "memoryEvent"]
        fn memory_event(self: &WindowTrace, kind: &QString, label: &QString);
        #[qinvokable]
        #[cxx_name = "saveWindowState"]
        fn save_window_state(self: &WindowTrace);
        /// Response Times (01 S205) for the windows and pages every QML file shares: a step
        /// starts and ends (`responseBegin`, `responseEnd`), and one that ends in a later
        /// frame is marked and given up or ended (`responseMark`, `responseSince`,
        /// `responseDrop`); `detail` is the window's or page's name. An id not in the list
        /// is ignored.
        #[qinvokable]
        #[cxx_name = "responseBegin"]
        fn response_begin(self: &WindowTrace, step: &QString, detail: &QString);
        #[qinvokable]
        #[cxx_name = "responseEnd"]
        fn response_end(self: &WindowTrace, step: &QString);
        #[qinvokable]
        #[cxx_name = "responseMark"]
        fn response_mark(self: &WindowTrace, step: &QString, detail: &QString);
        #[qinvokable]
        #[cxx_name = "responseSince"]
        fn response_since(self: &WindowTrace, step: &QString, detail: &QString);
        #[qinvokable]
        #[cxx_name = "responseDrop"]
        fn response_drop(self: &WindowTrace, step: &QString, detail: &QString);
        #[qinvokable]
        #[cxx_name = "_attached"]
        fn attached(self: &WindowTrace, screen: &QString, has_screen: bool, state: i32);
        #[qinvokable]
        #[cxx_name = "_rememberAll"]
        fn remember_all_slot(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_visibility"]
        fn visibility(self: &WindowTrace, value: i32);
        #[qinvokable]
        #[cxx_name = "_windowState"]
        fn window_state(self: &WindowTrace, state: i32);
        #[qinvokable]
        #[cxx_name = "_moved"]
        fn moved(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_screenChanged"]
        fn screen_changed(self: &WindowTrace, name: &QString, has: bool);
        #[qinvokable]
        #[cxx_name = "_screenAdded"]
        fn screen_added(self: &WindowTrace, name: &QString, w: i32, h: i32, x: i32, y: i32);
        #[qinvokable]
        #[cxx_name = "_screenRemoved"]
        fn screen_removed(self: &WindowTrace, name: &QString);
        #[qinvokable]
        #[cxx_name = "_primaryChanged"]
        fn primary_changed(self: &WindowTrace, name: &QString, has: bool);
        #[qinvokable]
        #[cxx_name = "_activeChanged"]
        fn active_changed(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_activeLine"]
        fn active_line(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_trayedChanged"]
        fn trayed_changed(self: &WindowTrace);
    }

    extern "Rust" {
        /// The memory release's garbage collection of the host's own (`gc.collect()`;
        /// none in the Rust program), between the JavaScript collection and the cache trim.
        #[cxx_name = "gremlin_ui_mr_py_collect"]
        fn py_collect();
        /// A Window trace step for "Main window" (the host's `note`).
        #[cxx_name = "gremlin_ui_wp_note"]
        fn wp_note(text: &QString);
        /// The window or engine the tray memory release was to work on was gone (the host's
        /// `deleted`).
        #[cxx_name = "gremlin_ui_wp_deleted"]
        fn wp_deleted(type_name: &QString);
        /// A Memory row event from the C++ side ("release", "tray-in").
        #[cxx_name = "gremlin_ui_mem_event"]
        fn mem_event(kind: &QString, label: &QString);
    }
}

// ---- The hosts ------------------------------------------------------------------------------

/// What the memory release needs from the program besides Qt.
pub trait MemoryReleaseHost: Send + Sync {
    /// The host's own garbage collection (`gc.collect()`).
    fn collect(&self);
    /// A Window trace step for "Main window" (`window_state.note("Main window", text)`).
    fn note(&self, text: &str);
    /// The window or the engine (`type_name`) was gone when the tray memory release came to
    /// work on it (the program's error hook reports it).
    fn deleted(&self, type_name: &str);
}

/// What the window trace needs from the program besides Qt. A call may not fail: the trace
/// never breaks the window.
pub trait WindowTraceHost: Send + Sync {
    /// `window_state.note(control, text, ring=ring)`.
    fn note(&self, control: &str, text: &str, ring: bool);
    /// `window_state.remember(key=value)`.
    fn remember(&self, key: &str, value: Option<bool>);
    /// The window's values, and the clock text as `at`.
    fn remember_all(&self, values: Vec<(&'static str, RememberValue)>);
    /// `window_state.set_page(name, what)`.
    fn set_page(&self, name: &str, what: &str);
    /// `window_state.recall("page_trayed")`.
    fn recall_page_trayed(&self) -> Option<bool>;
    /// The program's monotonic clock in seconds.
    fn monotonic(&self) -> f64;
    /// `window_state.tray_says()`.
    fn tray_says(&self) -> Option<bool>;
    /// `window_state.snapshot()`.
    fn snapshot(&self) -> Snapshot;
    /// `trace.recent_lines()` and `trace.RECENT_MAX`.
    fn recent_lines(&self) -> Vec<String>;
    fn recent_max(&self) -> i64;
    /// Screen Saver Mode's state as the block shows it: "off", "on, keeping displays off no".
    fn screen_saver_text(&self) -> String;
    /// A system.log line at Warning (the Save Window State block).
    fn log_warning(&self, text: &str);
    /// `trace.window(control, text)`: a WINDOW line while the Window row is on.
    fn trace_window(&self, control: &str, text: &str);
    /// The error text reading the main window after it was destroyed (Qt's
    /// "already deleted").
    fn window_gone_text(&self) -> String;
}

static MR_HOST: Mutex<Option<Arc<dyn MemoryReleaseHost>>> = Mutex::new(None);
static WT_HOST: Mutex<Option<Arc<dyn WindowTraceHost>>> = Mutex::new(None);

/// Sets what the memory release works through; replaces an earlier one.
pub fn set_memory_release_host(host: Arc<dyn MemoryReleaseHost>) {
    *MR_HOST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(host);
}

/// Sets what the window trace works through; replaces an earlier one.
pub fn set_window_trace_host(host: Arc<dyn WindowTraceHost>) {
    *WT_HOST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(host);
}

fn mr_host() -> Option<Arc<dyn MemoryReleaseHost>> {
    MR_HOST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn wt_host() -> Option<Arc<dyn WindowTraceHost>> {
    WT_HOST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

// ---- Unused QML memory (01 S199) ----------------------------------------------------------

/// After the last unload or close (memory_release.DELAY_MS).
pub const DELAY_MS: i32 = 1500;

/// Rust state behind `MemoryRelease` (none: the timer and the engine are Qt's).
#[derive(Default)]
pub struct MemoryReleaseRust;

impl ffi::MemoryRelease {
    fn request(&self) {
        ffi::mr_start(self);
    }

    fn cancel(&self) {
        ffi::mr_stop(self);
    }

    fn pending(&self) -> bool {
        ffi::mr_pending(self)
    }

    fn run(&self) {
        let released = ffi::mr_release(ffi::mr_engine(self));
        if released {
            wp_note(&QString::from("unused QML memory released"));
        }
        memory_events::release_finished(released);
    }
}

fn py_collect() {
    if let Some(host) = mr_host() {
        host.collect();
    }
}

fn wp_note(text: &QString) {
    if let Some(host) = mr_host() {
        host.note(&String::from(text));
    }
}

fn mem_event(kind: &QString, label: &QString) {
    memory_events::raise(&String::from(kind), &String::from(label));
}

fn wp_deleted(type_name: &QString) {
    if let Some(host) = mr_host() {
        host.deleted(&String::from(type_name));
    }
}

// ---- Memory while hidden to the tray (01 S87, S199) -----------------------------------------

/// Let the pages finish unloading before the clean-up (`tray_memory._SETTLE_MS`).
pub const TRAY_SETTLE_MS: i32 = 400;

/// `enter_tray(window, engine)`: tells the window to unload its pages, then releases
/// [`TRAY_SETTLE_MS`] later (Qt's timer, Qt thread). `engine` may be 0. False when the window
/// could not be told. `window_type` and `engine_type` name them if they are gone by then.
pub fn tray_enter_window(window: u64, engine: u64, window_type: &str, engine_type: &str) -> bool {
    ffi::tray_enter(
        window,
        engine,
        TRAY_SETTLE_MS,
        &QString::from(window_type),
        &QString::from(engine_type),
    )
}

/// `leave_tray(window)`: the window loads its pages again. False when it could not be told.
pub fn tray_leave_window(window: u64) -> bool {
    ffi::tray_leave(window)
}

/// `release(window, engine)` now.
pub fn tray_release_now(window: u64, engine: u64) {
    ffi::tray_release(window, engine);
}

/// Lets Windows take back the memory pages nothing is using now.
pub fn trim_working_set() {
    ffi::trim_working_set();
}

/// A hidden main window lets go of its scene graph and graphics.
pub fn release_hidden_graphics(window: u64) {
    ffi::release_hidden_graphics(window);
}

/// Sets the context property `memoryRelease`'s object: the engine's (made on first use); its
/// address.
pub fn memory_release_expose(engine: u64) -> u64 {
    ffi::mr_expose(engine, DELAY_MS)
}

/// The engine's MemoryRelease address, 0 before [`memory_release_expose`].
pub fn memory_release_of(engine: u64) -> u64 {
    ffi::mr_of(engine)
}

/// `release_unused(engine)`: JavaScript collection, the host's, then the component cache trim.
pub fn memory_release_unused(engine: u64) -> bool {
    ffi::mr_release(engine)
}

/// The release now, for `perf.memory {release}` (window thread): the same release; its end
/// writes the Memory row's "memory release" line.
pub fn release_now(engine: u64) -> bool {
    memory_release_unused(engine)
}

/// Trim RAM after a window closes (01 S232, the start flag `--trim-after-close`): on, the memory
/// release that follows a tool window's close is followed by one working-set trim.
pub fn set_trim_after_close(on: bool) {
    trim::TRIM.set(on);
}

// ---- Calls per window open (01 S229) -------------------------------------------------------

static OPENS: Mutex<opens::Opens> = Mutex::new(opens::Opens::new());

/// A QML step event, kept for the open's one line when it is an open step and the part is selected
/// (one check per event: not an open step, nothing; Tracing off or the part cleared, nothing).
fn open_event(id: &str, event: opens::Event<'_>) {
    open_event_in(gremlin_core::trace::global(), &OPENS, id, event);
}

fn open_event_in(
    tracer: &gremlin_core::trace::Tracer,
    opens: &Mutex<opens::Opens>,
    id: &str,
    event: opens::Event<'_>,
) {
    if !opens::is_open_step(id) {
        return;
    }
    if !tracer.enabled()
        || !tracer
            .response_ticked()
            .contains(&ResponsePart::CallsPerWindowOpen)
    {
        return;
    }
    let now = tracer.clock().monotonic();
    let opened = opens
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .apply(event, now);
    if let Some((name, detail)) = opened {
        tracer.response_control_line(ResponsePart::CallsPerWindowOpen, &name, &detail);
    }
}

/// What a page's `what` says for the Redraws row (01 S226): loaded is built, unloaded is torn
/// down, anything else ("failed to load") neither.
fn page_built(what: &str) -> Option<bool> {
    match what {
        "loaded" => Some(true),
        "unloaded" => Some(false),
        _ => None,
    }
}

// ---- Window tracing (01 S175-S178) ---------------------------------------------------------

/// What the one WindowTrace keeps between taps.
struct WtState {
    state: &'static str,
    screen: Option<String>,
    trayed_at: f64,
    gate: ActiveGate,
}

static WT: Mutex<WtState> = Mutex::new(WtState {
    state: "normal",
    screen: None,
    trayed_at: -1e9,
    gate: ActiveGate {
        line_at: -1e9,
        between: 0,
    },
});

fn wt() -> std::sync::MutexGuard<'static, WtState> {
    WT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Rust state behind `WindowTrace` (none: the one trace's state is [`WT`]).
#[derive(Default)]
pub struct WindowTraceRust;

fn wt_note(host: &dyn WindowTraceHost, control: &str, text: &str, ring: bool) {
    host.note(control, text, ring);
}

/// The main window now: not attached, destroyed after attaching, or its state.
enum WinNow {
    None,
    Gone,
    Read(WindowRead),
}

impl WinNow {
    fn read(self) -> Option<WindowRead> {
        match self {
            WinNow::Read(w) => Some(w),
            _ => None,
        }
    }
}

fn window_now() -> WinNow {
    let text = String::from(&ffi::wt_read());
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::String(g)) if g == "gone" => WinNow::Gone,
        _ => read_window().map_or(WinNow::None, WinNow::Read),
    }
}

/// The main window's state now; None when not attached or gone.
fn read_window() -> Option<WindowRead> {
    let text = String::from(&ffi::wt_read());
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    if !v.is_object() {
        return None;
    }
    let int = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
    Some(WindowRead {
        visible: v["visible"].as_bool().unwrap_or(false),
        visibility: int("visibility"),
        state: int("state"),
        x: int("x"),
        y: int("y"),
        w: int("w"),
        h: int("h"),
        screen: v["screen"].as_array().map(|s| {
            (
                s[0].as_str().unwrap_or("").to_owned(),
                s[1].as_f64().unwrap_or(1.0),
            )
        }),
        active: v["active"].as_bool().unwrap_or(false),
        trayed: v["trayed"].as_bool(),
    })
}

/// The window's values with the clock text.
fn remember_all(host: &dyn WindowTraceHost) {
    let Some(win) = read_window() else {
        return;
    };
    host.remember_all(trace::remembered(&win));
}

/// `state_text()`: the Save Window State block.
fn state_text(host: &dyn WindowTraceHost) -> String {
    let now = window_now();
    let gone = matches!(now, WinNow::Gone);
    let win = now.read();
    if win.is_some() {
        remember_all(host);
    }
    let tray_says = host.tray_says();
    let snap = host.snapshot();
    let (room, tab) = {
        let text = String::from(&ffi::wt_ui_state());
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(serde_json::Value::Array(a)) if a.len() == 2 => (
                a[0].as_str().unwrap_or("?").to_owned(),
                a[1].as_str().unwrap_or("?").to_owned(),
            ),
            _ => ("?".to_owned(), "?".to_owned()),
        }
    };
    let recent = host.recent_lines();
    let recent_max = host.recent_max();
    if gone {
        // `win.x()` refuses a deleted window inside its try; the window, tray, pages,
        // displays and Screen Saver Mode lines were not written.
        let inputs = StateInputs {
            recent,
            recent_max,
            ..StateInputs::default()
        };
        return trace::state_text_unreadable(&host.window_gone_text(), &inputs);
    }
    let inputs = StateInputs {
        tray_says,
        pages: snap.pages,
        room,
        tab,
        displays: snap.displays,
        displays_at: snap.displays_at.unwrap_or_else(|| "None".to_owned()),
        power: snap.power,
        power_at: snap.power_at.unwrap_or_else(|| "None".to_owned()),
        screen_saver: host.screen_saver_text(),
        recent,
        recent_max,
    };
    trace::state_text(win.as_ref(), &inputs)
}

impl ffi::WindowTrace {
    fn response_begin(&self, step: &QString, detail: &QString) {
        let (id, name) = (step.to_string(), detail.to_string());
        if !opens::is_open_step(&id) {
            gremlin_core::trace_response::begin_named_detail(&id, &name);
        }
        open_event(&id, opens::Event::Begin(&id, &name));
    }

    fn response_end(&self, step: &QString) {
        let id = step.to_string();
        if !opens::is_open_step(&id) {
            gremlin_core::trace_response::end_named(&id);
        }
        open_event(&id, opens::Event::End(&id));
    }

    fn response_mark(&self, step: &QString, detail: &QString) {
        let (id, name) = (step.to_string(), detail.to_string());
        if !opens::is_open_step(&id) {
            gremlin_core::trace_response::mark_named_detail(&id, &name);
        }
        open_event(&id, opens::Event::Mark(&id, &name));
    }

    fn response_since(&self, step: &QString, detail: &QString) {
        let (id, name) = (step.to_string(), detail.to_string());
        if !opens::is_open_step(&id) {
            gremlin_core::trace_response::since_named_detail(&id, &name);
        }
        open_event(&id, opens::Event::Since(&id, &name));
    }

    fn response_drop(&self, step: &QString, detail: &QString) {
        let (id, name) = (step.to_string(), detail.to_string());
        if !opens::is_open_step(&id) {
            gremlin_core::trace_response::drop_named_detail(&id, &name);
        }
        open_event(&id, opens::Event::Drop(&id, &name));
    }

    fn page(&self, name: &QString, what: &QString) {
        let Some(host) = wt_host() else {
            return;
        };
        let (name, what) = (String::from(name), String::from(what));
        host.set_page(&name, &what);
        if let Some(built) = page_built(&what) {
            gremlin_core::trace_frames::page_event(trace::MAIN, &name, built);
        }
        let win = match window_now() {
            // `win.isVisible()` raised; its except drops the line.
            WinNow::Gone => return,
            now => now.read(),
        };
        let noted = host.recall_page_trayed();
        let since = host.monotonic() - wt().trayed_at;
        let ring = trace::page_is_tray_event(&what, since, win.as_ref(), noted);
        wt_note(host.as_ref(), &name, &format!("{name} {what}"), ring);
    }

    fn save_window_state(&self) {
        save_state();
    }

    fn memory_event(&self, kind: &QString, label: &QString) {
        memory_events::raise(&String::from(kind), &String::from(label));
    }

    fn attached(&self, screen: &QString, has_screen: bool, state: i32) {
        let mut st = wt();
        st.screen = has_screen.then(|| String::from(screen));
        st.state = trace::state_name(state);
    }

    fn remember_all_slot(&self) {
        if let Some(host) = wt_host() {
            remember_all(host.as_ref());
        }
    }

    fn visibility(&self, value: i32) {
        let Some(host) = wt_host() else {
            return;
        };
        let text = trace::visibility_text(value)
            .map_or_else(|| format!("visibility {value}"), str::to_owned);
        wt_note(host.as_ref(), trace::MAIN, &text, true);
        remember_all(host.as_ref());
    }

    fn window_state(&self, state: i32) {
        let name = trace::state_name(state);
        let before = std::mem::replace(&mut wt().state, name);
        let Some(host) = wt_host() else {
            return;
        };
        if name == "normal" && before != "normal" {
            wt_note(host.as_ref(), trace::MAIN, "restored", true);
        }
        remember_all(host.as_ref());
    }

    fn moved(&self) {
        let Some(win) = read_window() else {
            return;
        };
        let Some(host) = wt_host() else {
            return;
        };
        wt_note(host.as_ref(), trace::MAIN, &win.moved_line(), true);
        remember_all(host.as_ref());
    }

    fn screen_changed(&self, name: &QString, has: bool) {
        let after = has.then(|| String::from(name));
        let before = std::mem::replace(&mut wt().screen, after.clone());
        let text = format!(
            "screen changed: {} \u{2192} {}",
            before.as_deref().unwrap_or("none"),
            after.as_deref().unwrap_or("none")
        );
        if let Some(host) = wt_host() {
            wt_note(host.as_ref(), trace::MAIN, &text, true);
            remember_all(host.as_ref());
        }
    }

    fn screen_added(&self, name: &QString, w: i32, h: i32, x: i32, y: i32) {
        let text = format!(
            "screen added {}",
            trace::screen_place(&String::from(name), w, h, x, y)
        );
        if let Some(host) = wt_host() {
            wt_note(host.as_ref(), trace::MAIN, &text, true);
        }
    }

    fn screen_removed(&self, name: &QString) {
        let text = format!("screen removed {}", String::from(name));
        if let Some(host) = wt_host() {
            wt_note(host.as_ref(), trace::MAIN, &text, true);
        }
    }

    fn primary_changed(&self, name: &QString, has: bool) {
        let shown = if has {
            String::from(name)
        } else {
            "none".to_owned()
        };
        let text = format!("primary screen now {shown}");
        if let Some(host) = wt_host() {
            wt_note(host.as_ref(), trace::MAIN, &text, true);
        }
    }

    fn active_changed(&self) {
        active_changed_now();
    }

    fn active_line(&self) {
        active_line_now();
    }

    fn trayed_changed(&self) {
        let Some(host) = wt_host() else {
            return;
        };
        let now = host.monotonic();
        wt().trayed_at = now;
        let value = read_window().and_then(|w| w.trayed);
        host.remember("page_trayed", value);
        let text = format!(
            "page trayed: {}",
            if value == Some(true) { "yes" } else { "no" }
        );
        wt_note(host.as_ref(), trace::MAIN, &text, true);
    }
}

/// At most one line a second.
fn active_changed_now() {
    let Some(host) = wt_host() else {
        return;
    };
    let win = match window_now() {
        // `win.isActive()` raises first; nothing else ran.
        WinNow::Gone => return,
        now => now.read(),
    };
    if let Some(w) = &win {
        host.remember("active", Some(w.active));
    }
    let now = host.monotonic();
    let timer = ffi::wt_timer_active(1);
    let step = wt().gate.changed(now, timer);
    match step {
        ActiveStep::LineNow => active_line_now(),
        ActiveStep::StartTimer(ms) => {
            ffi::wt_timer_start(1, i32::try_from(ms).unwrap_or(i32::MAX));
        }
        ActiveStep::Wait => {}
    }
}

/// The last state, with how many changes came between.
fn active_line_now() {
    let win = match window_now() {
        WinNow::None => return,
        WinNow::Gone => None,
        WinNow::Read(w) => Some(w),
    };
    let Some(host) = wt_host() else {
        return;
    };
    let now = host.monotonic();
    // The count and the time are reset, then the gone window raises.
    let text = wt().gate.line(now, win.as_ref().is_some_and(|w| w.active));
    if win.is_some() {
        wt_note(host.as_ref(), trace::MAIN, &text, false);
    }
}

/// `save_state()`: the block to system.log at Warning and, while the Window row is on, a
/// WINDOW line. Changes nothing.
fn save_state() {
    let Some(host) = wt_host() else {
        return;
    };
    let text = state_text(host.as_ref());
    host.log_warning(&text);
    host.trace_window(trace::MAIN, &text);
}

/// The one WindowTrace's address (made on first use, on the main thread): the context
/// property `windowTrace`.
pub fn window_trace_bridge() -> u64 {
    ffi::wt_bridge()
}

/// Connects the main window's taps (`window` is a QWindow's address, `engine` the QML
/// engine's, for the Save Window State block's room and tab).
pub fn window_trace_attach(window: u64, engine: u64) {
    ffi::wt_attach(window, engine);
}

/// The Save Window State block.
pub fn window_trace_state_text() -> String {
    wt_host()
        .map(|h| state_text(h.as_ref()))
        .unwrap_or_default()
}

/// Debug > Save Window State.
pub fn window_trace_save_state() {
    save_state();
}

/// Tests: forget the attached window's state.
pub fn window_trace_reset() {
    let mut st = wt();
    st.state = "normal";
    st.screen = None;
    st.trayed_at = -1e9;
    st.gate = ActiveGate::default();
}

#[cfg(test)]
mod tests;
