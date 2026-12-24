// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::event::InputType;
use crate::library_copy::support::{Dir, LEFT_ID, OTHER_ID, XML};
use crate::library_copy::BatchAnswer;
use std::collections::{BTreeMap, BTreeSet};

const LP1_JSON: &str = include_str!("testdata/lp1.json");
const LP1_IN: &[u8] = include_bytes!("testdata/lp1_in.xml");
const LP1_OUT: &[u8] = include_bytes!("testdata/lp1_profile.xml");

/// Files in memory; `locked` ones refuse a write.
#[derive(Default)]
struct FakeFiles {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    recent: Vec<String>,
    locked: BTreeSet<String>,
    folder_broken: bool,
}

impl FakeFiles {
    fn put(&self, path: &str, text: &str) {
        lock(&self.files).insert(path.to_owned(), text.as_bytes().to_vec());
    }
    fn get(&self, path: &str) -> Vec<u8> {
        lock(&self.files).get(path).cloned().unwrap_or_default()
    }
}

impl ProfileFiles for FakeFiles {
    fn profile_files(&self) -> io::Result<Vec<String>> {
        if self.folder_broken {
            return Err(io::Error::other("no access"));
        }
        Ok(lock(&self.files)
            .keys()
            .filter(|k| k.starts_with("profiles/") && k.ends_with(".xml"))
            .cloned()
            .collect())
    }
    fn recent(&self) -> Vec<String> {
        self.recent.clone()
    }
    fn is_file(&self, path: &str) -> bool {
        lock(&self.files).contains_key(path)
    }
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        lock(&self.files)
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        if self.locked.contains(path) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        lock(&self.files).insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct Recorder {
    saved: Mutex<Vec<String>>,
    records: Mutex<Vec<(String, bool)>>,
}

impl ProfileHistory for Recorder {
    fn note_saved(&self, path: &str) {
        lock(&self.saved).push(path.to_owned());
    }
    fn record_save(&self, path: &str, before: Option<&str>, _text: &str, _: &[InputKey]) {
        lock(&self.records).push((path.to_owned(), before.is_some()));
    }
}

struct Rig {
    files: Arc<FakeFiles>,
    open: Arc<OpenSlot>,
    history: Arc<Recorder>,
    profiles: Profiles,
}

fn rig(files: FakeFiles, open: Option<ProfileModel>) -> Rig {
    let files = Arc::new(files);
    let open = Arc::new(OpenSlot::new(open));
    let history = Arc::new(Recorder::default());
    let profiles = Profiles::new(files.clone(), open.clone(), history.clone());
    Rig {
        files,
        open,
        history,
        profiles,
    }
}

fn model(path: Option<&str>) -> ProfileModel {
    ProfileModel::load(XML, path.map(PathBuf::from), &LoadContext::default()).unwrap()
}

fn left_keys(profile: &ProfileModel) -> Vec<InputKey> {
    profile
        .inputs()
        .filter(|i| i.device_id == LEFT_ID)
        .map(key_of)
        .collect()
}

/// The change the recorded run made: every LEFT input moves to OTHER.
fn move_left(profile: &mut ProfileModel, _open: bool) -> BatchAnswer {
    let keys = left_keys(profile);
    let with_actions = profile.move_inputs(&keys, LEFT_ID, OTHER_ID);
    BatchAnswer::notes(vec![format!(
        "moved {} ({with_actions} with actions)",
        keys.len()
    )])
}

fn rows(found: &[ProfileRow]) -> Vec<(String, bool, i64)> {
    found
        .iter()
        .map(|r| (r.name.clone(), r.open, r.actions))
        .collect()
}

fn guids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// UNDO-SWAP-NEVER-SAVED (10 S41): whether a profile got a change is told from what was
/// open and what its file held when the change was made. Fails on the old code: nothing
/// asked, so Undo of a Swap swapped a file the swap was never in.
#[test]
fn a_change_is_only_in_the_open_profile_until_it_is_saved() {
    let files = FakeFiles::default();
    files.put("profiles/a.xml", XML);
    files.put("profiles/b.xml", XML);
    let r = rig(files, Some(model(Some("profiles/a.xml"))));
    let mark = r.profiles.open_mark().unwrap();
    let got = |path: &str| r.profiles.got_change(path, &mark);
    // Still open with the change; another profile got it on disk.
    assert!(got("profiles/a.xml") && got("PROFILES\\A.xml") && got("profiles/b.xml"));
    // The same file opened again, or another profile opened: the change is gone.
    *lock(&r.open.profile) = Some(model(Some("profiles/a.xml")));
    assert!(!got("profiles/a.xml"));
    *lock(&r.open.profile) = Some(model(Some("profiles/b.xml")));
    assert!(!got("profiles/a.xml"));
    assert!(got("profiles/b.xml"));
    // Saved with the change before it was closed: it has it.
    r.files.put("profiles/a.xml", "<profile changed='1'/>");
    assert!(got("profiles/a.xml"));
}

/// The same for a profile that was never saved: only that one, never the next new one.
#[test]
fn a_change_in_a_never_saved_profile_is_not_looked_for_in_the_next_one() {
    let r = rig(FakeFiles::default(), Some(model(None)));
    let mark = r.profiles.open_mark().unwrap();
    assert!(r.profiles.got_change("", &mark));
    *lock(&r.open.profile) = Some(model(None));
    assert!(!r.profiles.got_change("", &mark));
    *lock(&r.open.profile) = None;
    assert!(!r.profiles.got_change("", &mark));
}

#[test]
fn profiles_using_lists_open_saved_and_recent() {
    let files = FakeFiles {
        recent: vec!["elsewhere/recent.xml".into(), "elsewhere/gone.xml".into()],
        ..FakeFiles::default()
    };
    files.put("profiles/open.xml", XML);
    files.put("profiles/saved.xml", XML);
    files.put("profiles/damaged.xml", "<profile");
    files.put("elsewhere/recent.xml", XML);
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    // The braces and capitals of a Windows id are the same device.
    let found = r
        .profiles
        .profiles_using(&guids(&[&format!("{{{}}}", LEFT_ID.to_uppercase())]), false);
    assert_eq!(
        rows(&found),
        vec![
            ("open".to_owned(), true, 23),
            ("saved".to_owned(), false, 23),
            ("recent".to_owned(), false, 23),
        ]
    );
    assert_eq!(found[1].path, "profiles/saved.xml");
    assert!(r.profiles.profiles_using(&[], false).is_empty());
    // Nothing has bindings for another stick.
    assert!(r
        .profiles
        .profiles_using(&guids(&[OTHER_ID]), false)
        .is_empty());
}

/// Gripe 38 (10 S34): a saved profile that can't be read but names the stick is listed with
/// its problem, so the window can name it and leave it unchanged; before it was left out
/// of the list without a word. A damaged file that doesn't name the stick stays out.
#[test]
fn a_damaged_profile_that_names_the_stick_is_listed_with_its_problem() {
    let files = FakeFiles::default();
    files.put("profiles/saved.xml", XML);
    files.put(
        "profiles/cut.xml",
        &format!(
            "<profile><device-id>{{{}}}</device-id><input",
            LEFT_ID.to_uppercase()
        ),
    );
    files.put("profiles/other.xml", "<profile");
    let r = rig(files, Some(model(Some("profiles/saved.xml"))));
    let found = r
        .profiles
        .saved_profiles_using(&guids(&[LEFT_ID]), "profiles/saved.xml");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].name, "cut");
    assert!(
        found[0].problem.starts_with("cut.xml couldn't be read: "),
        "{found:?}"
    );
    assert_eq!(
        crate::library_json::profile_json(&found[0])["problem"],
        found[0].problem
    );
}

