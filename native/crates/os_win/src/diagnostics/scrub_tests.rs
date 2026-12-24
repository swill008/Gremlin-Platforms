// SPDX-License-Identifier: GPL-3.0-only

//! The folder scrub of Save Diagnostics (01 S132, tour T2): every way a path is written and
//! Windows' known folders. Each test fails on the old code, as its note says.

use super::scrub::{known_folders_from, short_path, user_folders_with, user_names_with};
use super::*;

fn zed() -> Vec<Folder> {
    folder_pairs(&[(r"C:\Users\Zed", USER_FOLDER)])
}

/// Fails on the old code: a path inside a JSON string that is itself inside a JSON string
/// (four backslashes between the parts, configuration.json line 616) kept `C:\\\\Users\\\\Zed`,
/// so the privacy check later flagged it; the old separator took one or two backslashes only.
#[test]
fn every_way_a_path_is_written_is_found() {
    let forms = [
        r"C:\Users\Zed\x",
        r"C:\\Users\\Zed\\x",
        r"C:\\\\Users\\\\Zed\\\\x",
        r"c:/users/zed/x",
        r"C:\Users/Zed\x",
    ];
    for form in forms {
        let got = scrub_folders(form, &zed());
        assert!(got.starts_with(USER_FOLDER), "{form} -> {got}");
        assert!(!got.to_lowercase().contains("zed"), "{form} -> {got}");
        assert!(got.ends_with('x'), "{form} -> {got}");
    }
}

/// Fails on the old code: the folder's parts did not match across four backslashes, so the name
/// replacement alone ran and left `C:\\\\Users\\\\<user name>`.
#[test]
fn a_json_in_json_path_loses_the_whole_user_folder() {
    let text = r#"{"path": "C:\\\\Users\\\\Zed\\\\AppData\\\\Local\\\\app.exe"}"#;
    assert_eq!(
        scrub_text(text, &["Zed".to_owned()], &zed()),
        r#"{"path": "<user folder>\\\\AppData\\\\Local\\\\app.exe"}"#
    );
}

/// Fails on the old code: a `file:///` address writes a space as `%20`, which the folder's
/// space did not match, so the data folder of this address stayed whole.
#[test]
fn a_file_address_is_found_with_its_percent_spaces() {
    let folders = folder_pairs(&[(r"C:\Users\Zed\Gremlin Platforms", DATA_FOLDER)]);
    assert_eq!(
        scrub_folders(
            "see file:///C:/Users/Zed/Gremlin%20Platforms/logs/a.log now",
            &folders
        ),
        "see file:///<data folder>/logs/a.log now"
    );
}

/// Guard (passes on the old code too): the wider separator does not make a longer name the folder.
#[test]
fn a_run_of_separators_does_not_make_a_longer_name_the_folder() {
    let text = r"C:\\Users\\Zedd\\x and C:\Users\Zed2";
    assert_eq!(scrub_folders(text, &zed()), text);
}

fn moved() -> Vec<Folder> {
    let mut list = zed();
    list.extend(folder_pairs(&[
        (r"E:\Users\Zed\Documents", "<Documents>"),
        (r"C:\Users\Zed\Documents", "<Documents>"),
        (r"C:\Users\Zed\Desktop", "<Desktop>"),
        (r"C:\Users\Zed\Documents\Gremlin Platforms", DATA_FOLDER),
    ]));
    list
}

/// New behaviour, given the known folders as pairs (the list's source is
/// `windows_known_folders_are_read_and_marked`): a Documents folder moved to E: is replaced too,
/// and one inside the user's folder is `<Documents>`, not `<user folder>\Documents`.
#[test]
fn a_known_folder_is_replaced_wherever_it_is() {
    let got = scrub_folders(
        r"a E:\Users\Zed\Documents\GitHub\r b C:\Users\Zed\Desktop\n.txt c C:\Users\Zed\Music\m",
        &moved(),
    );
    assert_eq!(
        got,
        r"a <Documents>\GitHub\r b <Desktop>\n.txt c <user folder>\Music\m"
    );
}

