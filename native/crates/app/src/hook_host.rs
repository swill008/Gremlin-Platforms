// SPDX-License-Identifier: GPL-3.0-only

//! The one owner of the keyboard and mouse hooks (HOOK-B; page 14 section 3, Python
//! `gremlin/windows_event_hook.py` plus `EventListener.__init__/terminate` and
//! `_mouse_handler`).
//!
//! - [`HookPort`]: what the hooks give the program. [`RealHooks`] wraps `os_win`'s
//!   `KeyboardHook` / `MouseHook` (built only in the real program, never in a test);
//!   [`NoHooks`] starts nothing (off-screen, test mode); `FakeHooks` (tests only) hands out
//!   queues a test pushes into.
//! - [`HookHost`]: Python's rules. The keyboard hook starts once, where the event listener is
//!   built, unless `no_hooks`; the mouse hook is counted (`acquire` / `release`, the last one
//!   out stops it); `stop` ends both at quit.
//! - The hook callback wakes the input thread directly (`Wake`, D-HOOK-WAKE-DIRECT): no pump
//!   thread, no polling. The input thread then calls [`HookHost::drain_keys`] and
//!   [`HookHost::drain_mouse`]; a mouse event becomes a core `Event` (button as the id,
//!   device `UUID_KEYBOARD`, as `_mouse_handler`) and goes to the program bus. Events with an
//!   unknown button are dropped here too.
//! - `no_hooks` is the one switch (D-HOOK-ONE-SWITCH): it keeps every hook off and is what the
//!   program passes to Screen Saver Mode's raw input (its `hooks` flag; the answer "input hooks
//!   are off" in `os_win::screen_saver_win`) -- see [`HookHost::hooks_enabled`].

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::Event;

use crate::editor_worlds::macro_world::RecorderHooks;
use crate::listener_host::Highlight;
use gremlin_core::sync::lock;
use gremlin_os_win::event_hook::{
    drain_key_events, KeyEvent, KeyboardHook, MouseEvent, MouseHook, Wake, QUEUE_CAPACITY,
};

/// What the hooks give the program (real: `os_win`; test: [`FakeHooks`]). `wake` is called by
/// the hook callback after it queued an event.
pub(crate) trait HookPort: Send {
    /// Starts the keyboard hook; the queue's receiver, or `None` when nothing was started.
    fn start_keys(&mut self, capacity: usize, wake: Wake) -> Result<Option<Receiver<KeyEvent>>>;
    /// Stops the keyboard hook; false if its thread did not end in time.
    fn stop_keys(&mut self) -> bool;
    /// Starts the mouse hook (the host calls it for the first user only).
    fn mouse_acquire(
        &mut self,
        capacity: usize,
        wake: Wake,
    ) -> Result<Option<Receiver<MouseEvent>>>;
    /// Stops the mouse hook (the host calls it when the last user is out).
    fn mouse_release(&mut self) -> bool;
}

/// Where a converted mouse event goes: the program bus (`ProgramBus::emit_mouse`).
pub(crate) trait MouseFeed: Send + Sync {
    fn emit_mouse(&self, event: &Event);
}

impl MouseFeed for crate::program_bus::ProgramBus {
    fn emit_mouse(&self, event: &Event) {
        Self::emit_mouse(self, event);
    }
}

/// The real Windows hooks.
pub(crate) struct RealHooks {
    key: KeyboardHook,
    mouse: MouseHook,
}

impl RealHooks {
    /// The real hooks, or `None` unless this is the real program (real mode on, not a test).
    /// Only the program's install makes them (a guard test checks it).
    pub(crate) fn new() -> Option<Self> {
        if gremlin_core::real_mode::refused() {
            return None;
        }
        Some(Self {
            key: KeyboardHook::new(),
            mouse: MouseHook::new(),
        })
    }
}

impl HookPort for RealHooks {
    fn start_keys(&mut self, capacity: usize, wake: Wake) -> Result<Option<Receiver<KeyEvent>>> {
        self.key.set_wake(Some(wake));
        let started = self.key.start(capacity);
        if !matches!(started, Ok(Some(_))) {
            self.key.set_wake(None);
        }
        started
    }

