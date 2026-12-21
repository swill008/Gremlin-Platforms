// SPDX-License-Identifier: GPL-3.0-only

//! Xbox Setup (D-XBOX-PADS, 06): whether the program sends to Xbox pads and how many. The window's rules are
//! here: the pad range, the clamp when applying, which pads a lower count turns off. The output
//! module's data (the pad count, setting it, the Map to Xbox bindings on pads) comes through a
//! [`PadBackend`] installed once (`set_xbox_backend`). No Qt.

use std::sync::{Arc, Mutex};

/// Most Xbox pads (`vigem.xbox.MAX_PADS`).
pub const MAX_PADS: i32 = 4;

/// What Xbox Setup needs from the output module.
pub trait PadBackend: Send + Sync {
    /// Xbox pads that are on (`output.xbox_pad_count`), 1 to [`MAX_PADS`].
    fn pad_count(&self) -> i32;
    /// Whether the program sends to Xbox pads at all (the **Xbox output** switch, 03 S147;
    /// on when never set).
    fn output_on(&self) -> bool;
    /// OK: turn pads 1 to `n` on and the switch to `output_on`, as one History group
    /// (03 S142).
    fn apply_setup(&self, n: i32, output_on: bool);
    /// Map to Xbox bindings (any mode) that send to these pads
    /// (`output.xbox_bindings_on_pads`).
    fn bindings_on_pads(&self, pads: &[i32]) -> Vec<String>;
}

static BACKEND: Mutex<Option<Arc<dyn PadBackend>>> = Mutex::new(None);

/// Installs the output module's side (the program at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn PadBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before the program installs one.
pub fn backend() -> Option<Arc<dyn PadBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The pads that are on; 1 (pad 1 is always on) with no backend.
pub fn pad_count() -> i32 {
    backend().map_or(1, |b| b.pad_count())
}

/// The Map to Xbox bindings on the pads above `n`: what turning the count down to `n`
/// leaves pointing at pads that are off.
pub fn bindings_outside(n: i32) -> Vec<String> {
    let pads: Vec<i32> = (n.max(1) + 1..=MAX_PADS).collect();
    match (pads.is_empty(), backend()) {
        (false, Some(b)) => b.bindings_on_pads(&pads),
        _ => Vec::new(),
    }
}

/// The **Xbox output** switch; on with no backend.
pub fn output_on() -> bool {
    backend().is_none_or(|b| b.output_on())
}

/// Apply `n` pads, clamped to 1..=[`MAX_PADS`], and the switch `on`; nothing happens when
/// both are already that.
pub fn apply(n: i32, on: bool) {
    let n = n.clamp(1, MAX_PADS);
    if let Some(b) = backend() {
        if n != b.pad_count() || on != b.output_on() {
            b.apply_setup(n, on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use std::sync::MutexGuard;

    /// The backend is process-wide: tests that install one take turns.
    static TURN: Mutex<()> = Mutex::new(());

    struct Fake {
        count: AtomicI32,
        output: AtomicBool,
        set: Mutex<Vec<(i32, bool)>>,
        asked: Mutex<Vec<Vec<i32>>>,
    }

    impl PadBackend for Fake {
        fn pad_count(&self) -> i32 {
            self.count.load(Ordering::SeqCst)
        }
        fn output_on(&self) -> bool {
            self.output.load(Ordering::SeqCst)
        }
        fn apply_setup(&self, n: i32, output_on: bool) {
            self.set.lock().unwrap().push((n, output_on));
            self.count.store(n, Ordering::SeqCst);
            self.output.store(output_on, Ordering::SeqCst);
        }
        fn bindings_on_pads(&self, pads: &[i32]) -> Vec<String> {
            self.asked.lock().unwrap().push(pads.to_vec());
            pads.iter().map(|p| format!("pad {p}")).collect()
        }
    }

    fn install(count: i32) -> (Arc<Fake>, MutexGuard<'static, ()>) {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let fake = Arc::new(Fake {
            count: AtomicI32::new(count),
            output: AtomicBool::new(true),
            set: Mutex::default(),
            asked: Mutex::default(),
        });
        set_backend(fake.clone());
        (fake, turn)
    }

    #[test]
    fn reads_the_count() {
        let (_fake, _turn) = install(2);
        assert_eq!(pad_count(), 2);
    }

    #[test]
    fn lists_bindings_on_the_pads_above() {
        let (fake, _turn) = install(4);
        assert_eq!(bindings_outside(1), ["pad 2", "pad 3", "pad 4"]);
        assert_eq!(*fake.asked.lock().unwrap(), vec![vec![2, 3, 4]]);
        // 0 and negatives count as 1; 4 and up leave no pad above.
        assert_eq!(bindings_outside(0).len(), 3);
        assert_eq!(bindings_outside(-5).len(), 3);
        assert!(bindings_outside(4).is_empty());
        assert!(bindings_outside(9).is_empty());
        assert_eq!(fake.asked.lock().unwrap().len(), 3);
    }

    #[test]
    fn applies_clamped_and_only_on_change() {
        let (fake, _turn) = install(2);
        apply(2, true);
        assert!(fake.set.lock().unwrap().is_empty());
        apply(9, true);
        assert_eq!(*fake.set.lock().unwrap(), vec![(4, true)]);
        apply(-3, true);
        assert_eq!(*fake.set.lock().unwrap(), vec![(4, true), (1, true)]);
        assert_eq!(pad_count(), 1);
    }

    #[test]
    fn apply_with_only_the_switch_changed_still_applies() {
        let (fake, _turn) = install(2);
        apply(2, false);
        assert_eq!(*fake.set.lock().unwrap(), vec![(2, false)]);
        assert!(!output_on());
        // Same count, same switch: nothing more.
        apply(2, false);
        assert_eq!(fake.set.lock().unwrap().len(), 1);
        apply(2, true);
        assert_eq!(*fake.set.lock().unwrap(), vec![(2, false), (2, true)]);
    }
}
