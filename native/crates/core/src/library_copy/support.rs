// SPDX-License-Identifier: GPL-3.0-only

//! Fakes shared by this module's tests and `library_swap`'s.

use super::*;
use crate::clock::VirtualClock;
use crate::library::{DiskFs, InternalInput, LibraryEnv, SetUp, SetupDraft};
use crate::sync::lock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

pub const GMAP: &[u8] =
    include_bytes!("../../../../../test/golden_files/stores/samples/library/setup1.gmap");
pub const XML: &str = include_str!("../../../../../test/unit/xml/profile_auto_mapping_tool.xml");
pub const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
pub const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
pub const OTHER_ID: &str = "11111111-2222-3333-4444-555555555555";

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary folder, removed at the end of the test.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("gremlin-libcopy-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Dir(p)
    }

    pub fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A built-in input with a real id, as the Keyboard's (its bindings can be put into a profile).
pub const BUILT_IN_GUID: &str = "{BB000000-0000-4000-8000-000000000001}";

pub struct FakeEnv {
    pub built_in: Vec<String>,
}

impl LibraryEnv for FakeEnv {
    fn connected(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn set_up(&self) -> Vec<SetUp> {
        Vec::new()
    }
    fn is_built_in_guid(&self, guid: &str) -> bool {
        self.built_in
            .iter()
            .any(|g| stored_guid_key(g) == stored_guid_key(guid))
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        Vec::new()
    }
    fn device_kind(&self, _guid: &str, _own_name: &str) -> String {
        String::new()
    }
    fn alias(&self, _guid: &str, default: &str) -> String {
        default.to_owned()
    }
    fn set_alias(&self, _guid: &str, _name: &str) -> String {
        String::new()
    }
    fn remove_device_folder(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
}

pub fn library(dir: &Dir, built_in: &[&str]) -> Library {
    library_clocked(dir, built_in).0
}

/// The same, with the clock it runs on (a test steps it to order its records).
pub fn library_clocked(dir: &Dir, built_in: &[&str]) -> (Library, VirtualClock) {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_796_985_000),
        Duration::ZERO,
    );
    let counter = Arc::new(AtomicU32::new(1));
    let lib = Library::new(
        Box::new(DiskFs::new(dir.0.join("library"))),
        Box::new(FakeEnv {
            built_in: built_in.iter().map(|s| (*s).to_owned()).collect(),
        }),
        Arc::new(clock.clone()),
    )
    .with_offset(time::UtcOffset::UTC)
    .with_keys(move |prefix| format!("{prefix}-{:08x}", counter.fetch_add(1, Ordering::SeqCst)));
    (lib, clock)
}

/// Keeps a saved setup of a stick (the golden pack), as the user's or an autosave.
#[allow(clippy::too_many_arguments)]
pub fn keep(
    lib: &Library,
    name: &str,
    guid: &str,
    setup_name: &str,
    autosave: bool,
    holds: &[&str],
    covers: Option<&[&str]>,
    module_file: &str,
    profiles: &[String],
) -> String {
    keep_as(
        lib,
        name,
        guid,
        setup_name,
        (autosave, !autosave),
        holds,
        covers,
        module_file,
        profiles,
    )
}

/// [`keep`] with its origin and its "own" flag apart (`(autosave, own)`): an autosave the user
/// kept for good is `(true, true)`.
#[allow(clippy::too_many_arguments)]
pub fn keep_as(
    lib: &Library,
    name: &str,
    guid: &str,
    setup_name: &str,
    (autosave, own): (bool, bool),
    holds: &[&str],
    covers: Option<&[&str]>,
    module_file: &str,
    profiles: &[String],
) -> String {
    let draft = SetupDraft {
        name: setup_name.to_owned(),
        description: String::new(),
        made_by: String::new(),
        made: String::new(),
        origin: if autosave {
            super::plan::AUTOSAVE
        } else {
            "user"
        }
        .to_owned(),
        own,
        reason: if autosave {
            setup_name.to_owned()
        } else {
            String::new()
        },
        holds: holds.iter().map(|s| (*s).to_owned()).collect(),
        profiles: profiles
            .iter()
            .map(|p| {
                // As `device_zip::keep_drafts` stores it.
                let path = if p.is_empty() { "." } else { p.as_str() };
                serde_json::json!({"path": path, "name": profile_name(p)})
            })
            .collect(),
        vjoys: Map::new(),
        covers: covers.map(|c| c.iter().map(|s| (*s).to_owned()).collect()),
        module_file: module_file.to_owned(),
        pack: GMAP.to_vec(),
        entry: None,
    };
    let answer = lib.keep_setups(name, guid, &[draft], false, "kept");
    assert!(answer.ok, "{}", answer.error);
    answer.setups[0].key.clone()
}