    fn stop_keys(&mut self) -> bool {
        let ended = self.key.stop();
        self.key.set_wake(None);
        ended
    }

    fn mouse_acquire(
        &mut self,
        capacity: usize,
        wake: Wake,
    ) -> Result<Option<Receiver<MouseEvent>>> {
        self.mouse.set_wake(Some(wake));
        let started = self.mouse.acquire(capacity);
        if !matches!(started, Ok(Some(_))) {
            self.mouse.set_wake(None);
        }
        started
    }

    fn mouse_release(&mut self) -> bool {
        let ended = self.mouse.release();
        if self.mouse.users() == 0 {
            self.mouse.set_wake(None);
        }
        ended
    }
}

/// No hooks (off-screen, test mode): nothing starts, no queue exists.
pub(crate) struct NoHooks;

impl HookPort for NoHooks {
    fn start_keys(&mut self, _capacity: usize, _wake: Wake) -> Result<Option<Receiver<KeyEvent>>> {
        Ok(None)
    }
    fn stop_keys(&mut self) -> bool {
        true
    }
    fn mouse_acquire(
        &mut self,
        _capacity: usize,
        _wake: Wake,
    ) -> Result<Option<Receiver<MouseEvent>>> {
        Ok(None)
    }
    fn mouse_release(&mut self) -> bool {
        true
    }
}

struct State {
    port: Box<dyn HookPort>,
    keys: Option<Receiver<KeyEvent>>,
    mouse: Option<Receiver<MouseEvent>>,
    mouse_users: u32,
}

/// The keyboard and mouse hooks' one owner.
pub(crate) struct HookHost {
    no_hooks: bool,
    wake: Wake,
    feed: Arc<dyn MouseFeed>,
    state: Mutex<State>,
}

impl HookHost {
    /// `wake` is what the hook callbacks call to wake the input thread, which then calls
    /// `drain_keys` / `drain_mouse`. `no_hooks` keeps every hook off.
    pub(crate) fn new(
        port: Box<dyn HookPort>,
        feed: Arc<dyn MouseFeed>,
        no_hooks: bool,
        wake: Wake,
    ) -> Arc<Self> {
        Arc::new(Self {
            no_hooks,
            wake,
            feed,
            state: Mutex::new(State {
                port,
                keys: None,
                mouse: None,
                mouse_users: 0,
            }),
        })
    }

    /// The program's host: the real hooks in the real program with hooks on, else none.
    pub(crate) fn for_program(no_hooks: bool, feed: Arc<dyn MouseFeed>, wake: Wake) -> Arc<Self> {
        let port: Box<dyn HookPort> = match RealHooks::new() {
            Some(real) if !no_hooks => Box::new(real),
            _ => Box::new(NoHooks),
        };
        Self::new(port, feed, no_hooks, wake)
    }

    /// False when `no_hooks` is set. The program hands this to Screen Saver Mode's raw input
    /// (`Drivers::real`'s hooks flag), so one switch answers "input hooks are off" there too.
    pub(crate) fn hooks_enabled(&self) -> bool {
        !self.no_hooks
    }

    /// `EventListener.__init__` / `restart`: starts the keyboard hook (once; false when it
    /// is off, already on or did not start). Call where `Step::EventListener` is built.
    pub(crate) fn start(&self) -> bool {
        if self.no_hooks {
            return false;
        }
        let mut state = lock(&self.state);
        if state.keys.is_some() {
            return false;
        }
        match state
            .port
            .start_keys(QUEUE_CAPACITY, Arc::clone(&self.wake))
        {
            Ok(Some(rx)) => {
                state.keys = Some(rx);
                true
            }
            Ok(None) => false,
            Err(err) => {
                log::warn!("the keyboard hook did not start: {err}");
                false
            }
        }
    }

    /// `EventListener.terminate()` (quit step S3): stops the keyboard hook and the mouse
    /// hook, whatever the count. Safe to call twice.
    pub(crate) fn stop(&self) {
        let mut state = lock(&self.state);
        if state.keys.take().is_some() && !state.port.stop_keys() {
            log::warn!("the keyboard hook's thread did not end in time");
        }
        if state.mouse.take().is_some() && !state.port.mouse_release() {
            log::warn!("the mouse hook's thread did not end in time");
        }
        state.mouse_users = 0;
    }