/// Guard: the longest folder wins, so the data folder inside Documents stays `<data folder>`
/// and the rest of Documents becomes `<Documents>`.
#[test]
fn the_longest_folder_still_wins_among_known_folders() {
    let got = scrub_folders(
        r"C:\Users\Zed\Documents\Gremlin Platforms\a and C:\Users\Zed\Documents\b",
        &moved(),
    );
    assert_eq!(got, r"<data folder>\a and <Documents>\b");
}

/// Fails on the old code (it does not compile: `known_folders` did not exist): Windows names
/// the known folders and every one it names carries one of our marks. A smoke test only: what
/// Windows names is this PC's own, so the scrub is proved on given paths below.
#[test]
fn windows_known_folders_are_read_and_marked() {
    let marks: Vec<&str> = known_folder_marks().collect();
    assert_eq!(
        marks,
        [
            "<Desktop>",
            "<Documents>",
            "<Downloads>",
            "<Pictures>",
            "<Music>",
            "<Videos>",
            "<OneDrive>",
            "<Saved Games>",
            "<AppData>",
            "<Local AppData>",
            "<Favorites>",
            "<Links>"
        ]
    );
    let found = known_folders();
    // Windows always names some known folders, for any account.
    assert!(!found.is_empty());
    for (path, mark) in &found {
        assert!(marks.contains(mark), "{mark}");
        assert!(!path.trim().is_empty());
    }
}

