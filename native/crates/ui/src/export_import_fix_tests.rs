// SPDX-License-Identifier: GPL-3.0-only

//! D-XI-FIXES (claude/plans/export-import-fixes-contract.md): the Export / Import Device window
//! as a person meets it. The real `qml/DialogDevicePack.qml` is loaded whole, off-screen, as the
//! root of a QML test file, so an old or new source is what runs. Only what the window imports
//! from the program is pretended:
//!
//! - `DevicePackModel` (the Rust backend) answers from a script of JSON texts and records its
//!   calls (`_hw.calls`),
//! - `Style`, `FilePicker`, `MessageLine`, `DismissibleDialog`, `ToolWindowMemory` and
//!   `DisabledReason` are small stand-ins, `Helpers.closeActionPanes` runs its callback at once
//!   or holds it until the test lets it go, and `RunningNote` is the real file's own text rules
//!   with a `running` switch the window sets from `backend.gremlinActive`.
//!
//! The root's own `Component.onCompleted` is renamed `_realCompleted` and called first, so the
//! window starts exactly as it does in the program, then the test's script runs in the window's
//! own scope (its ids, functions and the stand-ins). What a script reads is returned as text.
//!
//! What the script needs from the window, so a change there is known to break these tests:
//! the ids `_hw`, `_importPage` (`.saveAs`), `_message`, `_warn` (`.warnText`, `.links`), `_ignored`, `_ignoredText`; the
//! functions `openFile`, `askImport`, `runImport`, `selectionJson`, `reloadDevices`,
//! `refreshExport`; the object names `packImport`, `packUndo`, `packReplace`,
//! `packExportButton`; the backend calls `packDevices`, `peekPackDeviceById`, `peekPackZip`,
//! `previewPackImport`, `importPack`, `canUndoPackImport`, `keepPackImport`, `undoPackImport`,
//! `dropPackPreview`, `defaultExportUrl(name, guid)`, `exportFolderUrl`, `exportPackAsync`, `showFolder`
//! and the property `packExporting`. A new backend call or a new Gremlin type in the window
//! must be added to the stand-ins here (the load error says which is missing).
//!
//! Each test runs alone in a child copy of the test program (the one-application-per-process
//! guard: the platform is set inside Qt and asserted before any Qt work).

#![allow(clippy::expect_used)] // tests: the real sources must hold what they cut

use gremlin_ui_shim::app_ffi::app_shim;

use crate::profile_qml_model::qml_check;

const CHILD: &str = "GREMLIN_XIFIX_CHILD";

use crate::qml_text_tests::src;