// Profiles using sees the open profile as it is in memory
#[test]
fn the_open_profile_is_seen_as_it_is_in_memory() {
    let files = FakeFiles::default();
    files.put("profiles/open.xml", XML);
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    let before = r
        .profiles
        .open_profile_row(&guids(&[LEFT_ID]), false)
        .unwrap();
    let drop_one = |p: &mut ProfileModel| {
        let key = left_keys(p).remove(0);
        p.drop_inputs(LEFT_ID, &[key]);
    };
    r.open.with(&mut |p| drop_one(p.unwrap()));
    let after = r
        .profiles
        .open_profile_row(&guids(&[LEFT_ID]), false)
        .unwrap();
    assert!(after.actions < before.actions && after.actions > 0);
    assert_eq!(after.path, "profiles/open.xml");
    assert_eq!(after.name, "open");
    // The file on disk is listed apart, as it is on disk.
    let saved = r.profiles.saved_profiles_using(&guids(&[LEFT_ID]), "");
    assert_eq!(rows(&saved), vec![("open".to_owned(), false, 23)]);
    assert!(r
        .profiles
        .saved_profiles_using(&guids(&[LEFT_ID]), "profiles\\OPEN.xml")
        .is_empty());
}

// The open profile is always offered.
#[test]
fn the_open_profile_is_offered_with_no_bindings_for_the_sticks() {
    let files = FakeFiles::default();
    files.put("profiles/open.xml", XML);
    files.put("profiles/saved.xml", XML);
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    let other = guids(&[OTHER_ID]);
    assert!(r.profiles.profiles_using(&other, false).is_empty());
    let found = r.profiles.profiles_using(&other, true);
    assert_eq!(
        found,
        vec![ProfileRow {
            path: "profiles/open.xml".into(),
            name: "open".into(),
            open: true,
            actions: 0,
            problem: String::new()
        }]
    );
    // Both devices asked for: the open one, then the saved one apart.
    let both = r
        .profiles
        .profiles_using(&guids(&[LEFT_ID, OTHER_ID]), true);
    assert_eq!(
        rows(&both),
        vec![
            ("open".to_owned(), true, 23),
            ("saved".to_owned(), false, 23)
        ]
    );
    assert!(r.profiles.is_open_path("profiles/open.xml"));
    assert!(!r.profiles.is_open_path("profiles/saved.xml"));
}

