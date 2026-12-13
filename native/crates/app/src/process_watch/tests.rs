// SPDX-License-Identifier: GPL-3.0-only

#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{Notice, Origin};

use super::*;

struct Fake(AtomicU32);

impl ForegroundSource for Fake {
    fn foreground_pid(&self) -> u32 {
        self.0.load(Ordering::SeqCst)
    }
    fn image_path(&self, pid: u32) -> String {
        format!("C:/games/game{pid}.exe")
    }
}

/// Runs posted jobs at once, on the posting thread.
struct Inline;

impl MainThread for Inline {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

fn until(mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    done()
}

fn set_auto(config: &Config, on: bool) {
    config
        .set(
            "profile",
            "automation",
            "enable-auto-loading",
            Value::Bool(on),
        )
        .unwrap();
}

#[test]
fn follows_the_auto_load_option_and_delivers_each_change_once() {
    let dir = std::env::temp_dir().join(format!("gremlin-process-watch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(gremlin_core::clock::VirtualClock::starting_now()),
    ));
    gremlin_core::settings_registry::register_with(&config, "data", "profiles").unwrap();
    set_auto(&config, false);
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::new(Inline)));
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let deliver: Deliver = {
        let seen = Arc::clone(&seen);
        Arc::new(move |path| seen.lock().unwrap().push(path))
    };
    let fake = Arc::new(Fake(AtomicU32::new(1)));
    let wired = wire(&config, &hub, Arc::new(Inline), fake.clone(), deliver);
    // Off: nothing is watched.
    assert!(!wired.monitor.running());
    // On (ConfigChanged): the program in front is announced once.
    set_auto(&config, true);
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert!(wired.monitor.running());
    assert!(until(|| seen.lock().unwrap().len() == 1));
    assert_eq!(seen.lock().unwrap()[0], "C:/games/game1.exe");
    // Off again: the watcher ends.
    set_auto(&config, false);
    hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    assert!(!wired.monitor.running());
    wired.stop();
}