/// Runs the test named `name` alone in a child copy of the test program (waits at most 2 min)
/// and returns false; in the child it starts the off-screen application and returns true.
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
fn in_child(name: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        if app_shim::app_platform_name().is_empty() {
            let args = vec!["gremlin_ui_xifix_test.exe".to_owned()];
            assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
        }
        assert_eq!(app_shim::app_platform_name(), "offscreen");
        return true;
    }
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let full = format!("export_import_fix_tests::{name}");
    // --include-ignored: the child must run the one test it is asked for, also a marked one.
    let mut child = Command::new(exe)
        .args([
            "--exact",
            &full,
            "--include-ignored",
            "--test-threads=1",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
    false
}

// ---- the window, loaded whole ---------------------------------------------------------------

/// The real `RunningNote.qml` as an inline component: its own text rules, with `running`
/// standing in for `backend.gremlinActive` (the window sets it).
fn running_note_stub() -> String {
    let text = src(include_str!("../../../../qml/RunningNote.qml"));
    let at = text.find("\nLabel {\n").expect("RunningNote's Label") + "\nLabel {\n".len();
    let end = text.rfind('}').expect("RunningNote's end");
    let body = text[at..end]
        .replace(
            "visible: !!(backend && backend.gremlinActive)",
            "visible: running",
        )
        .replace("color: Style.warn", "color: \"red\"")
        .replace("Style.dp(12)", "12");
    assert!(
        body.contains("visible: running"),
        "RunningNote's visible rule changed"
    );
    assert!(
        !body.contains("Style."),
        "RunningNote uses another Style value"
    );
    assert!(
        !body.contains("backend"),
        "RunningNote reads the backend another way"
    );
    format!("    component RunningNote: Label {{\n        property bool running: false\n{body}\n    }}\n")
}

/// The real `MessageLine.qml` as an inline component (its own layout and text height rules),
/// over the `_st` stand-in for `Style`.
fn message_line_stub() -> String {
    let text = src(include_str!("../../../../qml/MessageLine.qml"));
    let at = text
        .find("\nRectangle {\n")
        .expect("MessageLine's Rectangle")
        + "\nRectangle {\n".len();
    let end = text.rfind('}').expect("MessageLine's end");
    let body: String = text[at..end]
        .lines()
        .filter(|l| !l.trim_start().starts_with("import "))
        .map(|l| format!("{l}\n"))
        .collect::<String>()
        .replace("Style.", "_st.");
    format!("    component MessageLine: Rectangle {{\n{body}\n    }}\n")
}

/// The real `FileLinks.qml` as an inline component, over the `_st` and `FilePicker` stand-ins.
fn file_links_stub() -> String {
    let text = src(include_str!("../../../../qml/FileLinks.qml"));
    let at = text
        .find("\nColumnLayout {\n")
        .expect("FileLinks' ColumnLayout")
        + "\nColumnLayout {\n".len();
    let end = text.rfind('}').expect("FileLinks' end");
    let body = text[at..end].replace("Style.", "_st.");
    format!("    component FileLinks: ColumnLayout {{\n{body}\n    }}\n")
}

/// The stand-ins and helpers put into the window's root. `ANSWERS` is the backend's script.
const STUBS: &str = r##"
    property string result: ""
    property var backend: _hostBackend
    Component.onCompleted: {
        try {
            _realCompleted()
            result = run()
        } catch (e) {
            result = "exception: " + e
        }
    }
    QtObject {
        id: _hostBackend
        property bool gremlinActive: false
        signal profileChanged()
    }
    // The program's own notices the window follows; a test sends them by hand.
    component ViewerDeviceModel: QtObject { signal modelReset() }
    component ModuleFileWatch: QtObject { signal changed() }
    component NamesStub: QtObject { signal changed() }
    NamesStub { id: _namesStub }
    QtObject {
        id: _factory
        function create(type, owner, options) { return _namesStub }
    }
    QtObject {
        id: _st
        property int fontSize: 14
        property color background: "#101010"
        property color bgCard: "#202020"
        property color bgRaised: "#282828"
        property color danger: "#c00000"
        property color accent: "#0060c0"
        property color fg: "#e0e0e0"
        property color fgMuted: "#a0a0a0"
        property color foreground: "#ffffff"
        property color line: "#404040"
        property color warn: "#e0a000"
        property color dangerText: "#ff8080"
        property string iconFont: ""
        function alpha(c, a) { return Qt.rgba(c.r, c.g, c.b, a) }
        function dp(x) { return x }
        function fitWidth(w, screen) { return w }
        function fitHeight(h, screen) { return h }
    }
    // Helpers.closeActionPanes: at once, or held until release() (a pane asking first).
    QtObject {
        id: _helpers
        property bool hold: false
        property var pending: []
        function closeActionPanes(f) {
            if (hold)
                pending.push(f)
            else
                f()
        }
        function release() {
            var p = pending
            pending = []
            for (var i = 0; i < p.length; ++i)
                p[i]()
        }
    }
    component ToolWindowMemory: QtObject {
        property var host
        property string name
        property real defaultWidth
        property real defaultHeight
    }
    component FilePicker: QtObject {
        property string kind
        property string mode
        property string title
        property string defaultSuffix
        property var nameFilters: []
        property var folder
        property var currentFile
        property string startIn
        property var _memory: ({ linkFolder: function(path) { return "here:" + path } })
        signal picked(var selected)
        function open() {}
        function localPath(url) { return String(url).replace("file:///", "") }
    }
    component DismissibleDialog: QtObject {
        function confirmThen() {}
        function open() {}
    }
    component DisabledReason: QtObject {
        property var target
        property string reason
    }
MESSAGELINE
FILELINKS
RUNNING
    component DevicePackModel: QtObject {
        property bool packExporting: false
        signal packExported(string raw)
        property var answers: ANSWERS
        property var calls: []
        // The selection the last import was asked with.
        property string sent: ""
        function packDevices() { calls.push("packDevices"); return JSON.stringify({ devices: answers.devices }) }
        function peekPackDeviceById(name, guid) { calls.push("peekPackDeviceById"); return JSON.stringify(answers.peek) }
        function peekPackZip(url) { calls.push("peekPackZip"); return JSON.stringify(answers.zip) }
        function previewPackImport(url, name, sel) { calls.push("previewPackImport"); return JSON.stringify(answers.preview) }
        function importPack(url, target, sel) { calls.push("importPack"); sent = sel; return JSON.stringify(answers.imp) }
        function canUndoPackImport() { return answers.canUndo === true }
        function keepPackImport() { calls.push("keepPackImport") }
        function undoPackImport(force) { calls.push("undoPackImport"); return JSON.stringify(answers.undo) }
        function dropPackPreview() {}
        function defaultExportUrl(name, guid) { calls.push("defaultExportUrl " + name + " " + guid); return "file:///C:/files/" + name + "_map.gmap" }
        function exportFolderUrl() { return "" }
        function exportPackAsync(name, dest, opts) { calls.push("exportPackAsync"); return JSON.stringify({ ok: true }) }
        function showFolder(path) {}
        function packHasProfile() { return true }
        function takePackExportResult() { return "" }
        function peekPackSize(name, guid, opts) { return JSON.stringify({ ok: true, bytes: 12288, sizeText: "12 KB" }) }
    }
    function xKids(o) {
        var r = []
        if (!o)
            return r
        var lists = [o.data, o.contentData]
        for (var l = 0; l < lists.length; ++l) {
            var list = lists[l]
            if (list === undefined || list === null)
                continue
            for (var i = 0; i < list.length; ++i)
                r.push(list[i])
        }
        if (o.contentItem)
            r.push(o.contentItem)
        return r
    }
    function xAll() {
        var out = []
        var todo = [_win]
        while (todo.length) {
            var o = todo.pop()
            if (!o || out.indexOf(o) >= 0)
                continue
            out.push(o)
            var k = xKids(o)
            for (var i = 0; i < k.length; ++i)
                todo.push(k[i])
        }
        return out
    }
    function xNamed(name) {
        var all = xAll()
        for (var i = 0; i < all.length; ++i) {
            if (all[i].objectName === name)
                return all[i]
        }
        return null
    }
    function xWhere(test) {
        var all = xAll()
        var out = []
        for (var i = 0; i < all.length; ++i) {
            if (test(all[i]))
                out.push(all[i])
        }
        return out
    }
    function run() {
        try {
SCRIPT
        } catch (e) {
            return "exception: " + e
        }
    }
"##;

/// What the backend answers unless a test overrides a key: one stick that can be exported,
/// and a file from it with an input module and one output.
const DEFAULTS: &str = r#"({
    devices: [{ name: "Test Stick", guid: "7e570001-0001-7e57-7e57-000000000001", label: "Test Stick", canExport: true, hasFile: true }],
    peek: { ok: true, device: "Test Stick", sizeText: "12 KB", photoUrl: "", modes: [{ name: "Default", count: 2 }, { name: "Combat", count: 1 }] },
    zip: { ok: true, suggestedName: "Test Stick", exportedName: "Test Stick",
           match: { name: "Test Stick", guid: "7e570001-0001-7e57-7e57-000000000001" }, notes: {}, drivers: [], photoUrl: "",
           sections: [
               { id: "in", kind: "input", title: "Input module", items: [{ id: "in/module", title: "Module file", checked: true }] },
               { id: "out:vJoy 1", kind: "output", title: "vJoy 1", target: "vJoy 1", items: [{ id: "out:vJoy 1/module", title: "Module file", checked: true }] }
           ] },
    preview: { ok: true, device: "Test Stick", pieces: ["The input module"], modes: [], hasModuleFile: true },
    imp: { ok: true, report: "Imported." },
    undo: { ok: true },
    canUndo: false
})"#;

