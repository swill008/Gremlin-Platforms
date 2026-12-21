// SPDX-License-Identifier: GPL-3.0-only

//! Tests: LIB-BG-PACKS (10 section 6): pack file work runs while the event loop turns.

use super::*;

/// The Library's folder with each `.gmap` write noting the thread it ran on and waiting
/// (bounded) for the event loop's probe to turn (a slow disk).
struct SlowPacks {
    inner: DiskFs,
    release: Arc<crate::sync::Event>,
    packs_on: Arc<Mutex<Vec<std::thread::ThreadId>>>,
}

impl LibraryFs for SlowPacks {
    fn read(&self, rel: &str) -> io::Result<Option<Vec<u8>>> {
        self.inner.read(rel)
    }
    fn write(&self, rel: &str, data: &[u8]) -> io::Result<()> {
        if rel.ends_with(GMAP_EXT) {
            lock(&self.packs_on).push(std::thread::current().id());
            // Bounded: when nothing turns the event loop meanwhile, the write goes on.
            self.release.wait_timeout(Duration::from_secs(2));
        }
        self.inner.write(rel, data)
    }
    fn remove_file(&self, rel: &str) -> io::Result<()> {
        self.inner.remove_file(rel)
    }
    fn exists(&self, rel: &str) -> bool {
        self.inner.exists(rel)
    }
    fn size(&self, rel: &str) -> u64 {
        self.inner.size(rel)
    }
    fn dirs(&self) -> Vec<String> {
        self.inner.dirs()
    }
    fn files_below(&self, dir: &str) -> Vec<String> {
        self.inner.files_below(dir)
    }
    fn remove_dir_if_empty(&self, dir: &str) {
        self.inner.remove_dir_if_empty(dir);
    }
    fn display(&self, rel: &str) -> String {
        self.inner.display(rel)
    }
}

struct Pumped<T> {
    out: T,
    /// Event-loop turns while the change ran (each read the list, as a refresh does).
    turns: u32,
    /// The thread the change was called on (the one that turns the loop).
    caller: std::thread::ThreadId,
}

/// Runs `change` on a thread of its own that has the event-loop pump installed, inside
/// responsive() (the Device Library window's change on the Qt thread). Each turn of the
/// loop reads the list (`devices()`, which takes the Library's lock: a list refresh or a
/// plan timer) and lets a waiting pack write go on. Bounded: a change that hangs (a turn
/// waiting for the lock its own thread holds) fails the test after 20 s.
fn pumped<T: Send + 'static>(
    lib: Arc<Library>,
    release: Arc<crate::sync::Event>,
    change: impl FnOnce(&Library) -> T + Send + 'static,
) -> Pumped<T> {
    use crate::library_profiles::{responsive_enter, responsive_exit, set_pump, PUMP_TESTS};
    let _turn = lock(&PUMP_TESTS);
    let (tx, rx) = std::sync::mpsc::channel();
    crate::threads::start(
        "Pump test change",
        move || {
            let turns = Arc::new(AtomicU32::new(0));
            let (refresh, counted) = (Arc::clone(&lib), Arc::clone(&turns));
            set_pump(Some(Arc::new(move || {
                let _ = refresh.devices();
                counted.fetch_add(1, Ordering::SeqCst);
                release.set();
                true
            })));
            responsive_enter();
            let out = change(&lib);
            responsive_exit();
            set_pump(None);
            let _ = tx.send(Pumped {
                out,
                turns: turns.load(Ordering::SeqCst),
                caller: std::thread::current().id(),
            });
        },
        None,
    )
    .expect("the change's thread starts");
    rx.recv_timeout(Duration::from_secs(20))
        .expect("the change hung: a turn of the event loop waited for the Library's lock")
}

