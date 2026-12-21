// SPDX-License-Identifier: GPL-3.0-only

//! The updater: version tags, newer-release rules, allowed URLs and notes.

use super::*;
use serde_json::json;
use std::cell::RefCell;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn release_doc(version: &str, asset: Value) -> Value {
    let mut entry = json!({
        "name": format!("Gremlin-Platforms-R2-{version}-Setup.exe"),
        "browser_download_url": "https://github.com/x/y/releases/download/t/s.exe",
        "size": 1000,
        "digest": format!("sha256:{DIGEST}"),
    });
    if let (Some(e), Some(a)) = (entry.as_object_mut(), asset.as_object()) {
        for (k, v) in a {
            e.insert(k.clone(), v.clone());
        }
    }
    json!({
        "tag_name": format!("Gremlin-Platforms-R2-{version}"),
        "html_url": "https://github.com/x/y/releases/tag/t",
        "body": "notes here",
        "assets": [{"name": format!("Gremlin-Platforms-R2-{version}.zip"), "size": 5}, entry],
    })
}

// Expected values below come from gremlin.updater / gremlin.util run with
// `poetry run python` (2026-12-11).

#[test]
fn version_from_tag_table() {
    // test_update_check.py::test_version_from_tag, plus Python-run extras.
    let cases: &[(&str, Option<&str>)] = &[
        ("Gremlin-Platforms-R2-1.0.0", Some("1.0.0")),
        ("Gremlin-Platforms-R2-2.10.3", Some("2.10.3")),
        ("1.2.3", Some("1.2.3")),
        ("r15-osc-2026_09_07_1200", None),
        ("", None),
        ("1.2.3.4", Some("2.3.4")),
        (" v1.2.3 ", Some("1.2.3")),
        ("1.2", None),
        ("a12.3.4", Some("12.3.4")),
        ("1.2.3-beta", None),
        ("Gremlin-Platforms-R1-1.0.39", Some("1.0.39")),
        ("01.02.03", Some("01.02.03")),
    ];
    for (tag, want) in cases {
        assert_eq!(version_from_tag(tag).as_deref(), *want, "{tag:?}");
    }
}

#[test]
fn is_newer_table() {
    let cases: &[(&str, &str, bool)] = &[
        ("1.0.3", "1.0.2", true),
        ("1.0.2", "1.0.2", false),
        ("1.10.0", "1.9.0", true),
        ("1.9.0", "1.10.0", false),
        ("1.0", "1.0.0", false),
        ("1.0.0", "1.0", true),
        ("1.0.1", "1.0", true),
        ("2", "1.9.9", true),
        ("bad", "1.0.0", false),
        ("1.0.0", "bad", false),
        ("", "1.0.0", false),
        ("1.0.0", "", false),
        ("1..0", "1.0.0", false),
        ("1.0.0.1", "1.0.0", true),
        ("+1.0.0", "0.9.9", true),
        (" 1.0.1", "1.0.0", true),
        ("1.0.-1", "1.0.0", false),
        ("01.0.0", "1.0.0", false),
        ("1.0.0", "1.0.0.0", false),
    ];
    for (a, b, want) in cases {
        assert_eq!(is_newer(a, b), *want, "{a:?} vs {b:?}");
    }
}

#[test]
fn should_offer_table() {
    // test_update_check.py::test_should_offer
    let cases: &[(&str, &str, &str, bool, bool)] = &[
        ("1.0.2", "1.0.2", "", true, false),
        ("1.0.3", "1.0.2", "", false, true),
        ("1.0.3", "1.0.2", "1.0.3", false, false),
        ("1.0.3", "1.0.2", "1.0.3", true, true),
        ("1.0.4", "1.0.2", "1.0.3", false, true),
        ("0.9.0", "1.0.0", "", true, false),
        ("1.10.0", "1.9.0", "", false, true),
        ("bad", "1.0.0", "", true, false),
    ];
    for (l, r, s, m, want) in cases {
        assert_eq!(should_offer(l, r, s, *m), *want, "{l} {r} {s} {m}");
    }
}