    /// `MouseHook().acquire()`: one more user (a Listen or a Record that wants the mouse).
    /// The first one starts the hook.
    pub(crate) fn mouse_acquire(&self) {
        let mut state = lock(&self.state);
        state.mouse_users += 1;
        if self.no_hooks || state.mouse_users != 1 {
            return;
        }
        match state
            .port
            .mouse_acquire(QUEUE_CAPACITY, Arc::clone(&self.wake))
        {
            Ok(rx) => state.mouse = rx,
            Err(err) => log::warn!("the mouse hook did not start: {err}"),
        }
    }

    /// `MouseHook().release()`: the last user out stops the hook; a release without an
    /// acquire does nothing.
    pub(crate) fn mouse_release(&self) {
        let mut state = lock(&self.state);
        if state.mouse_users == 0 {
            return;
        }
        state.mouse_users -= 1;
        if state.mouse_users == 0 && state.mouse.take().is_some() && !state.port.mouse_release() {
            log::warn!("the mouse hook's thread did not end in time");
        }
    }

    pub(crate) fn mouse_users(&self) -> u32 {
        lock(&self.state).mouse_users
    }

    pub(crate) fn keys_running(&self) -> bool {
        lock(&self.state).keys.is_some()
    }

    pub(crate) fn mouse_running(&self) -> bool {
        lock(&self.state).mouse.is_some()
    }

    /// The input thread's side of a key wake: hands every queued key to `handle`, oldest
    /// first (the program's own keys skipped while a Run is on, `drain_key_events`). Never
    /// waits; `handle` runs outside the host's lock.
    pub(crate) fn drain_keys(
        &self,
        run_on: impl Fn() -> bool,
        handle: impl FnMut(KeyEvent),
    ) -> usize {
        let mut taken = Vec::new();
        {
            let state = lock(&self.state);
            if let Some(rx) = &state.keys {
                drain_key_events(rx, &run_on, |e| taken.push(e));
            }
        }
        let count = taken.len();
        taken.into_iter().for_each(handle);
        count
    }

    /// The input thread's side of a mouse wake: converts each queued event and emits it on
    /// the program bus, with no Run gating (Python has none). Returns how many were emitted.
    pub(crate) fn drain_mouse(&self) -> usize {
        let mut taken = Vec::new();
        {
            let state = lock(&self.state);
            if let Some(rx) = &state.mouse {
                while let Ok(event) = rx.try_recv() {
                    taken.push(event);
                }
            }
        }
        let mut emitted = 0;
        for event in taken.iter().filter_map(crate::program_bus::mouse_event) {
            self.feed.emit_mouse(&event);
            emitted += 1;
        }
        emitted
    }
}

static PROGRAM: OnceLock<Arc<HookHost>> = OnceLock::new();

/// Keeps the program's hook host (once): the shell gives the one it built.
// J3 line: `crate::hook_host::set_program_hooks(host)` where the shell builds the host.
pub(crate) fn set_program_hooks(host: Arc<HookHost>) {
    // A test's host is never the process's: other tests read `program_hooks()` for none.
    #[cfg(not(test))]
    let _ = PROGRAM.set(host);
    #[cfg(test)]
    drop(host);
}

/// The program's hook host; `None` before the shell kept it (nothing then hooks the mouse).
pub(crate) fn program_hooks() -> Option<Arc<HookHost>> {
    PROGRAM.get().cloned()
}

/// The Macro recorder's [`RecorderHooks`] (Python `MouseHook().acquire()/release()` and
/// `shared_state.hold_input_highlighting`): the one [`HookHost`] and the program's one
/// [`Highlight`] holds. Both are read when asked for unless given (a test), so it can be made
/// before the shell has kept them.
pub(crate) struct ProgramRecorderHooks {
    hooks: Option<Arc<HookHost>>,
    holds: Option<Arc<dyn Highlight>>,
}

