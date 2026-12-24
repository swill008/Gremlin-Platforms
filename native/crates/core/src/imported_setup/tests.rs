// SPDX-License-Identifier: GPL-3.0-only

//! The imported setup's question and what Apply and Not Now do (03 S153), over real folders,
//! settings and profile files. None of it existed before: on the old code a stick of the same
//! name and controls took the imported folder by itself.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::*;
use crate::clock::VirtualClock;
use crate::config::PropertyType;
use crate::event::InputType;
use crate::library::LibResult;
use crate::library_copy::CurrentPack;
use crate::library_profiles::{DiskFiles, OpenSlot, ProfileFiles, ProfileHistory};
use crate::module_folders::{device_dir, dir_id};
use crate::module_store::ModuleHistoryPort;
use crate::profile_model::{InputKey, LoadContext};
use crate::store_host::StoreEnv;
use crate::sync::lock;

const OLD: &str = "03357CA0-A6E3-11F1-8001-444553540000";
const OLD_KEY: &str = "03357CA0A6E311F18001444553540000";
const NEW: &str = "7E570006-0006-7E57-7E57-000000000006";
const SECOND: &str = "7E570007-0007-7E57-7E57-000000000007";
const OTHER: &str = "11111111-2222-3333-4444-555555555555";
const NAME: &str = "Pilot";

struct Files;

impl ModuleHistoryPort for Files {
    fn is_module_file(&self, path: &Path) -> bool {
        path.ends_with(MODULE_FILE)
    }
    fn text_before(&self, _path: &Path) -> Option<String> {
        None
    }
    fn before_change(&self, _path: &Path) {}
    fn note_write(&self, _path: &Path, _text: &str, _old: Option<&str>) {}
    fn deleting(
        &self,
        _path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> io::Result<()>,
    ) -> io::Result<()> {
        delete()
    }
}

struct Env(Arc<Mutex<DeviceContext>>);

impl StoreEnv for Env {
    fn notify_module_files(&self) {}
    fn devices(&self) -> DeviceContext {
        lock(&self.0).clone()
    }
}

/// The profile files; a path with "locked" in it can't be written.
struct Disk(DiskFiles);

impl ProfileFiles for Disk {
    fn profile_files(&self) -> io::Result<Vec<String>> {
        self.0.profile_files()
    }
    fn recent(&self) -> Vec<String> {
        Vec::new()
    }
    fn is_file(&self, path: &str) -> bool {
        self.0.is_file(path)
    }
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        if path.contains("locked") {
            return Err(io::Error::other("the file is open in another program"));
        }
        self.0.write(path, bytes)
    }
}

#[derive(Default)]
struct Saves(Mutex<Vec<String>>);

impl ProfileHistory for Saves {
    fn record_save(
        &self,
        path: &str,
        _before: Option<&str>,
        _text: &str,
        _by_api: &[crate::profile_model::InputKey],
    ) {
        lock(&self.0).push(profile_name(path));
    }
}

#[derive(Default)]
struct Library {
    kept: Mutex<Vec<(String, String, String, usize)>>,
    fails: AtomicBool,
}

impl BuildPort for Library {
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        _trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult {
        let ok = !self.fails.load(Ordering::SeqCst);
        lock(&self.kept).push((name.into(), guid.into(), reason.into(), profiles.len()));
        LibResult {
            ok,
            error: if ok { "" } else { "The disk is full." }.to_owned(),
            ..LibResult::default()
        }
    }
    fn current_pack(
        &self,
        _key: &str,
        _profile: Option<&ProfileModel>,
    ) -> Result<CurrentPack, String> {
        Err(String::new())
    }
    fn draft(
        &self,
        _name: &str,
        _guid: &str,
        _profile: Option<&str>,
        _title: &str,
        _description: &str,
    ) -> Result<crate::library::SetupDraft, String> {
        Err(String::new())
    }
    fn save_configuration(
        &self,
        _name: &str,
        _guid: &str,
        _profile: Option<&str>,
        _title: &str,
        _description: &str,
    ) -> LibResult {
        LibResult::default()
    }
    fn digests(
        &self,
        _name: &str,
        _guid: &str,
        _profile: Option<&ProfileModel>,
    ) -> (String, String) {
        Default::default()
    }
}