#[test]
fn allowed_url_and_feed_url() {
    let cases: &[(&str, bool)] = &[
        ("https://github.com/x", true),
        ("HTTPS://Example.com/a", true),
        ("https:///x", false),
        ("http://localhost:8000/a", true),
        ("http://LOCALHOST/a", true),
        ("http://127.0.0.1:1/x", true),
        ("http://user@127.0.0.1/x", true),
        ("http://[::1]/x", false),
        ("http://example.com", false),
        ("ftp://x", false),
        ("file:///c:/x", false),
        ("", false),
        ("https://", false),
        ("https://u:p@host:80/", true),
        ("https:host", false),
    ];
    for (url, want) in cases {
        assert_eq!(allowed_url(url), *want, "{url:?}");
    }
    // test_update_check.py::test_feed_url
    let feeds: &[(&str, &str)] = &[
        ("", LATEST_RELEASE_URL),
        (
            "http://localhost:8000/latest.json",
            "http://localhost:8000/latest.json",
        ),
        ("https://example.com/latest", "https://example.com/latest"),
        ("http://example.com/latest", LATEST_RELEASE_URL),
        ("file:///c:/latest.json", LATEST_RELEASE_URL),
    ];
    for (configured, want) in feeds {
        assert_eq!(feed_url(configured), *want, "{configured:?}");
    }
    assert!(LATEST_RELEASE_URL.contains("swill008/Gremlin-Platforms"));
}

#[test]
fn notes_url_table() {
    let cases: &[(&str, &str)] = &[
        (
            "https://api.github.com/repos/o/r/releases/latest",
            "https://api.github.com/repos/o/r/releases?per_page=30",
        ),
        (
            "http://localhost:8000/releases/latest",
            "http://localhost:8000/releases?per_page=30",
        ),
        ("http://example.com/releases/latest", ""),
        ("https://x/latest.json", ""),
        (LATEST_RELEASE_URL, RELEASES_LIST_URL),
        ("", ""),
    ];
    for (feed, want) in cases {
        assert_eq!(notes_url(feed), *want, "{feed:?}");
    }
}

#[test]
fn release_picks_the_setup_asset() {
    // test_release_picks_the_setup_asset
    let r = parse_release(&release_doc("1.0.3", json!({}))).expect("release");
    assert_eq!(r.version, "1.0.3");
    assert_eq!(r.page_url, "https://github.com/x/y/releases/tag/t");
    let s = r.setup.expect("setup");
    assert_eq!(s.name, "Gremlin-Platforms-R2-1.0.3-Setup.exe");
    assert_eq!(s.size, 1000);
    assert_eq!(s.sha256, DIGEST);
    assert_eq!(r.notes, "notes here");
}

#[test]
fn release_without_a_verifiable_setup() {
    // test_release_without_a_verifiable_setup
    let changes = [
        json!({"digest": null}),
        json!({"digest": "md5:abc"}),
        json!({"digest": "sha256:short"}),
        json!({"browser_download_url": "http://example.com/s.exe"}),
        json!({"size": 0}),
        json!({"name": "Gremlin-Platforms-R2-1.0.2-Setup.exe"}),
    ];
    for change in changes {
        let r = parse_release(&release_doc("1.0.3", change.clone())).expect("release");
        assert!(r.setup.is_none(), "{change}");
    }
}

#[test]
fn asset_size_and_digest_forms() {
    // size as text / float works as Python's int(); digest case folds.
    let upper = format!("SHA256:{}", "AB".repeat(32));
    let r = parse_release(&release_doc(
        "1.0.3",
        json!({"size": "2048", "digest": upper}),
    ))
    .expect("release");
    let s = r.setup.expect("setup");
    assert_eq!(s.size, 2048);
    assert_eq!(s.sha256, "ab".repeat(32));
    let r = parse_release(&release_doc("1.0.3", json!({"size": 12.9}))).expect("release");
    assert_eq!(r.setup.expect("setup").size, 12);
    let r = parse_release(&release_doc("1.0.3", json!({"size": null}))).expect("release");
    assert!(r.setup.is_none());
}

#[test]
fn release_without_a_version() {
    // test_release_without_a_version
    for doc in [
        json!(null),
        json!([]),
        json!({}),
        json!({"tag_name": "r15-osc"}),
    ] {
        assert!(parse_release(&doc).is_none(), "{doc}");
    }
    assert!(parse_release_bytes(b"not json").is_none());
}

#[test]
fn local_test_server_is_allowed_for_assets() {
    // test_local_test_server_is_allowed_for_assets
    let doc = release_doc(
        "1.0.3",
        json!({"browser_download_url": "http://127.0.0.1:8000/s.exe"}),
    );
    assert!(parse_release(&doc).expect("release").setup.is_some());
}

