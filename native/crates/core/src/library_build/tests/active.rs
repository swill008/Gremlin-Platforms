// SPDX-License-Identifier: GPL-3.0-only

//! Make Active (10 S81, S82) over the program's own `LibraryBuild` and `Profiles`: the digests,
//! the bindings in a kept configuration and which profile is open are the real ones.

use super::*;
use crate::library::{Active, DeviceRow, SetupRow};
use crate::library_copy::support::{FakePacks, FakeSticks, XML};
use crate::library_copy::{Choices, Copier, OpResult};
use crate::library_profiles::{
    DiskFiles, OpenProfile, OpenSlot, ProfileHistory, Profiles as OpenAndSaved,
};
use crate::profile_model::InputKey;
use crate::sync::lock;

struct NoHistory;

impl ProfileHistory for NoHistory {
    fn record_save(
        &self,
        _path: &str,
        _before: Option<&str>,
        _text: &str,
        _by_api: &[crate::profile_model::InputKey],
    ) {
    }
}

struct Rig {
    dir: Dir,
    lib: Library,
    open: Arc<OpenSlot>,
    profiles: OpenAndSaved,
    packs: FakePacks,
    sticks: FakeSticks,
}

fn model(text: &str, path: &str) -> ProfileModel {
    let path = (!path.is_empty()).then(|| PathBuf::from(path));
    ProfileModel::load(text, path, &LoadContext::default()).unwrap()
}

fn left_keys(profile: &ProfileModel) -> Vec<InputKey> {
    profile
        .inputs()
        .filter(|i| i.device_id == LEFT_ID)
        .map(|i| {
            InputKey::new(
                &i.device_id,
                crate::event::InputType::from_name(&i.input_type).unwrap(),
                i.input_id.parse().unwrap(),
                &i.mode,
            )
        })
        .collect()
}

/// The test profile, with none of the left stick's bindings.
fn unbound() -> String {
    let mut profile = model(XML, "");
    let keys = left_keys(&profile);
    profile.drop_inputs(LEFT_ID, &keys);
    profile.xml_text()
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = Dir::new(tag);
        let lib = library(&dir, true, true);
        let folder = dir.0.join("profiles");
        std::fs::create_dir_all(&folder).unwrap();
        let open = Arc::new(OpenSlot::new(None));
        let files = DiskFiles {
            folder,
            recent: Vec::new(),
        };
        let slot: Arc<dyn OpenProfile> = open.clone();
        let profiles = OpenAndSaved::new(Arc::new(files), slot, Arc::new(NoHistory));
        let mut sticks = FakeSticks::new();
        sticks.plugged.push(BRACED.to_owned());
        sticks.known.push((LEFT.to_owned(), BRACED.to_owned()));
        Rig {
            dir,
            lib,
            open,
            profiles,
            packs: FakePacks::new(),
            sticks,
        }
    }

    /// A profile file; its path.
    fn file(&self, name: &str, text: &str) -> String {
        let path = self.dir.0.join("profiles").join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// The profile open now ("" was never saved).
    fn opens(&self, path: &str, text: &str) {
        *lock(&self.open.profile) = Some(model(text, path));
    }

    /// An edit of the profile open now, as Device Bindings makes it.
    fn edit_open(&self, edit: impl FnOnce(&mut ProfileModel)) {
        edit(
            lock(&self.open.profile)
                .as_mut()
                .expect("a profile is open"),
        );
    }

    fn with<R>(&self, f: impl FnOnce(&LibraryBuild<'_>, &Copier<'_>) -> R) -> R {
        let build = LibraryBuild {
            lib: &self.lib,
            env: &Store,
            profiles: &self.profiles,
        };
        let copier = Copier {
            lib: &self.lib,
            profiles: &self.profiles,
            packs: &self.packs,
            build: &build,
            sticks: &self.sticks,
        };
        f(&build, &copier)
    }

    /// Save Configuration to Library from the open profile, which makes it the active one.
    fn save(&self, title: &str, path: &str) -> String {
        self.with(|build, copier| {
            let out = build.save_configuration(LEFT, BRACED, Some(path), title, "");
            assert!(out.ok, "{}", out.error);
            let row = &out.setups[0];
            let marked = copier.mark_active(&row.device, &row.key, path);
            assert!(marked.ok, "{}", marked.error);
            row.key.clone()
        })
    }

    fn make_active(&self, key: &str, edits: &str) -> OpResult {
        let out = self.with(|_, copier| copier.make_active(key, &Choices::default(), edits));
        assert!(out.ok, "{}", out.error);
        out
    }

    fn undo(&self) -> OpResult {
        let out = self.with(|_, copier| copier.undo_last());
        assert!(out.ok, "{}", out.error);
        out
    }

    fn stick(&self) -> DeviceRow {
        self.lib.devices().remove(0)
    }

    /// (the settings, the bindings) edited since the active one was saved.
    fn edited(&self) -> (bool, bool) {
        let edited = self
            .with(|_, copier| copier.edited(&self.stick()))
            .expect("one is active");
        (edited.module, edited.bindings)
    }

    fn named(&self, name: &str) -> Option<SetupRow> {
        self.stick().setups.into_iter().find(|s| s.name == name)
    }

    /// The stick's settings edited since: the mark's digest is of other ones.
    fn settings_edited(&self) {
        let dev = self.stick();
        let mark = Active {
            module: "other settings".to_owned(),
            ..dev.active.unwrap()
        };
        assert!(self.lib.set_active(&dev.key, Some(&mark)).ok);
    }
}