struct Rig {
    dir: PathBuf,
    ctx: Arc<Mutex<DeviceContext>>,
    store: StoreHost,
    open: Arc<OpenSlot>,
    saves: Arc<Saves>,
    profiles: Profiles,
    library: Library,
    config: Config,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A button bound to the sound: its binding start `start`, connected to the Play Sound box.
fn button(device: &str, number: u32, start: &str) -> String {
    let connection = format!("e{}", &start[1..]);
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{number}</input-id><binding id=\"{start}\"><behavior>button</behavior><connect id=\"{connection}\" to=\"{SOUND}\"/></binding></input>"
    )
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

const START: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const START_TWO: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
const SOUND: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

/// A profile with these inputs and the Play Sound box they reach, its sound kept in `device`'s
/// folder.
fn profile(inputs: &str, device: &str, file: &str) -> String {
    let sound = Kept {
        device: device.to_owned(),
        file: file.to_owned(),
    }
    .path()
    .replace('<', "&lt;")
    .replace('>', "&gt;");
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id=\"{SOUND}\" type=\"play-sound\">{}{}{}</action></library><modes><mode>Default</mode></modes><devices><device><device-id>{}</device-id><device-name>{NAME}</device-name></device></devices></profile>",
        prop("string", "action-label", "Play Sound"),
        prop("string", "filename", &sound),
        prop("int", "volume", "50"),
        device.to_lowercase()
    )
}

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-imported-setup-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("modules")).unwrap();
        fs::create_dir_all(dir.join("profiles")).unwrap();
        let ctx: Arc<Mutex<DeviceContext>> = Arc::default();
        let clock = Arc::new(VirtualClock::starting_now());
        let store = StoreHost::new(
            dir.join("modules"),
            Arc::new(Files),
            Arc::clone(&clock) as _,
            Arc::new(Env(Arc::clone(&ctx))),
        );
        let open = Arc::new(OpenSlot::default());
        let saves = Arc::new(Saves::default());
        let profiles = Profiles::new(
            Arc::new(Disk(DiskFiles {
                folder: dir.join("profiles"),
                recent: Vec::new(),
            })),
            Arc::clone(&open) as _,
            Arc::clone(&saves) as _,
        );
        let config = Config::open(dir.join("configuration.json"), clock);
        Rig {
            dir,
            ctx,
            store,
            open,
            saves,
            profiles,
            library: Library::default(),
            config,
        }
    }

    /// With the imported setup in `modules/Pilot`.
    fn imported() -> Rig {
        let rig = Rig::new();
        rig.folder(NAME, OLD_KEY, Some("Sam"));
        rig
    }

    fn modules(&self) -> PathBuf {
        self.dir.join("modules")
    }

    fn folder(&self, name: &str, id: &str, from: Option<&str>) {
        let dir = self.modules().join(name);
        fs::create_dir_all(&dir).unwrap();
        let mut device = json!({"format": 1, "id": id, "name": name,
            "controls": {"buttons": 4, "axes": 2, "hats": 0, "axisIds": [1, 2]}});
        if let Some(from) = from {
            let mark = Mark {
                from: from.to_owned(),
                file: "Pilot.gmap".to_owned(),
                at: "2026-12-18".to_owned(),
            };
            device[IMPORT_MARK] = mark.to_value();
        }
        fs::write(dir.join(ID_FILE), device.to_string()).unwrap();
        fs::write(
            dir.join(MODULE_FILE),
            json!({"kind": "control.hardware", "device": NAME, "boundGuidLocal": id}).to_string(),
        )
        .unwrap();
    }

    fn plug(&self, guid: &str, name: &str, counts: (usize, usize, usize)) {
        let mut ctx = lock(&self.ctx);
        ctx.sticks.push(ConnectedDevice {
            guid: guid.to_owned(),
            name: name.to_owned(),
        });
        ctx.counts.insert(crate::modules::guid_key(guid), counts);
    }

    fn now(&self) -> DeviceContext {
        lock(&self.ctx).clone()
    }

    fn waiting(&self) -> Option<Offer> {
        waiting(&self.modules(), &self.now())
    }

    fn device(&self, folder: &str) -> Map<String, Json> {
        read_json_quiet(&self.modules().join(folder).join(ID_FILE))
    }

    fn save(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.join("profiles").join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn apply(&self) -> Result<Applied, String> {
        let offer = self.waiting().expect("a setup waits");
        Adopter {
            store: &self.store,
            modules: &self.modules(),
            profiles: &self.profiles,
            build: &self.library,
            config: &self.config,
        }
        .apply(&offer)
    }

    fn put_setting(&self, section: &str, group: &str, name: &str, value: Json) {
        let kind = if value.is_object() {
            PropertyType::Dict
        } else {
            PropertyType::List
        };
        self.config
            .register(
                section,
                group,
                name,
                kind,
                Value::Json(value),
                "",
                Map::new(),
                false,
            )
            .unwrap();
    }

    fn setting(&self, section: &str, group: &str, name: &str) -> Json {
        match self.config.value(section, group, name).unwrap() {
            Value::Json(value) => value,
            other => panic!("{other:?}"),
        }
    }

    /// Every file under the modules and profiles folders.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    let data = fs::read(&path).unwrap();
                    out.insert(path, data);
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.modules(), &mut out);
        walk(&self.dir.join("profiles"), &mut out);
        out
    }
}

