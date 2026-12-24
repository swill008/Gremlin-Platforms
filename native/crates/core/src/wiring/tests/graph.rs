// SPDX-License-Identifier: GPL-3.0-only

//! One box, one memory (16 S10, S11, S12; 06 S198) and each wiring's own observers (06 S201).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::{action, button, echo, factory, profile, recorder, root, seen, wiring, MODES};
use crate::profile_xml::read;
use crate::sync::lock;
use crate::wiring::{
    observers, BindingId, EventSeen, LogicalDevice, ObserverSet, Observers, RunObserver, Wiring,
};

/// 16 S12: a press that reaches one box by two connections (a fork that joins again) runs it
/// twice, in the order of 16 S19. Fails on the old code: each place had its own copy, and no
/// box passed anything on.
#[test]
fn a_box_reached_by_two_connections_runs_twice_in_connection_order() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["x", "y"]),
            echo("x", "x", &["j"]),
            echo("y", "y", &["j"]),
            recorder("j", "j", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(
        seen(),
        ["x true", "j true Native", "y true", "j true Native"]
    );
}

/// 16 S10, S11, 06 S198: two controls feeding one box share its one memory. Fails on the old
/// code: a run object for every place the box was used.
#[test]
fn two_controls_feeding_one_box_share_its_memory() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["c"]),
            root("r2", &["c"]),
            action("c", "counter", &[]),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    w.process_event(button(1, true));
    assert_eq!(seen(), ["count 1", "count 2", "count 3"]);
}

/// Counts what it hears of the device `device`.
struct Heard {
    device: String,
    events: AtomicUsize,
    ran: Mutex<Vec<BindingId>>,
}

impl RunObserver for Heard {
    fn event(&self, seen: &EventSeen) {
        if seen.device == self.device {
            self.events.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn binding_ran(&self, binding: &BindingId) {
        if binding.device == self.device {
            lock(&self.ran).push(binding.clone());
        }
    }
}

/// 06 S201: a wiring built with its own observers reports to them and never to the Run's
/// registry. Fails on the old code: one program-wide registry.
#[test]
fn a_wiring_with_its_own_observers_reports_nothing_to_the_runs() {
    const OWN: &str = "22222222-2222-4222-8222-222222222222";
    let p = read(&format!(
        "<profile version=\"17\"><inputs><input><device-id>{OWN}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s\"><behavior>button</behavior><connect id=\"c\" to=\"a\"/></binding>\
         </input></inputs><library>{}</library><modes><mode>Default</mode></modes></profile>",
        recorder("a", "own", "both")
    ))
    .unwrap();
    let heard = |device: &str| {
        Arc::new(Heard {
            device: device.to_owned(),
            events: AtomicUsize::new(0),
            ran: Mutex::default(),
        })
    };
    let run = heard(OWN);
    let run_id = observers().add(Arc::clone(&run) as Arc<dyn RunObserver>);
    let own = Arc::new(Observers::new());
    let mine = heard(OWN);
    own.add(Arc::clone(&mine) as Arc<dyn RunObserver>);
    let mut w = Wiring::build_with_observers(
        &p,
        &factory(),
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(&own)),
    )
    .unwrap();
    w.start("Default");
    let mut press = button(1, true);
    press.device_guid = OWN.to_owned();
    w.process_event(press);
    w.stop();
    observers().remove(run_id);
    assert_eq!(seen(), ["own true Native"]);
    assert_eq!(mine.events.load(Ordering::Relaxed), 1);
    assert_eq!(lock(&mine.ran).len(), 1);
    assert!(std::ptr::eq(w.observers(), &*own));
    assert_eq!(run.events.load(Ordering::Relaxed), 0);
    assert!(lock(&run.ran).is_empty());
}
