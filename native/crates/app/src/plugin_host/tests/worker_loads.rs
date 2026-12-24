// SPDX-License-Identifier: GPL-3.0-only

//! The worker's load: a late load, the time limit's timer, merged device events, the shown mode.

use super::*;

/// A plugin library that counts its drops (an unload).
struct Counted {
    drops: Arc<AtomicUsize>,
}

impl PluginLibrary for Counted {
    fn interface_version(&self) -> u32 {
        1
    }
    fn call(&self, request_json: &str) -> Result<String, String> {
        let request: Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        Ok(json!({"id": request["id"], "ok": true, "result": {}}).to_string())
    }
    fn shutdown(&self) {}
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}

/// Loads only once released (a slow DLL start-up).
struct SlowLoader {
    release: Arc<Event>,
    drops: Arc<AtomicUsize>,
}

impl Loader for SlowLoader {
    fn load(&self, _dll: &Path) -> Result<Box<dyn PluginLibrary>, String> {
        let _ = self.release.wait_timeout(WAIT);
        Ok(Box::new(Counted {
            drops: Arc::clone(&self.drops),
        }))
    }
}

/// A worker's setup over `loader` and `clock`, its events into `events`.
fn setup_with(
    dir: &TempDir,
    timeout_ms: u64,
    loader: Arc<dyn Loader>,
    clock: Arc<dyn Clock>,
    events: &Arc<Mutex<Vec<WorkerEvent>>>,
) -> WorkerSetup {
    let told = Arc::clone(events);
    WorkerSetup {
        id: "lone".to_owned(),
        name: "Lone Plugin".to_owned(),
        dll: dir.0.join("lone.dll"),
        timeout: Duration::from_millis(timeout_ms),
        markers: dir.0.clone(),
        data_folder: dir.0.join("data"),
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader,
        clock,
        events: Arc::new(move |_id: &str, event: WorkerEvent| lock(&told).push(event)),
        tick: None,
        notices: Arc::new(|_: &str, _: &str, _: &str| {}),
    }
}

/// A load that comes back after its time limit stays loaded (never unloaded while its own
/// start-up work may run). Fails on the old code: the late library was dropped (unloaded).
#[test]
fn a_late_load_stays_loaded() {
    let dir = TempDir::new("late-load");
    let release = Arc::new(Event::new());
    let drops = Arc::new(AtomicUsize::new(0));
    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::default();
    let loader = Arc::new(SlowLoader {
        release: Arc::clone(&release),
        drops: Arc::clone(&drops),
    });
    let worker = Worker::start(setup_with(
        &dir,
        100,
        loader as Arc<dyn Loader>,
        Arc::new(SystemClock),
        &events,
    ))
    .unwrap();
    wait_until("not answering", || {
        lock(&events)
            .iter()
            .any(|e| matches!(e, WorkerEvent::NotAnswering { step } if step == "load"))
    });
    release.set();
    wait_until("the thread ended", || worker.ended());
    assert_eq!(drops.load(Ordering::SeqCst), 0);
}

/// The real clock, counting the timers made on it.
#[derive(Default)]
struct CountingClock {
    after: AtomicUsize,
    every: AtomicUsize,
}

impl Clock for CountingClock {
    fn now(&self) -> SystemTime {
        SystemClock.now()
    }
    fn monotonic(&self) -> Duration {
        SystemClock.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        SystemClock.sleep(duration);
    }
    fn wait_timeout(&self, event: &Event, duration: Duration) -> bool {
        SystemClock.wait_timeout(event, duration)
    }
    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        self.after.fetch_add(1, Ordering::SeqCst);
        SystemClock.call_after(name, delay, f)
    }
    fn call_every(&self, name: &str, period: Duration, f: RepeatFn) -> TimerHandle {
        self.every.fetch_add(1, Ordering::SeqCst);
        SystemClock.call_every(name, period, f)
    }
}

/// The time limit is kept by one repeating timer per worker, never a timer (a thread on the
/// real clock) per call. Fails on the old code: every step made its own `call_after` timer.
#[test]
fn the_time_limit_uses_no_timer_per_call() {
    let dir = TempDir::new("limit-timer");
    let clock = Arc::new(CountingClock::default());
    let loader = Arc::new(FakeLoader::default());
    let events: Arc<Mutex<Vec<WorkerEvent>>> = Arc::default();
    let worker = Worker::start(setup_with(
        &dir,
        2000,
        Arc::clone(&loader) as Arc<dyn Loader>,
        Arc::clone(&clock) as Arc<dyn Clock>,
        &events,
    ))
    .unwrap();
    for n in 0..20 {
        assert!(worker.push(&format!("step_{n}"), json!({})));
    }
    wait_calls(&loader.calls, "the last step", |c| {
        c.iter().any(|(m, _)| m == "step_19")
    });
    assert_eq!(clock.after.load(Ordering::SeqCst), 0);
    assert_eq!(clock.every.load(Ordering::SeqCst), 1);
    worker.stop();
    wait_until("the thread ended", || worker.ended());
}

/// Gripe list 2 item 16: two waiting `devices` events merge (what came and went in both), and
/// a device that came and went again is in neither; nothing left, no event. Fails on the old
/// code: the newer event replaced the waiting one, so the first plug-in was lost.
#[test]
fn waiting_device_events_merge() {
    let mut q: VecDeque<Request> = VecDeque::new();
    let dev = |g: &str| json!({"guid": g, "name": g});
    let devices = |plugged: Vec<Value>, unplugged: Vec<Value>| {
        Request::new(
            0,
            "event",
            json!({"kind": "devices", "plugged": plugged, "unplugged": unplugged}),
        )
    };
    coalesce(&mut q, devices(vec![dev("A")], vec![]));
    coalesce(&mut q, devices(vec![dev("B")], vec![dev("C")]));
    assert_eq!(q.len(), 1);
    assert_eq!(
        q[0].args,
        json!({"kind": "devices", "plugged": [dev("A"), dev("B")], "unplugged": [dev("C")]})
    );
    coalesce(&mut q, devices(vec![dev("C")], vec![dev("A")]));
    assert_eq!(
        q[0].args,
        json!({"kind": "devices", "plugged": [dev("B")], "unplugged": []})
    );
    coalesce(&mut q, devices(vec![], vec![dev("B")]));
    assert!(q.is_empty(), "{q:?}");
}

/// 15 S16, PLG-MODE: with no mode in the request, the program's applier puts the binding in
/// the mode the main window shows, not the profile's first mode. Fails on the old code: the
/// program built its applier with `current_mode: || None` (there was no
/// `ApplyWorld::program` taking the shown mode), so the binding landed in "Default".
#[test]
fn the_programs_applier_adds_into_the_mode_the_window_shows() {
    crate::test_registry::ensure_registry();
    let mut model = ProfileModel::new();
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    model.add_mode("Landing").unwrap();
    let slot = Arc::new(OpenSlot::new(Some(model)));
    let applier = Applier::new(ApplyWorld::program(
        Arc::clone(&slot) as Arc<dyn OpenProfile>,
        Arc::new(FakeClaims::default()),
        Arc::new(|| Some("Landing".to_owned())),
    ));
    let added = applier.add("elite-dangerous", &request(5, false, keyboard()));
    assert!(added.undo, "{}", added.preview.refused);
    let guard = lock(&slot.profile);
    let model = guard.as_ref().unwrap();
    let landing = InputKey::new(STICK, InputType::JoystickButton, 5, "Landing");
    assert_eq!(model.input(&landing).map(|i| i.bindings.len()), Some(1));
    assert!(model.input(&key(5)).is_none_or(|i| i.bindings.is_empty()));
}
