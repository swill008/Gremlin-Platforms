// SPDX-License-Identifier: GPL-3.0-only

//! Whether a game controller is in use, for Screen Saver Mode's hold (12 S7b); Python
//! `gremlin/controller_activity.py`.
//!
//! A button press, a hat off centre, or an axis moving by at least Movement needed within
//! one second on a physical controller counts as use; the hold lasts Hold for after the last
//! use. Where an axis rests never counts, only change. Gremlin's own vJoy and Xbox outputs
//! and the Devices-tab devices (matched by device instance; by vendor and product id only
//! when the device's instance can't be read) never count. The slot runs
//! on the driver's thread: one lock, no logging per event.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::clock::Clock;
use crate::sync::lock;

pub const MOVEMENT_DEFAULT_PCT: i64 = 5;
pub const MOVEMENT_MIN_PCT: i64 = 1;
pub const MOVEMENT_MAX_PCT: i64 = 50;
pub const HOLD_DEFAULT_S: i64 = 300;
pub const HOLD_MIN_S: i64 = 60;
pub const HOLD_MAX_S: i64 = 3600;
pub const WINDOW_S: f64 = 1.0;

/// What the driver says about a device: (name, vendor id, product id, HID instance id,
/// Gremlin's own output).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControllerInfo {
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// The device's own HID instance id, upper case ("" when it can't be read): two sticks of
    /// one model share the ids above and differ here.
    pub instance_id: String,
    /// vJoy or a ViGEm Xbox pad.
    pub own: bool,
}

/// One joystick event as the slot sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControllerEvent {
    Axis {
        axis: u32,
        value: f64,
    },
    Button {
        pressed: bool,
    },
    /// `centred`: the hat is at its centre (or has no value).
    Hat {
        centred: bool,
    },
}

/// Looks a device up once (Python `_describe`, through the hardware module); None when the
/// driver can't describe it.
pub type Describe = Box<dyn Fn(&str) -> Option<ControllerInfo> + Send + Sync>;

/// The calls Screen Saver Mode makes on the tracker (a fake in its tests).
pub trait ControllerTracker: Send + Sync {
    fn configure(&self, movement_pct: i64, hold_s: i64);
    /// Devices-tab instance ids; those devices never count (12 S7b).
    fn set_ignored(&self, windows_ids: &[String]);
    /// (held, the device's name).
    fn in_use(&self) -> (bool, String);
    fn attach(&self);
    fn detach(&self);
    fn clear(&self);
}

fn clamp(value: i64, low: i64, high: i64) -> i64 {
    value.clamp(low, high)
}

/// The (vendor, product) pair in a Windows id, as Python's `VID_([0-9A-F]{4}).*?PID_(...)`.
pub fn vid_pid(windows_id: &str) -> Option<(u16, u16)> {
    let upper = windows_id.to_ascii_uppercase();
    let hex4 = |s: &str| -> Option<u16> {
        let digits = s.get(..4)?;
        if digits.chars().all(|c| c.is_ascii_hexdigit()) {
            u16::from_str_radix(digits, 16).ok()
        } else {
            None
        }
    };
    let mut from = 0;
    while let Some(at) = upper[from..].find("VID_") {
        let start = from + at + 4;
        if let Some(vid) = hex4(&upper[start..]) {
            let rest = &upper[start + 4..];
            let mut search = 0;
            while let Some(p) = rest[search..].find("PID_") {
                let pstart = search + p + 4;
                if let Some(pid) = hex4(&rest[pstart..]) {
                    return Some((vid, pid));
                }
                search = pstart;
            }
        }
        from = start;
    }
    None
}

#[derive(Default)]
struct State {
    movement_pct: i64,
    hold_s: i64,
    /// The Devices-tab instance ids, upper case.
    ignored: HashSet<String>,
    /// Their (vendor, product) pairs, used only for a device whose instance can't be read.
    ignored_pairs: HashSet<(u16, u16)>,
    anchors: HashMap<(String, u32), (f64, f64)>,
    last_use: Option<f64>,
    last_name: String,
    devices: HashMap<String, Option<ControllerInfo>>,
    attached: bool,
}

