// SPDX-License-Identifier: GPL-3.0-only

//! What a save reads, checks and writes (01 S212, S240; 13 S93): the checked zip, the window thread's
//! part of a save, and `support.bundle`'s save.

use super::*;

/// 01 S240, S254 (DIAG-FIX4, decided by the lead): a plain save (no countdown) checks the zip it
/// writes too, on its worker, telling its progress, so the box and the result line describe what
/// the zip holds (Running now read for the zip included), not the dialog's earlier check. Fails
/// on the old code: only a trace-first save was checked; a plain save brought back no check.
#[test]
fn every_save_checks_the_zip_it_writes() {
    let base = fresh("plaincheck");
    std::fs::write(
        base.join("logs").join("system.log"),
        "started; mail pilot@example.net\n",
    )
    .expect("log");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut tree = Tree::waiting(b.parts());
    tree.set_listing(b.list()());
    let plain = Selection::of(&tree, "", None);
    assert!(plain.trace_since.is_none(), "no countdown");
    let dest = base.join("out").join("plain.zip");
    let told = std::sync::Mutex::new(Vec::new());
    let saved = b
        .save_selected(
            b.collect_parts(&plain).expect("a plan"),
            &dest.display().to_string(),
            Box::new(|| {}),
            &|done, total, file| {
                told.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((done, total, file.to_owned()));
            },
        )
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    let check = saved.check.clone().expect("a plain save is checked too");
    assert_eq!(
        check.counts.iter().find(|(k, _)| *k == "Email address"),
        Some(&("Email address", 1)),
        "{check:?}"
    );
    assert!(
        saved.line().ends_with(&format!("{}.", check.check_title())),
        "{}",
        saved.line()
    );
    let told = told.into_inner().unwrap_or_else(|e| e.into_inner());
    assert!(
        told.iter().any(|(_, _, file)| file == "logs/system.log"),
        "the check tells its progress: {told:?}"
    );
}

/// The program's facts of [`Facts`] with a module, a device export, a History file, a window
/// picture and the Windows errors, noting every read the backend asks for. A file is read only
/// through a path or a list these give, so a part of a save that asks none of them reads no file.
pub(super) struct Noted {
    pub(super) facts: Facts,
    pub(super) asked: std::sync::Mutex<Vec<(&'static str, std::thread::ThreadId)>>,
}

impl Noted {
    fn note(&self, what: &'static str) {
        self.asked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((what, std::thread::current().id()));
    }