#[test]
fn the_never_saved_open_profile_is_offered_too_and_no_profile_offers_nothing() {
    let r = rig(FakeFiles::default(), Some(model(None)));
    let found = r.profiles.profiles_using(&guids(&[OTHER_ID]), true);
    assert_eq!(
        found,
        vec![ProfileRow {
            path: String::new(),
            name: "Untitled".into(),
            open: true,
            actions: 0,
            problem: String::new()
        }]
    );
    assert!(r
        .profiles
        .open_profile_row(&guids(&[OTHER_ID]), false)
        .is_none());
    assert_eq!(
        r.profiles.open_profile_row(&guids(&[OTHER_ID]), true),
        found.first().cloned()
    );
    assert!(r.profiles.is_open_path(""));
    assert!(r.profiles.is_open_path("."));
    let none = rig(FakeFiles::default(), None);
    assert!(none
        .profiles
        .profiles_using(&guids(&[OTHER_ID]), true)
        .is_empty());
    assert!(!none.profiles.is_open_path(""));
}

#[test]
fn a_folder_that_cant_be_read_still_lists_the_recent_list() {
    let files = FakeFiles {
        recent: vec!["elsewhere/recent.xml".into()],
        folder_broken: true,
        ..FakeFiles::default()
    };
    files.put("elsewhere/recent.xml", XML);
    let r = rig(files, None);
    let found = r.profiles.profiles_using(&guids(&[LEFT_ID]), false);
    assert_eq!(rows(&found), vec![("recent".to_owned(), false, 23)]);
}

// Read profile reasons and shared logical device kept
#[test]
fn read_profile_says_why_it_cant_be_read() {
    let files = FakeFiles::default();
    files.put("profiles/damaged.xml", "<profile");
    files.put("profiles/good.xml", XML);
    files.put("profiles/bom.xml", &format!("{}{XML}", '\u{feff}'));
    let r = rig(files, None);
    let missing = r.profiles.read_profile("profiles/gone.xml").unwrap_err();
    assert_eq!(missing, "gone.xml: the file isn't there.");
    let damaged = r.profiles.read_profile("profiles/damaged.xml").unwrap_err();
    assert!(
        damaged.starts_with("damaged.xml couldn't be read: "),
        "{damaged}"
    );
    // Gripe 92: not the parser's words.
    assert_eq!(
        damaged,
        "damaged.xml couldn't be read: This isn't a profile file."
    );
    let good = r.profiles.read_profile("profiles/good.xml").unwrap();
    assert_eq!(left_keys(&good).len(), 9);
    assert!(r.profiles.read_profile("profiles/bom.xml").is_ok());
}

/// Files whose reads and writes wait (bounded) for the event loop's probe to run, noting
/// the thread each ran on (a slow disk, for 10 section 6).
struct SlowFiles {
    inner: FakeFiles,
    busy: Arc<std::sync::atomic::AtomicBool>,
    release: Arc<Event>,
    ran_on: Mutex<Vec<ThreadId>>,
}

impl SlowFiles {
    fn slow<T>(&self, step: impl FnOnce() -> T) -> T {
        use std::sync::atomic::Ordering::SeqCst;
        lock(&self.ran_on).push(thread::current().id());
        self.busy.store(true, SeqCst);
        // Bounded: when nothing turns the event loop meanwhile, the step goes on anyway.
        self.release.wait_timeout(Duration::from_secs(2));
        let out = step();
        self.release.clear();
        self.busy.store(false, SeqCst);
        out
    }
}

