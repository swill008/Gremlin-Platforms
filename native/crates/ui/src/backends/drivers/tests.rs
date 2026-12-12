// SPDX-License-Identifier: GPL-3.0-only

//! Tests of [`RustDriversBackend`]: the vJoyConfig reads against
//! `test/golden_files/drivers_backend.json` (made by today's Python,
//! `make_drivers_backend.py`, from `rust_install._DriversBackend`) over a scripted command
//! runner; the installed versions over a fake registry; the guards. Nothing here runs
//! vJoyConfig, starts the helper or restarts Windows.

use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::sync::lock;
use gremlin_helper::runner::{CommandError, CommandResult};
use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/drivers_backend.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

/// Answers each vJoyConfig call from a script keyed by its arguments, and notes
/// `[program, arguments, timeout seconds]`.
struct Scripted {
    script: Value,
    seen: Mutex<Vec<(String, String, f64)>>,
}

impl CommandRunner for Scripted {
    fn run(&self, command: &[String], timeout: Duration) -> CommandResult {
        let key = command[1..].join(" ");
        lock(&self.seen).push((command[0].clone(), key.clone(), timeout.as_secs_f64()));
        match self.script.get(&key) {
            Some(answer) => Ok((
                answer[0].as_i64().expect("code"),
                answer[1].as_str().expect("text").to_owned(),
            )),
            None => Ok((-1, format!("unexpected {key}"))),
        }
    }
}

struct NoRegistry;

impl Registry for NoRegistry {
    fn value(&self, _path: &str, _name: &str) -> Option<String> {
        None
    }
    fn subkeys(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }
    fn file_version(&self, _path: &str) -> String {
        String::new()
    }
}

struct NeverLaunch;

impl Launch for NeverLaunch {
    fn launch(&self, _file: &str, _params: &str) -> Result<Box<dyn Process>, LaunchError> {
        Err(LaunchError::Failed("none".to_owned()))
    }
}

struct NeverRestart;

impl Restart for NeverRestart {
    fn restart(&self) -> Result<(), BackendError> {
        Ok(())
    }
}

fn folders() -> Folders {
    Folders {
        app: Some(PathBuf::from(r"C:\Gremlin")),
        temp: PathBuf::from(r"C:\Temp"),
        data: PathBuf::from(r"C:\Users\x\Gremlin Platforms"),
        program_files: r"C:\Program Files".to_owned(),
        system_root: r"C:\Windows".to_owned(),
    }
}

fn backend(
    registry: Arc<dyn Registry + Send + Sync>,
    commands: Arc<dyn CommandRunner + Send + Sync>,
) -> RustDriversBackend {
    RustDriversBackend::new(
        folders(),
        registry,
        commands,
        Arc::new(NeverLaunch),
        Arc::new(NeverRestart),
    )
}

fn shared(script: &Value) -> Arc<Scripted> {
    Arc::new(Scripted {
        script: script.clone(),
        seen: Mutex::default(),
    })
}

struct Share(Arc<Scripted>);

impl CommandRunner for Share {
    fn run(&self, command: &[String], timeout: Duration) -> CommandResult {
        self.0.run(command, timeout)
    }
}

fn commands_of(seen: &Scripted) -> Vec<Value> {
    lock(&seen.seen)
        .iter()
        .map(|(exe, key, t)| serde_json::json!([exe, key, t]))
        .collect()
}

#[test]
fn the_vjoy_reads_match_python() {
    let g = golden();
    let exe = g["exe"].as_str().expect("exe");
    let scenarios = g["scenarios"].as_array().expect("scenarios");
    assert_eq!(scenarios.len(), 7);
    for sc in scenarios {
        let name = sc["name"].as_str().expect("name");
        for method in ["vjoy_devices", "busy_ids"] {
            let seen = shared(&sc["script"]);
            let be = backend(Arc::new(NoRegistry), Arc::new(Share(seen.clone())));
            let want = &sc[method];
            assert!(want["error"].is_null(), "{name}");
            let got: Value = if method == "vjoy_devices" {
                be.vjoy_devices()
                    .expect("read")
                    .iter()
                    .map(|d| serde_json::json!([d.id, d.axes, d.buttons, d.hats]))
                    .collect::<Vec<_>>()
                    .into()
            } else {
                be.busy_ids().expect("read").into()
            };
            assert_eq!(got, want["result"], "{name}: {method}");
            let mut want_commands: Vec<Value> = want["commands"].as_array().unwrap().clone();
            for c in &mut want_commands {
                assert_eq!(c[0], exe, "{name}");
            }
            assert_eq!(
                commands_of(&seen),
                want_commands,
                "{name}: {method} commands"
            );
        }
    }
}

/// A registry with the three drivers' entries (the paths are the helper's own facts).
struct Installed;

impl Registry for Installed {
    fn value(&self, path: &str, name: &str) -> Option<String> {
        match (path.contains("8E31F76F"), path.contains("HidHide"), name) {
            (true, _, "DisplayVersion") => Some("2.2.2.0".to_owned()),
            (_, true, "Version") => Some("1.5.230".to_owned()),
            _ => None,
        }
    }
    fn subkeys(&self, _path: &str) -> Vec<String> {
        Vec::new()
    }
    fn file_version(&self, path: &str) -> String {
        if path.ends_with("ViGEmBus.sys") {
            assert_eq!(path, r"C:\Windows\System32\drivers\ViGEmBus.sys");
            "1.22.0".to_owned()
        } else {
            String::new()
        }
    }
}

