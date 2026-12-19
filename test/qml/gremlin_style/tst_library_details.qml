// SPDX-License-Identifier: GPL-3.0-only
//
// The pieces of the Device Library's details (10 S78-S80): the button row (what doesn't fit goes
// under More, the red one stays at the right), the Bindings tab (find, mode, +N more, only the
// rows in view are made), the Compare tab (which two are compared, only what's different) and
// the Overview's cards. Any QML warning fails a test.
import QtQuick
import QtTest
import Gremlin.Style
import "../../../qml"

TestCase {
    id: testCase
    name: "LibraryDetails"
    when: windowShown
    width: 1000
    height: 700
    visible: true

    function init() { failOnWarning(/.*/) }

    function find(name, from) {
        for (var i = 0; i < from.children.length; i++) {
            if (from.children[i].objectName === name)
                return from.children[i]
            var found = find(name, from.children[i])
            if (found)
                return found
        }
        return null
    }
    // The shown texts under an item.
    function texts(from) {
        var out = []
        for (var i = 0; i < from.children.length; i++) {
            var c = from.children[i]
            if (!c.visible)
                continue
            if (typeof c.text === "string" && c.text.length)
                out.push(c.text)
            out = out.concat(texts(c))
        }
        return out
    }

    // | The button row

    Component { id: buttonsMaker; LibraryButtons { } }
    readonly property var five: [
        { id: "active", text: "Make Active", kind: "main" },
        { id: "editBindings", text: "Edit Bindings…", kind: "plain" },
        { id: "copy", text: "Copy to Another Stick…", kind: "plain" },
        { id: "export", text: "Export…", kind: "plain", enabled: false, tip: "Why" },
        { id: "delete", text: "Delete…", kind: "danger" }
    ]

    function test_buttons_in_one_row() {
        var bar = createTemporaryObject(buttonsMaker, testCase, { width: 900, items: five })
        waitForRendering(bar)
        compare(bar._shown, 4)
        verify(!find("libraryButton_more", bar).visible, "nothing is left for More")
        var red = find("libraryButton_delete", bar)
        compare(red.x + red.width, bar.width)
        compare(find("libraryButton_active", bar).highlighted, true)
        compare(find("libraryButton_export", bar).enabled, false)
    }

    function test_what_does_not_fit_goes_under_more() {
        var bar = createTemporaryObject(buttonsMaker, testCase, { width: 420, items: five,
            moreItems: [{ id: "output", text: "Change vJoy Output…" }] })
        waitForRendering(bar)
        verify(bar._shown < 4)
        compare(bar._under.map(i => i.id), ["copy", "export", "output"].slice(bar._shown - 2))
        var more = find("libraryButton_more", bar)
        var red = find("libraryButton_delete", bar)
        verify(more.visible)
        verify(more.mapToItem(bar, more.width, 0).x <= red.x, "More ends before the red button")
        bar.width = 900
        compare(bar._shown, 4)
        compare(bar._under.map(i => i.id), ["output"])
    }

    function test_a_very_narrow_row_never_overlaps() {
        var bar = createTemporaryObject(buttonsMaker, testCase, { width: 260, items: five })
        waitForRendering(bar)
        compare(bar._shown, 1)
        var more = find("libraryButton_more", bar)
        verify(more.mapToItem(bar, more.width, 0).x <= find("libraryButton_delete", bar).x)
    }

    function test_a_click_names_the_button() {
        var bar = createTemporaryObject(buttonsMaker, testCase, { width: 900, items: five })
        waitForRendering(bar)
        var got = []
        bar.chosen.connect(id => got.push(id))
        mouseClick(find("libraryButton_active", bar))
        mouseClick(find("libraryButton_export", bar))
        mouseClick(find("libraryButton_delete", bar))
        compare(got, ["active", "delete"])
    }

    // | Bindings

    Component { id: bindingsMaker; LibraryBindings { width: 800; height: 300 } }

    function bindings() {
        var many = []
        for (var i = 1; i <= 400; i++)
            many.push({ input: "Button " + i, friendly: "", action: "Map to vJoy", output: "vJoy 2 · Button " + i, more: [] })
        return { ok: true, bindings: [
            { mode: "Default", inputs: 2, rows: [
                { input: "Button 1", friendly: "Trigger", action: "Map to vJoy", output: "vJoy 1 · Button 1",
                  more: [{ action: "Play Sound", output: "beep.wav" }] },
                { input: "Axis 1", friendly: "X", action: "Map to vJoy", output: "vJoy 1 · X", more: [] }] },
            { mode: "Landing", inputs: 400, rows: many }] }
    }

    function test_bindings_makes_only_the_rows_in_view() {
        var view = createTemporaryObject(bindingsMaker, testCase, { contents: bindings() })
        waitForRendering(view)
        var list = find("libraryBindingsList", view)
        compare(list.count, 404)
        compare(view._found, 402)
        verify(list.contentItem.children.length < 60, "made " + list.contentItem.children.length)
    }

    function test_bindings_find_and_mode() {
        var view = createTemporaryObject(bindingsMaker, testCase, { contents: bindings() })
        var box = find("libraryBindingsFind", view)
        box.text = "BEEP"
        compare(view._rows.map(r => r.kind === "row" ? r.input : r.text), ["Default", "Button 1"])
        box.text = ""
        view._mode = "Landing"
        compare(view._found, 400)
        // A mode the next configuration doesn't have: all of them.
        view.contents = { ok: true, bindings: [bindings().bindings[0]] }
        compare(view._found, 2)
    }

    function test_bindings_more_opens_the_rest() {
        var view = createTemporaryObject(bindingsMaker, testCase, { contents: bindings() })
        waitForRendering(view)
        verify(texts(view).indexOf("+1 more") >= 0)
        verify(texts(view).indexOf("Play Sound") < 0)
        view._toggle("Default\nButton 1")
        waitForRendering(view)
        verify(texts(view).indexOf("Play Sound") >= 0)
    }

    // | Compare

    QtObject {
        id: model
        signal result(var res)
        property var asked: []
        function configurationsOf(key) {
            return [{ key: "a", title: "Hat layer", active: true }, { key: "b", title: "Two-stage", active: false },
                    { key: "c", title: "2026-12-05", active: false }]
        }
        function compare(left, right) {
            asked = asked.concat([left + " | " + right])
            return asked.length
        }
    }
    Component { id: compareMaker; LibraryCompare { width: 900; height: 400; lib: model } }

    function test_compare_asks_for_the_active_one_as_it_is_now() {
        model.asked = []
        var view = createTemporaryObject(compareMaker, testCase, {
            details: { kind: "setup", key: "b", deviceKey: "d", title: "Two-stage", active: false } })
        compare(model.asked, [], "nothing is read while the tab is hidden")
        view.active = true
        compare(model.asked, ["now:d | b"])
        compare([view._leftTitle, view._rightTitle], ["Hat layer (now)", "Two-stage"])
        view._other = "c"
        view._ask()
        compare(model.asked[1], "c | b")
    }

    function test_compare_on_the_active_one_shows_its_edits() {
        model.asked = []
        var view = createTemporaryObject(compareMaker, testCase, { active: false,
            details: { kind: "setup", key: "a", deviceKey: "d", title: "Hat layer", active: true, edited: true } })
        view.active = true
        compare(model.asked, ["a | now:d"])
        compare([view._leftTitle, view._rightTitle], ["Hat layer (saved)", "Hat layer (now)"])
    }

    function test_compare_hides_what_is_the_same() {
        model.asked = []
        var view = createTemporaryObject(compareMaker, testCase, {
            details: { kind: "setup", key: "b", deviceKey: "d", title: "Two-stage", active: false } })
        view.active = true
        var answer = { op: "compare", ok: true, same: ["The Device Map is the same."], sections: [
            { title: "Setup", rows: [{ name: "Button 7", left: "x", right: "x", change: "same" }] },
            { title: "Sensitivity", rows: [{ name: "X Axis", left: "Straight", right: "Soft", change: "changed" },
                                           { name: "Y Axis", left: "Straight", right: "Straight", change: "same" }] }] }
        model.result(Object.assign({ ticket: 99 }, answer))
        compare(view._rows.length, 0, "another question's answer")
        model.result(Object.assign({ ticket: 1 }, answer))
        compare(view._rows.map(r => r.text || r.name), ["Sensitivity", "X Axis"])
        compare(view._rows[0].note, "1 difference")
        find("libraryOnlyDifferent", view).checked = false
        compare(view._rows.length, 5)
    }

    // | Overview

    Component { id: overviewMaker; LibraryOverview { width: 800; height: 500 } }

    function test_overview_of_a_device() {
        var view = createTemporaryObject(overviewMaker, testCase, {
            details: { kind: "device", key: "d", active: { key: "a", title: "Hat layer", edited: true },
                       activity: [{ text: "Saved “Hat layer”", at: "2026-12-18 17:41" }] },
            contents: { ok: true, sends: [{ name: "vJoy 1", inputs: 1 }], profiles: [], attention: [],
                        diff: { counts: { bindings: { changed: 3, added: 1, removed: 0 }, curves: 1, names: 0, map: 0, calibration: 0 } } } })
        waitForRendering(view)
        compare(view._cards.map(c => c.title), ["Active configuration", "Sends to"])
        var shown = texts(view)
        for (var text of ["Hat layer", "Active", "4 bindings, 1 curve", "1 input", "Saved “Hat layer”"])
            verify(shown.indexOf(text) >= 0, text)
        var asked = []
        view.linkClicked.connect(what => asked.push(what))
        view.linkClicked(view._cards[0].rows[2].what)
        compare(asked, ["save"])
    }

    function test_overview_of_a_configuration() {
        var view = createTemporaryObject(overviewMaker, testCase, {
            details: { kind: "setup", key: "b", active: false, activity: [] },
            contents: { ok: true, holds: [], sends: [], needs: [{ text: "Program: hello.exe", state: "unlinked" }],
                        diff: { title: "Hat layer", counts: { bindings: { changed: 0, added: 3, removed: 0 }, map: 1 } } } })
        compare(view._cards.map(c => c.title),
                ["Different from the active one, Hat layer", "What it holds", "What it needs on this PC"])
        compare(view._cards[0].rows.map(r => r.detail || r.link), ["3 added", "Same", "Changed", "Compare…"])
        compare(view._cards[2].rows[0].pill, "Not linked")
    }
}
