// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus
.import "helpers.js" as Helpers
.import "control_menu_insert.js" as Insert
.import "flow_insert_open.js" as FlowInsertOpen

// The right-click menus the four list pages share (Device Bindings, Logical
// Device, Keyboard, OSC). Each page passes itself and the bits only it has;
// the order, labels and enabled rules of the shared rows live here.
//
// standardMenu(page, opts): the menu for a row, a group or the empty list,
// in 16 S132's order: Undo, Redo (header); Edit in Flow Editor, Insert;
// Rename, Clear Name, History, Find uses…; the page's own rows, Appearance…;
// the row's delete (red, last); then the Group, Groups and Order sections.
// Read from page: editorLocked, _menuOnRow, _menuOnGroup, _menuKey,
// _menuTitle, _menuUser, _groupName, _picked, displayOpen (set), and the
// handlers _renameRow, _renameGroup, _openHistory, _groupAs,
// _askDeleteGroup, _askClearName(key, title, user).
// opts:
//   actionKey         the page's action key ("bindings", "logical", ...): the
//                     rows run that page's standardActions
//   layout            the page's layout model (undo/redo, groups, sorting,
//                     editInFlow, insertKinds, insertItem)
//   tree              the page's ControlTree (the Insert rows' row index)
//   kind              "logical": the menu kinds are kind, kind-row, kind-group
//   pageTitle         title on the empty list
//   manyNoun          "rows": the title for several picked rows ("3 rows")
//   picked            the picked keys, when the page has no _picked
//   renameGroup()     overrides page._renameGroup
//   clearName()       overrides page._askClearName(key, title, user)
//   clearNameEnabled(st)  default: the row has a name of the user's
//   rowSingleOnly     Rename only for one row (Insert always is)
//   quickAfterAdd(st)  rows after Insert
//   quickBeforeHistory(st) rows after Find uses…, before quickEnd
//   quickEnd(st)      rows before Appearance…
//   rowItems(st)      the row's delete, after Appearance… (red)
//   sortSystemLabel   "By System Name" / "By Key Name" / "By Address"
//   extraSections(st) [{ at, section }], at: "start", "afterGroup",
//                     "afterGroups", "end"
// A row (one picked) also gets Find uses… after History when the layout has
// findQuery(key) (ControlLayoutModel): Search filled in on that input.
// st (passed to the hooks): { locked, onRow, onRowLocked, onGroup, onEmpty,
// many, count, keys } where onRow/onGroup are false while locked, onRowLocked
// is a click on a row while the profile runs (S147: Edit in Flow Editor, the
// page's own rows and Appearance… only), onEmpty is the click on neither,
// and keys are the picked keys (or the clicked one).

function _M() {
    return Menus.MenuModel
}

// +-------------------------------------------------------------------------
// | The list pages' actions (13 S119-S125, the action list)
//
// Each page (Device Bindings "bindings", Logical Device "logical", Keyboard
// "keyboard", OSC "osc") declares the actions below for its own key with
// declare(), and its right-click menu rows run those same actions
// (Commands.runOwn), so a click, the menu and the API cannot drift. Read from
// page: _actionOwner (set by declare), editorLocked, _picked and
// the menu fields the handlers above use (_menuKey, _menuTitle, _menuUser,
// _menuGroup, _groupName), which the actions set from the row they are given.

function _C() {
    return Menus.Commands
}

// Declares specs for one page of the window `win` (its `_actions` token, set
// by the window); answers the owner to remove them with, "" when the window
// has no token (nothing declared).
function declare(win, key, specs) {
    var token = (win && win._actions) ? String(win._actions) : ""
    if (!token.length)
        return ""
    var owner = token + "/" + key
    _C().removeOwner(owner)
    _C().defineActions(owner, specs)
    return owner
}

function undeclare(owner) {
    if (owner && owner.length)
        _C().removeOwner(owner)
}

// A menu row that runs the page's action `id` with `args`.
function _row(page, id, label, enabled, opts, args) {
    var o = {}
    for (var k in (opts || {}))
        o[k] = opts[k]
    o.actionId = id
    return _M().action(label, function() {
        _C().runOwn(page._actionOwner, id, args || {})
    }, enabled, o)
}