/// Fails on the old code only on a PC where two known folders share one path (Music and Videos
/// moved to one folder made the old test's mark check fail); its value is that it no longer
/// reads this PC's folders: each of the 12 given folders is hidden under its own mark, and where
/// two marks share one path the first wins and nothing panics.
#[test]
fn known_folders_from_hides_each_under_its_mark_and_survives_a_shared_path() {
    let marks: Vec<&'static str> = known_folder_marks().collect();
    let paths: Vec<(String, &'static str)> = marks
        .iter()
        .enumerate()
        .map(|(n, mark)| (format!(r"X:\Fake\Folder{n}"), *mark))
        .collect();
    let found = known_folders_from(paths);
    assert_eq!(found.len(), 12);
    for (n, mark) in marks.iter().enumerate() {
        assert_eq!(
            scrub_folders(&format!(r"X:\Fake\Folder{n}\a.txt"), &found),
            format!(r"{mark}\a.txt")
        );
    }
    // Two marks, one path: the first listed wins (equal lengths keep their order).
    let shared = known_folders_from(vec![
        (r"X:\Media".to_owned(), "<Music>"),
        (r"X:\Media".to_owned(), "<Videos>"),
    ]);
    assert_eq!(scrub_folders(r"X:\Media\a.txt", &shared), r"<Music>\a.txt");
    // A folder inside another: the longer one wins.
    let nested = known_folders_from(vec![
        (r"X:\Media".to_owned(), "<Music>"),
        (r"X:\Media\Clips".to_owned(), "<Videos>"),
    ]);
    assert_eq!(
        scrub_folders(r"X:\Media\Clips\a.txt", &nested),
        r"<Videos>\a.txt"
    );
}

/// Fails on the old code: `user_folders` held the user's folder only, so a moved Documents
/// folder was never hidden.
#[test]
fn user_folders_hold_the_users_folder_and_the_known_folders() {
    let list = user_folders(r"C:\Users\Zed");
    assert_eq!(list[0], (r"C:\Users\Zed".to_owned(), USER_FOLDER));
    assert!(list.len() > 1);
    assert!(user_folders("")
        .iter()
        .all(|(_, mark)| *mark != USER_FOLDER));
}

/// Fails on the old code: the list held six folders, so a OneDrive, Saved Games or AppData path
/// kept its whole folder (01 S132: "the others Windows names as known folders").
#[test]
fn onedrive_saved_games_and_appdata_are_known_folders_too() {
    let folders = folder_pairs(&[
        (r"F:\OneDrive - Zed Family", "<OneDrive>"),
        (r"C:\Users\Zed\Saved Games", "<Saved Games>"),
        (r"C:\Users\Zed\AppData\Roaming", "<AppData>"),
    ]);
    let marks: Vec<&str> = known_folder_marks().collect();
    for (_, mark) in &folders {
        assert!(marks.contains(mark), "{mark} is not a known folder's mark");
    }
    assert_eq!(
        scrub_folders(r"a F:\OneDrive - Zed Family\Gremlin\x", &folders),
        r"a <OneDrive>\Gremlin\x"
    );
    // Windows names them on a PC that has them: each found one is scrubbed by its mark.
    for (path, mark) in known_folders() {
        assert!(marks.contains(&mark));
        assert!(!path.is_empty());
    }
    assert!(known_folders().iter().any(|(_, m)| *m == "<Saved Games>"));
}

/// Fails on the old code (it does not compile: `user_names_with`, `user_folders_with` did not
/// exist): the 8.3 short form of the user's folder is the user's name and folder too.
#[test]
fn the_short_form_of_the_users_folder_is_scrubbed() {
    let short = Some(r"C:\Users\STACIE~1");
    let profile = r"C:\Users\Stacie Williamson";
    let names = user_names_with("StacieW", profile, short);
    assert!(names.contains(&"STACIE~1".to_owned()), "{names:?}");
    let folders = user_folders_with(profile, short);
    for text in [
        r"temp C:\Users\STACIE~1\AppData\Local\Temp\qt.tmp",
        r#"{"temp": "C:\\Users\\STACIE~1\\AppData"}"#,
        r"\Device\HarddiskVolume3\Users\STACIE~1\x",
    ] {
        let got = scrub_text(text, &names, &folders);
        assert!(!got.contains("STACIE"), "{text} -> {got}");
    }
    assert_eq!(
        scrub_text(r"C:\Users\STACIE~1\x", &names, &folders),
        r"<user folder>\x"
    );
    // Without a short form the list is as before.
    assert_eq!(
        user_folders_with(profile, None).len(),
        user_folders(profile).len() - usize::from(short_path(profile).is_some())
    );
}

/// Fails on the old code (it does not compile: `short_path` did not exist): Windows gives the
/// short form of a path that has one, and nothing for a path that is not there.
#[test]
fn short_path_is_asked_of_windows() {
    assert_eq!(short_path(""), None);
    assert_eq!(short_path(r"C:\no such folder here\x"), None);
    let program_files = r"C:\Program Files";
    if let Some(short) = short_path(program_files) {
        assert!(short.contains('~'), "{short}");
    }
}

/// Fails on the old code: a known folder that is a whole drive hid every path on it, so the
/// privacy check no longer saw a drive. A folder with one part is left out. (The old test read this
/// PC's folders, which are never a drive root, so it passed without the filter.)
#[test]
fn a_known_folder_at_a_drive_root_is_left_out() {
    let kept = known_folders_from(vec![
        (r"D:\".to_owned(), "<Documents>"),
        ("E:/".to_owned(), "<Music>"),
        (r"D:\Docs".to_owned(), "<Pictures>"),
    ]);
    assert_eq!(kept, vec![(r"D:\Docs".to_owned(), "<Pictures>")]);
}

/// Fails on the old code: Local AppData, Favorites and Links were not known folders.
#[test]
fn local_appdata_favorites_and_links_are_known_folders() {
    let marks: Vec<&str> = known_folder_marks().collect();
    for mark in ["<Local AppData>", "<Favorites>", "<Links>"] {
        assert!(marks.contains(&mark), "{mark}");
    }
}