impl State {
    /// A Devices-tab device (12 S7b): by its instance; a device whose instance can't be read
    /// falls back to its vendor and product id.
    fn is_ignored(&self, info: &ControllerInfo) -> bool {
        if info.instance_id.is_empty() {
            self.ignored_pairs
                .contains(&(info.vendor_id, info.product_id))
        } else {
            self.ignored
                .contains(&info.instance_id.to_ascii_uppercase())
        }
    }
}

/// When a physical game controller was last used, and which one.
pub struct ControllerActivity {
    clock: Arc<dyn Clock>,
    describe: Describe,
    state: Mutex<State>,
}

impl ControllerActivity {
    pub fn new(clock: Arc<dyn Clock>, describe: Describe) -> Self {
        Self {
            clock,
            describe,
            state: Mutex::new(State {
                movement_pct: MOVEMENT_DEFAULT_PCT,
                hold_s: HOLD_DEFAULT_S,
                ..State::default()
            }),
        }
    }

    fn now(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }

    pub fn movement_pct(&self) -> i64 {
        lock(&self.state).movement_pct
    }

    pub fn hold_s(&self) -> i64 {
        lock(&self.state).hold_s
    }

    /// Whether the slot should be connected to the joystick events.
    pub fn attached(&self) -> bool {
        lock(&self.state).attached
    }

    pub fn note_axis(&self, device: &str, axis: u32, value: f64, name: &str) {
        let now = self.now();
        let mut st = lock(&self.state);
        let key = (device.to_owned(), axis);
        match st.anchors.get(&key).copied() {
            Some((t0, v0)) if now - t0 <= WINDOW_S => {
                if (value - v0).abs() / 2.0 * 100.0 >= st.movement_pct as f64 {
                    st.anchors.insert(key, (now, value));
                    st.last_use = Some(now);
                    st.last_name = name.to_owned();
                }
            }
            _ => {
                st.anchors.insert(key, (now, value));
            }
        }
    }

    pub fn note_press(&self, _device: &str, name: &str) {
        let now = self.now();
        let mut st = lock(&self.state);
        st.last_use = Some(now);
        st.last_name = name.to_owned();
    }

    fn device(&self, device: &str) -> Option<ControllerInfo> {
        if let Some(found) = lock(&self.state).devices.get(device) {
            return found.clone();
        }
        let found = (self.describe)(device);
        lock(&self.state)
            .devices
            .insert(device.to_owned(), found.clone());
        found
    }

    /// The device list changed (a plug or unplug): DirectInput may hand a GUID to the other
    /// twin, so every remembered description is dropped and asked again at the next event
    /// (12 S7b; `device_paths` never remembers an instance).
    pub fn forget_devices(&self) {
        lock(&self.state).devices.clear();
    }

    /// The slot on the joystick event (Python `_on_event`); `device` is the device's id.
    pub fn on_event(&self, device: &str, event: ControllerEvent) {
        let Some(info) = self.device(device) else {
            return;
        };
        if info.own || lock(&self.state).is_ignored(&info) {
            return;
        }
        match event {
            ControllerEvent::Axis { axis, value } => {
                self.note_axis(device, axis, value, &info.name)
            }
            ControllerEvent::Button { pressed } => {
                if pressed {
                    self.note_press(device, &info.name);
                }
            }
            ControllerEvent::Hat { centred } => {
                if !centred {
                    self.note_press(device, &info.name);
                }
            }
        }
    }
}

impl ControllerTracker for ControllerActivity {
    fn configure(&self, movement_pct: i64, hold_s: i64) {
        let mut st = lock(&self.state);
        st.movement_pct = clamp(movement_pct, MOVEMENT_MIN_PCT, MOVEMENT_MAX_PCT);
        st.hold_s = clamp(hold_s, HOLD_MIN_S, HOLD_MAX_S);
    }