// The menu row for an action whose id the page declares (pages use it for
// their own rows).
function actionRow(page, id, label, enabled, opts, args) {
    return _row(page, id, label, enabled, opts, args)
}

function _rowArg(tree, about) {
    return { name: "row", type: "string", required: true,
             about: about || "The input's shown name (your name for it, or its system name).",
             choices: function() { return tree.rowTitles(["parent"]) } }
}

// Points the page's menu fields at the row named `name` (as a right-click
// does) and selects it unless it is already picked. Answers the row.
function aim(page, tree, name) {
    var r = tree.rowNamed(name, ["parent"])
    page._menuKey = r.key
    page._menuTitle = r.title
    page._menuUser = r.userName
    page._menuGroup = r.groupName
    if ((page._picked || []).indexOf(r.key) < 0)
        tree.select(r.key, false)
    return r
}

function aimGroup(page, tree, name) {
    var r = tree.rowNamed(name, ["group"])
    page._groupName = r.groupName.length ? r.groupName : r.title
    return r
}

// Why a greyed Undo or Redo waits (05 S36): the Run first, then an open box settings
// dialog, else there is nothing to put back. The same sentences as Style's
// stopToEdit, closeSettingsToUndo and closeSettingsToRedo (this library has no Style).
function _undoWhy(page, L, word) {
    if (page.editorLocked)
        return "Stop the profile to change this."
    if (L.settingsOpen)
        return "Close the box's settings to " + word + "."
    return "Nothing to " + word + "."
}

function _unlocked(page) {
    return !page.editorLocked
}

// Why the page's layout can't be changed now (05, 01 S206): the model's
// layoutOffReason, "" when it can (a page without the property: always). It is
// what the layout rows show greyed and what the control API's refusal says.
function layoutOff(layout) {
    return layout && layout.layoutOffReason ? String(layout.layoutOffReason) : ""
}

// The menu row options of a layout row: while the layout is off the row is
// shown greyed (shownOff) with the reason as its tip.
function _gate(off, opts) {
    var o = {}
    for (var k in (opts || {}))
        o[k] = opts[k]
    if (off.length) {
        o.shownOff = true
        o.tip = off
    }
    return o
}

// Opens the Binding Flow Editor on the control of the row `rowKey` (16 S133,
// S136, S149). The layout model answers the control as JSON {device, control,
// mode} ("" for a group row: nothing opens); the main window opens the
// window, and answers "" or the object {error, code} of a refusal.
function openInFlow(layout, tree, rowKey) {
    var at = tree._rowOf(rowKey)
    var text = at < 0 ? "" : String(layout.editInFlow(at) || "")
    if (!text.length)
        return
    var j = JSON.parse(text)
    var main = Helpers.mainWindow()
    if (!main || typeof main.openBindingFlowEditor !== "function")
        throw _C().fail("not_ready", "The main window is not available.")
    var back = main.openBindingFlowEditor(j.device, j.control, j.mode)
    if (back && typeof back === "object" && back.error)
        throw _C().fail(String(back.code || "failed"), String(back.error))
}

// A double-click, Enter or the hover button on a row: the page's declared
// Edit in Flow Editor action for it, so the gesture, the menu and the control
// API run the same code (16 S136, S149).
function openRow(page, key, rowKey) {
    _C().runOwn(page._actionOwner, key + ".row.editInFlow", { row: rowKey })
}

// An Action Library item dropped on a row (RowLibraryDrop: ControlTree's libraryItemDropped):
// the page's declared Insert action for it, so the drop, the menu and the control API run the
// same code (16 S145, S207; contract D 3.8). Answers what the action answers.
function dropItem(page, key, rowKey, item) {
    return _C().runOwn(page._actionOwner, key + ".row.insertItem", { row: rowKey, item: String(item) })
}

// Whether `item` is exactly a kind's tag: every kind the program has, as actions.types lists
// them (the ActionRegistry's kindsJson, 16 S47). Read once, with `parent` as the reader's
// parent for that moment; the registry never changes.
var _kindTags = null
function isKindTag(item, parent) {
    if (_kindTags === null) {
        var registry = Qt.createQmlObject("import Gremlin.Backend\nActionRegistry {}", parent, "control_menu_kinds")
        _kindTags = JSON.parse(String(registry.kindsJson || "[]")).map(function(k) { return String(k.tag) })
        registry.destroy()
    }
    return _kindTags.indexOf(String(item)) >= 0
}

