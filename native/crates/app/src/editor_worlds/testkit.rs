// SPDX-License-Identifier: GPL-3.0-only

//! The worlds' tests over the test-mode runtime (fake vJoy and joystick drivers, no window, no
//! keyboard, no hook, no network): the program's owners built as `program_owners::build`
//! builds them, the behaviour suite's vJoy 1 output module, and fakes for the Qt objects.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::burst::{Job, Turns};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, Notice, NoticeHub};
use gremlin_core::profile_model::ProfileModel;
use gremlin_os_win::osc_discovery::HostInfo;
use gremlin_ui::profile_qml::ProfilePort;

use super::objects::FakeObjects;
use crate::program_owners::{build, OscProfile, OwnerInputs, ProgramOwners};
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, Runtime, TestInputs};
use crate::test_mode::Engine;

pub(crate) const MODULE: &str =
    include_str!("../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json");
pub(crate) const DEVICE: &str =
    include_str!("../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json");

pub(crate) const STICK_MODULE: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/module.json"
);
pub(crate) const STICK_DEVICE: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/device.json"
);

/// No application: the burst notice goes out at once.
struct NoApp;

impl Turns for NoApp {
    fn has_app(&self) -> bool {
        false
    }
    fn is_main(&self) -> bool {
        true
    }
    fn next_turn(&self, job: Job) {
        job();
    }
    fn to_main(&self, job: Job) {
        job();
    }
}

struct NoActions;

impl OscProfile for NoActions {
    fn has_osc_actions(&self, _: gremlin_core::event::InputType, _: i64) -> bool {
        false
    }
}

struct FakeHost;

impl HostInfo for FakeHost {
    fn pc_name(&self) -> String {
        "test pc".to_owned()
    }
    fn local_ipv4_addresses(&self) -> Vec<String> {
        vec!["10.1.2.3".to_owned()]
    }
}

/// The open profile as the editors' models read it, and the notices they send.
pub(crate) struct FakePort {
    pub(crate) model: Mutex<ProfileModel>,
    pub(crate) sent: Mutex<Vec<Notice>>,
}

impl FakePort {
    pub(crate) fn new() -> Arc<Self> {
        crate::test_registry::ensure_registry();
        let mut model = ProfileModel::new();
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        Arc::new(Self {
            model: Mutex::new(model),
            sent: Mutex::new(Vec::new()),
        })
    }
}

impl ProfilePort for FakePort {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        f(&mut self.model.lock().unwrap());
        true
    }
    fn send(&self, notice: Notice) {
        self.sent.lock().unwrap().push(notice);
    }
    fn editing_locked(&self) -> bool {
        false
    }
    fn options_macro_delay(&self) -> f64 {
        0.05
    }
    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)> {
        Vec::new()
    }
    fn rename_running_mode(&self, _: &str, _: &str) {}
    fn drop_running_mode(&self, _: &str) {}
    fn follow_editor(&self, _: &str, _: &str) {}
}

/// The test-mode program: runtime, owners, config, hub and fake Qt objects.
pub(crate) struct Kit {
    pub(crate) dir: PathBuf,
    pub(crate) runtime: Runtime,
    pub(crate) owners: ProgramOwners,
    pub(crate) config: Arc<Config>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) objects: Arc<FakeObjects>,
    pub(crate) clock: Arc<dyn Clock>,
}

impl Kit {
    pub(crate) fn engine(&self) -> &Arc<Engine> {
        self.runtime.engine().unwrap()
    }

    pub(crate) fn finish(self) {
        self.owners.close();
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A user folder of this call's own. Tests run in parallel in one process, and a helper called
/// by two tests passes the same tag: a folder named by tag and process alone was shared, so one
/// test's start or `finish` rewrote or removed the other's module files while its engine ran
/// (TEST-RULES then failed it at shutdown with MODULES-DAMAGED or MODULES-NO-ID).
pub(crate) fn kit_dir(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-actworlds-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// `before` runs on the user folder before the runtime is built (module files to read).
pub(crate) fn kit(tag: &str, before: impl FnOnce(&std::path::Path)) -> Kit {
    let dir = kit_dir(tag);
    let folder = dir.join("modules").join("vJoy 1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("module.json"), MODULE).unwrap();
    std::fs::write(folder.join("device.json"), DEVICE).unwrap();
    let stick = dir.join("modules").join("Test Stick");
    std::fs::create_dir_all(&stick).unwrap();
    std::fs::write(stick.join("module.json"), STICK_MODULE).unwrap();
    std::fs::write(stick.join("device.json"), STICK_DEVICE).unwrap();
    before(&dir);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    // Every setting registered, as the program's start does.
    let here = dir.display().to_string();
    gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = Runtime::build_test_mode(
        TestInputs {
            clock: Arc::clone(&clock),
            config: Arc::clone(&config),
            notices: Arc::clone(&notices),
            main,
        },
        &Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    let owners = build(
        &runtime,
        OwnerInputs {
            notices: Arc::clone(&notices),
            turns: Arc::new(NoApp),
            profile: Arc::new(NoActions),
            host: Arc::new(FakeHost),
        },
    )
    .expect("the runtime has an engine, a store and OSC's file");
    Kit {
        dir,
        runtime,
        owners,
        config,
        notices,
        objects: Arc::new(FakeObjects::default()),
        clock,
    }
}
