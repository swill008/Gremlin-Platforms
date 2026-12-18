// SPDX-License-Identifier: GPL-3.0-only

//! The voice download owner over an injected [`Fetch`]: no network, no server. Every test
//! works in its own folder under the temp folder.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::updater::TransferEnd;
use gremlin_core::voice::{EngineId, Part, Payload, Scope, VoiceManifest};
use sha2::{Digest, Sha256};

use super::{DownloadEvent, Fetch, VoiceDownloads};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh empty folder for one test.
fn temp_root(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("gremlin_voice_dl_{}_{n}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// A pinned part whose pins are those of `data`.
fn part(id: &str, name: &str, data: &[u8], payload: Payload) -> &'static Part {
    Box::leak(Box::new(Part {
        id: leak(id.to_owned()),
        url: leak(format!("https://example.test/{id}/{name}")),
        name: leak(name.to_owned()),
        size: data.len() as u64,
        sha256: leak(sha_hex(data)),
        licence: "CC0",
        credit: "",
        payload,
        scope: Scope::Voice,
    }))
}

fn manifest(parts: Vec<&'static Part>) -> VoiceManifest {
    VoiceManifest {
        engine: EngineId::Piper,
        voice_id: "test".to_owned(),
        parts,
    }
}

/// What the fake transport does for one address.
#[derive(Clone)]
enum Script {
    Bytes(Vec<u8>),
    Network(String),
    /// Waits (at most 5 s) until cancelled.
    Hang,
}

struct FakeFetch {
    scripts: Mutex<HashMap<String, Script>>,
    calls: Mutex<Vec<String>>,
}

impl FakeFetch {
    fn new(scripts: Vec<(&'static Part, Script)>) -> Arc<Self> {
        Arc::new(Self {
            scripts: Mutex::new(
                scripts
                    .into_iter()
                    .map(|(p, s)| (p.url.to_owned(), s))
                    .collect(),
            ),
            calls: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Fetch for FakeFetch {
    fn download(
        &self,
        url: &str,
        part: &Path,
        _stall: Duration,
        progress: &dyn Fn(u64),
        cancelled: &dyn Fn() -> bool,
    ) -> TransferEnd {
        self.calls.lock().unwrap().push(url.to_owned());
        let script = self.scripts.lock().unwrap().get(url).cloned();
        match script {
            None => TransferEnd::NetworkError("HTTP Error 404: Not Found".to_owned()),
            Some(Script::Network(text)) => {
                std::fs::write(part, b"half").unwrap();
                TransferEnd::NetworkError(text)
            }
            Some(Script::Hang) => {
                std::fs::write(part, b"half").unwrap();
                for _ in 0..500 {
                    if cancelled() {
                        return TransferEnd::Cancelled;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                TransferEnd::NetworkError("test fake never cancelled".to_owned())
            }
            Some(Script::Bytes(data)) => {
                let mut file = std::fs::File::create(part).unwrap();
                let mut got = 0_u64;
                for chunk in data.chunks(4) {
                    if cancelled() {
                        return TransferEnd::Cancelled;
                    }
                    std::io::Write::write_all(&mut file, chunk).unwrap();
                    got += chunk.len() as u64;
                    progress(got);
                }
                TransferEnd::Finished
            }
        }
    }
}

/// Starts a download and collects its events up to the last one.
fn run(dl: &Arc<VoiceDownloads>, m: VoiceManifest) -> Vec<DownloadEvent> {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    dl.start(
        m,
        Arc::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }),
    )
    .unwrap();
    collect(&rx)
}

fn collect(rx: &mpsc::Receiver<DownloadEvent>) -> Vec<DownloadEvent> {
    let mut seen = Vec::new();
    loop {
        let e = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("no last event");
        let last = !matches!(e, DownloadEvent::Progress { .. });
        seen.push(e);
        if last {
            return seen;
        }
    }
}

fn end(events: &[DownloadEvent]) -> &DownloadEvent {
    events.last().unwrap()
}

/// No `.part` file, no `.new` folder, no download folder anywhere under `root`.
fn assert_no_leftovers(root: &Path) {
    assert!(!root.join("download").exists(), "download folder left");
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                !name.ends_with(".new") && !name.ends_with(".part"),
                "left: {path:?}"
            );
            if path.is_dir() {
                stack.push(path);
            }
        }
    }
}

fn file_part(id: &str, name: &str, data: &[u8]) -> &'static Part {
    part(id, name, data, Payload::File)
}

// ---- tar.bz2 builders -------------------------------------------------------------------

enum Item<'a> {
    File(&'a str, &'a [u8]),
    Dir(&'a str),
    Symlink(&'a str, &'a str),
}

/// A .tar.bz2 whose entry paths are written as given (no checks, so unsafe ones can be made).
fn tar_bz2(items: &[Item]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for item in items {
        let mut header = tar::Header::new_gnu();
        let (name, data): (&str, &[u8]) = match item {
            Item::File(n, d) => {
                header.set_entry_type(tar::EntryType::Regular);
                (n, d)
            }
            Item::Dir(n) => {
                header.set_entry_type(tar::EntryType::Directory);
                (n, &[])
            }
            Item::Symlink(n, target) => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_link_name(target).unwrap();
                (n, &[])
            }
        };
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        let raw = header.as_old_mut();
        raw.name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        builder.append(&header, data).unwrap();
    }
    let tar_bytes = builder.into_inner().unwrap();
    let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
    std::io::Write::write_all(&mut encoder, &tar_bytes).unwrap();
    encoder.finish().unwrap()
}

fn tar_part(
    id: &str,
    archive: &[u8],
    strip: &'static str,
    expect: &'static [&'static str],
) -> &'static Part {
    part(
        id,
        "voice.tar.bz2",
        archive,
        Payload::TarBz2 { strip, expect },
    )
}