/// The window's pieces (`qml/DevicePack*.qml`, the split of 2026-12-20): the window and the
/// stand-in are one file here, so each piece is put in as an inline component of that file.
const PIECES: [(&str, &str); 4] = [
    (
        "DevicePackExportPage",
        include_str!("../../../../qml/DevicePackExportPage.qml"),
    ),
    (
        "DevicePackImportPage",
        include_str!("../../../../qml/DevicePackImportPage.qml"),
    ),
    (
        "DevicePackWarnDialog",
        include_str!("../../../../qml/DevicePackWarnDialog.qml"),
    ),
    (
        "DevicePackMark",
        include_str!("../../../../qml/DevicePackMark.qml"),
    ),
];

/// The window's text with every piece added as `component Name: Root { ... }` before the
/// root's closing brace (the pieces' imports and header comments are left out).
fn window_with_pieces() -> String {
    let mut text = src(include_str!("../../../../qml/DialogDevicePack.qml"));
    let close = text.rfind("\n}").expect("the window's closing brace") + 1;
    let mut inline = String::new();
    for (name, file) in PIECES {
        let file = src(file);
        let mut lines = file
            .lines()
            .filter(|l| !l.starts_with("import "))
            .skip_while(|l| l.trim().is_empty() || l.starts_with("//"));
        let root = lines.next().expect("the piece's root line");
        let kind = root.strip_suffix(" {").expect("a root type");
        inline.push_str(&format!("\n    component {name}: {kind} {{\n"));
        for line in lines {
            if line.is_empty() {
                inline.push('\n');
            } else {
                inline.push_str("    ");
                inline.push_str(line);
                inline.push('\n');
            }
        }
    }
    text.insert_str(close, &inline);
    text
}