#[test]
fn page_url_must_be_https() {
    let mut doc = release_doc("1.0.3", json!({}));
    doc["html_url"] = json!("http://github.com/x");
    assert_eq!(parse_release(&doc).expect("r").page_url, RELEASES_PAGE_URL);
    doc.as_object_mut().expect("obj").remove("html_url");
    assert_eq!(parse_release(&doc).expect("r").page_url, RELEASES_PAGE_URL);
}

#[test]
fn newer_releases_picks_between_running_and_latest() {
    let docs = json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.5", "body": "five"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four again"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three", "draft": true},
        {"tag_name": "Gremlin-Platforms-R2-1.0.6", "body": "six"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.2", "prerelease": true},
        {"tag_name": "Gremlin-Platforms-R2-1.0.1", "body": "old"},
        {"tag_name": "r15-osc", "body": "x"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.7", "body": null},
        "junk",
    ]);
    assert_eq!(
        notes_of(&newer_releases(&docs, "1.0.1", "1.0.5")),
        vec![
            ("1.0.5".to_string(), "five".to_string()),
            ("1.0.4".to_string(), "four".to_string())
        ]
    );
    assert!(newer_releases(&json!({}), "1.0.1", "1.0.5").is_empty());
    let docs = json!([{"tag_name": "Gremlin-Platforms-R2-1.0.7", "body": null}]);
    assert_eq!(
        newer_releases(&docs, "1.0.1", "1.0.7"),
        vec![FoundRelease {
            version: "1.0.7".to_string(),
            date: None,
            notes: String::new()
        }]
    );
}

/// (version, notes) of each found release.
fn notes_of(found: &[FoundRelease]) -> Vec<(String, String)> {
    found
        .iter()
        .map(|r| (r.version.clone(), r.notes.clone()))
        .collect()
}

#[test]
fn found_releases_carry_the_day_github_published_them() {
    // 01 S203c: each release found by the check has its date, read from `published_at` of
    // the data the check already fetched. Fails on the old code: no date was kept.
    let docs = json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.5", "body": "five",
         "published_at": "2026-12-06T10:11:12Z"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.4", "body": "four",
         "published_at": "2026-11-30"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two",
         "published_at": "yesterday-ish"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.1", "body": "x",
         "published_at": "2026-13-45T00:00:00Z"},
    ]);
    let found = newer_releases(&docs, "1.0.0", "1.0.5");
    let dates: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|r| (r.version.as_str(), r.date.as_deref()))
        .collect();
    assert_eq!(
        dates,
        vec![
            ("1.0.5", Some("2026-12-06")),
            ("1.0.4", Some("2026-11-30")),
            ("1.0.3", None),
            ("1.0.2", None),
            ("1.0.1", None),
        ]
    );
    // The latest release's own document carries the date too.
    let mut doc = release_doc("1.0.5", json!({}));
    doc["published_at"] = json!("2026-12-06T10:11:12Z");
    assert_eq!(
        parse_release(&doc).expect("release").date.as_deref(),
        Some("2026-12-06")
    );
    assert_eq!(
        parse_release(&release_doc("1.0.5", json!({})))
            .expect("release")
            .date,
        None
    );
}

struct Names(Vec<String>);
impl DirLister for Names {
    fn file_names(&self, _dir: &Path) -> Vec<String> {
        self.0.clone()
    }
}

