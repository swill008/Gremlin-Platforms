// SPDX-License-Identifier: GPL-3.0-only

//! Lock owners (01 S243; test builds only: compiled with the `lock-owners` switch).
//!
//! [`lock`] puts on record, per lock (the mutex's address), the thread that last took it
//! through the program's lock and where (the caller's file, line and column), and, per waiting
//! thread, the lock it waits for and where. [`wait_lines`] names them for a freeze report
//! (S113) and `program.stacks` (13 S154); a lock is named by the type it guards.
//!
//! The guard is the standard one, so every caller and every `Condvar` wait stays as it is, and
//! it has no release hook: the holder on record is the thread that last took the lock through
//! `sync::lock` (or got it back in `Event::wait_timeout`). A lock taken back inside another
//! `Condvar` wait, or with a plain `.lock()`, leaves the record behind. So a thread that finds
//! held a lock the record says it holds itself first tries for [`RELOCK_CONFIRM`]: if the lock
//! comes free, someone else had it; if not, the re-take is written to system.log at once with
//! both places, and the thread then waits as it always did (a real re-take never returns).
//!
//! The records sit behind one plain std mutex (never the program's lock, which would put itself
//! on record), held only to read or write them: never while a thread waits for a lock, sleeps
//! or logs. At most [`HELD_MAX`] locks are kept; past it the oldest takes go, except the locks
//! threads wait for.

use std::any::type_name;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, Thread, ThreadId};
use std::time::Duration;

use crate::clock::{Clock, SystemClock};

/// How long a lock the record says this thread holds may stay held by someone before the take
/// is reported as a re-take (a lock taken back in another thread's `Condvar` wait comes free
/// well within it).
const RELOCK_CONFIRM: Duration = Duration::from_millis(100);
/// The gap between two tries while confirming.
const RELOCK_POLL: Duration = Duration::from_millis(1);
/// The most locks kept on record.
const HELD_MAX: usize = 4096;
/// How many of the latest takes stay on record when [`HELD_MAX`] is passed.
const HELD_KEEP: u64 = 2048;

/// A place in the source: where `sync::lock` was called.
type Place = &'static Location<'static>;

/// The thread that last took a lock through the program's lock.
struct Holder {
    thread: Thread,
    place: Place,
    /// The take's number (a later take has a larger one).
    take: u64,
}

/// A thread that waits for a lock.
struct Wait {
    thread: Thread,
    lock: usize,
    /// The type the lock guards: the lock's name in the report.
    what: &'static str,
    place: Place,
    /// Where this thread took the lock it waits for, when it holds it itself (a re-take).
    holds_since: Option<Place>,
}

struct Records {
    held: BTreeMap<usize, Holder>,
    waits: Vec<Wait>,
    takes: u64,
}

static RECORDS: Mutex<Records> = Mutex::new(Records {
    held: BTreeMap::new(),
    waits: Vec::new(),
    takes: 0,
});

thread_local! {
    /// Set while this thread writes a re-take line (the log takes locks of its own).
    static REPORTING: Cell<bool> = const { Cell::new(false) };
}

fn records() -> MutexGuard<'static, Records> {
    RECORDS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn key<T>(mutex: &Mutex<T>) -> usize {
    std::ptr::from_ref(mutex).addr()
}

/// `sync::lock` in a test build: the lock, with the take (and any wait) on record.
pub(super) fn lock<T>(mutex: &Mutex<T>, place: Place) -> MutexGuard<'_, T> {
    let address = key(mutex);
    let free = try_take(mutex);
    if let Some(guard) = free {
        took(address, place, false);
        return guard;
    }
    let guard = wait_for(mutex, address, place);
    took(address, place, true);
    guard
}