    fn set_ignored(&self, windows_ids: &[String]) {
        let mut st = lock(&self.state);
        st.ignored = windows_ids.iter().map(|w| w.to_ascii_uppercase()).collect();
        st.ignored_pairs = windows_ids.iter().filter_map(|w| vid_pid(w)).collect();
    }

    fn in_use(&self) -> (bool, String) {
        let now = self.now();
        let st = lock(&self.state);
        match st.last_use {
            Some(at) if now - at < st.hold_s as f64 => (true, st.last_name.clone()),
            _ => (false, String::new()),
        }
    }

    fn attach(&self) {
        let mut st = lock(&self.state);
        if !st.attached {
            st.attached = true;
            st.devices.clear();
        }
    }

    fn detach(&self) {
        lock(&self.state).attached = false;
    }

    fn clear(&self) {
        let mut st = lock(&self.state);
        st.anchors.clear();
        st.last_use = None;
        st.last_name.clear();
    }
}

#[cfg(test)]
mod tests {
    //! Mirrors `test/unit/test_controller_activity.py`.
    use super::*;
    use crate::clock::VirtualClock;
    use std::time::{Duration, UNIX_EPOCH};

    fn make() -> (Arc<ControllerActivity>, VirtualClock) {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let describe: Describe = Box::new(|id: &str| match id {
            "stick" => Some(ControllerInfo {
                name: "Stick".into(),
                vendor_id: 0x044F,
                product_id: 0xB10A,
                instance_id: String::new(),
                own: false,
            }),
            "vjoy" => Some(ControllerInfo {
                name: "vJoy Device".into(),
                vendor_id: 0x1234,
                product_id: 0xBEAD,
                instance_id: String::new(),
                own: true,
            }),
            _ => None,
        });
        let activity = Arc::new(ControllerActivity::new(Arc::new(clock.clone()), describe));
        (activity, clock)
    }

    fn step(clock: &VirtualClock, s: f64) {
        clock.step(Duration::from_secs_f64(s));
    }

    #[test]
    fn test_first_value_only_anchors() {
        let (a, _c) = make();
        a.note_axis("stick", 0, 1.0, "Stick");
        assert_eq!(a.in_use(), (false, String::new()));
    }

    #[test]
    fn movement_within_a_second_counts() {
        let (a, c) = make();
        a.note_axis("stick", 0, 0.0, "Stick");
        step(&c, 0.5);
        a.note_axis("stick", 0, 0.11, "Stick"); // 5.5 % of the range
        assert_eq!(a.in_use(), (true, "Stick".into()));
    }

    #[test]
    fn small_or_slow_movement_never_counts() {
        let (a, c) = make();
        a.note_axis("stick", 0, 0.0, "Stick");
        step(&c, 0.5);
        a.note_axis("stick", 0, 0.05, "Stick"); // 2.5 %
        assert!(!a.in_use().0);
        step(&c, 1.5);
        a.note_axis("stick", 0, 0.5, "Stick"); // the anchor is too old: re-anchors
        assert!(!a.in_use().0);
    }

    #[test]
    fn hold_lasts_hold_for() {
        let (a, c) = make();
        a.configure(5, 60);
        a.note_press("stick", "Stick");
        step(&c, 59.0);
        assert!(a.in_use().0);
        step(&c, 1.0);
        assert!(!a.in_use().0);
    }

    #[test]
    fn configure_clamps() {
        let (a, _c) = make();
        a.configure(0, 10);
        assert_eq!((a.movement_pct(), a.hold_s()), (1, 60));
        a.configure(99, 99_999);
        assert_eq!((a.movement_pct(), a.hold_s()), (50, 3600));
    }

    #[test]
    fn own_outputs_ignored_and_unknown_devices_skip() {
        let (a, _c) = make();
        a.on_event("vjoy", ControllerEvent::Button { pressed: true });
        a.on_event("nobody", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0);
    }