#[test]
fn install_kind_by_uninstaller() {
    // test_install_kind (portable and installed; source is not ported)
    let dir = Path::new("C:/g");
    assert_eq!(install_kind(&Names(vec![]), dir), InstallKind::Portable);
    assert_eq!(
        install_kind(&Names(vec!["gremlin.exe".into()]), dir),
        InstallKind::Portable
    );
    assert_eq!(
        install_kind(&Names(vec!["unins000.exe".into()]), dir),
        InstallKind::Installed
    );
    assert_eq!(
        install_kind(&Names(vec!["UNINS001.EXE".into()]), dir),
        InstallKind::Installed
    );
    assert_eq!(
        install_kind(&Names(vec!["unins000.dat".into()]), dir),
        InstallKind::Portable
    );
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_updater_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn std_lister_sees_real_files() {
    let dir = temp_dir("lister");
    std::fs::write(dir.join("unins000.exe"), b"").expect("write");
    assert_eq!(install_kind(&StdDirLister, &dir), InstallKind::Installed);
    assert_eq!(
        install_kind(&StdDirLister, &dir.join("missing")),
        InstallKind::Portable
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_matches_size_and_digest() {
    // test_file_matches
    let dir = temp_dir("matches");
    let data = b"gremlin setup";
    let path = dir.join("setup.exe");
    std::fs::write(&path, data).expect("write");
    let digest = hex::encode(Sha256::digest(data));
    let n = data.len() as u64;
    assert!(file_matches(&path, n, &digest));
    assert!(file_matches(&path, n, &digest.to_ascii_uppercase()));
    assert!(!file_matches(&path, n + 1, &digest));
    assert!(!file_matches(&path, n, &"0".repeat(64)));
    assert!(!file_matches(&dir.join("missing.exe"), n, &digest));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn silent_update_restarts_the_program() {
    // test_silent_update_restarts_the_program
    let args = setup_arguments(None);
    assert!(args.contains(&"/SILENT".to_string()));
    assert!(args.contains(&"/LAUNCH=1".to_string()));
    assert_eq!(args.len(), 4);
    assert_eq!(
        setup_arguments(Some("C:/u/setup.log"))
            .last()
            .map(String::as_str),
        Some("/LOG=C:/u/setup.log")
    );
    assert_eq!(setup_name("1.2.3"), "Gremlin-Platforms-R2-1.2.3-Setup.exe");
}

type Reply = (String, Result<Vec<u8>, String>);

struct FakeNet {
    replies: RefCell<Vec<Reply>>,
    calls: RefCell<Vec<(String, Duration)>>,
}

impl FakeNet {
    fn new(replies: Vec<(&str, Result<Vec<u8>, String>)>) -> Self {
        Self {
            replies: RefCell::new(
                replies
                    .into_iter()
                    .map(|(u, r)| (u.to_string(), r))
                    .collect(),
            ),
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl ReleaseFetcher for FakeNet {
    fn fetch(&self, url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
        self.calls.borrow_mut().push((url.to_string(), timeout));
        self.replies
            .borrow()
            .iter()
            .find(|(u, _)| u == url)
            .map(|(_, r)| r.clone())
            .unwrap_or_else(|| Err("no route".to_string()))
    }
}

fn input<'a>(running: &'a str, skipped: &'a str, manual: bool) -> CheckInput<'a> {
    CheckInput {
        running,
        skipped,
        manual,
        offline: false,
        configured_feed: "",
        kept_notes_for: "",
        retry: false,
        failed_version: "",
        kind: InstallKind::Installed,
    }
}

fn latest_bytes(version: &str) -> Vec<u8> {
    serde_json::to_vec(&release_doc(version, json!({}))).expect("json")
}

#[test]
fn offline_never_touches_the_network() {
    // update_model.py:201 (GREMLIN_OFFLINE)
    let net = FakeNet::new(vec![]);
    let mut i = input("1.0.0", "", true);
    i.offline = true;
    assert_eq!(
        check(&net, &i),
        CheckOutcome::Failed(OFFLINE_TEXT.to_string())
    );
    assert!(net.calls.borrow().is_empty());
}

#[test]
fn check_offers_with_the_lists_notes() {
    let list = serde_json::to_vec(&json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
        {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two"},
    ]))
    .expect("json");
    let net = FakeNet::new(vec![
        (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
        (RELEASES_LIST_URL, Ok(list)),
    ]);
    match check(&net, &input("1.0.1", "", false)) {
        CheckOutcome::Offer { release, found, .. } => {
            assert_eq!(release.version, "1.0.3");
            assert_eq!(
                notes_of(&found),
                vec![
                    ("1.0.3".into(), "three".into()),
                    ("1.0.2".into(), "two".into())
                ]
            );
        }
        other => panic!("{other:?}"),
    }
    let calls = net.calls.borrow();
    assert_eq!(calls[0], (LATEST_RELEASE_URL.to_string(), CHECK_TIMEOUT));
    assert_eq!(calls[1], (RELEASES_LIST_URL.to_string(), NOTES_WAIT));
}

#[test]
fn a_check_offers_every_newer_release_with_its_date_from_the_data_it_fetched() {
    // 01 S203c: the offer carries the skipped versions too, each with its date; the
    // latest comes from its own document when the list lacks it. Two requests only.
    // Fails on the old code: an offer carried (version, notes) and no dates.
    let mut latest = release_doc("1.0.3", json!({}));
    latest["published_at"] = json!("2026-12-06T08:00:00Z");
    let list = serde_json::to_vec(&json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two",
         "published_at": "2026-12-01T08:00:00Z"},
    ]))
    .expect("json");
    let net = FakeNet::new(vec![
        (
            LATEST_RELEASE_URL,
            Ok(serde_json::to_vec(&latest).expect("json")),
        ),
        (RELEASES_LIST_URL, Ok(list)),
    ]);
    match check(&net, &input("1.0.1", "", false)) {
        CheckOutcome::Offer {
            found, from_list, ..
        } => {
            assert!(from_list);
            assert_eq!(
                found,
                vec![
                    FoundRelease {
                        version: "1.0.3".into(),
                        date: Some("2026-12-06".into()),
                        notes: "notes here".into()
                    },
                    FoundRelease {
                        version: "1.0.2".into(),
                        date: Some("2026-12-01".into()),
                        notes: "two".into()
                    },
                ]
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(net.calls.borrow().len(), 2);
}

#[test]
fn check_falls_back_to_the_releases_own_notes() {
    // No list reachable: the release's own notes.
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    match check(&net, &input("1.0.1", "", false)) {
        CheckOutcome::Offer { found, .. } => {
            assert_eq!(
                notes_of(&found),
                vec![("1.0.3".to_string(), "notes here".to_string())]
            );
        }
        other => panic!("{other:?}"),
    }
    // A list that lacks the latest: its own is put first.
    let list = serde_json::to_vec(&json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.2", "body": "two"},
    ]))
    .expect("json");
    let net = FakeNet::new(vec![
        (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
        (RELEASES_LIST_URL, Ok(list)),
    ]);
    match check(&net, &input("1.0.1", "", false)) {
        CheckOutcome::Offer { found, .. } => assert_eq!(
            notes_of(&found),
            vec![
                ("1.0.3".into(), "notes here".into()),
                ("1.0.2".into(), "two".into())
            ]
        ),
        other => panic!("{other:?}"),
    }
    // A list that is not JSON.
    let net = FakeNet::new(vec![
        (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
        (RELEASES_LIST_URL, Ok(b"<html>".to_vec())),
    ]);
    assert!(matches!(
        check(&net, &input("1.0.1", "", false)),
        CheckOutcome::Offer { found, .. } if found.len() == 1
    ));
}

#[test]
fn notes_source_and_kept_notes_decide_the_list_request() {
    // From the list: from_list. Without a list: the own notes, not from the list.
    let list = serde_json::to_vec(&json!([
        {"tag_name": "Gremlin-Platforms-R2-1.0.3", "body": "three"},
    ]))
    .expect("json");
    let net = FakeNet::new(vec![
        (LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3"))),
        (RELEASES_LIST_URL, Ok(list)),
    ]);
    let got = check(&net, &input("1.0.1", "", false));
    assert!(matches!(
        got,
        CheckOutcome::Offer {
            from_list: true,
            ..
        }
    ));
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    let got = check(&net, &input("1.0.1", "", false));
    assert!(matches!(
        got,
        CheckOutcome::Offer {
            from_list: false,
            ..
        }
    ));

    // Notes kept for that version: no list is asked for (update_model.py:249).
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    let kept = CheckInput {
        kept_notes_for: "1.0.3",
        ..input("1.0.1", "", false)
    };
    match check(&net, &kept) {
        CheckOutcome::Offer {
            found, from_list, ..
        } => assert!(found.is_empty() && !from_list),
        other => panic!("{other:?}"),
    }
    assert_eq!(net.calls.borrow().len(), 1);
    // Another version's kept notes do not count.
    let other = CheckInput {
        kept_notes_for: "1.0.2",
        ..input("1.0.1", "", false)
    };
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    check(&net, &other);
    assert_eq!(net.calls.borrow().len(), 2);
}

#[test]
fn a_try_again_download_asks_for_no_notes() {
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    let retry = CheckInput {
        retry: true,
        failed_version: "1.0.3",
        ..input("1.0.1", "", true)
    };
    // A portable copy cannot install: the notes are asked for.
    let portable = CheckInput {
        kind: InstallKind::Portable,
        ..retry.clone()
    };
    check(&net, &portable);
    assert_eq!(net.calls.borrow().len(), 2);
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    let got = check(&net, &retry);
    assert!(matches!(&got, CheckOutcome::Offer { release, found, .. }
        if release.setup.is_some() && found.is_empty()));
    assert_eq!(net.calls.borrow().len(), 1);
}

#[test]
fn a_custom_feed_has_no_list() {
    let net = FakeNet::new(vec![(
        "http://127.0.0.1:9/latest.json",
        Ok(latest_bytes("1.0.3")),
    )]);
    let mut i = input("1.0.1", "", true);
    i.configured_feed = "http://127.0.0.1:9/latest.json";
    assert!(matches!(check(&net, &i), CheckOutcome::Offer { .. }));
    assert_eq!(net.calls.borrow().len(), 1);
}

#[test]
fn startup_stays_quiet_about_a_skipped_version_manual_does_not() {
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(latest_bytes("1.0.3")))]);
    assert!(matches!(
        check(&net, &input("1.0.1", "1.0.3", false)),
        CheckOutcome::UpToDate(r) if r.version == "1.0.3"
    ));
    assert!(matches!(
        check(&net, &input("1.0.1", "1.0.3", true)),
        CheckOutcome::Offer { .. }
    ));
    assert!(matches!(
        check(&net, &input("1.0.3", "", true)),
        CheckOutcome::UpToDate(_)
    ));
}

#[test]
fn failures_say_why() {
    let net = FakeNet::new(vec![]);
    assert_eq!(
        check(&net, &input("1.0.1", "", true)),
        CheckOutcome::Failed("Could not reach GitHub: no route".into())
    );
    let net = FakeNet::new(vec![(
        LATEST_RELEASE_URL,
        Ok(b"{\"tag_name\":\"r15\"}".to_vec()),
    )]);
    assert_eq!(
        check(&net, &input("1.0.1", "", true)),
        CheckOutcome::Failed("GitHub didn't report a release version.".into())
    );
    let net = FakeNet::new(vec![(LATEST_RELEASE_URL, Ok(b"nope".to_vec()))]);
    assert!(matches!(
        check(&net, &input("1.0.1", "", true)),
        CheckOutcome::Failed(_)
    ));
}

#[test]
fn only_an_installed_copy_with_a_verified_setup_can_install() {
    // S117: portable only links; S118: no verified setup, no install.
    let with = parse_release(&release_doc("1.0.3", json!({}))).expect("r");
    let without = parse_release(&release_doc("1.0.3", json!({"size": 0}))).expect("r");
    assert!(can_install(InstallKind::Installed, Some(&with)));
    assert!(!can_install(InstallKind::Portable, Some(&with)));
    assert!(!can_install(InstallKind::Installed, Some(&without)));
    assert!(!can_install(InstallKind::Installed, None));
    assert!(is_retry_target(
        true,
        &with,
        "1.0.3",
        InstallKind::Installed
    ));
    assert!(!is_retry_target(
        false,
        &with,
        "1.0.3",
        InstallKind::Installed
    ));
    assert!(!is_retry_target(
        true,
        &with,
        "1.0.2",
        InstallKind::Installed
    ));
    assert!(!is_retry_target(
        true,
        &with,
        "1.0.3",
        InstallKind::Portable
    ));
    assert!(check_at_startup(true) && !check_at_startup(false));
}

/// updater.py:223 `updates_dir`: `updates` in the data folder.
#[test]
fn updates_dir_is_updates_in_the_data_folder() {
    let home = std::env::temp_dir().join(format!("gremlin-updates-dir-{}", std::process::id()));
    let folders = DataFolders::new(&home, None);
    let want = Path::new(&folders.data_folder()).join("updates");
    assert_eq!(updates_dir(&folders), want);
    assert_eq!(want.file_name().and_then(|n| n.to_str()), Some("updates"));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn download_decisions() {
    let folder = Path::new("C:/u");
    assert_eq!(
        download_decision(&TransferEnd::Finished, true, folder),
        DownloadDecision::Ready
    );
    assert!(matches!(
        download_decision(&TransferEnd::Finished, false, folder),
        DownloadDecision::Fail(t) if t.contains("does not match the checksum")
    ));
    assert_eq!(
        download_decision(&TransferEnd::Cancelled, false, folder),
        DownloadDecision::Cancelled
    );
    assert_eq!(
        download_decision(&TransferEnd::NetworkError("reset".into()), true, folder),
        DownloadDecision::Fail("Download failed: reset".into())
    );
    // A write error wins over everything, even a matching file.
    assert!(matches!(
        download_decision(&TransferEnd::WriteError("disk full".into()), true, folder),
        DownloadDecision::Fail(t) if t.contains("disk full") && t.ends_with("Nothing was installed.")
    ));
}

struct FakeRunner {
    ok: bool,
    started: RefCell<Vec<(PathBuf, Vec<String>, PathBuf)>>,
}
impl SetupRunner for FakeRunner {
    fn start_detached(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
        self.started
            .borrow_mut()
            .push((program.to_path_buf(), args.to_vec(), cwd.to_path_buf()));
        self.ok
    }
}

#[derive(Default)]
struct FakeStore {
    pending: (String, String),
    saves: u32,
}
impl PendingStore for FakeStore {
    fn set_pending(&mut self, version: &str, setup: &str) {
        self.pending = (version.to_string(), setup.to_string());
    }
    fn save_now(&mut self) {
        self.saves += 1;
    }
}

#[test]
fn pending_install_runs_the_verified_setup() {
    let dir = temp_dir("install");
    let setup = dir.join("Gremlin-Platforms-R2-1.0.3-Setup.exe");
    std::fs::write(&setup, b"x").expect("write");
    let runner = FakeRunner {
        ok: true,
        started: RefCell::new(vec![]),
    };
    let mut store = FakeStore::default();
    assert!(start_pending_install(
        &runner,
        &mut store,
        true,
        Some(&setup),
        "1.0.3"
    ));
    assert_eq!(store.pending.0, "1.0.3");
    assert_eq!(store.saves, 1);
    let started = runner.started.borrow();
    assert_eq!(started[0].0, setup);
    assert!(started[0].1.contains(&"/LAUNCH=1".to_string()));
    assert!(started[0]
        .1
        .last()
        .is_some_and(|a| a.starts_with("/LOG=") && a.ends_with(".log")));
    assert_eq!(started[0].2, dir);
    drop(started);

    // Not asked for, no path, or the file is gone: nothing starts.
    let runner = FakeRunner {
        ok: true,
        started: RefCell::new(vec![]),
    };
    let mut store = FakeStore::default();
    assert!(!start_pending_install(
        &runner,
        &mut store,
        false,
        Some(&setup),
        "1.0.3"
    ));
    assert!(!start_pending_install(
        &runner, &mut store, true, None, "1.0.3"
    ));
    let _ = std::fs::remove_file(&setup);
    assert!(!start_pending_install(
        &runner,
        &mut store,
        true,
        Some(&setup),
        "1.0.3"
    ));
    assert!(runner.started.borrow().is_empty());

    // The installer fails to start: the marks go again.
    std::fs::write(&setup, b"x").expect("write");
    let runner = FakeRunner {
        ok: false,
        started: RefCell::new(vec![]),
    };
    let mut store = FakeStore::default();
    assert!(!start_pending_install(
        &runner,
        &mut store,
        true,
        Some(&setup),
        "1.0.3"
    ));
    assert_eq!(store.pending, (String::new(), String::new()));
    assert_eq!(store.saves, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_update_note_and_leftover_cleanup() {
    assert_eq!(note_failed_update("", "", "1.0.0"), None);
    assert_eq!(note_failed_update("1.0.0", "x", "1.0.0"), None);
    assert_eq!(note_failed_update("bad", "x", "1.0.0"), None);
    let f = note_failed_update("1.0.3", "C:/u/updates/setup.exe", "1.0.0").expect("note");
    assert_eq!(f.version, "1.0.3");
    assert!(f.log.ends_with("setup.log"));
    assert_eq!(
        note_failed_update("1.0.3", "", "1.0.0").expect("note").log,
        ""
    );

    assert!(should_clean_leftovers("1.0.0", "1.0.1"));
    assert!(!should_clean_leftovers("", "1.0.1"));
    assert!(!should_clean_leftovers("1.0.1", "1.0.1"));
    assert!(!should_clean_leftovers("1.0.2", "1.0.1"));
    assert!(is_leftover_installer(
        "Gremlin-Platforms-R2-1.0.3-Setup.exe"
    ));
    assert!(!is_leftover_installer("setup.LOG"));
}
