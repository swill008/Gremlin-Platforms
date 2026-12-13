// SPDX-License-Identifier: GPL-3.0-only

//! The dill callbacks and the bounded queue they fill; the input thread drains it.
//!
//! dill calls [`on_input_event`] and [`on_device_change`] on its own thread. A C callback
//! carries no context, so the queue it fills is the one [`install`]ed in a process-wide
//! slot.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, PoisonError, RwLock, TryLockError};
use std::time::Duration;

use crate::abi::{DeviceSummary, JoystickInputData};

/// dill `InputType` values (`JoystickInputData::input_type`).
pub const INPUT_AXIS: u8 = 1;
pub const INPUT_BUTTON: u8 = 2;
pub const INPUT_HAT: u8 = 3;

/// dill `DeviceActionType` values (the device-change callback's action).
pub const DEVICE_CONNECTED: u8 = 1;
pub const DEVICE_DISCONNECTED: u8 = 2;

/// Events the input thread takes from the queue, in the order dill sent them.
#[derive(Clone, Debug)]
pub enum DriverEvent {
    Input(JoystickInputData),
    /// A device and its action ([`DEVICE_CONNECTED`] or [`DEVICE_DISCONNECTED`]); boxed
    /// so input events, the common case, stay small in the queue.
    DeviceChange(Box<DeviceSummary>, u8),
    /// No driver event: the receiver's owner wakes its own waiter ([`EventQueue::wake`]);
    /// dill never sends it.
    Wake,
}

/// The sending end: never blocks; a full queue drops the event and counts it.
#[derive(Clone, Debug)]
pub struct EventQueue {
    sender: SyncSender<DriverEvent>,
    dropped: Arc<AtomicU64>,
}

impl EventQueue {
    /// Queues `event` without waiting; false (and one more drop counted) when full or closed.
    pub fn push(&self, event: DriverEvent) -> bool {
        if self.sender.try_send(event).is_ok() {
            return true;
        }
        self.dropped.fetch_add(1, Ordering::Relaxed);
        false
    }

    /// Events dropped because the queue was full or closed.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Wakes the thread waiting on the receiver without a driver event; never blocks and
    /// counts no drop (a full queue already wakes it).
    pub fn wake(&self) {
        let _ = self.sender.try_send(DriverEvent::Wake);
    }
}

/// The receiving end, owned by the input thread.
#[derive(Debug)]
pub struct EventReceiver {
    receiver: Receiver<DriverEvent>,
    dropped: Arc<AtomicU64>,
}

impl EventReceiver {
    /// The next event, waiting at most `timeout`; `None` when none came or every sender is gone.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<DriverEvent> {
        self.receiver.recv_timeout(timeout).ok()
    }

    /// The next event if one is waiting.
    pub fn try_recv(&self) -> Option<DriverEvent> {
        self.receiver.try_recv().ok()
    }

    /// Events dropped so far because the queue was full.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

/// A queue holding at most `capacity` events (at least 1).
pub fn event_queue(capacity: usize) -> (EventQueue, EventReceiver) {
    let (sender, receiver) = sync_channel(capacity.max(1));
    let dropped = Arc::new(AtomicU64::new(0));
    (
        EventQueue {
            sender,
            dropped: Arc::clone(&dropped),
        },
        EventReceiver { receiver, dropped },
    )
}

/// The queue the callbacks fill. Only [`install`] and [`uninstall`] write it.
static INSTALLED: RwLock<Option<EventQueue>> = RwLock::new(None);
/// Events that arrived with no queue installed (or while one was being swapped).
static UNROUTED: AtomicU64 = AtomicU64::new(0);

/// Makes `queue` the one the callbacks fill, replacing any other.
pub fn install(queue: EventQueue) {
    *INSTALLED.write().unwrap_or_else(PoisonError::into_inner) = Some(queue);
}