/// The real window's source, made into a test file: the program's imports taken out, the
/// program's types and `Style` pointed at the stand-ins, the root's own start renamed.
fn window_qml(overrides: &str, script: &str) -> String {
    let text = window_with_pieces();
    let mut kept = String::new();
    // The window's own JavaScript files (`import "confirm.js" as Confirm`), from its folder.
    let mut js_imports = String::new();
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("import \"") {
            if let Some((file, alias)) = rest.split_once('"') {
                js_imports.push_str(&format!("import \"{}\"{alias}\n", file_url("qml", file)));
            }
            continue;
        }
        if t.starts_with("import ") || t.contains("U.Universal.") {
            continue;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    let mut kept = kept
        .replace("Style.", "_st.")
        .replace("Helpers.", "_helpers.")
        .replace("property DevicePackModel ", "property var ")
        .replace("property DeviceNames ", "property var ")
        .replace("ModelFactory.", "_factory.")
        .replace(
            "RunningNote {",
            "RunningNote { running: !!(backend && backend.gremlinActive);",
        );
    // The root's own start (4 spaces in): renamed, so the script can run after it.
    let at = kept
        .find("\n    Component.onCompleted:")
        .expect("the window's own Component.onCompleted");
    let line_end = at + 1 + kept[at + 1..].find('\n').expect("a line end");
    let line = kept[at + 1..line_end].to_owned();
    let rest = line.trim_start_matches("    Component.onCompleted:").trim();
    let renamed = if rest == "{" {
        "    function _realCompleted() {".to_owned()
    } else {
        format!("    function _realCompleted() {{ {rest} }}")
    };
    kept.replace_range(at + 1..line_end, &renamed);
    let root = kept
        .find("ApplicationWindow {\n")
        .expect("the window's root")
        + "ApplicationWindow {\n".len();
    let answers = format!(
        "(function() {{ var d = {DEFAULTS}; var o = {overrides}; for (var k in o) d[k] = o[k]; return d }})()"
    );
    let stubs = STUBS
        .replace("ANSWERS", &answers)
        .replace("RUNNING", &running_note_stub())
        .replace("MESSAGELINE", &message_line_stub())
        .replace("FILELINKS", &file_links_stub())
        .replace("SCRIPT", script);
    let mut out = String::from(
        "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Layouts\nimport QtQuick.Window\n",
    );
    // The window's actions (13 S119) go through the program's own command list.
    out.push_str(&format!(
        "import \"{}\" as Commands\n",
        file_url("theme/Gremlin/Menus", "commands.js")
    ));
    out.push_str(&js_imports);
    out.push('\n');
    out.push_str(&kept[..root]);
    out.push_str(&stubs);
    out.push_str(&kept[root..]);
    out
}

/// A file of the program (`folder` from the repository root) as a file URL test QML imports.
fn file_url(folder: &str, file: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(folder)
        .join(file);
    let path = std::fs::canonicalize(&path).unwrap_or(path);
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.trim_start_matches("//?/");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// Loads the window, runs `script` (which `return`s text) and answers that text. In the parent
/// copy of the test program it runs the test in a child and answers `None`.
fn scenario(name: &str, overrides: &str, script: &str) -> Option<String> {
    if !in_child(name) {
        return None;
    }
    Some(qml_check(&window_qml(overrides, script), &[]))
}

// ---- decision 1: a file that can't be opened says why ----------------------------------------

/// Fails on the old code: `openFile` throws away the core's reason and writes "stick.gmap can't
/// be read. Nothing is open."; the contract's line is "<file name>: <reason> Nothing is open."
#[test]
fn a_file_that_cannot_be_opened_says_the_cores_reason() {
    let Some(got) = scenario(
        "a_file_that_cannot_be_opened_says_the_cores_reason",
        r#"({ zip: { ok: false, error: "This file was made by a newer version of the program." } })"#,
        r#"
        openFile("file:///C:/files/stick.gmap")
        return [_message.text, _message.failed].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "stick.gmap: This file was made by a newer version of the program. Nothing is open.|true"
    );
}

// ---- decision 2: no import while the profile runs --------------------------------------------

/// Fails on the old code: Import and Restore Import stay enabled during a Run (the question is
/// asked, then nothing happens), no reason is given, and the yellow note reads "The profile is
/// running. Changes here take effect the next time it starts." instead of the one sentence.
#[test]
fn import_and_restore_import_are_grey_while_the_profile_runs() {
    let Some(got) = scenario(
        "import_and_restore_import_are_grey_while_the_profile_runs",
        "({})",
        r#"
        _hw.answers.canUndo = true
        openFile("file:///C:/files/stick.gmap")
        var imp = xNamed("packImport")
        var undo = xNamed("packUndo")
        var before = [imp.enabled, undo.enabled].join(",")
        _hostBackend.gremlinActive = true
        var after = [imp.enabled, undo.enabled].join(",")
        var reasons = []
        var wanted = ["packImport", "packUndo"]
        for (var w = 0; w < wanted.length; ++w) {
            var found = xWhere(function(o) {
                return o.reason !== undefined && o.target && o.target.objectName === wanted[w]
            })
            reasons.push(found.length ? found[0].reason : "(none)")
        }
        var notes = xWhere(function(o) { return o.running === true && o.appliesAtOnce !== undefined })
        var texts = []
        for (var n = 0; n < notes.length; ++n)
            texts.push(notes[n].text)
        return [before, after, reasons.join(","), texts.join("/")].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "true,true|false,false|Stop the profile to import.,Stop the profile to import.|The profile is running."
    );
}

// ---- the name box ----------------------------------------------------------------------------

/// Fails on the old code: for a device this PC doesn't have, the file gives no suggested name
/// and `openFile` copies only that, so "Name of the new device" stays empty and Import is grey
/// with no reason. The file's own device name must fill the box.
#[test]
fn the_name_box_takes_the_files_device_name_when_nothing_else_is_suggested() {
    let Some(got) = scenario(
        "the_name_box_takes_the_files_device_name_when_nothing_else_is_suggested",
        r#"({ zip: { ok: true, suggestedName: "", exportedName: "Gladiator EVO", match: null, notes: {}, drivers: [], photoUrl: "",
              sections: [{ id: "in", kind: "input", title: "Input module", items: [{ id: "in/module", title: "Module file", checked: true }] }] } })"#,
        r#"
        openFile("file:///C:/files/evo.gmap")
        return [_importPage.saveAs.text, xNamed("packImport").enabled].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "Gladiator EVO|true");
}