// ---- refusing -----------------------------------------------------------------------------

#[test]
fn an_unpinned_part_is_refused_before_anything_is_fetched() {
    let root = temp_root("unpinned");
    let fake = FakeFetch::new(vec![]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake.clone());
    let mut unpinned = *file_part("piper/unpinned", "a.bin", b"data");
    unpinned.size = 0;
    unpinned.sha256 = "";
    let unpinned: &'static Part = Box::leak(Box::new(unpinned));
    let m = manifest(vec![unpinned]);

    let plan = dl.plan(&m);
    assert_eq!(
        plan.refused.as_deref(),
        Some("piper/unpinned: not available yet")
    );
    let started = dl.start(m, Arc::new(|_| {}));
    assert_eq!(started, Err("piper/unpinned: not available yet".to_owned()));
    assert!(fake.calls().is_empty());
    assert!(!dl.is_running());
    assert_no_leftovers(&root);
}

#[test]
fn a_part_with_only_a_missing_checksum_is_refused() {
    let root = temp_root("nosha");
    let dl = VoiceDownloads::with_fetch(root, FakeFetch::new(vec![]));
    let mut p = *file_part("piper/nosha", "a.bin", b"data");
    p.sha256 = "";
    let p: &'static Part = Box::leak(Box::new(p));
    assert!(dl.plan(&manifest(vec![p])).refused.is_some());
}

#[test]
fn a_part_that_is_not_https_or_has_an_unsafe_name_is_refused() {
    let root = temp_root("unsafe_part");
    let dl = VoiceDownloads::with_fetch(root, FakeFetch::new(vec![]));
    let mut http = *file_part("piper/http", "a.bin", b"data");
    http.url = "http://example.test/a.bin";
    let http: &'static Part = Box::leak(Box::new(http));
    assert_eq!(
        dl.plan(&manifest(vec![http])).refused.as_deref(),
        Some("piper/http: the address isn't https, so it was refused")
    );
    let mut name = *file_part("piper/name", "a.bin", b"data");
    name.name = "..\\a.bin";
    let name: &'static Part = Box::leak(Box::new(name));
    assert!(dl.plan(&manifest(vec![name])).refused.is_some());
    let mut id = *file_part("piper/../escape", "a.bin", b"data");
    id.id = "piper/../escape";
    let id: &'static Part = Box::leak(Box::new(id));
    assert!(dl.plan(&manifest(vec![id])).refused.is_some());
}

// ---- plan -------------------------------------------------------------------------------

#[test]
fn the_plan_lists_the_parts_still_to_fetch_with_host_size_and_licence() {
    let root = temp_root("plan");
    let dl = VoiceDownloads::with_fetch(root, FakeFetch::new(vec![]));
    let a = file_part("runtime/x", "a.bin", b"aaaa");
    let b = file_part("piper/v", "b.bin", b"bbbbbb");
    let m = manifest(vec![a, b]);
    let plan = dl.plan(&m);
    assert_eq!(plan.refused, None);
    assert_eq!(plan.total, 10);
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.items[0].part_id, "runtime/x");
    assert_eq!(plan.items[0].host, "example.test");
    assert_eq!(plan.items[1].size, 6);
    assert_eq!(plan.items[1].licence, "CC0");
    assert_eq!(dl.missing_bytes(&m), 10);
}