/// Callbacks drop (and count) every event from now on: the stop path.
pub fn uninstall() {
    *INSTALLED.write().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Events the callbacks dropped because no queue was installed.
pub fn unrouted() -> u64 {
    UNROUTED.load(Ordering::Relaxed)
}

/// Hands `event` to the installed queue without waiting.
fn enqueue(event: DriverEvent) {
    let slot = match INSTALLED.try_read() {
        Ok(slot) => slot,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        // `install` / `uninstall` holds the slot: never wait on it from dill's thread.
        Err(TryLockError::WouldBlock) => {
            UNROUTED.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };
    match slot.as_ref() {
        Some(queue) => {
            queue.push(event);
        }
        None => {
            UNROUTED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// dill's `C_EVENT_CALLBACK`.
///
/// AGENTS.md "the dill callback only enqueues": a bounded `try_send`, no blocking, no GIL,
/// no Qt, no info-level logging; a full queue drops the event and counts it.
pub extern "C" fn on_input_event(data: JoystickInputData) {
    enqueue(DriverEvent::Input(data));
}

/// dill's `C_DEVICE_CHANGE_CALLBACK`. Same rule as [`on_input_event`]: only enqueues.
pub extern "C" fn on_device_change(summary: DeviceSummary, action: u8) {
    enqueue(DriverEvent::DeviceChange(Box::new(summary), action));
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use gremlin_core::sync::lock;
    use gremlin_core::threads;

    use super::*;
    use crate::abi::Guid;
    use crate::dill::{DeviceChangeCallback, EventCallback};
    use crate::source::JoystickSource;

    /// The installed slot is process-wide: these tests take turns.
    static SLOT: Mutex<()> = Mutex::new(());

    const THREADS: u8 = 4;
    const PER_THREAD: i32 = 500;
    const BOUND: Duration = Duration::from_secs(20);

    fn event(thread: u8, seq: i32) -> JoystickInputData {
        JoystickInputData {
            device_guid: Guid {
                data1: 0x7E57_0001,
                ..Guid::default()
            },
            input_type: INPUT_BUTTON,
            input_index: thread,
            value: seq,
        }
    }

    /// Calls the C callback `PER_THREAD` times from each of `THREADS` threads; true when
    /// every thread ended within the bound (nothing blocked).
    fn send_from_threads() -> bool {
        let callback: EventCallback = on_input_event;
        let handles: Vec<_> = (0..THREADS)
            .map(|thread| {
                threads::start(
                    &format!("dill callback test {thread}"),
                    move || {
                        for seq in 0..PER_THREAD {
                            // SAFETY: `callback` is our own Rust function, safe to call.
                            unsafe { callback(event(thread, seq)) };
                        }
                    },
                    None,
                )
                .unwrap()
            })
            .collect();
        handles.iter().all(|handle| handle.wait(BOUND))
    }

    #[test]
    fn callback_delivers_every_event_in_order_per_thread() {
        let _turn = lock(&SLOT);
        let capacity = usize::from(THREADS) * PER_THREAD as usize;
        let (queue, receiver) = event_queue(capacity);
        install(queue);
        let ended = send_from_threads();
        uninstall();
        assert!(ended, "a callback thread did not end");

        let mut next = [0i32; THREADS as usize];
        while let Some(event) = receiver.try_recv() {
            let DriverEvent::Input(data) = event else {
                panic!("unexpected event {event:?}");
            };
            let thread = usize::from(data.input_index);
            assert_eq!(data.value, next[thread], "thread {thread} out of order");
            next[thread] += 1;
        }
        assert_eq!(next, [PER_THREAD; THREADS as usize]);
        assert_eq!(receiver.dropped(), 0);
    }

    #[test]
    fn full_queue_drops_and_counts_without_blocking() {
        let _turn = lock(&SLOT);
        let (queue, receiver) = event_queue(8);
        install(queue);
        let ended = send_from_threads();
        uninstall();
        assert!(ended, "a callback blocked on the full queue");

        let mut received = 0u64;
        while receiver.try_recv().is_some() {
            received += 1;
        }
        assert_eq!(received, 8);
        let sent = u64::from(THREADS) * PER_THREAD as u64;
        assert_eq!(receiver.dropped(), sent - 8);
    }

    #[test]
    fn device_change_callback_enqueues_the_summary() {
        let _turn = lock(&SLOT);
        let (queue, receiver) = event_queue(4);
        install(queue);
        let callback: DeviceChangeCallback = on_device_change;
        let summary = crate::fakes::FakeJoystickSource::new().devices()[0];
        // SAFETY: `callback` is our own Rust function, safe to call.
        unsafe { callback(summary, DEVICE_DISCONNECTED) };
        uninstall();
        match receiver.recv_timeout(Duration::from_secs(1)) {
            Some(DriverEvent::DeviceChange(got, action)) => {
                assert_eq!(got.device_guid, summary.device_guid);
                assert_eq!(action, DEVICE_DISCONNECTED);
            }
            other => panic!("expected a device change, got {other:?}"),
        }
    }

    #[test]
    fn without_a_queue_events_are_counted_as_unrouted() {
        let _turn = lock(&SLOT);
        uninstall();
        let before = unrouted();
        on_input_event(event(0, 1));
        assert_eq!(unrouted(), before + 1);
    }

    /// PUMP-WAKE: the owner's wake reaches a waiting receiver; on a full queue it is
    /// dropped without counting (the queued events wake the receiver anyway).
    #[test]
    fn wake_reaches_the_receiver_and_counts_no_drop() {
        let (queue, receiver) = event_queue(1);
        queue.wake();
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(1)),
            Some(DriverEvent::Wake)
        ));
        assert!(queue.push(DriverEvent::Input(event(0, 1))));
        queue.wake();
        assert_eq!(queue.dropped(), 0, "a wake on a full queue is no drop");
        assert!(matches!(receiver.try_recv(), Some(DriverEvent::Input(_))));
        assert!(receiver.try_recv().is_none());
    }

    #[test]
    fn receiver_times_out_when_empty() {
        let (_queue, receiver) = event_queue(1);
        assert!(receiver.recv_timeout(Duration::from_millis(5)).is_none());
    }
}
