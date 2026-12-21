// SPDX-License-Identifier: GPL-3.0-only

//! The control API's device and window events (13 S62): the device list and the shown windows,
//! looked at against their last state.

use crate::runtime::Runtime;
use gremlin_core::notices::NoticeHub;
use gremlin_core::threads;
use gremlin_ui::main_thread_qt::QtMainThread;
use std::sync::Arc;
use std::time::Duration;

/// How often the shown windows are looked at for `windowOpened` / `windowClosed` (13 S62).
const WINDOW_LOOK: Duration = Duration::from_millis(500);

/// `devicePlugged` / `deviceUnplugged` (13 S62): each device-list change, against the list
/// before it.
pub(super) fn follow_device_events(runtime: &Runtime, notices: &Arc<dyn NoticeHub>) {
    fn listed(list: &crate::runtime::devices::DeviceList) -> Vec<(String, String)> {
        list.joystick_devices()
            .into_iter()
            .map(|d| (d.guid, d.name))
            .collect()
    }
    let (Some(engine), Some(devices)) = (runtime.engine(), runtime.devices()) else {
        return;
    };
    let watch = crate::shell::ctl_calls::DeviceWatch::new(listed(devices));
    let (devices, hub) = (Arc::clone(devices), Arc::clone(notices));
    engine.follow_device_changes(Arc::new(move || {
        watch.changed(hub.as_ref(), listed(&devices));
    }));
}

/// `windowOpened` / `windowClosed` (13 S62): the shown windows, looked at on the main thread
/// every [`WINDOW_LOOK`] (one look queued at a time, so a frozen window thread never gets a
/// pile of them); the timer ends with the program's threads.
pub(super) fn follow_window_events(notices: &Arc<dyn NoticeHub>) {
    use gremlin_ui::window_plumbing::tools::{qt::QtSeam, Seam};
    use std::sync::atomic::{AtomicBool, Ordering};
    let watch = Arc::new(crate::shell::ctl_calls::WindowWatch::default());
    let queued = Arc::new(AtomicBool::new(false));
    let hub = Arc::clone(notices);
    let look = Arc::new(move || {
        if queued.swap(true, Ordering::SeqCst) {
            return;
        }
        let (watch, hub, queued) = (Arc::clone(&watch), Arc::clone(&hub), Arc::clone(&queued));
        gremlin_core::notices::MainThread::post(
            &QtMainThread,
            Box::new(move || {
                let shown = QtSeam
                    .windows()
                    .into_iter()
                    .filter(|w| w.visible && !w.title.is_empty())
                    .map(|w| (w.ptr, w.title))
                    .collect();
                watch.look(hub.as_ref(), shown);
                queued.store(false, Ordering::SeqCst);
            }),
        );
    });
    if let Err(error) = threads::repeat("control API window events", WINDOW_LOOK, look) {
        ::log::warn!(target: "system", "The window events for the control API couldn't start: {error}");
    }
}