/// The lock if it is free now (a poisoned one too); None while someone holds it.
fn try_take<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    let attempt = mutex.try_lock();
    match attempt {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// `Event::wait_timeout` got its lock back inside the `Condvar` wait: the caller holds it again.
#[track_caller]
pub(super) fn retaken<T>(mutex: &Mutex<T>) {
    took(key(mutex), Location::caller(), false);
}

/// One text per waiting thread, oldest wait first (`sync::lock_waits`).
pub(super) fn wait_lines() -> Vec<String> {
    let records = records();
    let held = &records.held;
    records
        .waits
        .iter()
        .map(|wait| line(wait, held.get(&wait.lock)))
        .collect()
}

/// Puts the calling thread on record as the lock's holder (and, after a wait, off the waits).
fn took(address: usize, place: Place, waited: bool) {
    let me = thread::current();
    let mut records = records();
    if waited {
        let id = me.id();
        records.waits.retain(|wait| wait.thread.id() != id);
    }
    records.takes += 1;
    let take = records.takes;
    records.held.insert(
        address,
        Holder {
            thread: me,
            place,
            take,
        },
    );
    if records.held.len() > HELD_MAX {
        trim(&mut records);
    }
}

/// Drops the oldest takes: the latest [`HELD_KEEP`] stay, and every lock a thread waits for.
fn trim(records: &mut Records) {
    let from = records.takes.saturating_sub(HELD_KEEP);
    let waited: Vec<usize> = records.waits.iter().map(|wait| wait.lock).collect();
    records
        .held
        .retain(|address, holder| holder.take > from || waited.contains(address));
}

/// Where this thread took the lock, when the record says it holds it.
fn held_by(address: usize, me: ThreadId) -> Option<Place> {
    let records = records();
    records
        .held
        .get(&address)
        .filter(|holder| holder.thread.id() == me)
        .map(|holder| holder.place)
}

/// What the tries before a re-take report found.
enum Confirm<'a, T> {
    /// The lock came free: someone else had it, the record was behind.
    CameFree(MutexGuard<'a, T>),
    /// Another thread took it through the program's lock meanwhile.
    TakenByOther,
    /// Still held after [`RELOCK_CONFIRM`], and the record still says this thread.
    StillHeld,
}

/// Tries the lock every [`RELOCK_POLL`] for at most [`RELOCK_CONFIRM`] of real time.
fn confirm<T>(mutex: &Mutex<T>, address: usize, me: ThreadId) -> Confirm<'_, T> {
    let clock = SystemClock;
    let start = clock.monotonic();
    loop {
        let free = try_take(mutex);
        if let Some(guard) = free {
            return Confirm::CameFree(guard);
        }
        if held_by(address, me).is_none() {
            return Confirm::TakenByOther;
        }
        if clock.monotonic().saturating_sub(start) >= RELOCK_CONFIRM {
            return Confirm::StillHeld;
        }
        clock.sleep(RELOCK_POLL);
    }
}

/// Waits for a lock someone holds, on record while it waits. A lock the record says this
/// thread holds is confirmed first and, if it stays held, reported as a re-take at once.
fn wait_for<T>(mutex: &Mutex<T>, address: usize, place: Place) -> MutexGuard<'_, T> {
    let me = thread::current();
    let what = type_name::<T>();
    let mine = if REPORTING.get() {
        None
    } else {
        held_by(address, me.id())
    };
    let mut holds_since = None;
    if let Some(first) = mine {
        let found = confirm(mutex, address, me.id());
        match found {
            Confirm::CameFree(guard) => return guard,
            Confirm::TakenByOther => {}
            Confirm::StillHeld => {
                report_retake(&me, what, first, place);
                holds_since = Some(first);
            }
        }
    }
    records().waits.push(Wait {
        thread: me.clone(),
        lock: address,
        what,
        place,
        holds_since,
    });
    let guard = mutex.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(first) = holds_since {
        // A real re-take never gets here: another thread had the lock after all.
        report_came_free(&me, what, first, place);
    }
    guard
}

/// The re-take line (S243: reported at once, with both places).
fn report_retake(me: &Thread, what: &str, first: Place, again: Place) {
    REPORTING.set(true);
    ::log::error!(
        target: "system",
        "Lock owners (test build): {} takes the lock on {what} again at {again} while it holds \
         it (it took it at {first}); it now waits for itself",
        label(me)
    );
    REPORTING.set(false);
}

/// The line that takes a re-take report back: the lock came free after all.
fn report_came_free(me: &Thread, what: &str, first: Place, again: Place) {
    REPORTING.set(true);
    ::log::warn!(
        target: "system",
        "Lock owners (test build): not a re-take after all: the lock on {what} that {} waited \
         for at {again} came free (another thread had taken it back without the program's lock \
         since the take at {first})",
        label(me)
    );
    REPORTING.set(false);
}

fn line(wait: &Wait, holder: Option<&Holder>) -> String {
    let who = label(&wait.thread);
    let at = wait.place;
    let lock = format!("the lock on {} (0x{:x})", wait.what, wait.lock);
    match (wait.holds_since, holder) {
        (Some(first), _) => {
            format!("{who} waits at {at} for {lock}, which it holds itself: it took it at {first}")
        }
        (None, Some(holder)) => format!(
            "{who} waits at {at} for {lock}, held by {}, which took it at {}",
            label(&holder.thread),
            holder.place
        ),
        (None, None) => format!(
            "{who} waits at {at} for {lock}; its holder is not on record (taken without the \
             program's lock, or long ago)"
        ),
    }
}

fn label(thread: &Thread) -> String {
    format!(
        "thread {} ({:?})",
        thread.name().unwrap_or("(unnamed)"),
        thread.id()
    )
}

#[cfg(test)]
mod tests;