/// What the fake autosave was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveCall {
    pub name: String,
    pub guid: String,
    pub trigger: String,
    pub reason: String,
    pub profiles: Vec<String>,
}

/// An autosave that keeps a real saved setup of the golden pack in the Library.
pub struct FakeBuild<'a> {
    pub lib: &'a Library,
    pub calls: Mutex<Vec<AutosaveCall>>,
    pub fail: Mutex<Vec<String>>,
    pub current: Mutex<Option<CurrentPack>>,
    /// The module digests to answer, one by one; the last one stays.
    pub modules: Mutex<Vec<String>>,
    pub bindings: Mutex<String>,
    /// Each `save_configuration`: its profile, name and description.
    pub saved: Mutex<Vec<Saved>>,
}

pub type Saved = (Option<String>, String, String);

impl<'a> FakeBuild<'a> {
    pub fn new(lib: &'a Library) -> FakeBuild<'a> {
        FakeBuild {
            lib,
            calls: Mutex::new(Vec::new()),
            fail: Mutex::new(Vec::new()),
            current: Mutex::new(None),
            modules: Mutex::new(vec![String::new()]),
            bindings: Mutex::new(String::new()),
            saved: Mutex::new(Vec::new()),
        }
    }
    /// The stick's digests from now on.
    pub fn stick_is(&self, module: &str, bindings: &str) {
        *lock(&self.modules) = vec![module.to_owned()];
        bindings.clone_into(&mut lock(&self.bindings));
    }
    pub fn saved(&self) -> Vec<Saved> {
        lock(&self.saved).clone()
    }
    fn kept(&self, key: &str) -> LibResult {
        let row = self
            .lib
            .devices()
            .into_iter()
            .flat_map(|d| d.setups)
            .find(|s| s.key == key);
        LibResult {
            ok: true,
            setups: row.into_iter().collect(),
            ..LibResult::default()
        }
    }
    pub fn calls(&self) -> Vec<AutosaveCall> {
        lock(&self.calls).clone()
    }
}

impl BuildPort for FakeBuild<'_> {
    fn autosave(
        &self,
        name: &str,
        guid: &str,
        trigger: &str,
        reason: &str,
        profiles: &[String],
    ) -> LibResult {
        lock(&self.calls).push(AutosaveCall {
            name: name.to_owned(),
            guid: guid.to_owned(),
            trigger: trigger.to_owned(),
            reason: reason.to_owned(),
            profiles: profiles.to_vec(),
        });
        if lock(&self.fail).iter().any(|n| n == name) {
            return LibResult {
                ok: false,
                error: "disk full".to_owned(),
                ..LibResult::default()
            };
        }
        let key = keep(
            self.lib,
            name,
            guid,
            reason,
            true,
            &["setup", "bindings"],
            Some(&["setup", "bindings"]),
            "module.json",
            profiles,
        );
        self.kept(&key)
    }

    fn current_pack(
        &self,
        _key: &str,
        _profile: Option<&ProfileModel>,
    ) -> Result<CurrentPack, String> {
        lock(&self.current)
            .clone()
            .ok_or_else(|| "That device is no longer in the Device Library.".to_owned())
    }

    /// Holds the settings only, so a replaced configuration can be told.
    fn draft(
        &self,
        _name: &str,
        _guid: &str,
        _profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> Result<SetupDraft, String> {
        Ok(SetupDraft {
            name: title.to_owned(),
            description: description.to_owned(),
            made_by: String::new(),
            made: String::new(),
            origin: "user".to_owned(),
            own: true,
            reason: String::new(),
            holds: vec!["setup".to_owned()],
            profiles: Vec::new(),
            vjoys: Map::new(),
            covers: None,
            module_file: String::new(),
            pack: GMAP.to_vec(),
            entry: None,
        })
    }

    fn save_configuration(
        &self,
        name: &str,
        guid: &str,
        profile: Option<&str>,
        title: &str,
        description: &str,
    ) -> LibResult {
        lock(&self.saved).push((
            profile.map(str::to_owned),
            title.to_owned(),
            description.to_owned(),
        ));
        let key = keep(
            self.lib,
            name,
            guid,
            title,
            false,
            &["setup", "bindings"],
            None,
            "",
            &[],
        );
        self.kept(&key)
    }

    fn digests(
        &self,
        _name: &str,
        _guid: &str,
        profile: Option<&ProfileModel>,
    ) -> (String, String) {
        let mut modules = lock(&self.modules);
        let module = if modules.len() > 1 {
            modules.remove(0)
        } else {
            modules[0].clone()
        };
        let bindings = profile.map(|_| lock(&self.bindings).clone());
        (module, bindings.unwrap_or_default())
    }
}

/// One recorded `apply`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyCall {
    pub own: String,
    pub items: Vec<String>,
    pub profile: bool,
    pub fresh: bool,
    pub target_guid: String,
    pub choices: Choices,
    pub keep_links: bool,
    pub keep_places: bool,
}

