// SPDX-License-Identifier: GPL-3.0-only

//! Frame names from the symbol files (13 S154). Every case fails on the old code, where it does
//! not compile: `symbol_names` did not exist and no frame was ever named from a .pdb.

use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::sync::Event;

use super::*;
use crate::stall_report::{self, ExportCache};

/// Parks the calling thread in this function until `stop` is set, so this function's frame is
/// on the thread's sampled stack.
#[inline(never)]
fn park_here_for_the_symbol_names_test(ready: &Sender<u32>, stop: &Event) {
    let _ = ready.send(stall_report::current_thread_id());
    stop.wait_timeout(Duration::from_secs(20));
    let _ = std::hint::black_box(ready);
}

/// One sample of a thread parked in [`park_here_for_the_symbol_names_test`], taken the way
/// `program.stacks` takes it.
fn sampled_frames_of_a_parked_thread() -> Vec<String> {
    let (ready, id) = mpsc::channel();
    let stop = Arc::new(Event::new());
    let parked = Arc::clone(&stop);
    let thread = std::thread::Builder::new()
        .name("symbol-names-parked".to_owned())
        .spawn(move || park_here_for_the_symbol_names_test(&ready, &parked))
        .unwrap();
    let os_id = id.recv_timeout(Duration::from_secs(5)).unwrap();
    let frames = stall_report::sample_native_stack(os_id, &mut ExportCache::new());
    stop.set();
    thread.join().unwrap();
    frames.unwrap()
}

fn exe_file_name() -> String {
    let exe = std::env::current_exe().unwrap();
    exe.file_name().unwrap().to_string_lossy().into_owned()
}

/// dbghelp's process-wide options, read under the walk lock (another test's naming holds it
/// while its own options are set).
fn dbghelp_options() -> u32 {
    let _walk = lock(&WALK_LOCK);
    // SAFETY: only reads the options; no dbghelp call runs while the walk lock is held.
    unsafe { SymGetOptions() }
}

fn folder(tag: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("gremlin_symbol_names_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn a_module_offset_frame_is_read_and_every_other_frame_is_not() {
    assert_eq!(
        module_offset("gremlin_app.exe+0x1a2b"),
        Some(("gremlin_app.exe", 0x1a2b))
    );
    assert_eq!(
        module_offset("Qt6Core.DLL+0xFF0"),
        Some(("Qt6Core.DLL", 0xff0))
    );
    for frame in [
        "ntdll.dll!NtWaitForSingleObject+0x14",
        "0x7ff612340000",
        "gremlin_app.exe+0x1a2b  gremlin_app::run+0x2b (src\\run.rs:12)",
        "..\\gremlin_app.exe+0x10",
        "C:gremlin_app.exe+0x10",
        "gremlin_app.exe+0x",
        "gremlin_app.exe+0xzz",
        "notes.txt+0x10",
        ".exe+0x10",
    ] {
        assert_eq!(module_offset(frame), None, "{frame}");
    }
}

#[test]
fn a_named_frame_reads_like_the_resolve_freeze_script_prints_it() {
    let name = symbol_text("gremlin_app::run", 0x2b, Some(("src\\run.rs", 12)));
    assert_eq!(name, "gremlin_app::run+0x2b (src\\run.rs:12)");
    assert_eq!(
        named_frame("gremlin_app.exe+0x1a2b", &name),
        "gremlin_app.exe+0x1a2b  gremlin_app::run+0x2b (src\\run.rs:12)"
    );
    assert_eq!(symbol_text("f", 0, None), "f+0x0");
    // A named frame is no longer a module offset, so it is never named twice.
    assert_eq!(module_offset(&named_frame("m.exe+0x10", "f+0x0")), None);
}

/// The real path: a sampled stack of this test exe, named from the .pdb the test build keeps
/// beside it.
#[test]
fn a_frame_of_this_exe_is_named_from_its_pdb_beside_it() {
    let exe = std::env::current_exe().unwrap();
    let folder = exe.parent().unwrap();
    assert!(
        has_pdb(folder),
        "a test build keeps its .pdb beside the exe: {}",
        folder.display()
    );
    let frames = sampled_frames_of_a_parked_thread();
    let texts: Vec<&str> = frames.iter().map(String::as_str).collect();
    let own = format!("{}+0x", exe_file_name());
    assert!(
        texts.iter().any(|f| f.starts_with(&own)),
        "no frame of {own}: {frames:?}"
    );
    let options_before = dbghelp_options();
    let named = name_frames(folder, &texts);
    assert_eq!(named.len(), texts.len());
    let parked = texts.iter().zip(&named).find_map(|(frame, name)| {
        name.as_deref()
            .filter(|n| n.contains("park_here_for_the_symbol_names_test"))
            .map(|n| (*frame, n.to_owned()))
    });
    assert!(
        parked.is_some(),
        "the parked function is not named: {frames:?} -> {named:?}"
    );
    let (frame, text) = parked.unwrap();
    // The frame keeps its module and offset; the function, its displacement and the source
    // line follow, as the script prints them.
    assert!(text.starts_with(&format!("{frame}  ")), "{text}");
    assert!(text.contains("+0x") && text.contains("tests.rs:"), "{text}");
    // Frames that carry a name already (the system modules' exports) are left alone.
    for (frame, name) in texts.iter().zip(&named) {
        if module_offset(frame).is_none() {
            assert_eq!(name, &None, "{frame}");
        }
    }
    // The session was closed and dbghelp's options put back: the next naming is the same.
    assert_eq!(dbghelp_options(), options_before);
    assert_eq!(name_frames(folder, &texts), named);
}

#[test]
fn nothing_is_named_from_a_folder_without_the_module_and_its_pdb() {
    let frame = format!("{}+0x1000", exe_file_name());
    let empty = folder("empty");
    assert_eq!(
        name_frames(&empty, &[frame.as_str(), "ntdll.dll!NtDelayExecution+0x14"]),
        vec![None, None]
    );
    // A .pdb alone is not enough: the module file must be in the folder too.
    std::fs::write(empty.join("other.pdb"), b"not a pdb").unwrap();
    assert_eq!(name_frames(&empty, &[frame.as_str()]), vec![None]);
}

#[test]
fn a_module_whose_pdb_is_not_its_own_stays_unnamed() {
    let both = folder("not_its_pdb");
    std::fs::write(both.join("fake.dll"), b"not a module").unwrap();
    std::fs::write(both.join("fake.pdb"), b"not a pdb").unwrap();
    assert_eq!(
        name_frames(&both, &["fake.dll+0x10", "fake.dll+0x20"]),
        vec![None, None]
    );
}