/// The question's words, with and without Made by.
#[test]
fn the_question_names_who_made_the_file_and_the_file() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    let mut offer = rig.waiting().unwrap();
    assert_eq!(
        offer.question(),
        "You have an imported setup from Sam for this device, Pilot. Would you like to apply it?"
    );
    assert_eq!(offer.file_line(), "Pilot.gmap, imported 18 December 2026");
    offer.mark.from.clear();
    assert_eq!(
        offer.question(),
        "You have an imported setup for this device, Pilot. Would you like to apply it?"
    );
    assert_eq!(long_date("soon"), "soon");
}

/// Only a plugged-in stick of that name, with those controls and no module of its own.
#[test]
fn it_is_asked_only_for_a_stick_it_fits() {
    let rig = Rig::imported();
    assert_eq!(rig.waiting(), None, "nothing is plugged in");
    rig.plug(SECOND, "Throttle", (4, 2, 0));
    rig.plug(OTHER, NAME, (5, 2, 0));
    assert_eq!(rig.waiting(), None, "another name, other controls");
    rig.plug(NEW, NAME, (4, 2, 0));
    assert_eq!(rig.waiting().unwrap().stick.guid, NEW);

    let set_up = Rig::imported();
    set_up.folder("Pilot (2)", &NEW.replace('-', ""), None);
    set_up.plug(NEW, NAME, (4, 2, 0));
    assert_eq!(set_up.waiting(), None, "it has a module of its own");

    let own = Rig::imported();
    own.plug(OLD, NAME, (4, 2, 0));
    assert_eq!(own.waiting(), None, "the setup is this stick's");

    let plain = Rig::new();
    plain.folder(NAME, OLD_KEY, None);
    plain.plug(NEW, NAME, (4, 2, 0));
    assert_eq!(plain.waiting(), None, "a folder without the mark");
}

/// A marked folder is never taken by its name; without the mark 03 S109 stays as it was.
#[test]
fn a_waiting_setup_is_not_taken_by_its_name() {
    for (from, folder) in [(Some("Sam"), "Pilot (2)"), (None, NAME)] {
        let rig = Rig::new();
        rig.folder(NAME, OLD_KEY, from);
        rig.plug(NEW, NAME, (4, 2, 0));
        let found = device_dir(&rig.modules(), &rig.now(), NAME, NEW);
        assert_eq!(found, rig.modules().join(folder));
        // Its own id still finds it.
        let own = device_dir(&rig.modules(), &rig.now(), NAME, OLD);
        assert_eq!(own, rig.modules().join(NAME));
    }
}

/// The mark stays through every rewrite of `device.json`, and goes when the setup's own
/// stick turns up.
#[test]
fn the_mark_stays_until_it_is_answered() {
    let rig = Rig::imported();
    let folder = rig.modules().join(NAME);
    let files = rig.store.store();
    files.write_id(&folder, OLD_KEY, "Sam's stick").unwrap();
    files.note_controls(&folder, (4, 2, 1), None).unwrap();
    assert_eq!(rig.device(NAME)["name"], "Sam's stick");
    assert_eq!(mark_of(&folder).unwrap().from, "Sam");
    rig.plug(OLD, NAME, (4, 2, 0));
    rig.store.ensure_device_dir(NAME, OLD).unwrap();
    assert_eq!(mark_of(&folder), None);
}