pub struct FakePacks {
    pub ids: PackIds,
    pub plan: WirePlan,
    pub limits: Option<Controls>,
    pub checked: Controls,
    pub applied: Mutex<Vec<ApplyCall>>,
    pub fail_apply: Mutex<bool>,
    /// Only an import into a profile fails.
    pub fail_wires: Mutex<bool>,
    /// What an import into a profile makes (its modes are really added).
    pub makes: Made,
    /// What the profiles use of it later.
    pub used: Vec<String>,
    pub taken: Mutex<Vec<(Made, BTreeSet<String>)>>,
    /// The files of a change saved again since it (Undo asks first).
    pub changed: Vec<String>,
    /// What was counted as used when Undo checked for later saves.
    pub asked_used: Mutex<Vec<BTreeSet<String>>>,
    /// The pack is in the old layout: the pack reader refuses it with the program's sentence
    /// (10 S85).
    pub old_layout: bool,
}

impl FakePacks {
    pub fn new() -> FakePacks {
        FakePacks {
            ids: PackIds {
                input: [
                    "in.checks",
                    "in.names",
                    "in.groups",
                    "in.layout",
                    "in.view",
                    "in.image",
                    "in.calibration",
                    "pic:photo.png",
                ]
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
                modes: vec!["Default".to_owned(), "Landing".to_owned()],
            },
            plan: WirePlan::default(),
            limits: None,
            checked: Controls::new(),
            applied: Mutex::new(Vec::new()),
            fail_apply: Mutex::new(false),
            fail_wires: Mutex::new(false),
            makes: Made::default(),
            used: Vec::new(),
            taken: Mutex::new(Vec::new()),
            changed: Vec::new(),
            asked_used: Mutex::new(Vec::new()),
            old_layout: false,
        }
    }
    fn refusal(&self) -> Result<(), String> {
        if self.old_layout {
            Err(crate::error::OLD_LAYOUT_SENTENCE.to_owned())
        } else {
            Ok(())
        }
    }
    pub fn applied(&self) -> Vec<ApplyCall> {
        lock(&self.applied).clone()
    }
}

impl PackPort for FakePacks {
    fn item_ids(&self, _pack: &str) -> Result<PackIds, String> {
        self.refusal()?;
        Ok(self.ids.clone())
    }
    fn readable(&self, _pack: &str) -> Result<(), String> {
        self.refusal()
    }
    fn checked_ids(&self, _pack: &str) -> Result<Controls, String> {
        Ok(self.checked.clone())
    }
    fn plan_wires(
        &self,
        _pack: &str,
        _wires: &[String],
        _limits: Option<&Controls>,
        onto: &Onto<'_>,
        _profile: Option<&ProfileModel>,
    ) -> Result<WirePlan, String> {
        let mut plan = self.plan.clone();
        for output in &mut plan.outputs {
            if let Some(to) = onto.choices.outputs.get(&output.name) {
                output.to.clone_from(to);
            }
        }
        Ok(plan)
    }
    fn device_limits(&self, _guid: &str) -> Option<Controls> {
        self.limits.clone()
    }
    fn apply(
        &self,
        _pack: &str,
        own: &str,
        items: &[String],
        profile: Option<&mut ProfileModel>,
        fresh: bool,
        onto: &Onto<'_>,
    ) -> ApplyAnswer {
        lock(&self.applied).push(ApplyCall {
            own: own.to_owned(),
            items: items.to_vec(),
            profile: profile.is_some(),
            fresh,
            target_guid: onto.guid.to_owned(),
            choices: onto.choices.clone(),
            keep_links: onto.keep_links,
            keep_places: onto.keep_places,
        });
        if *lock(&self.fail_apply) || (profile.is_some() && *lock(&self.fail_wires)) {
            return ApplyAnswer {
                error: "the pack broke".to_owned(),
                ..ApplyAnswer::default()
            };
        }
        let mut made = Made::default();
        if let Some(p) = profile {
            // Something the profile's text shows, so a batch saves it.
            p.remember_device(onto.guid, own);
            made = self.makes.clone();
            for (path, modes) in &mut made.modes {
                *path = path_of(p);
                modes.retain(|mode| p.add_mode(mode).is_ok());
            }
        }
        ApplyAnswer {
            ok: true,
            error: String::new(),
            report: "Imported.\nTwo lines.".to_owned(),
            made,
        }
    }
    fn used_by(&self, _made: &Made, _profile: &ProfileModel) -> BTreeSet<String> {
        self.used.iter().cloned().collect()
    }
    fn changed_since(&self, _made: &Made, used: &BTreeSet<String>) -> Vec<String> {
        lock(&self.asked_used).push(used.clone());
        self.changed.clone()
    }
    fn take_back(&self, made: &Made, used: &BTreeSet<String>) -> TakenBack {
        lock(&self.taken).push((made.clone(), used.clone()));
        TakenBack {
            logical: !made.logical.is_empty(),
            ..TakenBack::default()
        }
    }
}