// ---- the lists follow the world --------------------------------------------------------------

/// Fails on the old code: the window reads the device list and the modes only when it starts,
/// when the device or tab changes and after an import, so after another profile is opened (or a
/// device plugged in) the window still shows the old modes and devices, and Export writes a
/// file without wires and says it worked.
///
/// The window is told by `backend.profileChanged` (and the device, name, module file and mode
/// notices), each of which calls `refreshAll` on the next turn; the script has no turns, so it
/// calls `refreshAll` itself and the connection is pinned in the source.
#[test]
fn the_mode_list_follows_another_profile_opened_meanwhile() {
    let Some(got) = scenario(
        "the_mode_list_follows_another_profile_opened_meanwhile",
        "({})",
        r#"
        function modes() {
            var names = []
            for (var i = 0; i < exportModes.length; ++i)
                names.push(exportModes[i].name)
            return names.join(",")
        }
        function learn() {
            _win.refreshAll()
        }
        var first = modes()
        _hw.answers.peek = { ok: true, device: "Test Stick", sizeText: "30 KB", photoUrl: "", modes: [{ name: "Space", count: 4 }] }
        _hw.answers.devices = [
            { name: "Test Stick", guid: "7e570001-0001-7e57-7e57-000000000001", label: "Test Stick", canExport: true, hasFile: true },
            { name: "Throttle", guid: "7e570002-0001-7e57-7e57-000000000002", label: "Throttle", canExport: true, hasFile: true }
        ]
        learn()
        return [first, modes(), _deviceModel.count].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "Default,Combat|Space|2");
    let window = src(include_str!("../../../../qml/DialogDevicePack.qml"));
    for notice in [
        "function onProfileChanged()",
        "function onModelReset()",
        "function onConfigChanged()",
    ] {
        let line = format!("{notice} {{ Qt.callLater(_win.refreshAll) }}");
        assert!(window.contains(&line), "{line}");
    }
}

// ---- one click, one import -------------------------------------------------------------------

/// Fails on the old code: `runImport` has no busy flag, so a second click on Replace while the
/// first import is still starting (a pane asking about unsaved changes, or the dialog's closing
/// transition) imports again, and Restore Import then goes back to the first import only. The
/// stand-in holds the panes' callback, so both clicks happen before the import runs.
#[test]
fn a_second_click_on_replace_does_not_import_again() {
    let Some(got) = scenario(
        "a_second_click_on_replace_does_not_import_again",
        "({})",
        r#"
        openFile("file:///C:/files/stick.gmap")
        _helpers.hold = true
        askImport()
        var replace = xNamed("packReplace")
        for (var i = 0; i < 2; ++i) {
            // A greyed button can't be clicked.
            if (replace.enabled)
                replace.clicked()
        }
        _helpers.release()
        var imports = 0
        for (var c = 0; c < _hw.calls.length; ++c) {
            if (_hw.calls[c] === "importPack")
                ++imports
        }
        return imports
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "1");
}

// ---- output names after the same file is opened twice ----------------------------------------

/// Fails on the old code: `loadPack` sets `sections` before `targets`, and each output's name
/// box reads `targets` when it is made, so the box of the file opened a second time shows the
/// name typed for the first, while `selectionJson` (what the import uses) has the file's own.
#[test]
fn an_output_name_box_shows_what_the_import_will_use_after_the_file_is_opened_twice() {
    let Some(got) = scenario(
        "an_output_name_box_shows_what_the_import_will_use_after_the_file_is_opened_twice",
        "({})",
        r#"
        var _seen = null
        function box() {
            // Only in a row that is still shown: a replaced row goes a turn later.
            var found = xWhere(function(o) {
                return o.placeholderText === "Output name on this machine"
            })
            // The row made last: the replaced one goes a turn later, and the script has no turns.
            var made = null
            for (var i = 0; i < found.length; ++i) {
                if (!_seen || found[i] !== _seen)
                    made = found[i]
            }
            _seen = made
            return made
        }
        openFile("file:///C:/files/stick.gmap")
        var first = box()
        first.text = "My vJoy"
        first.textEdited()
        openFile("file:///C:/files/stick.gmap")
        var second = box()
        var sent = JSON.parse(selectionJson()).outputs["vJoy 1"]
        return [second.text === sent, second.text, sent].join("|")
        "#,
    ) else {
        return;
    };
    assert!(got.starts_with("true|"), "{got}");
}