/// Not Now: the setup stays a device of its own, also once its mark is gone, and isn't asked
/// about again; a second stick of the same kind is still asked about by itself.
#[test]
fn not_now_leaves_the_setup_and_asks_each_stick_once() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    rig.plug(SECOND, NAME, (4, 2, 0));
    for stick in [NEW, SECOND] {
        let offer = rig.waiting().unwrap();
        assert_eq!(offer.stick.guid, stick);
        leave(&rig.store, &rig.modules(), &rig.now(), &offer).unwrap();
    }
    assert_eq!(rig.waiting(), None);
    assert!(!rig.device(NAME).contains_key(IMPORT_MARK));
    for (stick, folder) in [(OLD, NAME), (NEW, "Pilot (2)"), (SECOND, "Pilot (3)")] {
        assert_eq!(
            device_dir(&rig.modules(), &rig.now(), NAME, stick),
            rig.modules().join(folder)
        );
    }
    assert!(rig.modules().join(NAME).join(MODULE_FILE).is_file());
}

/// Apply moves the folder, the settings, the saved profiles (also one that only names the
/// stick in an action) and the open one, after an autosave.
#[test]
fn apply_moves_everything_to_the_sticks_id() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    let bound = profile(&button(&OLD.to_lowercase(), 2, START), OLD, "beep.wav");
    let flying = rig.save("flying.xml", &bound);
    let named = rig.save(
        "named.xml",
        &profile(&button(OTHER, 1, START), OLD, "beep.wav"),
    );
    let apart = rig.save(
        "apart.xml",
        &profile(&button(OTHER, 1, START), OTHER, "beep.wav"),
    );
    let before = fs::read(&apart).unwrap();
    *lock(&rig.open.profile) =
        Some(ProfileModel::load(&bound, None, &LoadContext::default()).unwrap());
    rig.put_setting(
        "devices",
        "display",
        "aliases",
        json!([[NEW, "Mine"], [OLD, "Sam's stick"], [OTHER, "Pedals"]]),
    );
    rig.put_setting(
        "global",
        "internal",
        "device-map-last-device",
        json!({"guid": format!("{{{OLD}}}"), "zoom": 2}),
    );
    rig.config.init_calibration(OLD, 1).unwrap();
    rig.config
        .set_calibration(OLD, 1, (-100, -5, 5, 100, false))
        .unwrap();

    let done = rig.apply().unwrap();
    assert!(done.open_changed && done.left.is_empty());

    let kept = lock(&rig.library.kept).clone();
    assert_eq!(
        kept,
        [(
            NAME.to_owned(),
            OLD.to_owned(),
            "Autosave: before applying an imported setup".to_owned(),
            2
        )]
    );
    let folder = rig.modules().join(NAME);
    assert_eq!(norm_id(&dir_id(&folder)), norm_id(NEW));
    let device = rig.device(NAME);
    assert!(!device.contains_key(IMPORT_MARK));
    assert_eq!(device["controls"]["buttons"], 4);
    let module = read_json_quiet(&folder.join(MODULE_FILE));
    assert_eq!(module["boundGuidLocal"], NEW);
    assert_eq!(module["boundName"], NAME);

    for path in [&flying, &named] {
        let text = fs::read_to_string(path).unwrap().to_lowercase();
        assert!(!text.contains(&OLD.to_lowercase()), "{text}");
        assert!(text.contains(&format!("{}&gt;\\sounds\\beep.wav", NEW.to_lowercase())));
    }
    assert_eq!(fs::read(&apart).unwrap(), before);
    let mut saves = lock(&rig.saves.0).clone();
    saves.sort();
    assert_eq!(saves, ["flying", "named"], "a History entry each");
    {
        let open = lock(&rig.open.profile);
        let open = open.as_ref().unwrap();
        let key = |id| InputKey::new(id, InputType::JoystickButton, 2, "Default");
        assert!(open.input(&key(NEW)).is_some());
        assert!(open.input(&key(OLD)).is_none());
        assert!(!open.xml_text().to_lowercase().contains(&OLD.to_lowercase()));
    }

    assert_eq!(
        rig.setting("devices", "display", "aliases"),
        json!([[NEW, "Sam's stick"], [OTHER, "Pedals"]])
    );
    assert_eq!(
        rig.setting("global", "internal", "device-map-last-device"),
        json!({"guid": format!("{{{NEW}}}"), "zoom": 2})
    );
    assert_eq!(
        rig.config.get_calibration(NEW, 1),
        (-100, -5, 5, 100, false)
    );
    assert_eq!(
        rig.config.get_calibration(OLD, 1),
        (-32768, 0, 0, 32767, true)
    );
    assert_eq!(rig.waiting(), None);
}

