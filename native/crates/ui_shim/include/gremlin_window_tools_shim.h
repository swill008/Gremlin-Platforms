// SPDX-License-Identifier: GPL-3.0-only
// The control API's window tools (13 S38-S44, D-RUST-J-WINDOW-TOOLS): the Qt half. Windows
// and items cross as pointer-sized integers; each is checked against the live windows / the
// items of the last `items_json` walk before use. Keys and mouse events go into the program's
// own window through Qt's in-program window-system queue (qt_handleKeyEvent /
// qt_handleMouseEvent, the path QTest uses), never through the OS. Main (Qt) thread only.
// The rules (names, picking, key names, answers) are Rust: native/crates/ui/src/
// window_plumbing/tools.rs.
#pragma once
#include <QtGui/QImage>
#include <cstddef>
#include <cstdint>

#include "rust/cxx.h"

namespace gremlin_window_tools {

// The application's QQuickWindows as JSON [{"ptr", "title", "visible", "main"}] in top-level
// order ("ptr" a decimal string).
rust::String windows_json();
// The window's shown item tree (content plus overlay) as JSON nodes {id (pre-order), ptr,
// classes, objectName, text, readOnly, checkable, checked, enabled, placeholder, x, y, width,
// height, focus, color, selected, tooltip, popup, value, children}; "null" when the window is
// gone. Remembers the walked items for the calls below.
rust::String items_json(std::size_t window);
// {"x","y","width","height"} of the window, "null" when gone.
rust::String window_geometry(std::size_t window);
// The pre-order id (in the last walk) of the window's active focus item, -1 for none.
std::int32_t focused_id(std::size_t window);
// Makes the window the active one (when it is not) and lets the activation arrive.
void activate(std::size_t window);
// Gives item `id` of the last walk the keyboard focus; false when it is gone.
bool focus_item(std::int32_t id);
// One key press or release into the window (`modifiers` Qt::KeyboardModifiers bits).
void key(std::size_t window, std::int32_t key, std::int32_t modifiers, rust::Str text,
         bool press);
// One mouse event in the window at (x, y) in its pixels: kind 0 press, 1 release, 2 move;
// `button` 1 left, 2 right, 4 middle; `held` the buttons down after the event. `gap_ms`
// moves the event clock on first (a fresh click: more than the double-click time).
void mouse(std::size_t window, std::int32_t kind, double x, double y, std::int32_t button,
           std::int32_t held, std::int32_t gap_ms);
// Resizes the window (its minimum and maximum apply); "<width>x<height>" afterwards.
rust::String resize(std::size_t window, std::int32_t width, std::int32_t height);
// window.set on item `id` of the last walk: kind 1 combo box, 2 spin box, 3 slider, 4 tab bar.
// `by_index` picks the combo box's / tab bar's entry `number`; else `text` names it (exact,
// then any case) or `number` is the spin box's / slider's value. JSON {"value"} afterwards,
// {"missing": true} when the entry isn't there, "null" when the item is gone.
rust::String set_value(std::int32_t id, std::int32_t kind, rust::Str text, double number,
                       bool by_index);
// The platform name.
rust::String platform_name();
// test.clipboard: the clipboard's text into `out` / set to `text`. Both refuse (false, the
// clipboard untouched) unless the platform is off-screen, whose clipboard lives in the
// process (QT TEST PLATFORM rule: never the user's real clipboard).
bool clipboard_text(rust::String& out);
bool clipboard_set_text(rust::Str text);

// test.fire_timers (13 S49): every running QML Timer under the window (or only the one whose
// objectName is `name`) fires once now, as when its interval passes: a one-shot one stops,
// a repeating one starts its interval again. How many fired; -1 when the window is gone.
std::int32_t fire_timers(std::size_t window, rust::Str name);
// test.answer_dialog (13 S48): from now on, every 100 ms, each shown QML FileDialog or
// FolderDialog is answered with the next queued answer (take_dialog_answer, Rust) or
// cancelled. Once; test mode only (the caller's check).
void dialog_watch_install();
// wait.idle (13 S63): how many shown file or folder dialogs the watch hasn't answered yet
// (0 when it isn't installed). Safe from any thread; asks the main thread.
std::size_t dialogs_pending();

// window.close: closes the window; whether it is still shown afterwards (it asked first).
bool close_window(std::size_t window);
// program.exit: the titles of the shown windows with unsaved edits, as a JSON array. A window
// answers through hasUnsavedWork() (tool windows), displayUnsaved() or
// deviceMappingEditorNeedsLeave() (the main window), the QML functions its close asks with.
rust::String unsaved_windows_json();
// program.exit: why the shown windows can't let the program end now, as a JSON array of
// sentences, which discard doesn't override (13 S61). A window answers through its QML
// busyReason(): the sentence, or "" when it isn't busy.
rust::String busy_windows_json();
// window.press: holds item `id` of the last walk for a queued click; its handle.
std::int32_t hold_item(std::int32_t id);
// Clicks a held item as the user's click would (its click(), else a press and release at its
// centre); false when it is gone. The handle is used up.
bool click_held(std::int32_t held);
// window.type: item `id`'s text as JSON [text] ([null] when it has none), "null" when gone.
rust::String field_text(std::int32_t id);
// Selects all and types `text` into the field as key events (empty: Delete).
void type_keys(std::int32_t id, rust::Str text);
// Puts the field's text back.
void set_text(std::int32_t id, rust::Str text);
// Finishes the edit (editingFinished; a spin box also takes Enter).
void finish_edit(std::int32_t id, bool in_spin_box);
// QFileInfo(path).absoluteDir(): "1" or "0" (exists) then the absolute folder.
rust::String folder_of(rust::Str path);
// window.screenshot: grabWindow() saved to `path`: "null", "nosave" or "<width>x<height>".
rust::String grab_window(std::size_t window, rust::Str path);
// Save Diagnostics' window picture: the same grab as grab_window (the debug frame hidden), kept
// in memory and saved nowhere; a null picture when the window is gone. Main thread; the picture
// may then be encoded on any thread (QImage is reentrant, its sharing counted atomically).
QImage grab_window_image(std::size_t window);

// window.screenshot with an item: the window's grab cropped to (x, y, width, height) in window
// pixels, saved to `path`: "null", "nosave", "empty" or "<width>x<height>".
rust::String grab_window_rect(std::size_t window, rust::Str path, std::int32_t x,
                              std::int32_t y, std::int32_t width, std::int32_t height);
// window.scroll on flickable `id` of the last walk. mode 0 by `amount` pixels, 1 to the top, 2 to
// the bottom, 3 until item `target` (last walk, -1 none) shows, 4 by `amount` pages. JSON
// {"contentY","atStart","atEnd","visibleAfter"?}; {"refused"} when it is no flickable; "null"
// when an item is gone.
rust::String scroll_item(std::int32_t id, std::int32_t mode, double amount, std::int32_t target);
// menu.read: the QML Menu called `name` under the window as JSON, "null" when there is none.
rust::String menu_read(std::size_t window, rust::Str name);
// The QML file the window was made from ("WindowHistory.qml"), "" when unknown.
rust::String window_source(std::size_t window);
// The `chartJson` of the one `FlowEditor` object under the window ("" when there is none).
rust::String flow_chart_json(std::size_t window);
// test.animations: while `off`, each walk of a window's items first finishes its running QML
// animations (endless ones excepted).
void animations_set(bool off);
// True while any of Qt's own menu, combo or tooltip effects is on (off with animations_set(true)).
bool ui_effects_enabled();
// help.get / help.search (13, 12a): the Help book (qml/help/index.js under `qml_root`) loaded
// through a throwaway QML engine as JSON {"chapters", "topics", "plain"} (plain: each topic's
// visible text, from help_search.js); {"error": text} when it did not load. Main thread.
rust::String help_book_json(rust::Str qml_root);

// screens.list / the facts screens section (13 S142): every screen as JSON [{"name", "x", "y",
// "width", "height" (the available area, desktop pixels), "scale", "refresh", "primary"}].
rust::String screens_json();
// window.move: moves the window's top-left corner; false when the window is gone.
bool move_window(std::size_t window, std::int32_t x, std::int32_t y);
// window.state: 0 hide, 1 show normal, 2 minimize, 3 maximize; false when the window is gone.
bool set_window_state(std::size_t window, std::int32_t state);

}  // namespace gremlin_window_tools