    /// What was asked since the last take, in order, with the thread that asked.
    pub(super) fn take_on(&self) -> Vec<(&'static str, std::thread::ThreadId)> {
        std::mem::take(&mut *self.asked.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub(super) fn take(&self) -> Vec<&'static str> {
        self.take_on().into_iter().map(|(what, _)| what).collect()
    }
}

impl DiagSource for Noted {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        self.note("logs_dir");
        self.facts.logs_dir()
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        self.note("settings_path");
        self.facts.settings_path()
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        self.note("tester_dir");
        self.facts.tester_dir()
    }
    fn devices(&self) -> Value {
        self.note("devices");
        self.facts.devices()
    }
    fn versions(&self) -> Value {
        self.note("versions");
        self.facts.versions()
    }
    fn profile(&self) -> Option<ProfileFacts> {
        self.note("profile");
        self.facts.profile()
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.note("window_state");
        self.facts.window_state()
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        self.note("recent_lines");
        self.facts.recent_lines()
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        self.note("snapshot_text");
        self.facts.snapshot_text()
    }
    fn log_exception(&self, text: &str) {
        self.facts.log_exception(text);
    }
    fn doctor_text(&self, _scope: gremlin_core::doctor::Scope) -> Option<String> {
        self.note("doctor_text");
        None
    }
    fn folders(&self) -> Vec<diagnostics::Folder> {
        self.note("folders");
        Vec::new()
    }
    fn module_files(&self) -> Vec<(String, String)> {
        self.note("module_files");
        vec![("Stick".to_owned(), "{\"name\": \"Stick\"}".to_owned())]
    }
    fn device_exports(&self) -> Vec<diagnostics::Item> {
        self.note("device_exports");
        vec![("Stick".to_owned(), Ok(b"GMAP".to_vec()))]
    }
    fn history_files(&self) -> Vec<(String, String)> {
        self.note("history_files");
        vec![("a.jsonl".to_owned(), "{}\n".to_owned())]
    }
    fn vjoy_report(&self) -> String {
        self.note("vjoy_report");
        String::new()
    }
    fn window_count(&self) -> usize {
        self.note("window_count");
        1
    }
    fn window_screenshots(&self) -> Vec<diagnostics::Item> {
        self.note("window_screenshots");
        vec![("Main".to_owned(), Ok(b"PNG".to_vec()))]
    }
    fn running_now(&self) -> Vec<gremlin_os_win::diagnostics::RunningSection> {
        self.note("running_now");
        Vec::new()
    }
    fn windows_errors(
        &self,
        _scrub: &dyn Fn(&str) -> String,
    ) -> Result<Vec<gremlin_os_win::event_extract::EventEntry>, String> {
        self.note("windows_errors");
        Ok(Vec::new())
    }
}

/// 01 S212 (the user's answer 4 a, 2026-12-23): Save's part on the window's thread reads only the
/// window state (the one fact only that thread may read); no file, no device export, no History
/// or module file, no Windows Event Log and no window picture. The save worker gathers every
/// selected part and the zip holds them. Fails on the old code: the dialog's collect ran on the
/// window's thread and asked for all of them there.
#[test]
fn the_window_threads_part_of_a_save_reads_no_file_and_no_event_log() {
    let base = fresh("windowpart");
    std::fs::write(base.join("logs").join("system.log"), "started\n").expect("log");
    let facts = Arc::new(Noted {
        facts: Facts {
            base: base.clone(),
            profile: None,
        },
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let b = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc {
            qt_desktop: String::new(),
            userprofile: "C:\\Users\\Zed".to_owned(),
        }),
        clock(),
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    let pair = |part: &str, name: &str| (part.to_owned(), name.to_owned());
    let selection = Selection {
        files: vec![
            pair("logs", "logs/system.log"),
            pair("logs", "running-now.txt"),
            pair("modules", "modules/Stick/module.json"),
            pair("exports", "exports/Stick.gmap"),
            pair("history", "history/a.jsonl"),
            pair("screenshots", diagnostics::SHOTS_ROW),
            pair("windows-errors", "windows-errors.txt"),
        ],
        listed_at: vec![(
            "logs/system.log".to_owned(),
            gremlin_core::clock::program().now(),
        )],
        description: "It stops.".to_owned(),
        trace_since: None,
    };
    let order = b.collect_parts(&selection).expect("an order");
    assert_eq!(
        facts.take(),
        vec!["window_state"],
        "the window's thread read more than the window state"
    );
    let dest = base.join("out").join("worker.zip");
    // The save worker: another thread than the window's (this test's).
    let window = std::thread::current().id();
    let saved = std::thread::scope(|scope| {
        scope
            .spawn(|| save_quietly(&b, order, &dest))
            .join()
            .expect("the worker")
    });
    assert!(saved.ok, "{}", saved.message);
    let asked_on = facts.take_on();
    assert!(
        asked_on.iter().all(|(_, thread)| *thread != window),
        "every read of the save ran on the worker: {asked_on:?}"
    );
    let asked: Vec<&str> = asked_on.iter().map(|(what, _)| *what).collect();
    // Running now is the last read of the gather (tracing is put back after it, 01 S213).
    let running = asked
        .iter()
        .position(|what| *what == "running_now")
        .expect("Running now was read");
    for part in [
        "module_files",
        "device_exports",
        "history_files",
        "windows_errors",
        "window_screenshots",
    ] {
        let at = asked.iter().rposition(|what| *what == part);
        assert!(
            at.is_some_and(|at| at < running),
            "{part} before Running now: {asked:?}"
        );
    }
    for read in [
        "logs_dir",
        "module_files",
        "device_exports",
        "history_files",
        "windows_errors",
        "window_screenshots",
        "running_now",
    ] {
        assert!(
            asked.contains(&read),
            "{read} on the save worker: {asked:?}"
        );
    }
    assert!(
        !asked.contains(&"window_state"),
        "the window state is the window's thread's: {asked:?}"
    );
    let names = zip_names(&dest);
    for name in [
        "logs/system.log",
        "modules/Stick/module.json",
        "exports/Stick.gmap",
        "history/a.jsonl",
        "screenshots/Main.png",
        "windows-errors.txt",
    ] {
        assert!(names.contains(&name.to_owned()), "{name}: {names:?}");
    }
}

/// 01 S240 (DIAG-FIX3-LEFT 5): a save writes the very texts it checked. Here the log gains a
/// line with an email address right after the save's check has read it (the check's progress
/// is told then): the zip holds the log as checked, so the new line is not in it unchecked, and
/// the box's check describes the zip. Fails on the old code: the save checked the files, then
/// the zip read them again, so the line went into the zip and the check never saw it.
#[test]
fn a_save_writes_the_very_texts_it_checked() {
    let base = fresh("readonce");
    let log = base.join("logs").join("system.log");
    std::fs::write(&log, "started\n").expect("log");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let selection = Selection {
        files: vec![("logs".to_owned(), "logs/system.log".to_owned())],
        ..Selection::default()
    };
    let dest = base.join("out").join("once.zip");
    let grown = std::sync::atomic::AtomicBool::new(false);
    let saved = b
        .save_selected(
            b.collect_parts(&selection).expect("an order"),
            &dest.display().to_string(),
            Box::new(|| {}),
            &|done, total, file| {
                let after_the_log = file == "logs/system.log" && done == total && total > 0;
                if after_the_log && !grown.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    let mut f = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&log)
                        .expect("the log");
                    std::io::Write::write_all(&mut f, b"mail pilot@example.net\n").expect("grow");
                }
            },
        )
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert!(
        grown.load(std::sync::atomic::Ordering::SeqCst),
        "the log grew during the save"
    );
    let entries = zip_entries(&dest, &base);
    let text = entries
        .iter()
        .find(|e| e["name"] == "logs/system.log")
        .map(|e| s(&e["text"]))
        .expect("the log is in the zip");
    assert_eq!(text, "started\n", "the zip holds the log as checked");
    let check = saved.check.expect("checked");
    assert_eq!(check.lines, 0, "{check:?}");
}