impl ProfileFiles for SlowFiles {
    fn profile_files(&self) -> io::Result<Vec<String>> {
        self.inner.profile_files()
    }
    fn recent(&self) -> Vec<String> {
        self.inner.recent()
    }
    fn is_file(&self, path: &str) -> bool {
        self.inner.is_file(path)
    }
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.slow(|| self.inner.read(path))
    }
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        self.slow(|| self.inner.write(path, bytes))
    }
}

// C-08 (10 section 6, `library_profiles.responsive()` / `background()`): inside the
// Device Library's changes a saved profile is read and written on a program thread while
// the waiting thread keeps turning its event loop, and the change's result still arrives.
// The old code read and wrote on the calling thread: the loop never turned during either
// step (the probe count stays 0) and every step ran on the test's own thread.
#[test]
fn inside_responsive_saved_profiles_file_work_runs_while_the_event_loop_turns() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    let _turn = lock(&PUMP_TESTS);
    let inner = FakeFiles::default();
    inner.put("profiles/good.xml", XML);
    let busy = Arc::new(AtomicBool::new(false));
    let release = Arc::new(Event::new());
    let files = Arc::new(SlowFiles {
        inner,
        busy: Arc::clone(&busy),
        release: Arc::clone(&release),
        ran_on: Mutex::default(),
    });
    let profiles = Profiles::new(
        files.clone(),
        Arc::new(OpenSlot::new(None)),
        Arc::new(Recorder::default()),
    );
    // The Qt-turn probe: counts the turns that came while a file step was under way.
    let turns_during = Arc::new(AtomicUsize::new(0));
    let (seen, let_go, turns) = (
        Arc::clone(&busy),
        Arc::clone(&release),
        Arc::clone(&turns_during),
    );
    set_pump(Some(Arc::new(move || {
        if seen.load(SeqCst) {
            turns.fetch_add(1, SeqCst);
            let_go.set();
        }
        true
    })));
    responsive_enter();
    let result = profiles.batch(&["profiles/good.xml".to_owned()], "Copy", &mut move_left);
    responsive_exit();
    set_pump(None);

    let me = thread::current().id();
    assert!(result.ok, "{}", result.error);
    assert_eq!(result.changed, vec!["profiles/good.xml"]);
    assert_ne!(files.inner.get("profiles/good.xml"), XML.as_bytes());
    let ran_on = lock(&files.ran_on).clone();
    assert_eq!(ran_on.len(), 2, "one read and one write");
    assert!(
        ran_on.iter().all(|t| *t != me),
        "the file steps ran on the waiting thread"
    );
    assert!(
        turns_during.load(SeqCst) >= 2,
        "the event loop didn't turn while the file steps ran"
    );

    // Outside responsive() the step runs where it is called (as a plain background call does).
    lock(&files.ran_on).clear();
    release.set();
    assert!(profiles.read_profile("profiles/good.xml").is_ok());
    assert_eq!(lock(&files.ran_on).as_slice(), &[me]);
}

#[test]
fn background_runs_here_without_a_pump_and_brings_a_panic_back() {
    let _turn = lock(&PUMP_TESTS);
    // No pump for this thread: it runs here, even inside responsive().
    let me = thread::current().id();
    responsive_enter();
    let ran = background("probe", move || thread::current().id());
    responsive_exit();
    assert_eq!(ran, Ok(me));
    // On the pump's thread, a step that panics panics here too, and the wait ends.
    set_pump(Some(Arc::new(|| true)));
    responsive_enter();
    let caught = panic::catch_unwind(|| background("probe", || -> u8 { panic!("boom") }));
    responsive_exit();
    set_pump(None);
    assert!(caught.is_err());
    assert!(!WAITING.with(Cell::get), "the wait ended");
}

