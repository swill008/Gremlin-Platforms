// SPDX-License-Identifier: GPL-3.0-only

//! Macro: making the macro tag, the editors' state, and the settings calls.

use super::*;

impl MacroTag {
    pub fn new(world: Arc<dyn MacroWorld>) -> Self {
        Self {
            world,
            states: Mutex::new(HashMap::new()),
            keys: AtomicU64::new(1),
            tokens: AtomicU64::new(1),
        }
    }

    pub(super) fn state_made(&self, handle: Handle) {
        if lock(&self.states).contains_key(&handle) {
            return;
        }
        // Read outside the lock: the world may be slow.
        let (events, timings) = self.world.record_defaults();
        let holder = self.world.new_holder();
        let config = RecordDefaults {
            events,
            timings,
            holder,
        };
        lock(&self.states)
            .entry(handle)
            .or_insert_with(|| EditorState {
                config,
                ..EditorState::default()
            });
    }

    pub(super) fn with_state<T>(&self, handle: Handle, f: impl FnOnce(&mut EditorState) -> T) -> T {
        self.state_made(handle);
        let mut states = lock(&self.states);
        f(states.entry(handle).or_default())
    }

    pub(super) fn next_key(&self) -> u64 {
        self.keys.fetch_add(1, Ordering::Relaxed)
    }

    /// What the outside world gives the editor (lists, key names, clocks, the Logical
    /// Device identifiers, highlighting and the mouse hook).
    pub fn world(&self) -> &dyn MacroWorld {
        &*self.world
    }

    /// `macro_config`: the recording thresholds as they are now.
    pub fn record_settings(&self) -> RecordSettings {
        let (min_change, min_interval) = self.world.record_settings();
        RecordSettings {
            min_change,
            min_interval,
        }
    }

    /// `macro_init`: the record settings the editor was made with, and the thresholds now.
    pub fn init(&self, cx: &CallCx<'_>) -> MacroInit {
        let config = self.with_state(cx.record.handle, |s| s.config.clone());
        MacroInit {
            events: config.events,
            timings: config.timings,
            holder: config.holder,
            settings: self.record_settings(),
        }
    }

    /// `macro_read`: the macro's settings and its number of steps.
    pub fn read(&self, cx: &CallCx<'_>) -> Result<MacroSettings, EditorError> {
        cx.with_action(|m, id| {
            let a = m.action(id).ok_or_else(|| key_error(id))?;
            let d = read_macro(a)?;
            Ok(MacroSettings {
                repeat_mode: d.repeat_mode,
                count: d.count,
                delay: d.delay,
                exclusive: d.exclusive,
                preemptive: d.preemptive,
                steps: step_positions(a).len(),
            })
        })
    }

    /// `macro_orphaned`: the editor was deleted while recording (its record stays).
    pub fn orphaned(&self, cx: &CallCx<'_>) {
        self.with_state(cx.record.handle, |s| s.orphan = true);
    }
}