fn binds(row: &SetupRow) -> bool {
    row.holds.iter().any(|h| h == "bindings")
        && PackMembers::read(&std::fs::read(&row.pack).unwrap())
            .unwrap()
            .names()
            .contains(&crate::device_zip::WIRES_ENTRY)
}

/// Old code: a configuration saved with no bindings had no profile to compare, so bindings made
/// since were never edits, and Save and Replace left them out.
#[test]
fn bindings_made_after_a_save_without_any_are_edits_and_are_kept() {
    for edits in ["new", "replace"] {
        let rig = Rig::new(&format!("unbound-{edits}"));
        let none = unbound();
        let path = rig.file("a.xml", &none);
        rig.opens(&path, &none);
        let two = rig.save("Two", &path);
        let one = rig.save("One", &path);
        assert!(!binds(&rig.named("One").unwrap()));
        assert_eq!(rig.edited(), (false, false));
        rig.opens(&path, XML);
        assert_eq!(rig.edited(), (false, true), "{edits}");
        rig.make_active(&two, edits);
        let name = if edits == "new" {
            "One (edited)"
        } else {
            "One"
        };
        assert!(binds(&rig.named(name).unwrap()), "{edits}");
        assert_eq!(rig.stick().active.unwrap().setup, two);
        assert_eq!(rig.edited(), (false, false), "{edits}");
        let back = rig.undo();
        assert!(back.warnings.is_empty(), "{:?}", back.warnings);
        assert!(rig.named("One (edited)").is_none());
        assert!(!binds(&rig.named("One").unwrap()));
        assert_eq!(rig.stick().active.unwrap().setup, one);
    }
}

/// Old code: the default choice failed ("couldn't be saved") and nothing could be made active.
#[test]
fn edits_whose_profile_is_gone_are_saved_with_the_open_ones_bindings() {
    for (stored, edits) in [("", "new"), ("", "replace"), ("gone.xml", "new")] {
        let rig = Rig::new(&format!("gone-{edits}-{}", stored.len()));
        let path = if stored.is_empty() {
            String::new()
        } else {
            rig.file(stored, XML)
        };
        rig.opens(&path, XML);
        let two = rig.save("Two", &path);
        rig.save("One", &path);
        rig.settings_edited();
        if !path.is_empty() {
            std::fs::remove_file(&path).unwrap();
        }
        let other = rig.file("other.xml", XML);
        rig.opens(&other, XML);
        assert_eq!(rig.edited(), (true, false));
        let plan = rig.with(|_, copier| copier.plan_active(&two, &Choices::default()));
        assert!(plan.ok && plan.edited.is_some(), "{}", plan.error);
        let out = rig.make_active(&two, edits);
        let was = if stored.is_empty() {
            "Untitled"
        } else {
            "gone"
        };
        assert!(
            out.warnings.contains(&format!(
                "{was} isn't here any more, so your edits were saved with the bindings of the open profile, other."
            )),
            "{:?}",
            out.warnings
        );
        let name = if edits == "new" {
            "One (edited)"
        } else {
            "One"
        };
        assert!(binds(&rig.named(name).unwrap()));
    }
}

/// Old code: Undo took the edits out of the Library although the profile they were in was
/// closed without saving, so they were nowhere.
#[test]
fn undo_keeps_the_saved_edits_when_the_stick_cant_get_them_back() {
    for (edits, file) in [
        ("new", "a.xml"),
        ("replace", "a.xml"),
        ("new", ""),
        ("replace", ""),
    ] {
        let rig = Rig::new(&format!("closed-{edits}-{}", file.len()));
        let path = if file.is_empty() {
            String::new()
        } else {
            rig.file(file, XML)
        };
        rig.opens(&path, XML);
        let two = rig.save("Two", &path);
        let one = rig.save("One", &path);
        // One binding taken out in the open profile (a never-saved one stays the same profile).
        rig.edit_open(|profile| {
            let keys = left_keys(profile);
            profile.drop_inputs(LEFT_ID, &keys[..1]);
        });
        rig.make_active(&two, edits);
        let name = if edits == "new" {
            "One (edited)"
        } else {
            "One"
        };
        let held = |rig: &Rig| rig.named(name).map(|s| std::fs::read(s.pack).unwrap());
        let saved = held(&rig);
        assert!(saved.is_some());
        // Closed without saving: another profile is open.
        let other = rig.file("other.xml", XML);
        rig.opens(&other, XML);
        let back = rig.undo();
        assert!(held(&rig) == saved, "{edits} {file:?}: the edits stay");
        assert!(
            back.warnings
                .iter()
                .any(|w| w.contains("couldn't all be put back")),
            "{:?}",
            back.warnings
        );
        assert_eq!(rig.stick().active.unwrap().setup, one);
    }
}