// ---- the refusal instead of the question -----------------------------------------------------

/// Fails on the old code: `askImport` knows nothing of the preview's `refused` text, so an
/// import that can't be done (the same device as a new one, a stick onto a vJoy, two outputs on
/// one vJoy, no name) still opens the Replace question and refuses afterwards. The refusal must
/// be the message, in the failed style, with no question.
#[test]
fn a_refused_import_shows_the_refusal_and_no_question() {
    let Some(got) = scenario(
        "a_refused_import_shows_the_refusal_and_no_question",
        "({})",
        r#"
        openFile("file:///C:/files/stick.gmap")
        _hw.answers.preview = { ok: true, device: "Test Stick", pieces: ["The input module"], modes: [], hasModuleFile: true,
                                refused: "Test Stick already has a device folder here, so this file can't be imported as a new device. Nothing was changed." }
        askImport()
        return [_message.text, _message.failed, _warn.visible, _warn.warnText.text.length].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "Test Stick already has a device folder here, so this file can't be imported as a new device. Nothing was changed.|true|false|0"
    );
}

// ---- what the question lists (decisions 4, 6, 7, 8, 16) --------------------------------------

/// Fails on the old code: the question is made from the old preview keys only, so another
/// device an action names, OSC inputs and targets that will be added and a mode a Change Mode
/// names that isn't here are never shown.
#[test]
fn the_question_lists_what_the_file_brings() {
    let Some(got) = scenario(
        "the_question_lists_what_the_file_brings",
        "({})",
        r#"
        openFile("file:///C:/files/stick.gmap")
        _hw.answers.preview = { ok: true, device: "Test Stick", pieces: ["The input module"], modes: [], hasModuleFile: true,
                                otherDevices: ["Throttle"], missingOsc: ["OSC Button 4"], oscTargets: ["Lights"],
                                wrongModes: ["Night Flight"] }
        askImport()
        var t = _warn.warnText.text
        var parts = ["Uses another device: Throttle.", "Will be added to OSC:", "OSC Button 4", "Lights", "Night Flight"]
        var seen = []
        for (var i = 0; i < parts.length; ++i)
            seen.push(t.indexOf(parts[i]) >= 0)
        return seen.join(",")
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "true,true,true,true,true");
}

/// 08 S137, S139. Fails on the old code: a program was one line of text with nothing to link it
/// by, and keys, addresses, sounds and missing vJoy controls were not said at all.
#[test]
fn the_question_links_programs_and_says_what_the_file_does() {
    let Some(got) = scenario(
        "the_question_links_programs_and_says_what_the_file_does",
        "({})",
        r#"
        openFile("file:///C:/files/stick.gmap")
        var program = { kind: "program", path: "<user>\\tools\\hello.exe", arguments: "--quiet", inputs: ["Button 20 in Keys"] }
        function asked(links, does) {
            return { ok: true, device: "Test Stick", pieces: ["The input module"], modes: [], hasModuleFile: true,
                     facts: { links: links, does: does } }
        }
        _hw.answers.preview = asked([program], ["Types keys: Button 1 in Keys", "Brings 1 sound: beep.wav"])
        askImport()
        var shown = [xNamed("packLinksTitle").text, xNamed("fileLinkTitle").text, xNamed("fileLinkPath").text,
                     xNamed("fileLinkState").text, xNamed("packFacts").text]
        // Nothing is linked until the user does it.
        runImport()
        shown.push(JSON.stringify(JSON.parse(_hw.sent).links))
        askImport()
        var link = xWhere(function(o) { return o.objectName === "fileLinkButton" })
        link[link.length - 1].clicked()
        var picker = xNamed("fileLinkPicker")
        shown.push(picker.startIn)
        picker.picked("file:///C:/Apps/hello.exe")
        runImport()
        shown.push(JSON.stringify(JSON.parse(_hw.sent).links))
        // Another question starts with nothing linked, and an empty one shows no titles.
        _hw.answers.preview = asked([], [])
        askImport()
        shown.push(JSON.stringify(_warn.links.chosen), _warn.links.visible, xNamed("packFactsTitle").visible)
        return shown.join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "Starts programs|Button 20 in Keys starts this program with “--quiet”|\
         <user>\\tools\\hello.exe|Not linked|\
         \u{2022} Types keys: Button 1 in Keys\n\u{2022} Brings 1 sound: beep.wav|{}|\
         here:<user>\\tools\\hello.exe|{\"<user>\\\\tools\\\\hello.exe\":\"C:/Apps/hello.exe\"}|\
         {}|false|false"
    );
}