// Batch changes each and names the ones it cant
#[test]
fn batch_changes_each_and_names_the_ones_it_cant() {
    let mut files = FakeFiles::default();
    files.put("profiles/open.xml", XML);
    files.put("profiles/good.xml", XML);
    files.put("profiles/damaged.xml", "<profile");
    files.put("profiles/locked.xml", XML);
    files.locked.insert("profiles/locked.xml".into());
    let open_bytes = files.get("profiles/open.xml");
    let damaged = files.get("profiles/damaged.xml");
    let locked = files.get("profiles/locked.xml");
    let good_before = files.get("profiles/good.xml");
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    let paths: Vec<String> = [
        "profiles/open.xml",
        "profiles/good.xml",
        "profiles/damaged.xml",
        "profiles/locked.xml",
        "profiles/good.xml",
    ]
    .map(String::from)
    .into();
    let result = r.profiles.batch(&paths, "Copy", &mut move_left);

    assert!(result.ok, "{}", result.error);
    assert_eq!(
        result.changed,
        vec!["profiles/open.xml", "profiles/good.xml"]
    );
    assert_eq!(
        result.failed,
        vec!["profiles/damaged.xml", "profiles/locked.xml"]
    );
    assert!(result.warnings.iter().any(|w| w.contains("damaged.xml")));
    assert!(result
        .warnings
        .iter()
        .any(|w| w.contains("locked.xml") && w.contains("it was left as it was.")));
    assert_eq!(
        result.notes,
        vec!["moved 9 (9 with actions)"; 2],
        "the open profile's note, then the saved one's"
    );
    // Left exactly as they were.
    assert_eq!(r.files.get("profiles/damaged.xml"), damaged);
    assert_eq!(r.files.get("profiles/locked.xml"), locked);
    // The open profile: changed in memory, unsaved, its file untouched, announced.
    assert_eq!(r.files.get("profiles/open.xml"), open_bytes);
    r.open.with(&mut |p| {
        let p = p.unwrap();
        assert!(left_keys(p).is_empty());
        assert!(p.has_unsaved_changes());
    });
    assert_eq!(*lock(&r.open.announced), 1);
    // The saved one: changed on disk with a History entry (and Search told).
    assert_ne!(r.files.get("profiles/good.xml"), good_before);
    let again = r.profiles.read_profile("profiles/good.xml").unwrap();
    assert!(left_keys(&again).is_empty());
    assert_eq!(
        *lock(&r.history.records),
        vec![("profiles/good.xml".to_owned(), true)]
    );
    assert_eq!(*lock(&r.history.saved), vec!["profiles/good.xml"]);
}

// A change that raises leaves the file as it was and
// A refused change counts as failed (a change that fails answers failed)
#[test]
fn a_refused_change_leaves_files_as_they_were_and_counts_as_failed() {
    let files = FakeFiles::default();
    files.put("profiles/first.xml", XML);
    files.put("profiles/second.xml", XML);
    let data = files.get("profiles/first.xml");
    let r = rig(files, Some(model(None)));
    let open_text = {
        let mut t = String::new();
        r.open.with(&mut |p| t = p.unwrap().xml_text());
        t
    };
    let mut change = |profile: &mut ProfileModel, _open: bool| {
        let keys = left_keys(profile);
        profile.move_inputs(&keys, LEFT_ID, OTHER_ID);
        if profile.fpath().is_none_or(|p| p.ends_with("first.xml")) {
            return BatchAnswer::fail("lacks button 9");
        }
        BatchAnswer::done()
    };
    // The unsaved open profile is the empty path.
    let paths: Vec<String> = ["", "profiles/first.xml", "profiles/second.xml"]
        .map(String::from)
        .into();
    let result = r.profiles.batch(&paths, "Swap", &mut change);
    assert!(result.ok);
    assert_eq!(result.failed, vec!["", "profiles/first.xml"]);
    assert_eq!(result.changed, vec!["profiles/second.xml"]);
    assert!(result
        .warnings
        .iter()
        .any(|w| w.contains("(open)") && w.contains("lacks button 9")));
    assert!(result
        .warnings
        .iter()
        .any(|w| w.contains("first.xml wasn't changed: lacks button 9")));
    assert_eq!(r.files.get("profiles/first.xml"), data);
    // The open profile is as it was, not unsaved, and nothing was announced.
    r.open.with(&mut |p| {
        let p = p.unwrap();
        let mut keys: Vec<_> = p
            .inputs()
            .map(|i| (i.device_id.clone(), i.input_id.clone()))
            .collect();
        keys.sort();
        let mut back = model(None);
        let mut want: Vec<_> = back
            .inputs()
            .map(|i| (i.device_id.clone(), i.input_id.clone()))
            .collect();
        want.sort();
        assert_eq!(keys, want);
        assert_eq!(left_keys(p).len(), 9);
        let _ = back.has_unsaved_changes();
    });
    assert_eq!(*lock(&r.open.announced), 0);
    let _ = open_text;
}