/// The same when the configuration made active holds no bindings, so its Undo has none to put in
/// a profile.
#[test]
fn undo_keeps_the_saved_edits_of_a_closed_profile_it_never_changed() {
    let rig = Rig::new("closed-unchanged");
    let none = unbound();
    let path = rig.file("a.xml", &none);
    rig.opens(&path, &none);
    let two = rig.save("Two", &path);
    rig.save("One", &path);
    rig.opens(&path, XML);
    rig.make_active(&two, "new");
    let other = rig.file("other.xml", &none);
    rig.opens(&other, &none);
    rig.undo();
    assert!(rig.named("One (edited)").is_some_and(|s| binds(&s)));
}

/// Old code: only another name kept it.
#[test]
fn undo_keeps_the_saved_edits_the_user_described() {
    let rig = Rig::new("described");
    let path = rig.file("a.xml", XML);
    rig.opens(&path, XML);
    let two = rig.save("Two", &path);
    rig.save("One", &path);
    rig.settings_edited();
    rig.make_active(&two, "new");
    let kept = rig.named("One (edited)").unwrap();
    assert!(rig.lib.describe(&kept.key, "With the new hat").ok);
    rig.undo();
    assert!(rig.named("One (edited)").is_some());
}

/// Old code: the autosave before Make Active pushed the one that was active until then over the
/// limit, so Undo had nothing to make active again.
#[test]
fn the_autosaved_one_that_was_active_survives_the_limit() {
    let rig = Rig::new("limit");
    let path = rig.file("a.xml", XML);
    rig.opens(&path, XML);
    let two = rig.save("Two", &path);
    assert!(rig.lib.set_settings(Some(1), None).ok);
    let auto = rig.with(|build, _| {
        let paths = std::slice::from_ref(&path);
        let out = build.autosave(LEFT, BRACED, "copy", "Autosave: before X", paths);
        assert!(out.ok, "{}", out.error);
        out.keys[0].clone()
    });
    rig.make_active(&auto, "drop");
    rig.make_active(&two, "");
    let there = || rig.stick().setups.iter().any(|s| s.key == auto);
    assert!(there());
    // The next autosave doesn't take it either while this is the last change.
    rig.with(|build, _| {
        assert!(
            build
                .autosave(LEFT, BRACED, "copy", "Autosave: before Y", &[])
                .ok
        );
    });
    assert!(there());
    rig.undo();
    assert_eq!(rig.stick().active.unwrap().setup, auto);
}

/// Old code: the stick had none of its settings and "edited since saved" stayed.
#[test]
fn a_stick_whose_setup_is_deleted_has_no_active_configuration() {
    for trigger in ["deleted", "module_file"] {
        let rig = Rig::new(&format!("cleared-{trigger}"));
        let path = rig.file("a.xml", XML);
        rig.opens(&path, XML);
        rig.save("One", &path);
        assert!(rig.stick().active.is_some());
        rig.with(|build, _| {
            assert!(
                build
                    .autosave(LEFT, BRACED, trigger, "Autosave: gone", &[])
                    .ok
            );
        });
        assert_eq!(rig.stick().active, None, "{trigger}");
        assert!(rig.named("One").is_some());
    }
}

/// Old code: "." was any never-saved profile, so after New the active one read as edited and
/// Replace took its bindings out without a word.
#[test]
fn another_never_saved_profile_is_not_the_one_a_configuration_was_saved_from() {
    let rig = Rig::new("new-unsaved");
    rig.opens("", XML);
    let two = rig.save("Two", "");
    rig.save("One", "");
    assert_eq!(rig.edited(), (false, false));
    // File > New, nothing saved.
    rig.opens("", &unbound());
    assert_eq!(rig.edited(), (false, false), "its profile is gone");
    rig.settings_edited();
    let make =
        |edits: &str| rig.with(|_, copier| copier.make_active(&two, &Choices::default(), edits));
    let refused = make("replace");
    assert!(!refused.ok);
    assert!(
        refused.error.contains("would lose its bindings"),
        "{}",
        refused.error
    );
    assert!(binds(&rig.named("One").unwrap()));
    let saved = make("new");
    assert!(saved.ok, "{}", saved.error);
    assert!(
        saved
            .warnings
            .iter()
            .any(|w| w.contains("isn't here any more")),
        "{:?}",
        saved.warnings
    );
}