/// 08 S59a. Fails on the old code: a file from another PC opened with As a new device, and the
/// device was looked for by name alone, so a twin's file went onto the first of the two.
#[test]
fn a_file_goes_onto_the_one_device_it_is_for() {
    let Some(got) = scenario(
        "a_file_goes_onto_the_one_device_it_is_for",
        "({})",
        r#"
        _hw.answers.devices = [
            { name: "Gladiator", guid: "{AAAA}", label: "Gladiator", canExport: true, hasFile: true },
            { name: "Gladiator", guid: "{BBBB}", label: "Gladiator (2)", canExport: false, hasFile: false }
        ]
        reloadDevices()
        function opened(match) {
            _hw.answers.zip = { ok: true, suggestedName: "", exportedName: "Gladiator", match: match, notes: {}, drivers: [],
                                photoUrl: "", sections: [] }
            openFile("file:///C:/files/evo.gmap")
            return [importTarget, _importPage.saveAs.text, importGuid, xNamed("packImportDevice").currentIndex].join(",")
        }
        var all = [opened({ name: "Gladiator", guid: "{BBBB}" })]
        // There and back keeps the twin.
        setTarget("new")
        setTarget("existing")
        all.push([importGuid, JSON.parse(selectionJson()).targetGuid].join(","))
        all.push(opened(null))
        // A Home card's own Import goes onto that card's device, whatever the file says.
        openFor("import", "Gladiator", "{AAAA}")
        all.push(opened({ name: "Gladiator", guid: "{BBBB}" }))
        return all.join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "existing,Gladiator,{BBBB},1|{BBBB},{BBBB}|new,Gladiator,,-1|existing,Gladiator,{AAAA},0"
    );
}

/// A name or a note in the file is shown as it is, never read as markup (picture 1). Fails on
/// the old code: no text of the window said so, and "<b>Bold</b>" came out bold.
#[test]
fn texts_from_the_file_are_plain_text() {
    let Some(got) = scenario(
        "texts_from_the_file_are_plain_text",
        "({})",
        r#"
        var plain = ["packNotes", "packWarningText", "packFacts"]
        return plain.map(function(name) { return xNamed(name).textFormat === Text.PlainText }).join(",")
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "true,true,true");
    // The "Import Ignored" notice names the file and is the shared DismissibleDialog (a
    // popup this scenario does not build): both its labels are plain text.
    let dialog = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../qml/DismissibleDialog.qml"),
    )
    .expect("qml/DismissibleDialog.qml");
    for name in ["dismissibleTitle", "dismissibleMessage"] {
        let at = dialog.find(&format!("objectName: \"{name}\"")).expect(name);
        let label = &dialog[at..dialog[at..].find('}').map_or(dialog.len(), |e| at + e)];
        assert!(
            label.contains("textFormat: Text.PlainText"),
            "{name} must be plain text"
        );
    }
}

// ---- decision 8: what Export left out is said ------------------------------------------------

/// Fails on the old code: the export result's `leftOut` sentences are not read, so the message
/// says only "Wrote <file>" and a person never learns that two unfinished actions are missing.
#[test]
fn an_export_says_what_it_left_out() {
    let Some(got) = scenario(
        "an_export_says_what_it_left_out",
        "({})",
        r#"
        _hw.packExported(JSON.stringify({
            ok: true, path: "C:/files/stick.gmap", sizeText: "12 KB", folderUrl: "file:///C:/files",
            leftOut: ["Left out: 2 unfinished actions (Play Sound on Button 3, Macro on Button 4)."]
        }))
        return [_message.text.indexOf("Wrote C:/files/stick.gmap") === 0,
                _message.text.indexOf("Left out: 2 unfinished actions (Play Sound on Button 3, Macro on Button 4).") >= 0].join(",")
        "#,
    ) else {
        return;
    };
    assert_eq!(got, "true,true");
}

// ---- 08 AU-64: the file name is the name the program shows ------------------------------------

/// Fails on the old code: the click set the id with a separate `setDeviceGuid` call and asked
/// `defaultExportUrl(name)` with the name only, so the file name could miss the alias or twin
/// name whenever the two calls came apart. Now the id goes with the name in the one call.
#[test]
fn the_export_file_name_is_asked_with_the_devices_id() {
    let Some(got) = scenario(
        "the_export_file_name_is_asked_with_the_devices_id",
        "({})",
        r#"
        startExportClick()
        var asked = _hw.calls.filter(function(c) { return c.indexOf("defaultExportUrl") === 0 })
        return [asked.join(";"), String(_save.currentFile), _message.text].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "defaultExportUrl Test Stick 7e570001-0001-7e57-7e57-000000000001|file:///C:/files/Test Stick.gmap|"
    );
}

// ---- 43 modes --------------------------------------------------------------------------------

/// Report 7. Fails on the old code: the mode ticks sit in a flow that pushes Export beyond the
/// window (43 modes: y 2123 of 780) with no scroll bar.
#[test]
fn with_43_modes_the_export_button_is_inside_the_window() {
    let mut modes = String::from("[");
    for i in 1..=43 {
        if i > 1 {
            modes.push(',');
        }
        modes.push_str(&format!("{{ name: \"Mode {i}\", count: 1 }}"));
    }
    modes.push(']');
    let overrides = format!(
        "({{ peek: {{ ok: true, device: \"Test Stick\", sizeText: \"12 KB\", photoUrl: \"\", modes: {modes} }} }})"
    );
    let Some(got) = scenario(
        "with_43_modes_the_export_button_is_inside_the_window",
        &overrides,
        r#"
        _win.visible = true
        var b = xNamed("packExportButton")
        if (!b)
            return "no Export button"
        var bottom = b.mapToItem(_win.contentItem, 0, b.height).y
        return [bottom <= _win.height, Math.round(bottom), _win.height].join(",")
        "#,
    ) else {
        return;
    };
    assert!(got.starts_with("true,"), "{got}");
}