impl ProgramRecorderHooks {
    /// Over the program's own owners, looked up at each call.
    pub(crate) fn program() -> Self {
        Self {
            hooks: None,
            holds: None,
        }
    }

    /// Over the given owners (tests).
    #[cfg(test)]
    pub(crate) fn over(hooks: Arc<HookHost>, holds: Arc<dyn Highlight>) -> Self {
        Self {
            hooks: Some(hooks),
            holds: Some(holds),
        }
    }
}

impl RecorderHooks for ProgramRecorderHooks {
    fn mouse_hook(&self, acquire: bool) {
        let Some(host) = self.hooks.clone().or_else(program_hooks) else {
            return;
        };
        if acquire {
            host.mouse_acquire();
        } else {
            host.mouse_release();
        }
    }

    fn highlight(&self, hold: bool, holder: &str) {
        let Some(holds) = self
            .holds
            .clone()
            .or_else(|| crate::listener_host::program_holds().map(|h| h as Arc<dyn Highlight>))
        else {
            return;
        };
        if hold {
            holds.hold(holder);
        } else {
            holds.release(holder, Duration::ZERO);
        }
    }
}

/// A port a test drives (never a real hook): it hands out the queues and plays the hook
/// callback with [`FakeHooks::press_key`] / [`FakeHooks::click`], which wake like the real one.
#[cfg(test)]
pub(crate) use fake::FakeHooks;

#[cfg(test)]
mod fake {
    use std::sync::mpsc::{sync_channel, SyncSender};

    use super::*;

    #[derive(Default)]
    struct Inner {
        key_tx: Option<SyncSender<KeyEvent>>,
        mouse_tx: Option<SyncSender<MouseEvent>>,
        key_wake: Option<Wake>,
        mouse_wake: Option<Wake>,
        log: Vec<&'static str>,
    }

    /// Cloneable handle: one goes into the host, the test keeps another.
    #[derive(Clone, Default)]
    pub(crate) struct FakeHooks(Arc<Mutex<Inner>>);

    impl FakeHooks {
        pub(crate) fn calls(&self) -> Vec<&'static str> {
            lock(&self.0).log.clone()
        }

        /// The hook callback for a key: queue it, then wake.
        pub(crate) fn press_key(&self, event: KeyEvent) -> bool {
            let inner = lock(&self.0);
            let sent = inner
                .key_tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(event).is_ok());
            if sent {
                if let Some(wake) = &inner.key_wake {
                    wake();
                }
            }
            sent
        }

        /// The hook callback for a mouse event: queue it, then wake.
        pub(crate) fn click(&self, event: MouseEvent) -> bool {
            let inner = lock(&self.0);
            let sent = inner
                .mouse_tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(event).is_ok());
            if sent {
                if let Some(wake) = &inner.mouse_wake {
                    wake();
                }
            }
            sent
        }
    }

    impl HookPort for FakeHooks {
        fn start_keys(
            &mut self,
            capacity: usize,
            wake: Wake,
        ) -> Result<Option<Receiver<KeyEvent>>> {
            let mut inner = lock(&self.0);
            inner.log.push("start_keys");
            let (tx, rx) = sync_channel(capacity);
            inner.key_tx = Some(tx);
            inner.key_wake = Some(wake);
            Ok(Some(rx))
        }
        fn stop_keys(&mut self) -> bool {
            let mut inner = lock(&self.0);
            inner.log.push("stop_keys");
            inner.key_tx = None;
            inner.key_wake = None;
            true
        }
        fn mouse_acquire(
            &mut self,
            capacity: usize,
            wake: Wake,
        ) -> Result<Option<Receiver<MouseEvent>>> {
            let mut inner = lock(&self.0);
            inner.log.push("mouse_acquire");
            let (tx, rx) = sync_channel(capacity);
            inner.mouse_tx = Some(tx);
            inner.mouse_wake = Some(wake);
            Ok(Some(rx))
        }
        fn mouse_release(&mut self) -> bool {
            let mut inner = lock(&self.0);
            inner.log.push("mouse_release");
            inner.mouse_tx = None;
            inner.mouse_wake = None;
            true
        }
    }
}

#[cfg(test)]
mod tests;
