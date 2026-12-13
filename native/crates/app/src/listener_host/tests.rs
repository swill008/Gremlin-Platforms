// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::event::{InputId, InputValue};

use super::*;

struct Words1;

impl Words for Words1 {
    fn input_label(&self, input_type: InputType, id: &IdKey) -> Option<String> {
        match (input_type, id) {
            (InputType::Keyboard, IdKey::Key(30, false)) => Some("A".to_owned()),
            (InputType::JoystickButton, IdKey::Num(n)) => Some(format!("Button {n}")),
            _ => None,
        }
    }

    fn device_label(&self, guid: &str) -> String {
        format!("label of {guid}")
    }
}

fn heard(event_type: &str, identifier: &[i64]) -> Heard {
    Heard {
        guid: "abc".to_owned(),
        event_type: event_type.to_owned(),
        identifier: identifier.to_vec(),
    }
}

#[test]
fn listen_words_name_the_first_input_only() {
    let words = Words1;
    let heard_button =
        ProgramListen::heard(&words, &[heard("button", &[3]), heard("button", &[4])]);
    assert_eq!(
        heard_button,
        vec![SearchHeard {
            is_key: false,
            label: "Button 3".to_owned(),
            device: "label of abc".to_owned(),
        }]
    );
    let key = ProgramListen::heard(&words, &[heard("key", &[30, 0])]);
    assert_eq!(
        key,
        vec![SearchHeard {
            is_key: true,
            label: "A".to_owned(),
            device: String::new(),
        }]
    );
    // A name the layout has none for falls back to the id's text (`except: str(ident)`).
    let odd = ProgramListen::heard(&words, &[heard("key", &[99, 1])]);
    assert_eq!(odd[0].label, "(99, True)");
    assert!(ProgramListen::heard(&words, &[]).is_empty());
}

struct Count(Mutex<Vec<String>>);

impl Hear for Count {
    fn joystick(&self, event: &Event) {
        lock(&self.0).push(format!("joystick {}", event.identifier));
    }
    fn keyboard(&self, event: &Event) {
        lock(&self.0).push(format!("keyboard {}", event.identifier));
    }
    fn mouse(&self, event: &Event) {
        lock(&self.0).push(format!("mouse {}", event.identifier));
    }
}

#[test]
fn the_bus_serves_only_the_streams_each_connection_wants() {
    let bus = Arc::new(ListenBus::default());
    let sink = Arc::new(Count(Mutex::default()));
    let event = Event::new(
        InputType::JoystickButton,
        InputId::Index(2),
        "abc",
        InputValue::Button(true),
    );
    let guard = bus.connect(
        Wants {
            joystick: false,
            mouse: false,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.joystick(&event);
    bus.mouse(&event);
    bus.keyboard(&event);
    assert_eq!(*lock(&sink.0), vec!["keyboard 2".to_owned()]);
    let both = bus.connect(
        Wants {
            joystick: true,
            mouse: true,
        },
        Arc::clone(&sink) as Arc<dyn Hear>,
    );
    bus.joystick(&event);
    bus.mouse(&event);
    assert_eq!(lock(&sink.0).len(), 3);
    drop(both);
    drop(guard);
    bus.keyboard(&event);
    assert_eq!(
        lock(&sink.0).len(),
        3,
        "disconnected: nothing more is heard"
    );
}

#[test]
fn highlighting_returns_after_the_delay_and_a_new_hold_cancels_it() {
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(10));
    let holds = HighlightHolds::new(Arc::new(clock.clone()));
    assert!(!holds.suspended());
    holds.hold("listen-1");
    assert!(holds.suspended());
    holds.release("listen-1", Duration::from_secs(2));
    clock.step(Duration::from_secs(1));
    assert!(holds.suspended(), "still held before the delay");
    clock.step(Duration::from_secs(2));
    assert!(!holds.suspended());
    // A hold in the delay cancels the release.
    holds.hold("listen-1");
    holds.release("listen-1", Duration::from_secs(2));
    holds.hold("listen-1");
    clock.step(Duration::from_secs(5));
    assert!(holds.suspended());
    // No delay, or no hold: let go at once.
    holds.release("listen-1", Duration::ZERO);
    assert!(!holds.suspended());
    holds.release("never-held", Duration::from_secs(2));
    assert!(!holds.suspended());
}

/// The real host and manager (as the program has them), with the port's state set by the test:
/// the manager's own port never opens in test mode.
struct HostOsc {
    host: Arc<crate::osc_host::AppOscHost>,
    listening: std::sync::atomic::AtomicBool,
}

impl OscSource for HostOsc {
    fn listening(&self) -> bool {
        self.listening.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn hook(&self, heard: HeardOsc) -> Box<dyn Send> {
        Box::new(
            self.host
                .subscribe_incoming(Arc::new(move |address, _, _| heard(address))),
        )
    }
}

fn osc_rig(
    listening: bool,
) -> (
    ProgramListen,
    gremlin_os_win::osc_manager::OscManager,
    Arc<HostOsc>,
    Arc<Mutex<Vec<String>>>,
) {
    use gremlin_core::input_thread::InputThread;
    let clock = VirtualClock::starting_now();
    let input: InputThread<Event> = InputThread::new(Arc::new(clock) as Arc<dyn Clock>);
    let host = crate::osc_host::AppOscHost::new(
        Arc::new(|| None),
        Arc::new(|| "Default".to_owned()),
        Arc::new(input),
        gremlin_core::trace::global().clone(),
    );
    let manager = gremlin_os_win::osc_manager::OscManager::new(
        host.clone(),
        gremlin_core::trace::global().clone(),
        true,
    );
    let osc = Arc::new(HostOsc {
        host,
        listening: std::sync::atomic::AtomicBool::new(listening),
    });
    let said: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&said);
    let listen = ProgramListen::new(
        Arc::new(Words1),
        Arc::new(|_| {}),
        Arc::clone(&osc) as Arc<dyn OscSource>,
        Arc::new(move |address| lock(&sink).push(address.to_owned())),
    );
    (listen, manager, osc, said)
}

fn packet(manager: &gremlin_os_win::osc_manager::OscManager, address: &str) {
    manager.dispatch(&gremlin_os_win::osc_net::Received {
        address: address.to_owned(),
        args: vec![],
        peer: "127.0.0.1:9000".parse().unwrap(),
        time: 0.0,
    });
}

#[test]
fn search_listen_hears_an_osc_message_while_the_port_listens() {
    let (listen, manager, _osc, said) = osc_rig(true);
    // Before Listen: not heard.
    packet(&manager, "/before");
    assert!(ListenPort::start(&listen), "OSC is listening: hooked");
    packet(&manager, "/fire");
    packet(&manager, "");
    assert_eq!(*lock(&said), vec!["/fire".to_owned()]);
    // Stopped but not unhooked (the window unhooks by `unhook_osc`): still hooked.
    ListenPort::stop(&listen, false);
    packet(&manager, "/still");
    assert_eq!(lock(&said).len(), 2);
    ListenPort::stop(&listen, true);
    packet(&manager, "/after");
    assert_eq!(lock(&said).len(), 2, "unhooked: nothing more is heard");
}

#[test]
fn search_listen_does_not_hook_osc_while_the_port_is_off() {
    let (listen, manager, _osc, said) = osc_rig(false);
    assert!(!ListenPort::start(&listen));
    packet(&manager, "/fire");
    assert!(lock(&said).is_empty());
}