// ---- a download -------------------------------------------------------------------------

#[test]
fn a_file_part_downloads_checks_and_becomes_ready() {
    let root = temp_root("file_ok");
    let p = file_part("piper/v", "voice.bin", b"0123456789abcdef");
    let fake = FakeFetch::new(vec![(p, Script::Bytes(b"0123456789abcdef".to_vec()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake.clone());
    let m = manifest(vec![p]);

    let events = run(&dl, m.clone());

    assert_eq!(end(&events), &DownloadEvent::Finished);
    assert_eq!(
        std::fs::read(root.join("piper").join("v").join("voice.bin")).unwrap(),
        b"0123456789abcdef"
    );
    assert!(dl.is_ready(p));
    assert_eq!(dl.missing_bytes(&m), 0);
    assert!(!dl.is_running());
    assert_no_leftovers(&root);
    // Nothing is fetched twice.
    let again = run(&dl, m);
    assert_eq!(again, vec![DownloadEvent::Finished]);
    assert_eq!(fake.calls().len(), 1);
}

#[test]
fn progress_is_one_bar_over_the_missing_parts_and_ends_at_the_total() {
    let root = temp_root("progress");
    let ready = file_part("runtime/r", "r.bin", b"rrrr");
    let a = file_part("piper/a", "a.bin", &vec![1_u8; 600 * 1024]);
    let fake = FakeFetch::new(vec![
        (ready, Script::Bytes(b"rrrr".to_vec())),
        (a, Script::Bytes(vec![1_u8; 600 * 1024])),
    ]);
    let dl = VoiceDownloads::with_fetch(root, fake.clone());
    // The runtime is ready already: only `a` counts.
    assert_eq!(
        run(&dl, manifest(vec![ready])).last(),
        Some(&DownloadEvent::Finished)
    );
    let m = manifest(vec![ready, a]);

    let events = run(&dl, m);

    assert_eq!(fake.calls().len(), 2, "ready part fetched again");
    let progress: Vec<(u64, u64)> = events
        .iter()
        .filter_map(|e| match e {
            DownloadEvent::Progress { done, total } => Some((*done, *total)),
            _ => None,
        })
        .collect();
    let total = 600 * 1024;
    assert!(progress.iter().all(|(_, t)| *t == total));
    assert!(
        progress.windows(2).all(|w| w[0].0 <= w[1].0),
        "not rising: {progress:?}"
    );
    assert_eq!(progress.first(), Some(&(0, total)));
    assert_eq!(progress.last(), Some(&(total, total)));
    assert!(
        progress.len() < 20,
        "progress is not throttled: {}",
        progress.len()
    );
    assert_eq!(end(&events), &DownloadEvent::Finished);
}

#[test]
fn shared_parts_are_fetched_first_in_manifest_order() {
    let root = temp_root("order");
    let a = file_part("runtime/a", "a.bin", b"aa");
    let b = file_part("kokoro/b", "b.bin", b"bb");
    let c = file_part("kokoro/c", "c.bin", b"cc");
    let fake = FakeFetch::new(vec![
        (a, Script::Bytes(b"aa".to_vec())),
        (b, Script::Bytes(b"bb".to_vec())),
        (c, Script::Bytes(b"cc".to_vec())),
    ]);
    let dl = VoiceDownloads::with_fetch(root, fake.clone());
    assert_eq!(
        end(&run(&dl, manifest(vec![a, b, c]))),
        &DownloadEvent::Finished
    );
    assert_eq!(fake.calls(), vec![a.url, b.url, c.url]);
}

// ---- checksum ---------------------------------------------------------------------------

#[test]
fn a_wrong_checksum_is_refused_and_deleted() {
    let root = temp_root("badsum");
    let p = file_part("piper/v", "voice.bin", b"0123456789");
    // Same length, other bytes.
    let fake = FakeFetch::new(vec![(p, Script::Bytes(b"9876543210".to_vec()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    assert_eq!(
        end(&events),
        &DownloadEvent::Failed(
            "voice.bin: the checksum doesn't match, so it was refused".to_owned()
        )
    );
    assert!(!dl.is_ready(p));
    assert!(!root.join("piper").join("v").exists());
    assert_no_leftovers(&root);
}

#[test]
fn a_wrong_size_is_refused_and_deleted() {
    let root = temp_root("badsize");
    let p = file_part("piper/v", "voice.bin", b"0123456789");
    let fake = FakeFetch::new(vec![(p, Script::Bytes(b"01234".to_vec()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    assert_eq!(
        end(&events),
        &DownloadEvent::Failed(
            "voice.bin: the checksum doesn't match, so it was refused".to_owned()
        )
    );
    assert_no_leftovers(&root);
}

// ---- failing and cancelling ----------------------------------------------------------

#[test]
fn a_network_failure_ends_with_its_text_and_leaves_nothing() {
    let root = temp_root("network");
    let p = file_part("piper/v", "voice.bin", b"0123456789");
    let fake = FakeFetch::new(vec![(p, Script::Network("timed out".to_owned()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    assert_eq!(
        end(&events),
        &DownloadEvent::Failed("voice.bin: timed out".to_owned())
    );
    assert!(!dl.is_running());
    assert!(!dl.is_ready(p));
    assert_no_leftovers(&root);
}

#[test]
fn a_failed_second_part_keeps_the_whole_first_part_and_nothing_half_made() {
    let root = temp_root("second_fails");
    let a = file_part("runtime/a", "a.bin", b"aaaa");
    let b = file_part("piper/b", "b.bin", b"bbbb");
    let fake = FakeFetch::new(vec![
        (a, Script::Bytes(b"aaaa".to_vec())),
        (b, Script::Network("connection reset".to_owned())),
    ]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![a, b]));

    assert!(matches!(end(&events), DownloadEvent::Failed(_)));
    assert!(dl.is_ready(a));
    assert!(!dl.is_ready(b));
    assert_no_leftovers(&root);
}

#[test]
fn cancel_stops_a_download_and_deletes_what_it_made() {
    let root = temp_root("cancel");
    let p = file_part("piper/v", "voice.bin", &vec![7_u8; 4096]);
    let fake = FakeFetch::new(vec![(p, Script::Bytes(vec![7_u8; 4096]))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let canceller = Arc::clone(&dl);
    dl.start(
        manifest(vec![p]),
        Arc::new(move |e| {
            if matches!(e, DownloadEvent::Progress { done, .. } if done > 0) {
                canceller.cancel();
            }
            let _ = tx.lock().unwrap().send(e);
        }),
    )
    .unwrap();

    let events = collect(&rx);

    assert_eq!(end(&events), &DownloadEvent::Cancelled);
    assert!(!dl.is_running());
    assert!(!dl.is_ready(p));
    assert!(!root.join("piper").join("v").exists());
    assert_no_leftovers(&root);
}

#[test]
fn only_one_download_runs_at_a_time_and_cancel_returns_at_once() {
    let root = temp_root("one_at_a_time");
    let p = file_part("piper/v", "voice.bin", b"0123456789");
    let fake = FakeFetch::new(vec![(p, Script::Hang)]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    dl.start(
        manifest(vec![p]),
        Arc::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }),
    )
    .unwrap();
    assert!(dl.is_running());

    assert_eq!(
        dl.start(manifest(vec![p]), Arc::new(|_| {})),
        Err("A download is already running.".to_owned())
    );
    assert!(
        dl.remove(&[p]).is_err(),
        "remove must wait for the download"
    );

    let before = std::time::Instant::now();
    dl.cancel();
    assert!(before.elapsed() < Duration::from_millis(100));
    let events = collect(&rx);
    assert_eq!(end(&events), &DownloadEvent::Cancelled);
    assert!(!dl.is_running());
    assert_no_leftovers(&root);
}

#[test]
fn a_new_download_can_start_as_soon_as_the_last_event_arrives() {
    let root = temp_root("restart");
    let p = file_part("piper/v", "voice.bin", b"abcd");
    let fake = FakeFetch::new(vec![(p, Script::Network("reset".to_owned()))]);
    let dl = VoiceDownloads::with_fetch(root, fake.clone());
    assert!(matches!(
        end(&run(&dl, manifest(vec![p]))),
        DownloadEvent::Failed(_)
    ));
    fake.scripts
        .lock()
        .unwrap()
        .insert(p.url.to_owned(), Script::Bytes(b"abcd".to_vec()));
    // The failure left the cancel flag alone: a fresh start must not begin cancelled.
    dl.cancel();
    assert_eq!(end(&run(&dl, manifest(vec![p]))), &DownloadEvent::Finished);
}

// ---- tar.bz2 ----------------------------------------------------------------------------

#[test]
fn a_tar_bz2_is_unpacked_without_its_top_folder_and_expect_is_checked() {
    let root = temp_root("tar_ok");
    let archive = tar_bz2(&[
        Item::Dir("vits-piper-x/"),
        Item::File("vits-piper-x/x.onnx", b"model"),
        Item::File("vits-piper-x/tokens.txt", b"tokens"),
        Item::Dir("vits-piper-x/espeak-ng-data/"),
        Item::File("vits-piper-x/espeak-ng-data/en_dict", b"dict"),
    ]);
    let p = tar_part(
        "piper/x",
        &archive,
        "vits-piper-x",
        &["x.onnx", "tokens.txt", "espeak-ng-data"],
    );
    let fake = FakeFetch::new(vec![(p, Script::Bytes(archive.clone()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    assert_eq!(end(&events), &DownloadEvent::Finished, "{events:?}");
    let dir = root.join("piper").join("x");
    assert_eq!(std::fs::read(dir.join("x.onnx")).unwrap(), b"model");
    assert_eq!(
        std::fs::read(dir.join("espeak-ng-data").join("en_dict")).unwrap(),
        b"dict"
    );
    assert!(!dir.join("vits-piper-x").exists());
    assert!(dir.join(".ready.json").is_file());
    assert!(dl.is_ready(p));
    assert_no_leftovers(&root);
}

#[test]
fn a_tar_bz2_without_a_strip_folder_unpacks_in_place() {
    let root = temp_root("tar_nostrip");
    let archive = tar_bz2(&[
        Item::File("a.dll", b"dll"),
        Item::File("sub/b.dll", b"dll2"),
    ]);
    let p = tar_part("runtime/r", &archive, "", &["a.dll", "sub/b.dll"]);
    let fake = FakeFetch::new(vec![(p, Script::Bytes(archive.clone()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);
    assert_eq!(end(&run(&dl, manifest(vec![p]))), &DownloadEvent::Finished);
    assert!(root
        .join("runtime")
        .join("r")
        .join("sub")
        .join("b.dll")
        .is_file());
}

#[test]
fn an_archive_missing_an_expected_file_is_refused_and_leaves_no_folder() {
    let root = temp_root("tar_expect");
    let archive = tar_bz2(&[Item::File("x/model.onnx", b"model")]);
    let p = tar_part("piper/x", &archive, "x", &["model.onnx", "tokens.txt"]);
    let fake = FakeFetch::new(vec![(p, Script::Bytes(archive.clone()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    assert_eq!(
        end(&events),
        &DownloadEvent::Failed("voice.tar.bz2: archive is missing tokens.txt; refused".to_owned())
    );
    assert!(!root.join("piper").join("x").exists());
    assert!(!dl.is_ready(p));
    assert_no_leftovers(&root);
}

#[test]
fn unsafe_archive_entries_are_refused_and_nothing_is_written_outside() {
    let cases: Vec<(&str, Vec<Item>)> = vec![
        ("parent", vec![Item::File("x/../../evil.txt", b"evil")]),
        ("absolute", vec![Item::File("/evil.txt", b"evil")]),
        ("drive", vec![Item::File("x/C:evil.txt", b"evil")]),
        (
            "backslash",
            vec![Item::File("x\\..\\..\\evil.txt", b"evil")],
        ),
        ("symlink", vec![Item::Symlink("x/link", "../../evil")]),
        ("outside_strip", vec![Item::File("other/a.txt", b"a")]),
    ];
    for (tag, items) in cases {
        let root = temp_root(&format!("tar_unsafe_{tag}"));
        let archive = tar_bz2(&items);
        let p = tar_part("piper/x", &archive, "x", &[]);
        let fake = FakeFetch::new(vec![(p, Script::Bytes(archive.clone()))]);
        let dl = VoiceDownloads::with_fetch(root.clone(), fake);

        let events = run(&dl, manifest(vec![p]));

        match end(&events) {
            DownloadEvent::Failed(text) => {
                assert!(text.contains("refused"), "{tag}: {text}");
            }
            other => panic!("{tag}: expected a refusal, got {other:?}"),
        }
        assert!(!root.join("piper").join("x").exists(), "{tag}");
        assert!(!root.join("evil.txt").exists(), "{tag}");
        assert!(!root.parent().unwrap().join("evil.txt").exists(), "{tag}");
        assert_no_leftovers(&root);
    }
}

#[test]
fn bytes_that_are_not_a_bzip2_archive_fail_with_a_clear_text() {
    let root = temp_root("tar_corrupt");
    let junk = b"this is not a bzip2 archive at all".to_vec();
    let p = tar_part("piper/x", &junk, "", &[]);
    let fake = FakeFetch::new(vec![(p, Script::Bytes(junk.clone()))]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);

    let events = run(&dl, manifest(vec![p]));

    match end(&events) {
        DownloadEvent::Failed(text) => {
            assert!(
                text.starts_with("voice.tar.bz2: the program can't unpack it"),
                "{text}"
            )
        }
        other => panic!("expected a failure, got {other:?}"),
    }
    assert!(!root.join("piper").join("x").exists());
    assert_no_leftovers(&root);
}

// ---- ready, replace, remove -------------------------------------------------------------

#[test]
fn ready_needs_the_marker_the_pins_and_the_files() {
    let root = temp_root("ready");
    let p = file_part("piper/v", "voice.bin", b"abcd");
    let dl = VoiceDownloads::with_fetch(
        root.clone(),
        FakeFetch::new(vec![(p, Script::Bytes(b"abcd".to_vec()))]),
    );
    assert!(!dl.is_ready(p));
    assert_eq!(end(&run(&dl, manifest(vec![p]))), &DownloadEvent::Finished);
    assert!(dl.is_ready(p));

    // Another pin for the same id (a replaced archive) is not ready.
    let other = file_part("piper/v", "voice.bin", b"abce");
    assert!(!dl.is_ready(other));
    // A deleted file is not ready.
    std::fs::remove_file(root.join("piper").join("v").join("voice.bin")).unwrap();
    assert!(!dl.is_ready(p));
    // A damaged marker is not ready.
    std::fs::write(root.join("piper").join("v").join("voice.bin"), b"abcd").unwrap();
    assert!(dl.is_ready(p));
    std::fs::write(root.join("piper").join("v").join(".ready.json"), "{").unwrap();
    assert!(!dl.is_ready(p));
}

#[test]
fn an_old_or_half_made_folder_is_replaced_whole() {
    let root = temp_root("replace");
    let dir = root.join("piper").join("v");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("stale.txt"), b"old").unwrap();
    std::fs::create_dir_all(root.join("piper").join("v.new")).unwrap();
    std::fs::write(root.join("piper").join("v.new").join("junk"), b"x").unwrap();
    let p = file_part("piper/v", "voice.bin", b"abcd");
    let dl = VoiceDownloads::with_fetch(
        root.clone(),
        FakeFetch::new(vec![(p, Script::Bytes(b"abcd".to_vec()))]),
    );

    assert_eq!(end(&run(&dl, manifest(vec![p]))), &DownloadEvent::Finished);

    assert!(!dir.join("stale.txt").exists());
    assert!(dir.join("voice.bin").is_file());
    assert_no_leftovers(&root);
}

#[test]
fn remove_deletes_the_parts_and_the_folders_it_empties() {
    let root = temp_root("remove");
    let a = file_part("piper/a", "a.bin", b"aaaa");
    let b = file_part("piper/b", "b.bin", b"bbbb");
    let fake = FakeFetch::new(vec![
        (a, Script::Bytes(b"aaaa".to_vec())),
        (b, Script::Bytes(b"bbbb".to_vec())),
    ]);
    let dl = VoiceDownloads::with_fetch(root.clone(), fake);
    assert_eq!(
        end(&run(&dl, manifest(vec![a, b]))),
        &DownloadEvent::Finished
    );

    dl.remove(&[a]).unwrap();
    assert!(!dl.is_ready(a));
    assert!(dl.is_ready(b));
    assert!(root.join("piper").is_dir());

    dl.remove(&[b]).unwrap();
    assert!(!dl.is_ready(b));
    assert!(!root.join("piper").exists(), "emptied folder left");
    assert!(root.is_dir());
    // Removing what is not there is not an error.
    dl.remove(&[a, b]).unwrap();
}