/// 01 S240, 13 S93 (DIAG-FIX3-LEFT 7): `support.bundle`'s save lists every entry the zip was
/// written with (the .gmap exports and window pictures too) and counts what is in the texts it
/// wrote, never the matched text. Fails on the old code: `save_bundle` did not exist, and the
/// call counted and listed the files before the write read them again.
#[test]
fn a_bundle_save_lists_and_counts_what_it_wrote() {
    let base = fresh("bundlesave");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    let mut plan = plan_of(bundle_plan(&b, false).expect("a plan"));
    plan.exports = vec![("Stick".to_owned(), Ok(vec![1, 2, 3]))];
    plan.screenshots = vec![("Main".to_owned(), Ok(vec![4]))];
    std::fs::write(
        base.join("logs").join("system.log"),
        "started; mail pilot@example.net\n",
    )
    .expect("log");
    let dest = base.join("out").join("bundle.zip");
    std::fs::create_dir_all(dest.parent().expect("folder")).expect("folder");
    let saved = b
        .save_bundle(Box::new(plan), &dest.display().to_string())
        .expect("a result");
    assert!(saved.ok, "{}", saved.message);
    assert_eq!(
        saved.files,
        zip_names(&dest),
        "the list is the zip's entries"
    );
    assert!(
        saved.files.contains(&"exports/Stick.gmap".to_owned()),
        "{:?}",
        saved.files
    );
    assert!(
        saved.files.contains(&"screenshots/Main.png".to_owned()),
        "{:?}",
        saved.files
    );
    assert_eq!(saved.privacy["counts"]["email"], 1, "{}", saved.privacy);
    let shown = saved.privacy.to_string();
    assert!(
        !shown.contains("example.net"),
        "never the matched text: {shown}"
    );
}

/// A plan another program made answers nothing, so the call reports the failure text.
#[test]
fn a_bundle_save_of_another_plan_saves_nothing() {
    let base = fresh("bundlealien");
    let b = backend(&base, None, "", "C:\\Users\\Zed");
    assert!(b.save_bundle(Box::new(5_u8), "x.zip").is_none());
}