    #[test]
    fn devices_tab_ids_ignored_by_vendor_and_product() {
        let (a, _c) = make();
        a.set_ignored(&["HID\\VID_044F&PID_B10A&MI_00\\7&1".into()]);
        a.on_event("stick", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0);
        a.set_ignored(&[]);
        a.on_event("stick", ControllerEvent::Button { pressed: true });
        assert!(a.in_use().0);
    }

    /// Two sticks of one model (same vendor and product id): only the Devices-tab one is
    /// ignored (33h, CONTROLLER-HOLD-TWIN-IDS). Fails on the old code, which matched the
    /// pair only and so ignored the second stick too.
    #[test]
    fn a_twin_of_a_listed_stick_still_holds() {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let describe: Describe = Box::new(|id: &str| {
            let instance = match id {
                "listed" => "HID\\VID_044F&PID_B10A\\7&AAA&0&0000",
                "twin" => "HID\\VID_044F&PID_B10A\\7&BBB&0&0000",
                _ => return None,
            };
            Some(ControllerInfo {
                name: "Stick".into(),
                vendor_id: 0x044F,
                product_id: 0xB10A,
                instance_id: instance.into(),
                own: false,
            })
        });
        let a = ControllerActivity::new(Arc::new(clock), describe);
        a.set_ignored(&["hid\\vid_044f&pid_b10a\\7&aaa&0&0000".into()]);
        a.on_event("listed", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0, "the listed stick never holds");
        a.on_event("twin", ControllerEvent::Button { pressed: true });
        assert!(a.in_use().0, "its twin is not listed, so it holds");
    }

    /// After a plug or unplug the GUIDs swap between two same-model sticks: the right stick
    /// is matched again (12 S7b). Fails on the old code, which kept the first description.
    #[test]
    fn a_device_change_asks_the_instance_again() {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let swapped = Arc::new(Mutex::new(false));
        let flag = swapped.clone();
        let describe: Describe = Box::new(move |id: &str| {
            let first = id == "guid-1";
            let swapped = *flag.lock().unwrap();
            let instance = if first != swapped {
                "HID\\VID_044F&PID_B10A\\7&AAA&0&0000"
            } else {
                "HID\\VID_044F&PID_B10A\\7&BBB&0&0000"
            };
            Some(ControllerInfo {
                name: "Stick".into(),
                vendor_id: 0x044F,
                product_id: 0xB10A,
                instance_id: instance.into(),
                own: false,
            })
        });
        let a = ControllerActivity::new(Arc::new(clock), describe);
        a.set_ignored(&["HID\\VID_044F&PID_B10A\\7&AAA&0&0000".into()]);
        a.on_event("guid-1", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0, "guid-1 is the listed stick");
        *swapped.lock().unwrap() = true;
        a.forget_devices();
        a.on_event("guid-1", ControllerEvent::Button { pressed: true });
        assert!(a.in_use().0, "guid-1 is now the twin, so it holds");
        a.clear();
        a.on_event("guid-2", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0, "guid-2 is now the listed stick");
    }

    #[test]
    fn button_release_and_centred_hat_never_count() {
        let (a, _c) = make();
        a.on_event("stick", ControllerEvent::Button { pressed: false });
        a.on_event("stick", ControllerEvent::Hat { centred: true });
        assert!(!a.in_use().0);
        a.on_event("stick", ControllerEvent::Hat { centred: false });
        assert!(a.in_use().0);
    }

    #[test]
    fn test_clear() {
        let (a, _c) = make();
        a.note_press("stick", "Stick");
        a.clear();
        assert!(!a.in_use().0);
    }

    #[test]
    fn vid_pid_parses_any_case() {
        assert_eq!(
            vid_pid("hid\\vid_28de&pid_1142&mi_02"),
            Some((0x28DE, 0x1142))
        );
        assert_eq!(vid_pid("ROOT\\HIDCLASS\\0000"), None);
    }