// The Find bar's actions (ControlFindBar `bar`) for the page key: Clear, the
// filter checkboxes and "Binding output not found".
function findActions(key, bar) {
    return [
        { id: key + ".find.clear", text: "Clear", page: key, run: function() { bar.clear() } },
        { id: key + ".find.filter", text: "Filter", page: key,
          args: [{ name: "name", type: "choice", required: true, about: "The filter's name.",
                   choices: function() { return (bar.filters || []).map(function(f) { return f.name }) } },
                 { name: "on", type: "bool", required: true, about: "The filter on or off." }],
          run: function(a) {
              if (!bar.setChecked(String(a.name), !!a.on))
                  throw new Error("not_found: No filter called '" + a.name + "'.")
          } },
        { id: key + ".find.cantSend", text: "Binding output not found", page: key,
          args: [{ name: "on", type: "bool", required: true, about: "The filter on or off." }],
          enabled: function() { return !!bar.showCantSend },
          reason: function() { return "This list has no actions to send." },
          run: function(a) { bar.setCantSend(!!a.on) } }
    ]
}

// The standard actions every list page has. key: the page key. o: { layout,
// tree, setName(key, name)
// (default layout.setUserName), clearNameEnabled(key) }. Page-specific
// actions are added by the page after these.
function standardActions(page, key, o) {
    var L = o.layout
    var T = o.tree
    var unlocked = function() { return _unlocked(page) }
    // A layout step (a move, a group, a sort): also off while no known device is
    // shown; the reason is the model's sentence (a refusal of the control API too).
    var layoutOn = function() { return _unlocked(page) && !layoutOff(L).length }
    var needLayout = function() {
        return page.editorLocked ? "The profile is running." : layoutOff(L)
    }
    var group = { name: "group", type: "string", required: true,
                  about: "The group's name.",
                  choices: function() { return (L.groups || []).map(function(g) { return g.title }) } }
    var specs = [
        { id: key + ".select", text: "Select", page: key,
          args: [_rowArg(T)],
          run: function(a) {
              var r = T.rowNamed(a.row, ["parent"])
              T.select(r.key, false)
          } },
        { id: key + ".row.toggle", text: "Open or fold the input", page: key,
          args: [_rowArg(T, "The input to unfold or fold.")],
          run: function(a) { T.toggleOpen(T.rowNamed(a.row, ["parent"]).key) } },
        { id: key + ".group.toggle", text: "Open or fold the group", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group's name." }],
          run: function(a) { T.toggleGroup(T.rowNamed(a.group, ["group"]).groupKey) } },
        { id: key + ".row.move", text: "Move the input", page: key,
          args: [_rowArg(T, "The input to move."),
                 { name: "to", type: "string", required: true,
                   about: "The input or group it goes next to or into." },
                 { name: "where", type: "choice", required: true, choices: ["before", "after", "into"],
                   about: "Before or after the input, or into the group." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) {
              var from = T.rowNamed(a.row, ["parent"]).key
              var to = T.rowNamed(a.to, a.where === "into" ? ["group"] : ["parent"]).key
              T.moveLater("parent", from, to, a.where)
          } },
        { id: key + ".group.move", text: "Move the group", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group to move." },
                 { name: "to", type: "string", required: true, about: "The group it takes the place of." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) {
              T.moveLater("row", T.rowNamed(a.group, ["group"]).key, T.rowNamed(a.to, ["group"]).key, "")
          } },
        { id: key + ".undo", text: "Undo", page: key,
          enabled: function() { return !!L.canUndo },
          reason: function() { return _undoWhy(page, L, "undo") },
          run: function() { L.undo() } },
        { id: key + ".redo", text: "Redo", page: key,
          enabled: function() { return !!L.canRedo },
          reason: function() { return _undoWhy(page, L, "redo") },
          run: function() { L.redo() } },
        // Edit in Flow Editor (16 S133, S136, S147): also while the profile runs.
        { id: key + ".row.editInFlow", text: "Edit in Flow Editor", page: key,
          args: [_rowArg(T, "The input whose binding opens in the Binding Flow Editor.")],
          run: function(a) { openInFlow(L, T, T.rowNamed(a.row, ["parent"]).key) } },
        // Insert (16 S134; 13 S164): one box into the row's binding, one Undo step; or an Action
        // Library item (a row drop runs this too, 16 S145, S207). The tag check comes first
        // (contract D-Q4 a, risk 8): an item that is exactly a kind's tag is the stage 1 Insert,
        // even when a library flow has that same name. Anything else is a library item: the
        // Binding Flow Editor opens at the row's control in the page's mode and inserts it as
        // flowEditor.flow.insert does (flow_insert_open.js), and its answer ({ran: true, asked}
        // included) is this run's.
        { id: key + ".row.insertItem", text: "Insert", page: key,
          args: [_rowArg(T, "The input whose binding gets the box."),
                 { name: "item", type: "string", required: true,
                   about: "The kind of box to insert (its tag, as the Insert menu lists them), or an Action Library item's shown name or key (plain:<tag>, builtIn:<n>, file:<file name>)." }],
          enabled: unlocked, reason: function() { return "The profile is running." },
          run: function(a) {
              var at = T._rowOf(T.rowNamed(a.row, ["parent"]).key)
              var item = String(a.item)
              if (isKindTag(item, page)) {
                  var why = String(L.insertItem(at, item) || "")
                  if (why.length)
                      return _C().refused(why)
                  return undefined
              }
              var text = at < 0 ? "" : String(L.editInFlow(at) || "")
              if (!text.length)
                  return undefined
              var j = JSON.parse(text)
              return FlowInsertOpen.useInFlowEditor(item, j.device, j.control, j.mode)
          } },
        { id: key + ".row.rename", text: "Rename", page: key,
          args: [_rowArg(T),
                 { name: "name", type: "string", required: false,
                   about: "Your name for the input; without it the rename box opens, as a click does." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) {
              var r = aim(page, T, a.row)
              if (a.name === undefined) {
                  page._renameRow()
                  return
              }
              if (o.setName)
                  o.setName(r.key, String(a.name))
              else
                  L.setUserName(r.key, String(a.name))
          } },
        { id: key + ".row.history", text: "History", page: key,
          args: [_rowArg(T)],
          run: function(a) { aim(page, T, a.row); page._openHistory() } },
        { id: key + ".row.findUses", text: "Find uses…", page: key,
          args: [_rowArg(T)],
          enabled: function() { return typeof L.findQuery === "function" },
          reason: function() { return "This page cannot search for an input's uses." },
          run: function(a) {
              var r = aim(page, T, a.row)
              openSearch(_withTitle(L.findQuery(r.key), r.title))
          } },
        { id: key + ".row.clearName", text: "Clear Name", page: key,
          args: [_rowArg(T)],
          destructive: !o.clearName, undoable: true,   // a page's own clearName asks nothing
          enabled: function(a) {
              if (!layoutOn())
                  return false
              if (o.clearNameEnabled && a && a.row !== undefined) {
                  var r = T.rowsNamed(a.row, ["parent"])
                  return r.length === 1 ? !!o.clearNameEnabled(r[0]) : true
              }
              return true
          },
          reason: function() {
              return !layoutOn() ? needLayout() : "This input has no name of yours."
          },
          run: function(a) {
              var r = aim(page, T, a.row)
              if (o.clearName)
                  o.clearName()
              else
                  page._askClearName(r.key, r.title, r.userName)
          } },
        { id: key + ".row.groupAs", text: "Group as", page: key,
          args: [_rowArg(T), { name: "group", type: "string", required: true,
                               about: "The group's name (a new name makes the group)." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) { aim(page, T, a.row); page._groupAs(String(a.group)) } },
        { id: key + ".row.moveToGroup", text: "Move to group", page: key,
          args: [_rowArg(T), group],
          enabled: layoutOn, reason: needLayout,
          run: function(a) {
              aim(page, T, a.row)
              var g = (L.groups || []).filter(function(x) {
                  return String(x.title).toLowerCase() === String(a.group).toLowerCase() })
              if (!g.length)
                  throw new Error("not_found: No group called '" + a.group + "'.")
              L.moveSelected(g[0].name)
          } },
        { id: key + ".group.add", text: "New Group", page: key,
          args: [{ name: "name", type: "string", required: true, about: "The new group's name." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) { L.addGroup(String(a.name)) } },
        { id: key + ".group.rename", text: "Rename Group", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group's name." },
                 { name: "name", type: "string", required: false,
                   about: "The new name; without it the rename box opens, as a click does." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) {
              aimGroup(page, T, a.group)
              if (a.name === undefined) {
                  if (o.renameGroup) o.renameGroup()
                  else page._renameGroup()
                  return
              }
              L.renameGroup(page._groupName, String(a.name).trim())
          } },
        { id: key + ".group.moveUp", text: "Move Group Up", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group's name." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) { aimGroup(page, T, a.group); L.moveGroupUp(page._groupName) } },
        { id: key + ".group.moveDown", text: "Move Group Down", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group's name." }],
          enabled: layoutOn, reason: needLayout,
          run: function(a) { aimGroup(page, T, a.group); L.moveGroupDown(page._groupName) } },
        { id: key + ".group.delete", text: "Delete Group", page: key,
          args: [{ name: "group", type: "string", required: true, about: "The group's name." }],
          destructive: true, undoable: true,
          enabled: layoutOn, reason: needLayout,
          run: function(a) { aimGroup(page, T, a.group); page._askDeleteGroup(page._groupName) } },
        { id: key + ".order.bySystem", text: o.sortSystemLabel || "By System Name", page: key,
          enabled: layoutOn, reason: needLayout,
          run: function() { L.sortBySystem() } },
        { id: key + ".order.byName", text: "By Your Name", page: key,
          enabled: layoutOn, reason: needLayout,
          run: function() { L.sortByName() } },
        { id: key + ".order.groupNames", text: "Group Names A to Z", page: key,
          enabled: layoutOn, reason: needLayout,
          run: function() { L.sortGroupNames() } },
        { id: key + ".appearance", text: "Appearance…", page: key,
          run: function() { page.displayOpen = true } }
    ]
    return specs
}

function _call(fn, st) {
    if (!fn)
        return []
    var out = typeof fn === "function" ? fn(st) : fn
    return out || []
}

function state(page, opts) {
    var o = opts || {}
    var locked = !!page.editorLocked
    var picked = o.picked !== undefined ? o.picked : (page._picked || [])
    var count = picked.length
    return {
        locked: locked,
        onRow: !!page._menuOnRow && !locked,
        onRowLocked: !!page._menuOnRow && locked,
        onGroup: !!page._menuOnGroup && !locked,
        onEmpty: !page._menuOnRow && !page._menuOnGroup,
        many: count > 1,
        count: count,
        keys: count > 0 ? picked.slice() : [page._menuKey]
    }
}

function standardMenu(page, opts) {
    var M = _M()
    var o = opts || {}
    var L = o.layout
    var st = state(page, o)
    var onRow = st.onRow, onGroup = st.onGroup, many = st.many, locked = st.locked
    var onRowLocked = st.onRowLocked
    // No known device is shown: the layout rows are greyed with the reason.
    var off = layoutOff(L)
    var offOn = off.length === 0
    var kind = (onRow || onRowLocked) ? o.kind + "-row" : (onGroup ? o.kind + "-group" : o.kind)
    var title = (onRow || onRowLocked) ? (many ? st.count + " " + o.manyNoun : page._menuTitle)
                      : (onGroup ? page._groupName : o.pageTitle)
    var key = o.actionKey
    // The row's key names it (a shown name can repeat; a key never does).
    var rowArgs = { row: page._menuKey }
    // With several rows picked, Edit in Flow Editor and Insert work on the
    // first picked control in the list's order (16 S137), not the clicked one.
    var firstKey = (many && o.tree && o.tree.firstPickedKey.length) ? o.tree.firstPickedKey : page._menuKey
    var firstArgs = { row: firstKey }
    var groupArgs = { group: page._groupName }
    // While the profile runs, a row's menu keeps only the steps the model
    // allows now (a move, an OSC feedback step; S147).
    var undoRow = { label: "Undo", enabled: !!L.canUndo, actionId: key + ".undo",
        run: function() { Menus.Commands.runOwn(page._actionOwner, key + ".undo", {}) } }
    var redoRow = { label: "Redo", enabled: !!L.canRedo, actionId: key + ".redo",
        run: function() { Menus.Commands.runOwn(page._actionOwner, key + ".redo", {}) } }
    var header = locked ? (onRowLocked ? [L.canUndo ? undoRow : null, L.canRedo ? redoRow : null] : [])
                        : [undoRow, redoRow]

    var quick = []
    if (onRow || onRowLocked) {
        quick.push(_row(page, key + ".row.editInFlow", "Edit in Flow Editor", undefined, { hint: "Ctrl+E" }, firstArgs))
    }
    if (onRow) {
        var single = !o.rowSingleOnly || !many
        if (o.tree)
            quick.push(Insert.insertRow(page, o.tree, L, key, firstKey))
        quick = quick.concat(_call(o.quickAfterAdd, st))
        if (single)
            quick.push(_row(page, key + ".row.rename", "Rename", offOn ? undefined : false,
                            _gate(off), rowArgs))
        var clearOn = o.clearNameEnabled ? !!o.clearNameEnabled(st)
                                         : (page._menuUser || "").length > 0
        quick.push(_row(page, key + ".row.clearName", "Clear Name", offOn ? clearOn : false,
                        _gate(off), rowArgs))
        if (!many)
            quick.push(_row(page, key + ".row.history", "History", undefined, null, rowArgs))
        if (!many && typeof L.findQuery === "function")
            quick.push(_row(page, key + ".row.findUses", "Find uses…",
                            !!searchTextOf(_withTitle(L.findQuery(page._menuKey), page._menuTitle)).length,
                            null, rowArgs))
        quick = quick.concat(_call(o.quickBeforeHistory, st))
    }
    if (onGroup)
        quick.push(_row(page, key + ".group.rename", "Rename Group", offOn ? undefined : false,
                        _gate(off), groupArgs))
    quick = quick.concat(_call(o.quickEnd, st))
    quick.push(_row(page, key + ".appearance", "Appearance…", undefined, null, {}))
    if (onRow)
        quick = quick.concat(_call(o.rowItems, st))

    var moveTo = []
    if (onRow) {
        var groups = L.groups || []
        for (var i = 0; i < groups.length; i++) {
            (function(g) {
                // After the menu has closed; the move rebuilds the list.
                moveTo.push(M.action("Move to " + g.title, function() {
                    Qt.callLater(function() {
                        Menus.Commands.runOwn(page._actionOwner, key + ".row.moveToGroup",
                                              { row: rowArgs.row, group: g.title })
                    })
                }, offOn ? undefined : false, _gate(off, { actionId: key + ".row.moveToGroup" })))
            })(groups[i])
        }
    }

    var extra = _call(o.extraSections, st)
    var at = function(where) {
        return extra.filter(function(e) { return e && e.at === where })
                    .map(function(e) { return e.section })
    }
    var sections = at("start")
    sections.push(onRow ? M.section("group", "Group", [
        M.entry("Group as", function(name) {
            Menus.Commands.runOwn(page._actionOwner, key + ".row.groupAs", { row: rowArgs.row, group: name })
        }, offOn, _gate(off, { placeholder: "Name, then Enter", actionId: key + ".row.groupAs" }))
    ].concat(moveTo)) : null)
    sections = sections.concat(at("afterGroup"))
    sections.push(locked ? null : M.section("groups", "Groups", [
        M.entry("New Group", function(name) {
            Menus.Commands.runOwn(page._actionOwner, key + ".group.add", { name: name })
        }, offOn, _gate(off, { placeholder: "Name, then Enter", keepOpen: true, actionId: key + ".group.add" })),
        onGroup ? _row(page, key + ".group.moveUp", "Move Group Up", offOn ? undefined : false, _gate(off), groupArgs) : null,
        onGroup ? _row(page, key + ".group.moveDown", "Move Group Down", offOn ? undefined : false, _gate(off), groupArgs) : null,
        onGroup ? _row(page, key + ".group.delete", "Delete Group", offOn, _gate(off, { danger: true }), groupArgs) : null
    ]))
    sections = sections.concat(at("afterGroups"))
    sections.push(locked ? null : M.section("order", "Order", [
        _row(page, key + ".order.bySystem", o.sortSystemLabel || "By System Name", offOn ? undefined : false, _gate(off), {}),
        _row(page, key + ".order.byName", "By Your Name", offOn ? undefined : false, _gate(off), {}),
        _row(page, key + ".order.groupNames", "Group Names A to Z", offOn ? undefined : false, _gate(off), {})
    ]))
    sections = sections.concat(at("end"))
    return M.menu(kind, title, quick, sections, header)
}

// The row's query with its title (the input's system name) for the text.
function _withTitle(query, title) {
    if (!query || !query.kind)
        return null
    var q = {}
    for (var k in query)
        q[k] = query[k]
    q.title = String(title || "")
    return q
}

// Find uses… (Search, D-01-SEARCH-INDEX): opens the main window's Search
// with text in the box, e.g. 'vjoy:"1 button 2"' or 'mode:"Default"'. An
// old-style query dict is turned into that text (searchTextOf). False when
// there is no main window to ask.
function openSearch(textOrQuery) {
    var main = Helpers.mainWindow()
    if (!main || typeof main.openSearch !== "function")
        return false
    main.openSearch(searchTextOf(textOrQuery))
    return true
}

// The input type's word, as the list keys spell it.
var _TYPE_WORD = { 1: "key", 2: "axis", 3: "button", 4: "hat" }

// A prefix's value in quotes (a quote inside is dropped).
function quoted(text) {
    return '"' + String(text).replace(/"/g, "") + '"'
}

function _words(parts) {
    return parts.filter(function(p) {
        return p !== null && p !== undefined && typeof p !== "object" && String(p).length > 0
    }).join(" ")
}

// The Search box text for textOrQuery: text as it is; an old-style query
// dict as prefix text: {kind: "mode", mode} -> mode:"<mode>", {kind:
// "action", actionTag} -> action:"<tag>", {kind: "output", output, outputId,
// inputType, inputId, outputKey} -> <output>:"<id> <type> <input>", {kind:
// "input", deviceGuid, inputType, inputId, title} -> device:"<name>" <input>
// (a key: key:"<title>"). The device's name comes from the main window's
// searchDeviceName(guid). "" for nothing.
function searchTextOf(textOrQuery) {
    var q = textOrQuery
    if (q === null || q === undefined)
        return ""
    if (typeof q === "string")
        return q
    var kind = String(q.kind || "")
    if (kind === "mode")
        return q.mode ? "mode:" + quoted(q.mode) : ""
    if (kind === "action")
        return q.actionTag ? "action:" + quoted(q.actionTag) : ""
    if (kind === "output") {
        var out = String(q.output || "")
        if (!out.length)
            return ""
        var value = (out === "osc" || out === "mouse")
            ? _words([q.outputKey, q.inputId])
            : _words([q.outputId, _TYPE_WORD[Number(q.inputType)], q.inputId])
        return value.length ? out + ":" + quoted(value) : out + ":"
    }
    if (kind === "input") {
        var type = Number(q.inputType)
        var title = String(q.title || "")
        if (type === 1 && title.length)
            return "key:" + quoted(title)
        var main = Helpers.mainWindow()
        var name = (main && typeof main.searchDeviceName === "function")
            ? String(main.searchDeviceName(String(q.deviceGuid || "")) || "") : ""
        var what = title.length ? title : _words([_TYPE_WORD[type], q.inputId])
        return _words([name.length ? "device:" + quoted(name) : "", what])
    }
    return ""
}

// The Find uses… row; off without something to search for.
// act: { owner, id, args, run? }: the row runs that declared action (Commands.runOwn, or
// act.run(id, args) for a card with no window token of its own) and carries its id, so
// the click and the API agree (13 S119); the card, chip or row's own code declares it.
function findUsesItem(textOrQuery, act) {
    var text = searchTextOf(textOrQuery)
    return _M().action("Find uses…", function() {
        if (typeof act.run === "function")
            act.run(act.id, act.args || {})
        else
            _C().runOwn(act.owner, act.id, act.args || {})
    }, text.length > 0, { actionId: act.id })
}

// A menu of only Find uses…, for the views without a row menu of their own
// (vJoy Viewer chips, Xbox Output View rows, Manage Modes).
function findUsesMenu(kind, title, query, act) {
    return _M().menu(kind, title, [findUsesItem(query, act)])
}
