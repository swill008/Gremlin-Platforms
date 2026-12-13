// SPDX-License-Identifier: GPL-3.0-only

//! The input feed over a fake sink and over the test-mode engine's input path (the fake
//! Test Stick; no hook, no real device).

use std::sync::Mutex;

use gremlin_core::event::{InputId, InputType, InputValue};
use gremlin_drivers::events::INPUT_BUTTON;

use super::*;
use crate::editor_worlds::testkit::kit;

fn button(guid: &str) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        guid,
        InputValue::Button(true),
    )
}

#[test]
fn every_listener_hears_an_event_until_it_is_taken_out() {
    let feed = EventFeed::new();
    let heard: Arc<Mutex<Vec<(u64, u32)>>> = Arc::default();
    let sink = |tag: u64| -> EventSink {
        let heard = Arc::clone(&heard);
        Arc::new(move |event: &Event| {
            if let InputId::Index(n) = event.identifier {
                heard.lock().unwrap().push((tag, n));
            }
        })
    };
    let first = feed.subscribe(sink(1));
    let second = feed.subscribe(sink(2));
    feed.publish(&button("11111111-1111-4111-8111-111111111111"));
    feed.unsubscribe(first);
    feed.publish(&button("11111111-1111-4111-8111-111111111111"));
    // An unknown id is ignored (Python ignores a disconnect that finds nothing).
    feed.unsubscribe(999);
    feed.unsubscribe(second);
    feed.publish(&button("11111111-1111-4111-8111-111111111111"));
    assert_eq!(*heard.lock().unwrap(), [(1, 1), (2, 1), (2, 1)]);
}

#[test]
fn a_listener_may_take_itself_out_while_it_is_called() {
    let feed = EventFeed::new();
    let id = Arc::new(Mutex::new(0));
    let calls = Arc::new(Mutex::new(0));
    let (own, count, fed) = (Arc::clone(&id), Arc::clone(&calls), Arc::clone(&feed));
    *id.lock().unwrap() = feed.subscribe(Arc::new(move |_| {
        *count.lock().unwrap() += 1;
        fed.unsubscribe(*own.lock().unwrap());
    }));
    feed.publish(&button("11111111-1111-4111-8111-111111111111"));
    feed.publish(&button("11111111-1111-4111-8111-111111111111"));
    assert_eq!(
        *calls.lock().unwrap(),
        1,
        "no lock is held while a sink runs"
    );
}

// `InputModuleRuntime().event`: what the engine's input path lets through reaches the feed.
#[test]
fn the_engines_input_path_feeds_the_listeners() {
    let kit = kit("feed", |_| {});
    let feed = EventFeed::new();
    feed.follow(kit.engine());
    let heard: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let id = feed.subscribe(Arc::new(move |e: &Event| {
        sink.lock().unwrap().push(e.clone())
    }));
    let stick = gremlin_drivers::fakes::stick_guid();
    assert!(kit.engine().deliver(stick, INPUT_BUTTON, 1, 1));
    {
        let heard = heard.lock().unwrap();
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0].event_type, InputType::JoystickButton);
        assert_eq!(heard[0].identifier, InputId::Index(1));
        assert!(!heard[0].synthetic);
    }
    feed.unsubscribe(id);
    assert!(kit.engine().deliver(stick, INPUT_BUTTON, 1, 0));
    assert_eq!(heard.lock().unwrap().len(), 1, "taken out: nothing more");
    kit.finish();
}
