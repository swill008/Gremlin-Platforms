// SPDX-License-Identifier: GPL-3.0-only

//! Host-side plugin UI guards (gripe list 2 items 2, 3, 14): they read the QML and the bridge
//! sources only; no Qt and no program start.

use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// A source file without its `//` comment lines.
fn code(rel: &str) -> String {
    fs::read_to_string(repo().join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Item 3. Fails on the old code: the list took 0.42 of the width, the three sections were
/// `TextCard`s (no bullets) and "Where it is" was two lines with "(Comes with the program)".
#[test]
fn plugins_window_is_a_narrow_list_with_bullets() {
    let win = code("qml/WindowPlugins.qml");
    assert!(
        win.contains("_split.width * 0.28"),
        "the list is about a third of the width"
    );
    assert!(
        win.contains("component BulletCard"),
        "bullet points need their own card"
    );
    for name in ["pluginCan", "pluginReads", "pluginWrites"] {
        let at = win.find(&format!("objectName: \"{name}\"")).expect(name);
        let start = win[..at].rfind('{').expect("open brace");
        assert!(
            win[..start].trim_end().ends_with("BulletCard"),
            "{name} must be a BulletCard"
        );
    }
    assert!(win.contains("Comes with the program\"") && !win.contains("(Comes with the program)"));
    assert!(
        win.contains("Style.fitHeight(Style.dp(980), Screen)")
            && win.contains("Style.fitWidth(Style.dp(1280), Screen)"),
        "all four sections fit"
    );
}

/// Item 14. Fails on the old code: the footer had only the saved line, Health had no Plugins
/// part, and the Health button's number could not be switched.
#[test]
fn notices_show_in_the_footer_and_in_health_but_not_in_the_red_number() {
    let main = code("qml/Main.qml");
    // The footer and the toolbar are pieces of the main window (to-do 224).
    let footer = code("qml/MainFooter.qml");
    let toolbar = code("qml/MainToolbar.qml");
    assert!(footer.contains("objectName: \"pluginNoticeLine\""));
    assert!(main.contains("readonly property bool pluginNoticesInRedNumber: false"));
    assert!(toolbar.contains(
        "(mainWindow.pluginNoticesInRedNumber ? mainWindow.pluginNotices.length : 0)"
    ));
    let line_at = footer.find("objectName: \"pluginNoticeLine\"").unwrap();
    let line = &footer[line_at..(line_at + 1200).min(footer.len())];
    assert!(
        line.contains("textFormat: Text.PlainText"),
        "a plugin's text is untrusted"
    );
    assert!(
        line.contains("Commands.trigger(\"tools.health\")"),
        "a click opens Health"
    );

    let health = code("qml/DialogHealth.qml");
    assert!(health.contains("objectName: \"healthPlugins\""));
    assert!(health.contains("objectName: \"healthPluginDismiss\""));
    // The Dismiss button runs the declared action, which dismisses the notice (S116 action list).
    assert!(health.contains("run: (a) => { self._pluginsModel.dismissNotice(a.row) }"));
    assert!(health.contains(
        "Commands.runOwn(_root._actions, \"health.plugins.dismiss\", {row: String(modelData.id)})"
    ));
    assert!(!health.contains("pluginNotices.length + ") && !health.contains("healthBrokenCount"));
}

/// Item 2. Fails on the old code: the bridge had no `openPath` or `pathExists`.
#[test]
fn the_bridge_opens_and_checks_paths() {
    let bridge = code("native/crates/ui/src/plugin_bridge.rs");
    assert!(bridge.contains("fn open_path(self: &PluginBridge, path: &QString) -> QString;"));
    assert!(bridge.contains("fn path_exists(self: &PluginBridge, path: &QString) -> bool;"));
    let model = code("native/crates/ui/src/plugins_model.rs");
    assert!(model.contains("fn dismiss_notice(self: Pin<&mut PluginsModel>, id: i32);"));
}