/// All or nothing: one profile can't be written, so everything is as it was and it still waits.
#[test]
fn a_failure_puts_everything_back() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    // The stick has a folder already, with a sound of its own under the same name.
    rig.store.ensure_device_dir(NAME, NEW).unwrap();
    for (folder, data) in [(NAME, "sam"), ("Pilot (2)", "mine")] {
        let dir = rig.modules().join(folder);
        fs::create_dir_all(dir.join(SOUNDS)).unwrap();
        fs::write(sound_at(&dir, "beep.wav"), data).unwrap();
    }
    let bound = profile(&button(&OLD.to_lowercase(), 2, START), OLD, "beep.wav");
    rig.save("a.xml", &bound);
    rig.save("locked.xml", &bound);
    let aliases = json!([[OLD, "Sam's stick"]]);
    rig.put_setting("devices", "display", "aliases", aliases.clone());
    let before = rig.files();

    let why = rig.apply().unwrap_err();
    assert!(
        why.contains("locked") && why.ends_with(" Nothing was changed."),
        "{why}"
    );
    assert_eq!(rig.files(), before);
    assert_eq!(rig.setting("devices", "display", "aliases"), aliases);
    assert!(rig.waiting().is_some());
}

/// Without its autosave nothing starts.
#[test]
fn no_autosave_no_apply() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    rig.library.fails.store(true, Ordering::SeqCst);
    let before = rig.files();
    assert_eq!(
        rig.apply().unwrap_err(),
        "The disk is full. Nothing was changed."
    );
    assert_eq!(rig.files(), before);
}

/// A stick that has a folder but no module: its sounds come along under a free name, in the
/// profiles too, its folder goes, and what it had on the same input is replaced (it got an
/// autosave of its own). A profile that can't be read is named.
#[test]
fn what_the_stick_had_comes_along() {
    let rig = Rig::imported();
    rig.plug(NEW, NAME, (4, 2, 0));
    rig.store.ensure_device_dir(NAME, NEW).unwrap();
    for (folder, data) in [(NAME, "sam"), ("Pilot (2)", "mine")] {
        let dir = rig.modules().join(folder);
        fs::create_dir_all(dir.join(SOUNDS)).unwrap();
        fs::write(sound_at(&dir, "beep.wav"), data).unwrap();
    }
    let new = NEW.to_lowercase();
    let mine = rig.save(
        "mine.xml",
        &profile(&button(&new, 2, START), NEW, "beep.wav"),
    );
    let both = rig.save(
        "both.xml",
        &profile(
            &(button(&new, 2, START) + &button(&OLD.to_lowercase(), 2, START_TWO)),
            OLD,
            "beep.wav",
        ),
    );
    rig.save("broken.xml", &format!("<profile>{OLD}"));

    let done = rig.apply().unwrap();
    assert_eq!(done.left, ["broken"]);
    assert_eq!(lock(&rig.library.kept).len(), 2);
    assert!(!rig.modules().join("Pilot (2)").exists());
    let folder = rig.modules().join(NAME);
    assert_eq!(fs::read(sound_at(&folder, "beep.wav")).unwrap(), b"sam");
    assert_eq!(
        fs::read(sound_at(&folder, "beep (2).wav")).unwrap(),
        b"mine"
    );
    assert!(fs::read_to_string(&mine)
        .unwrap()
        .contains("\\sounds\\beep (2).wav"));
    let text = fs::read_to_string(&both).unwrap();
    assert!(text.contains("\\sounds\\beep.wav"));
    assert_eq!(text.matches("<input>").count(), 1, "{text}");
}