// ---- decision 22: a file that can't be opened keeps Restore Import ---------------------------

/// Fails on the old code: `openFile` calls `keepPackImport` before it looks into the file, so
/// choosing a file that can't be opened ends Restore Import for the import before it. Only a
/// file that opens may end it (08 S82); the button and the failed file's name stay shown.
#[test]
fn a_file_that_cannot_be_opened_keeps_restore_import() {
    let Some(got) = scenario(
        "a_file_that_cannot_be_opened_keeps_restore_import",
        "({})",
        r#"
        _hw.answers.canUndo = true
        openFile("file:///C:/files/a.gmap")
        runImport()
        var good = _hw.answers.zip
        _hw.calls = []
        _hw.answers.zip = { ok: false, error: "The file is empty." }
        openFile("file:///C:/files/b.gmap")
        var keptAfterBad = _hw.calls.indexOf("keepPackImport") >= 0
        var buttonAfterBad = _win.canUndo
        var message = _message.text
        _hw.answers.zip = good
        openFile("file:///C:/files/c.gmap")
        var keptAfterGood = _hw.calls.indexOf("keepPackImport") >= 0
        return [keptAfterBad, buttonAfterBad, keptAfterGood, message].join("|")
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        "false|true|true|b.gmap: The file is empty. Nothing is open."
    );
}

// ---- decision 23: a long import report leaves the list its room ------------------------------

/// Fails on the old code: the message line allows 120 px of text (about 7 lines), so a report
/// with a line per mode makes the bar about 136 px tall and takes the list's room. It must be
/// no taller than about 3 lines of text plus its padding, the text scrolling in it, and the list
/// must stay at least about 3 rows (96 px) high at the default size 860x780.
#[test]
fn a_long_import_report_scrolls_in_three_lines_and_the_list_keeps_its_room() {
    let Some(got) = scenario(
        "a_long_import_report_scrolls_in_three_lines_and_the_list_keeps_its_room",
        "({})",
        r#"
        openFile("file:///C:/files/a.gmap")
        var lines = []
        for (var i = 1; i <= 20; ++i)
            lines.push("Mode " + i + ": 3 actions were imported.")
        _hw.answers.imp = { ok: true, report: lines.join("\n") }
        runImport()
        _win.visible = true
        var bar = _message.height
        var list = xNamed("packList").height
        var scrolls = xNamed("messageScroll").contentHeight > xNamed("messageScroll").height
        return [bar <= 80, list >= 90, scrolls, _win.width, _win.height].join("|") + "|" + Math.round(bar) + "|" + Math.round(list)
        "#,
    ) else {
        return;
    };
    assert!(got.starts_with("true|true|true|860|780|"), "{got}");
}

/// The window sets the smaller text height, MessageLine keeps 120 px for every other window,
/// and the list keeps a 3-row minimum.
#[test]
fn the_message_line_height_is_settable_and_the_window_sets_it() {
    let line = src(include_str!("../../../../qml/MessageLine.qml"));
    assert!(line.contains("    property real maxTextHeight: Style.dp(120)"));
    assert!(!line.contains("readonly property real maxTextHeight"));
    let window = window_with_pieces();
    assert!(window.contains("maxTextHeight: Style.dp(60)"));
    assert!(window.contains("Layout.minimumHeight: Style.dp(96)"));
}

// ---- decision 21: the yellow note says only that the profile is running ----------------------

/// Fails on the old code: History and the Auto Mapping Tool show `RunningNote {}`, which read
/// "The profile is running. Changes here take effect the next time it starts."; the note now
/// has one sentence, and Module Setup's own.
#[test]
fn the_running_note_has_two_sentences_and_no_unused_options() {
    let note = src(include_str!("../../../../qml/RunningNote.qml"));
    assert!(note.contains("\"The profile is running.\""));
    assert!(note.contains("\"The profile is running. Changes you save take effect right away.\""));
    assert!(!note.contains("next time it starts"));
    assert!(!note.contains("whenApplies"));
    assert!(!note.contains("onlyRunning"));
    for file in [
        src(include_str!("../../../../qml/DialogHistory.qml")),
        src(include_str!("../../../../qml/DialogAutoMappingTool.qml")),
        src(include_str!("../../../../qml/DialogDevicePack.qml")),
        src(include_str!("../../../../qml/DialogManageModes.qml")),
    ] {
        assert!(file.contains("RunningNote {"));
        assert!(!file.contains("onlyRunning"));
        assert!(!file.contains("whenApplies"));
    }
}