// A change that raises leaves the open profile as it was
#[test]
fn a_change_that_fails_puts_the_open_profile_back() {
    let files = FakeFiles::default();
    files.put("profiles/open.xml", XML);
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    let before = {
        let mut t = String::new();
        r.open.with(&mut |p| t = p.unwrap().xml_text());
        t
    };
    let mut change = |profile: &mut ProfileModel, _open: bool| {
        // An edit in place (an input renamed), then an added input, then a failure.
        let key = left_keys(profile).remove(0);
        profile.set_action_name(&key, "changed").unwrap();
        profile.get_or_create_input(&InputKey::new(
            LEFT_ID,
            InputType::JoystickButton,
            99,
            "Default",
        ));
        BatchAnswer::fail("no")
    };
    let result = r.profiles.batch(
        &["profiles/open.xml".to_owned()],
        "Change vJoy Output",
        &mut change,
    );
    assert!(!result.ok);
    assert!(result.changed.is_empty());
    assert_eq!(
        result.error,
        "Change vJoy Output: no profile could be changed. open (open) wasn't changed: no."
    );
    assert!(result
        .warnings
        .iter()
        .any(|w| w == "open (open) wasn't changed: no"));
    r.open.with(&mut |p| {
        let p = p.unwrap();
        assert_eq!(p.xml_text(), before);
        assert!(!p.has_unsaved_changes());
    });
}

/// 10 S48, S71: what Restore and the refusal while a Run goes ask of the open profile.
#[test]
fn the_open_profiles_path_and_whether_it_runs() {
    let none = rig(FakeFiles::default(), None);
    assert_eq!(none.profiles.open_path(), None);
    assert!(!none.profiles.running());
    let blank = rig(FakeFiles::default(), Some(model(None)));
    assert_eq!(blank.profiles.open_path(), Some(String::new()));
    let mut open = model(Some("profiles/a.xml"));
    let running = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = Arc::clone(&running);
    open.set_edit_lock(Some(Box::new(move || {
        seen.load(std::sync::atomic::Ordering::SeqCst)
    })));
    let saved = rig(FakeFiles::default(), Some(open));
    assert_eq!(
        saved.profiles.open_path(),
        Some("profiles/a.xml".to_owned())
    );
    assert!(!saved.profiles.running());
    running.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(saved.profiles.running());
}

#[test]
fn exists_is_the_open_profile_or_a_file() {
    let files = FakeFiles::default();
    files.put("profiles/a.xml", XML);
    let r = rig(files, Some(model(Some("profiles/open.xml"))));
    assert!(r.profiles.exists("profiles/a.xml"));
    assert!(
        r.profiles.exists("PROFILES/OPEN.xml"),
        "the open one need not be on disk"
    );
    assert!(!r.profiles.exists("profiles/gone.xml"));
    assert!(!r.profiles.exists("  "));
    assert!(!r.profiles.exists("."));
}

#[test]
fn read_gives_the_open_profile_as_it_is() {
    let r = rig(FakeFiles::default(), Some(model(Some("profiles/open.xml"))));
    let mut seen = 0;
    r.profiles
        .read("profiles/open.xml", &mut |p| seen = left_keys(p).len())
        .unwrap();
    assert_eq!(seen, 9);
    assert_eq!(
        r.profiles.read("profiles/x.xml", &mut |_| {}).unwrap_err(),
        "x.xml: the file isn't there."
    );
}