pub struct FakeSticks {
    pub plugged: Vec<String>,
    pub known: Vec<(String, String)>,
    pub unclaimed: Option<(i64, i64)>,
    pub specials: Vec<String>,
    pub copyable_no: Vec<String>,
    /// The program's names for devices (the user's, the connected ones'), by id.
    pub names: Vec<(String, String)>,
    pub scripts: Mutex<BTreeMap<String, String>>,
    pub modules: Mutex<BTreeMap<String, Vec<u8>>>,
    pub pictures: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl FakeSticks {
    pub fn new() -> FakeSticks {
        FakeSticks {
            plugged: Vec::new(),
            known: Vec::new(),
            unclaimed: None,
            specials: Vec::new(),
            copyable_no: Vec::new(),
            names: Vec::new(),
            scripts: Mutex::new(BTreeMap::new()),
            modules: Mutex::new(BTreeMap::new()),
            pictures: Mutex::new(BTreeMap::new()),
        }
    }
}

impl StickPort for FakeSticks {
    fn copy_target_ok(&self, guid: &str) -> bool {
        self.plugged
            .iter()
            .any(|g| stored_guid_key(g) == stored_guid_key(guid))
    }
    fn copyable(&self, guid: &str) -> bool {
        !self
            .copyable_no
            .iter()
            .any(|g| stored_guid_key(g) == stored_guid_key(guid))
    }
    fn is_built_in_guid(&self, guid: &str) -> bool {
        ["{BUILT-IN}", BUILT_IN_GUID]
            .iter()
            .any(|g| stored_guid_key(guid) == stored_guid_key(g))
    }
    /// The one rule over this fake program: its own name for the device, else the name
    /// the profile stored, else the id.
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.names
            .iter()
            .find(|(g, _)| stored_guid_key(g) == stored_guid_key(guid))
            .map(|(_, name)| name.clone())
            .or_else(|| (!held.trim().is_empty()).then(|| held.trim().to_owned()))
            .unwrap_or_else(|| guid.to_owned())
    }
    fn match_known_device(&self, name: &str, guid: &str) -> Option<String> {
        self.known
            .iter()
            .find(|(n, g)| n == name && stored_guid_key(g) == stored_guid_key(guid))
            .map(|(n, _)| n.clone())
    }
    fn is_special(&self, uid: &str) -> bool {
        self.specials.iter().any(|s| s == uid)
    }
    fn vjoy_allows(&self, vjoy: i64, _kind: &str, number: i64) -> bool {
        self.unclaimed != Some((vjoy, number))
    }
    fn script_text(&self, path: &str) -> Option<String> {
        lock(&self.scripts).get(path).cloned()
    }
    fn module_file_exists(&self, own: &str, _guid: &str) -> bool {
        lock(&self.modules).contains_key(own)
    }
    fn delete_module_file(&self, own: &str, _guid: &str) -> io::Result<()> {
        lock(&self.modules).remove(own);
        Ok(())
    }
    fn write_module_file(&self, own: &str, _guid: &str, bytes: &[u8]) -> io::Result<()> {
        lock(&self.modules).insert(own.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn picture_bytes(&self, own: &str, _guid: &str, rel: &str) -> Option<Vec<u8>> {
        lock(&self.pictures).get(&format!("{own}/{rel}")).cloned()
    }
    fn put_picture(&self, own: &str, _guid: &str, rel: &str, data: &[u8]) -> io::Result<()> {
        lock(&self.pictures).insert(format!("{own}/{rel}"), data.to_vec());
        Ok(())
    }
}