#[test]
fn installed_versions_come_from_the_registry_rules_in_the_driver_order() {
    let be = backend(Arc::new(Installed), Arc::new(Share(shared(&Value::Null))));
    let got = be.installed_versions().expect("versions");
    let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["vjoy", "vigembus", "hidhide"]);
    let versions: Vec<&str> = got.iter().map(|(_, v)| v.as_str()).collect();
    assert_eq!(versions, ["2.2.2.0", "1.22.0", "1.5.230"]);
    let none = backend(Arc::new(NoRegistry), Arc::new(Share(shared(&Value::Null))));
    assert!(none
        .installed_versions()
        .expect("versions")
        .iter()
        .all(|(_, v)| v.is_empty()));
}

#[test]
fn the_folders_are_the_ones_given() {
    let be = backend(Arc::new(NoRegistry), Arc::new(Share(shared(&Value::Null))));
    assert_eq!(be.app_dir(), Some(PathBuf::from(r"C:\Gremlin")));
    assert_eq!(be.temp_dir(), PathBuf::from(r"C:\Temp"));
    assert_eq!(
        be.lost_path(),
        PathBuf::from(r"C:\Users\x\Gremlin Platforms").join("vjoy_lost.json")
    );
}

#[test]
fn the_real_ports_refuse_under_test() {
    let start: StartFn = Arc::new(|_, _| panic!("the elevated start was called from a test"));
    let launch = ElevatedLaunch::new(start);
    assert!(matches!(
        launch.launch("C:\\Gremlin\\helper.exe", "--x"),
        Err(LaunchError::Guard(_))
    ));
    let err = ShutdownRestart.restart().expect_err("refused");
    assert!(err.guard, "{err:?}");
    assert_eq!(err.text, "Windows restart called from a test");
}

struct Alive(Mutex<bool>);

impl HelperProcess for Alive {
    fn pid(&self) -> Option<u32> {
        None
    }
    fn running(&self) -> bool {
        *lock(&self.0)
    }
    fn close(&self) {
        *lock(&self.0) = false;
    }
}

#[test]
fn a_started_helper_is_a_process_and_a_decline_is_refused() {
    let process = Arc::new(Alive(Mutex::new(true)));
    let handed = process.clone();
    let ok: StartFn = Arc::new(move |_, _| Ok(handed.clone()));
    let mut started = started(&ok, "h.exe", "--x").expect("started");
    assert!(started.running());
    started.close();
    assert!(!process.running());
    let refused: StartFn = Arc::new(|_, _| Err(OwnerLaunchError::Refused));
    assert!(matches!(started_err(&refused), LaunchError::Refused));
    let failed: StartFn = Arc::new(|_, _| Err(OwnerLaunchError::Failed("no".into())));
    assert_eq!(started_err(&failed), LaunchError::Failed("no".to_owned()));
}

fn started_err(start: &StartFn) -> LaunchError {
    match super::started(start, "h.exe", "") {
        Err(e) => e,
        Ok(_) => panic!("expected an error"),
    }
}

/// The window reads the layout on its worker and the busy ids on another when Run stops:
/// every thread gets the same answer from one backend.
#[test]
fn threads_reading_together_get_the_same_answers() {
    let g = golden();
    let sc = &g["scenarios"][1];
    let be = Arc::new(backend(
        Arc::new(NoRegistry),
        Arc::new(Share(shared(&sc["script"]))),
    ));
    type Answer = (Vec<VJoyDevice>, Vec<i64>);
    let answers: Arc<Mutex<Vec<Answer>>> = Arc::default();
    let workers: Vec<_> = (0..8)
        .map(|n| {
            let (be, answers) = (Arc::clone(&be), Arc::clone(&answers));
            gremlin_core::threads::start(
                &format!("drivers-race-{n}"),
                move || {
                    for _ in 0..25 {
                        let got = (be.vjoy_devices().unwrap(), be.busy_ids().unwrap());
                        lock(&answers).push(got);
                    }
                },
                None,
            )
            .expect("start")
        })
        .collect();
    for worker in &workers {
        assert!(worker.wait(Duration::from_secs(30)), "a worker did not end");
    }
    let answers = lock(&answers);
    assert_eq!(answers.len(), 200);
    assert!(answers.iter().all(|a| *a == answers[0]));
    assert_eq!(answers[0].1, vec![2, 5, 6]);
}

#[test]
fn a_command_that_could_not_run_reads_as_nothing() {
    struct Dead;
    impl CommandRunner for Dead {
        fn run(&self, _command: &[String], _timeout: Duration) -> CommandResult {
            Err(CommandError::Spawn("not found".to_owned()))
        }
    }
    let be = backend(Arc::new(NoRegistry), Arc::new(Dead));
    assert_eq!(be.vjoy_devices().unwrap(), Vec::new());
    assert_eq!(be.busy_ids().unwrap(), Vec::<i64>::new());
}