    // Ports of the remaining tests in `test/unit/test_controller_activity.py`, with the
    // Python test names. The fake driver's "pJoy Pro" (0x5678 / 0xFACE) is "phys".

    fn make_phys(
        calls: Option<Arc<Mutex<Vec<String>>>>,
    ) -> (Arc<ControllerActivity>, VirtualClock) {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let describe: Describe = Box::new(move |id: &str| {
            if let Some(calls) = &calls {
                calls.lock().unwrap().push(id.to_owned());
                return Some(ControllerInfo {
                    name: "Pad".into(),
                    vendor_id: 1,
                    product_id: 2,
                    instance_id: String::new(),
                    own: false,
                });
            }
            match id {
                "phys" => Some(ControllerInfo {
                    name: "pJoy Pro".into(),
                    vendor_id: 0x5678,
                    product_id: 0xFACE,
                    instance_id: String::new(),
                    own: false,
                }),
                "vjoy" => Some(ControllerInfo {
                    name: "vJoy Device".into(),
                    vendor_id: 0x1234,
                    product_id: 0xBEAD,
                    instance_id: String::new(),
                    own: true,
                }),
                _ => None,
            }
        });
        let activity = Arc::new(ControllerActivity::new(Arc::new(clock.clone()), describe));
        (activity, clock)
    }

    fn ms(clock: &VirtualClock, millis: u64) {
        clock.step(Duration::from_millis(millis));
    }

    #[test]
    fn test_resting_throttle_never_counts() {
        let (a, c) = make_phys(None);
        for _ in 0..100 {
            a.note_axis("d", 2, 0.73, "Throttle");
            ms(&c, 50);
        }
        assert!(!a.in_use().0);
    }

    #[test]
    fn test_slow_drift_never_counts() {
        // 2 % of the range per second: never 5 % within 1 s.
        let (a, c) = make_phys(None);
        let mut v = -1.0;
        for _ in 0..400 {
            a.note_axis("d", 0, v, "Stick");
            ms(&c, 100);
            v += 0.004;
        }
        assert!(!a.in_use().0);
    }

    #[test]
    fn test_five_percent_within_one_second_counts() {
        let (a, c) = make_phys(None);
        a.note_axis("d", 0, 0.0, "Stick");
        ms(&c, 500);
        a.note_axis("d", 0, 0.09, "Stick"); // 4.5 %
        assert!(!a.in_use().0);
        ms(&c, 400);
        a.note_axis("d", 0, 0.1, "Stick"); // 5 %
        assert_eq!(a.in_use(), (true, "Stick".into()));
    }

    #[test]
    fn test_move_after_old_anchor_reanchors() {
        let (a, c) = make_phys(None);
        a.note_axis("d", 0, 0.0, "Stick");
        ms(&c, 1500);
        a.note_axis("d", 0, 0.5, "Stick"); // anchor too old: re-anchors only
        assert!(!a.in_use().0);
        ms(&c, 200);
        a.note_axis("d", 0, 0.62, "Stick");
        assert!(a.in_use().0);
    }

    #[test]
    fn test_button_press_and_hold_expiry() {
        let (a, c) = make_phys(None);
        a.configure(5, 60);
        a.note_press("d", "Pad");
        assert_eq!(a.in_use(), (true, "Pad".into()));
        ms(&c, 59_900);
        assert!(a.in_use().0);
        ms(&c, 100);
        assert_eq!(a.in_use(), (false, String::new()));
    }

    #[test]
    fn test_configure_clamps() {
        let (a, _c) = make_phys(None);
        a.configure(0, 5);
        assert_eq!(
            (a.movement_pct(), a.hold_s()),
            (MOVEMENT_MIN_PCT, HOLD_MIN_S)
        );
        a.configure(99, 99_999);
        assert_eq!(
            (a.movement_pct(), a.hold_s()),
            (MOVEMENT_MAX_PCT, HOLD_MAX_S)
        );
        a.configure(12, 600);
        assert_eq!((a.movement_pct(), a.hold_s()), (12, 600));
    }