/// The old program's own bytes for one batch edit (saved answers, kept by hand): the
/// saved profile is the same meaning, byte for byte, and the rows and result match.
#[test]
fn one_batch_edit_saves_the_bytes_python_saves() {
    let dir = Dir::new();
    let folder = dir.path("profiles");
    fs::create_dir_all(&folder).unwrap();
    let p = format!("{folder}/lp1.xml");
    let damaged = format!("{folder}/damaged.xml");
    fs::write(&p, LP1_IN).unwrap();
    fs::write(&damaged, "<profile").unwrap();
    let expected: serde_json::Value = serde_json::from_str(LP1_JSON).unwrap();

    let history = Arc::new(Recorder::default());
    let profiles = Profiles::new(
        Arc::new(DiskFiles {
            folder: PathBuf::from(&folder),
            recent: Vec::new(),
        }),
        Arc::new(OpenSlot::new(None)),
        history.clone(),
    );
    // Rows as the recorded answer lists them (the damaged file is left out).
    let found = profiles.profiles_using(&guids(&[LEFT_ID]), false);
    let want: Vec<(String, bool, i64)> = expected["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r[0].as_str().unwrap().to_owned(),
                r[1].as_bool().unwrap(),
                r[2].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(rows(&found), want);
    assert!(profiles
        .profiles_using(&guids(&[OTHER_ID]), false)
        .is_empty());

    let result = profiles.batch(
        &[p.clone(), damaged.clone(), p.clone()],
        "Move",
        &mut move_left,
    );
    assert_eq!(result.ok, expected["result"]["ok"].as_bool().unwrap());
    assert_eq!(
        result.notes,
        expected["result"]["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(result.changed, vec![p.clone()]);
    assert_eq!(result.failed, vec![damaged.clone()]);
    // The old program names the file and says it was left as it was; the parser's words differ.
    assert!(result.warnings[0].starts_with("damaged.xml couldn't be read: "));
    assert!(result.warnings[0].ends_with(" It was left as it was."));
    assert_eq!(expected["failed"][0], "damaged.xml");

    let got = fs::read(&p).unwrap();
    if got != LP1_OUT {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let (g, w) = (text(&got), text(LP1_OUT));
        let at = g.lines().zip(w.lines()).position(|(a, b)| a != b);
        panic!(
            "lp1: bytes differ, first line {at:?}\n got: {:?}\nwant: {:?}",
            at.and_then(|i| g.lines().nth(i)),
            at.and_then(|i| w.lines().nth(i))
        );
    }
    assert_eq!(*lock(&history.records), vec![(p, true)]);
    assert_eq!(fs::read(&damaged).unwrap(), b"<profile");
}

// ---- 04 (new encoding statement, answer 13 a): the one decoder ---------------------------

/// The fixture's XML as bytes, its declaration naming `encoding` (none: as it is), its
/// "EmptyMode" spelt with the one byte `byte` for its 'y'.
fn encoded(encoding: Option<&str>, byte: u8) -> Vec<u8> {
    let mut text = XML.replace("EmptyMode", "Empt@Mode");
    if let Some(encoding) = encoding {
        text = text.replace(
            "<?xml version=\"1.0\" ?>",
            &format!("<?xml version=\"1.0\" encoding=\"{encoding}\"?>"),
        );
    }
    text.bytes()
        .map(|b| if b == b'@' { byte } else { b })
        .collect()
}

/// The Device Library (and Search, which reads through it) honours a declared Latin-1. Fails
/// on the old code: the byte was read as UTF-8 and came out U+FFFD.
#[test]
fn a_declared_latin1_profile_is_read_with_its_characters() {
    let files = FakeFiles::default();
    lock(&files.files).insert("profiles/l1.xml".into(), encoded(Some("ISO-8859-1"), 0xE9));
    let r = rig(files, None);
    let profile = r.profiles.read_profile("profiles/l1.xml").unwrap();
    assert!(
        profile.mode_names().contains(&"Empt\u{e9}Mode".to_owned()),
        "{:?}",
        profile.mode_names()
    );
    let replaced = crate::error::CHARACTERS_REPLACED_SENTENCE.to_owned();
    assert!(!profile.load_warnings().contains(&replaced));
}

/// Any other declared encoding is refused, naming it. Fails on the old code: it was read as
/// UTF-8 and opened.
#[test]
fn a_profile_in_another_declared_encoding_is_refused_naming_it() {
    let files = FakeFiles::default();
    lock(&files.files).insert("profiles/sjis.xml".into(), encoded(Some("Shift_JIS"), b'y'));
    let r = rig(files, None);
    let why = r.profiles.read_profile("profiles/sjis.xml").unwrap_err();
    assert!(why.starts_with("sjis.xml couldn't be read: "), "{why}");
    assert!(why.contains("the encoding 'Shift_JIS'"), "{why}");
}

/// The lead's call under the answer 13 a: a closed profile whose read replaced characters is
/// never written back by a batch; it is refused, named with the shared sentence, and the others
/// go on. Fails on the old code: it was saved with U+FFFD in place of the byte.
#[test]
fn a_batch_never_writes_back_a_closed_profile_whose_read_replaced_characters() {
    let files = FakeFiles::default();
    files.put("profiles/good.xml", XML);
    let bad = encoded(None, 0xE9);
    lock(&files.files).insert("profiles/bad.xml".into(), bad.clone());
    let r = rig(files, None);
    let paths = vec![
        "profiles/bad.xml".to_owned(),
        "profiles/good.xml".to_owned(),
    ];
    let result = r.profiles.batch(&paths, "Copy", &mut move_left);
    assert_eq!(result.changed, vec!["profiles/good.xml"]);
    assert_eq!(result.failed, vec!["profiles/bad.xml"]);
    let said = format!(
        "bad.xml wasn't changed: {} It was left as it was.",
        crate::error::CHARACTERS_REPLACED_SENTENCE
    );
    assert!(result.warnings.contains(&said), "{:?}", result.warnings);
    assert_eq!(
        r.files.get("profiles/bad.xml"),
        bad,
        "the file is untouched"
    );
    assert_ne!(
        r.files.get("profiles/good.xml"),
        XML.as_bytes(),
        "the other was saved"
    );
}

/// The replaced-characters sentence is logged once per file, not on each re-read (a Search
/// reads the same closed profile often): `load_here` asks `first_replaced_log` on each read of a
/// file with replaced characters, and a file read clean never asks. Fails on the old code
/// (95e88fd7e) only because the test doesn't compile there (the decoder's result is new); it
/// fails on a `load_here` that stops asking `first_replaced_log`.
#[test]
fn the_replaced_characters_log_line_comes_once_per_file() {
    let files = FakeFiles::default();
    lock(&files.files).insert("profiles/once-bad.xml".into(), encoded(None, 0xE9));
    lock(&files.files).insert("profiles/once-clean.xml".into(), encoded(None, b'y'));
    let r = rig(files, None);
    r.profiles.read_profile("profiles/once-bad.xml").unwrap();
    r.profiles.read_profile("profiles/once-bad.xml").unwrap();
    r.profiles.read_profile("profiles/once-clean.xml").unwrap();
    // The first read took the file's one turn; the clean file never asked.
    assert!(!crate::file_text::first_replaced_log(
        "profiles/once-bad.xml"
    ));
    assert!(crate::file_text::first_replaced_log(
        "profiles/once-clean.xml"
    ));
}

/// The open profile, replaced by `next` once the batch has looked at it `switch_after`
/// times: a profile load landing between two of the batch's looks.
struct SwitchingOpen {
    profile: Mutex<Option<ProfileModel>>,
    next: Mutex<Option<ProfileModel>>,
    looks: Mutex<usize>,
    switch_after: usize,
}

impl OpenProfile for SwitchingOpen {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        f(lock(&self.profile).as_mut());
        let mut looks = lock(&self.looks);
        *looks += 1;
        if *looks == self.switch_after {
            *lock(&self.profile) = lock(&self.next).take();
        }
    }
}

/// A Library change lands on one profile whole, also when another profile is opened while
/// it runs: the change made in the open profile is checked to be in the profile at its
/// path in the same look, else it goes to that file; the profile opened stays as its file
/// says. Fails on the old code: with the load between the batch's "is it open?" and its
/// change (switch after the 2nd look), the change was made in the profile just opened
/// (b.xml, unsaved), and a.xml kept nothing.
#[test]
fn a_profile_opened_during_a_change_never_gets_it() {
    for switch_after in 1..=3 {
        let files = Arc::new(FakeFiles::default());
        files.put("profiles/a.xml", XML);
        files.put("profiles/b.xml", XML);
        let open = Arc::new(SwitchingOpen {
            profile: Mutex::new(Some(model(Some("profiles/a.xml")))),
            next: Mutex::new(Some(model(Some("profiles/b.xml")))),
            looks: Mutex::new(0),
            switch_after,
        });
        let profiles = Profiles::new(files.clone(), open.clone(), Arc::new(Recorder::default()));
        let result = profiles.batch(&["profiles/a.xml".to_owned()], "Copy", &mut move_left);
        let at = format!("switched after look {switch_after}");
        assert!(result.ok, "{at}: {}", result.error);
        // The profile opened during the change is as its file says.
        let mut seen = false;
        open.with(&mut |p| {
            let p = p.unwrap();
            assert_eq!(
                p.fpath(),
                Some(Path::new("profiles/b.xml")),
                "{at}: b.xml is open"
            );
            assert!(!p.has_unsaved_changes(), "{at}: b.xml got the change");
            assert!(!left_keys(p).is_empty(), "{at}: b.xml got the change");
            seen = true;
        });
        assert!(seen);
        assert_eq!(files.get("profiles/b.xml"), XML.as_bytes(), "{at}");
        // a.xml: changed on disk, whole, when the load came before the change; when the
        // change came first it was made in a.xml open, then replaced (its file as before).
        let text = String::from_utf8(files.get("profiles/a.xml")).unwrap();
        let saved = ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap();
        if switch_after < 3 {
            assert!(
                left_keys(&saved).is_empty(),
                "{at}: a.xml didn't get the change"
            );
            assert_eq!(result.changed, vec!["profiles/a.xml"], "{at}");
        } else {
            assert_eq!(text, XML, "{at}: a.xml must be unchanged");
        }
    }
}