/// A Library over `dir` whose pack writes are [`SlowPacks`].
fn slow_library(
    dir: &Dir,
) -> (
    Arc<Library>,
    Arc<crate::sync::Event>,
    Arc<Mutex<Vec<std::thread::ThreadId>>>,
) {
    let release = Arc::new(crate::sync::Event::new());
    let packs_on = Arc::new(Mutex::new(Vec::new()));
    let lib = Library::new(
        Box::new(SlowPacks {
            inner: DiskFs::new(dir.0.clone()),
            release: Arc::clone(&release),
            packs_on: Arc::clone(&packs_on),
        }),
        Box::new(FakeEnv(Arc::new(Mutex::new(EnvState::default())))),
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(START),
            Duration::ZERO,
        )) as Arc<dyn Clock>,
    )
    .with_offset(UtcOffset::UTC);
    (Arc::new(lib), release, packs_on)
}

// LIB-BG-PACKS (F-PACKBG, 2026-12-13; 10 section 6): Save to Device Library and Import
// Device write the new `.gmap` and read it back on a program thread while the calling
// thread turns its event loop, and a turn that reads the list does not wait for the
// change. The old code wrote inline while it held the Library's lock: the loop never
// turned (turns 0) and every pack write ran on the calling thread.
#[test]
fn a_pack_save_and_import_write_off_the_calling_thread_while_the_loop_turns() {
    let dir = Dir::new();
    let (lib, release, packs_on) = slow_library(&dir);

    let saved = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
        lib.keep_setups(
            NAME,
            GUID,
            &[draft("Mine", "user", true, "")],
            false,
            "Saved",
        )
    });
    assert!(saved.out.ok, "{}", saved.out.error);
    assert_eq!(saved.out.setups.len(), 1);
    assert!(
        saved.turns >= 1,
        "the event loop didn't turn while the pack was written"
    );
    {
        let on = lock(&packs_on);
        assert_eq!(on.len(), 1, "one pack written");
        assert!(
            on.iter().all(|t| *t != saved.caller),
            "the pack was written on the calling thread"
        );
    }
    lock(&packs_on).clear();
    release.clear();

    let imported = pumped(Arc::clone(&lib), Arc::clone(&release), |lib| {
        lib.import_pack("shared.gmap", "shared", GMAP, &ImportTexts::default())
    });
    assert!(imported.out.ok, "{}", imported.out.error);
    assert_eq!(imported.out.setups.len(), 1);
    assert!(
        imported.turns >= 1,
        "the event loop didn't turn while the pack was written"
    );
    let on = lock(&packs_on).clone();
    assert_eq!(on.len(), 1, "one pack written");
    assert!(
        on.iter().all(|t| *t != imported.caller),
        "the pack was written on the calling thread"
    );
    // Both are in the list, read back.
    let setups: usize = lib.devices().iter().map(|d| d.setups.len()).sum();
    assert_eq!(setups, 2);
}

// LIB-BG-PACKS (F-PACKBG; 10 S36, section 6): Move...'s copy of the Library folder runs on a
// program thread while the calling thread turns its event loop (each turn reading the
// list), and the folder is switched. The old code copied inline: the loop never turned.
#[test]
fn move_copies_the_library_off_the_calling_thread_while_the_loop_turns() {
    let dir = Dir::new();
    let (lib, release, _) = slow_library(&dir);
    release.set();
    // Enough packs that the copy outlasts the first look at it.
    for n in 0..40 {
        let kept = [draft(&format!("Set {n}"), "user", true, "")];
        let out = lib.keep_setups(NAME, GUID, &kept, false, "Saved");
        assert!(out.ok, "{}", out.error);
    }
    let root = LibraryRoot::new(dir.0.clone());
    let target = dir.0.with_file_name(format!(
        "{}-moved",
        dir.0.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&target);
    let (to, shared_root) = (target.clone(), root.clone());
    let moved = pumped(Arc::clone(&lib), release, move |lib| {
        lib.move_to(&shared_root, &to, &|_: &Path| Ok(()))
    });
    assert!(moved.out.is_ok(), "{:?}", moved.out);
    assert!(
        moved.turns >= 1,
        "the event loop didn't turn while the Library was copied"
    );
    assert_eq!(root.get(), target);
    assert!(target.join(LIST_NAME).is_file());
    let _ = std::fs::remove_dir_all(&target);
}