    #[test]
    fn test_movement_setting_used() {
        let (a, c) = make_phys(None);
        a.configure(20, 300);
        a.note_axis("d", 0, 0.0, "Stick");
        ms(&c, 100);
        a.note_axis("d", 0, 0.3, "Stick"); // 15 %
        assert!(!a.in_use().0);
        ms(&c, 100);
        a.note_axis("d", 0, 0.4, "Stick"); // 20 % from the anchor
        assert!(a.in_use().0);
    }

    #[test]
    fn test_slot_button_on_physical_device() {
        let (a, _c) = make_phys(None);
        a.on_event("phys", ControllerEvent::Button { pressed: false });
        assert!(!a.in_use().0);
        a.on_event("phys", ControllerEvent::Button { pressed: true });
        assert_eq!(a.in_use(), (true, "pJoy Pro".into()));
    }

    #[test]
    fn test_slot_hat_off_centre() {
        let (a, _c) = make_phys(None);
        a.on_event("phys", ControllerEvent::Hat { centred: true });
        assert!(!a.in_use().0);
        a.on_event("phys", ControllerEvent::Hat { centred: false });
        assert!(a.in_use().0);
    }

    #[test]
    fn test_slot_axis() {
        let (a, c) = make_phys(None);
        a.on_event(
            "phys",
            ControllerEvent::Axis {
                axis: 1,
                value: 0.0,
            },
        );
        ms(&c, 200);
        a.on_event(
            "phys",
            ControllerEvent::Axis {
                axis: 1,
                value: 0.2,
            },
        );
        assert_eq!(a.in_use(), (true, "pJoy Pro".into()));
    }

    #[test]
    fn test_slot_vjoy_never_counts() {
        let (a, c) = make_phys(None);
        a.on_event("vjoy", ControllerEvent::Button { pressed: true });
        a.on_event("vjoy", ControllerEvent::Hat { centred: false });
        a.on_event(
            "vjoy",
            ControllerEvent::Axis {
                axis: 1,
                value: -1.0,
            },
        );
        ms(&c, 100);
        a.on_event(
            "vjoy",
            ControllerEvent::Axis {
                axis: 1,
                value: 1.0,
            },
        );
        assert!(!a.in_use().0);
    }

    #[test]
    fn test_slot_ignored_vid_pid() {
        let (a, _c) = make_phys(None);
        a.set_ignored(&["HID\\VID_5678&PID_FACE&MI_02\\8&1a2b3c&0&0000".into()]);
        a.on_event("phys", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0);
        a.set_ignored(&["HID\\VID_28DE&PID_1142&MI_02\\x".into(), "not an id".into()]);
        a.on_event("phys", ControllerEvent::Button { pressed: true });
        assert!(a.in_use().0);
    }

    #[test]
    fn test_slot_vigem_own_pad_never_counts() {
        // Python patches `is_vigem_xbox_summary`; here the driver's own flag says so.
        let (a, _c) = make_phys(None);
        a.on_event("vjoy", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0);
    }

    #[test]
    fn test_slot_unknown_device_ignored() {
        let (a, _c) = make_phys(None);
        a.on_event("unknown", ControllerEvent::Button { pressed: true });
        assert!(!a.in_use().0);
    }

    #[test]
    fn test_device_looked_up_once() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (a, _c) = make_phys(Some(calls.clone()));
        for _ in 0..5 {
            a.on_event("phys", ControllerEvent::Button { pressed: true });
        }
        assert_eq!(*calls.lock().unwrap(), vec!["phys".to_owned()]);
    }

    #[test]
    fn test_attach_detach_idempotent() {
        // The flag half only; connecting to the event listener is the UI layer's.
        let (a, _c) = make_phys(None);
        assert!(!a.attached());
        a.attach();
        a.attach();
        assert!(a.attached());
        a.detach();
        a.detach();
        assert!(!a.attached());
        a.attach();
        assert!(a.attached());
    }
}
