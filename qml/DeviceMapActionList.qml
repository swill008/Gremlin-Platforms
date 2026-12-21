// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's own control-API window actions (the list act(id, args)
// runs; 13 S29).
// Part of DialogDeviceMappingEditor.qml (_dmActions); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    // A tick-like action: `on` sets it, no `on` flips it.
    function _onArg(args, now) {
        return (args && args.on !== undefined) ? !!args.on : !now
    }

    // A style value typed in an action argument: true, false and numbers are read as such.
    function _styleValue(v) {
        if (v === "true" || v === true)
            return true
        if (v === "false" || v === false)
            return false
        if (typeof v === "string" && v.length && !isNaN(Number(v)))
            return Number(v)
        return v
    }

    function _windowActions() {
        var NE = _needEdit
        var ND = _needDevice
        var onArg = [ { name: "on", type: "bool", required: false, about: "On or off; left out, it flips." } ]
        function ed() { return _editorWin._ed() }
        function a(id, text, run, o) {
            var s = { id: "deviceMap." + id, text: text, run: run }
            for (var k in (o || {}))
                s[k] = o[k]
            return s
        }
        var editing_ = function() { return _editorWin.editing }
        var layerRow = [ { name: "row", type: "string", required: true,
                           about: "The layer's shown name, or its key (id:part) when several rows share a name." } ]
        var layersOpen = function() { return _layersSide.open && _editorWin.editing }
        var layersWhy = function() { return _editorWin.editing ? "Layers is not open." : NE }
        var needEdit = function() { return NE }
        var selected_ = function() { var e = ed(); return _editorWin.editing && !!e && !!e.selectedId }
        var selectedWhy = function() { return _editorWin.editing ? "Select an item first." : NE }
        var out = [
            a("mapping.edit", "Edit Mapping", function() { _dmEdit.enterEdit() },
              { shortcut: "Ctrl+E", enabled: function() { return _editorWin.canEnterEdit },
                reason: function() { return _editorWin.editing ? "The map is already being edited." : ND } }),
            a("mapping.save", "Save", function() { _dmEdit.saveEdit() },
              { shortcut: "Ctrl+S", enabled: editing_, reason: needEdit }),
            a("mapping.cancel", "Cancel", function() { _dmEdit.cancelEdit() },
              { shortcut: "Ctrl+Shift+W", enabled: editing_, reason: needEdit }),
            a("history.open", "History", function() { _dmCommands.openHistory() },
              { shortcut: "Ctrl+H", enabled: function() { return _editorWin.targetName.length > 0 }, reason: function() { return ND } }),
            a("device.open", "Device",
              function(args) {
                  var r = Commands.matchRow(_devices.listRows() || [], args.row,
                                            function(d) { return String(d.label || d.name) },
                                            function(d) { return String(d.guid || "") })
                  return _editorWin.openForDevice(r.name, r.guid)
              },
              { args: [ { name: "row", type: "string", required: true, about: "The device's shown name, or its GUID when two share a name.",
                          choices: function() { return (_devices.listRows() || []).map(function(r) { return String(r.label || r.name) }) } } ] }),
            a("device.menu", "Choose a Device", function() { return _dmCommands.openDeviceMenu() }),
            a("template.save", "Save Layout as Template…", function() { if ((_editorWin.layoutNow() || []).length > 0) _templateNameDlg.open() },
              { shortcut: "Ctrl+Shift+S", enabled: function() { return _editorWin.targetName.length > 0 && (_editorWin.layoutNow() || []).length > 0 },
                reason: function() { return _editorWin.targetName.length ? "The layout is empty." : ND } }),
            a("template.apply", "Apply Template",
              function(args) { _dmLayouts.openCopyLayout({ name: args.row, template: true }) },
              { args: [ { name: "row", type: "string", required: true, about: "The template's name.",
                          choices: function() { return (_editorWin.templateList || []).map(function(t) { return t.name }) } } ],
                enabled: function() { return _editorWin.targetName.length > 0 && _editorWin.templateList.length > 0 },
                reason: function() { return _editorWin.targetName.length ? "There are no templates yet." : ND } }),
            a("template.manage", "Manage Templates…", function() { _templatesDlg.open() },
              { shortcut: "Ctrl+Shift+T", enabled: function() { return _editorWin.targetName.length > 0 }, reason: function() { return ND } }),
            a("printExport.open", "Print & Export…", function() { _editorWin.openPrintExport() },
              { shortcut: "Ctrl+P", enabled: function() { return _editorWin.targetName.length > 0 }, reason: function() { return ND } }),
            a("window.close", "Close", function() { _editorWin.close() }, { shortcut: "Ctrl+W" }),
            a("edit.undo", "Undo", function() { var e = ed(); if (e) e.undo() },
              { shortcut: "Ctrl+Z", enabled: function() { var e = ed(); return _editorWin.editing && !!e && !!e.canUndo }, reason: function() { return _editorWin.editing ? "Nothing to undo." : NE } }),
            a("edit.redo", "Redo", function() { var e = ed(); if (e) e.redo() },
              { shortcut: "Ctrl+Y", enabled: function() { var e = ed(); return _editorWin.editing && !!e && !!e.canRedo }, reason: function() { return _editorWin.editing ? "Nothing to redo." : NE } }),
            a("edit.pasteImage", "Paste Image", function() { _dmPictures.pastePicture() },
              { shortcut: "Ctrl+Shift+V", enabled: function() { return _editorWin.editing && _hw.clipboardHasImage },
                reason: function() { return _editorWin.editing ? "There is no image on the clipboard." : NE } }),
            a("background.edit", "Edit Background", function() { _dmPlanes.setEditPlane("background") },
              { enabled: function() { return _editorWin.editing && !_editorWin.bgMode }, reason: function() { return _editorWin.editing ? "The background is already being edited." : NE } }),
            a("background.toggle", "Edit Background or Foreground", function() { _dmPlanes.toggleEditPlane() },
              { shortcut: "Ctrl+B", enabled: editing_, reason: needEdit }),
            a("background.done", "Done Editing the Background", function() { _dmPlanes.setEditPlane("foreground") },
              { enabled: function() { return _editorWin.bgMode }, reason: function() { return "The background is not being edited." } }),
            a("background.addImage", "Add Background Image…", function() { _bgPictureDialog.open() },
              { shortcut: "Ctrl+I", enabled: editing_, reason: needEdit }),
            a("background.clear", "Clear Background", function() { _dmPictures.clearBackground() },
              { enabled: editing_, reason: needEdit }),
            a("plane.move", "Move to the Other Plane", function() { if (!_dmCommands.typingNow()) _dmPlanes.moveSelectionToOtherPlane() },
              { shortcut: "Ctrl+Shift+B", enabled: editing_, reason: needEdit }),
            a("layout.copyFrom", "Copy Device Map from Device",
              function(args) {
                  return _dmLayouts.openCopyLayout(Commands.matchRow(_editorWin.savedLayouts || [], args.row,
                                                                     function(r) { return String(r.name) }))
              },
              { args: [ { name: "row", type: "string", required: true, about: "The device whose layout to copy.",
                          choices: function() { return (_editorWin.savedLayouts || []).map(function(r) { return r.name }) } } ],
                enabled: function() { return _editorWin.targetName.length > 0 && _editorWin.savedLayouts.length > 0 },
                reason: function() { return _editorWin.targetName.length ? "No other device has a saved layout." : ND } }),
            a("layout.mirror", "Mirror Layout", function() { _dmLayouts.mirrorNow() }, { shortcut: "Ctrl+M", enabled: editing_, reason: needEdit }),
            a("layout.reset", "Reset Layout", function() { _editorWin.askResetLayout() },
              { enabled: editing_, reason: needEdit, destructive: true, undoable: true }),
            a("options.open", "Device Map Options…", function() { _dmCommands.openOptions() }, { shortcut: "Ctrl+," }),
            a("view.zoomIn", "Zoom In", function() { _dmCommands.zoomStep(1.25) }, { shortcut: "Ctrl+=" }),
            a("view.zoomOut", "Zoom Out", function() { _dmCommands.zoomStep(0.8) }, { shortcut: "Ctrl+-" }),
            a("view.zoomPage", "Zoom to Fit Page", function() { _editorWin.zoomToPage() }, { shortcut: "Ctrl+1" }),
            a("view.zoomSelection", "Zoom to Selection", function() { _editorWin.zoomToSelection() },
              { shortcut: "Ctrl+2", enabled: function() { var e = ed(); return !!(e && e.selectedIds && e.selectedIds.length) }, reason: function() { return "Select an item first." } }),
            a("view.fitImage", "Fit to Image Frame", function() { _dmSync.fitToPhotoFrame() },
              { shortcut: "Ctrl+3", enabled: function() { return _editorWin.editing && !_editorWin.fittedThisEdit },
                reason: function() { return _editorWin.editing ? "The map is already fitted to the frame." : NE } }),
            a("view.reset", "Reset View", function() { _dmView.resetViewNow() }, { shortcut: "Ctrl+0" }),
            a("panel.chips", "Chips", function(args) { if (_onArg(args, _chipsSide.open) !== _chipsSide.open) _chipsSide.toggle() },
              { args: onArg, shortcut: "F6", enabled: editing_, reason: needEdit, checked: function() { return _chipsSide.open } }),
            a("panel.layers", "Layers", function(args) { if (_onArg(args, _layersSide.open) !== _layersSide.open) _layersSide.toggle() },
              { args: onArg, shortcut: "F7", enabled: editing_, reason: needEdit, checked: function() { return _layersSide.open } }),
            a("panel.properties", "Properties", function(args) {
                  var now = _editorWin.propsOn && _layersSide.open
                  if (_onArg(args, now) !== now) _dmCommands.toggleProps()
              },
              { args: onArg, shortcut: "F4", enabled: editing_, reason: needEdit, checked: function() { return _editorWin.propsOn && _layersSide.open } }),
            a("layers.search", "Search layers…", function() { _dmCommands.searchLayers() }, { shortcut: "Ctrl+F", enabled: editing_, reason: needEdit }),
            a("view.rulers", "Rulers", function(args) { _opts.set("rulers", _onArg(args, _opts.values["rulers"] === true)) },
              { args: onArg, shortcut: "Ctrl+R", checked: function() { return _opts.values["rulers"] === true } }),
            a("view.guides", "Show Guides", function(args) { _dmCommands.setGuidesShown(_onArg(args, _editorWin.guidesOn)) },
              { args: onArg, shortcut: "Ctrl+;", checked: function() { return _editorWin.guidesOn } }),
            a("guides.clear", "Clear Guides", function() { var e = ed(); if (e) e.clearRulerGuides() },
              { enabled: function() { return _editorWin.guidesX.length + _editorWin.guidesY.length > 0 }, reason: function() { return "There are no guides." } }),
            a("grid.show", "Show Grid", function(args) { _editorWin.setGridPref("gridOn", _onArg(args, _editorWin.gridOn)) },
              { args: onArg, shortcut: "Ctrl+'", checked: function() { return _editorWin.gridOn } }),
            a("grid.size", "Grid Size", function(args) { _editorWin.setGridPref("gridSize", Number(args.size)) },
              { args: [ { name: "size", type: "choice", required: true, about: "Grid size.",
                          choices: function() { return ["1", "2", "4", "8", "12", "16", "24", "32", "48", "64", "200", "400"] } } ] }),
            a("snap.grid", "Snap to Grid", function(args) { _editorWin.setGridPref("snapOn", _onArg(args, _editorWin.snapOn)) },
              { args: onArg, shortcut: "Ctrl+Shift+'", checked: function() { return _editorWin.snapOn } }),
            a("snap.entities", "Snap to Entities", function(args) { _editorWin.setGridPref("snapEntOn", _onArg(args, _editorWin.snapEntOn)) },
              { args: onArg, shortcut: "Ctrl+Shift+;", checked: function() { return _editorWin.snapEntOn } }),
            a("printArea.show", "Show Print Area", function(args) { _editorWin.setPrintAreaShown(_onArg(args, _editorWin.printAreaOn)) },
              { args: onArg, enabled: editing_, reason: needEdit, checked: function() { return _editorWin.printAreaOn } }),
            a("printArea.set", "Set Print Area", function() { _editorWin.armPrintArea() },
              { enabled: editing_, reason: needEdit }),
            a("printArea.clear", "Clear Print Area", function() { var e = ed(); if (e) e.clearPrintArea() },
              { enabled: function() { return _editorWin.editing && !!_editorWin.printArea }, reason: function() { return _editorWin.editing ? "There is no print area." : NE } }),
            a("printArea.color", "Print Area Color…", function() { _editorWin.openPrintAreaColor() }),
            a("panels.reset", "Reset Panels", function() { _editorWin.resetPanels() }),
            a("chipText.set", "Chip Text", function(args) { _opts.set("chip-text", args.mode) },
              { args: [ { name: "mode", type: "choice", required: true, about: "What a chip shows.",
                          choices: function() { return ["Name", "Action", "Name and action"] } } ] }),
            a("labelsMode.set", "Labels Mode", function(args) { _editorWin.labelMode = (args.mode === "Follow the Program") ? "" : args.mode },
              { args: [ { name: "mode", type: "choice", required: true, about: "The mode whose labels show.",
                          choices: function() { return ["Follow the Program"].concat(_editorWin.profileModes || []) } } ] }),
            a("layers.close", "Close Layers", function() { _layersSide.fold() }, { enabled: function() { return _layersSide.open }, reason: function() { return "Layers is not open." } }),
            a("layers.showAll", "Show All", function() { var e = ed(); if (e) e.showAll() }, { enabled: editing_, reason: needEdit }),
            a("layers.unlockAll", "Unlock All", function() { var e = ed(); if (e) e.unlockAll() }, { enabled: editing_, reason: needEdit }),
            a("layers.filter", "Show a kind of layer", function(args) { _layersPanel.toggleKind(args.kind) },
              { args: [ { name: "kind", type: "string", required: true, about: "The kind's key: all, chip, shape, line, picture, text or table." } ],
                enabled: function() { return _layersSide.open }, reason: function() { return "Layers is not open." } }),
            a("layers.select", "Select a layer", function(args) {
                  var f = _layersPanel.rowNamed(args.row)
                  if (f.error)
                      return f
                  _layersPanel.select(f.row, 0)
              }, { args: layerRow, enabled: layersOpen, reason: layersWhy }),
            a("layers.open", "Open or close a layer's parts", function(args) {
                  var f = _layersPanel.rowNamed(args.row)
                  if (f.error)
                      return f
                  _layersPanel.toggleOpen(f.row.id)
              }, { args: layerRow, enabled: layersOpen, reason: layersWhy }),
            a("layers.delete", "Delete a layer", function(args) {
                  var f = _layersPanel.rowNamed(args.row)
                  if (f.error)
                      return f
                  _layersPanel.deleteRow(f.row)
              }, { args: layerRow, enabled: layersOpen, reason: layersWhy }),
            a("layers.flag", "Hide or lock a layer", function(args) {
                  var f = _layersPanel.rowNamed(args.row)
                  if (f.error)
                      return f
                  _layersPanel.flag(f.row, args.flag)
              }, { args: layerRow.concat([ { name: "flag", type: "choice", required: true, about: "What to switch.",
                                             choices: function() { return ["hidden", "locked"] } } ]),
                   enabled: layersOpen, reason: layersWhy }),
            a("layers.move", "Move a layer", function(args) { return _layersPanel.moveRowBefore(args.row, args.before === undefined ? "" : args.before) },
              { args: layerRow.concat([ { name: "before", type: "string", required: false, about: "The row it goes above; left out, to the bottom of its plane." } ]),
                enabled: layersOpen, reason: layersWhy }),
            a("property.linkSize", "Keep proportions", function(args) { var e = ed(); if (e) e.linkSize = _onArg(args, !!e.linkSize) },
              { args: onArg, enabled: function() { return !!ed() && _editorWin.editing }, reason: needEdit,
                checked: function() { var e = ed(); return !!e && !!e.linkSize } }),
            a("guide.add", "Add a ruler guide", function(args) {
                  var e = ed()
                  if (e.beginGesture)
                      e.beginGesture()
                  e.addRulerGuide(args.axis, Math.max(0, Math.min(1, Number(args.position))))
                  if (e.endGesture)
                      e.endGesture()
              },
              { args: [ { name: "axis", type: "choice", required: true, about: "x for a vertical guide, y for a horizontal one.", choices: function() { return ["x", "y"] } },
                        { name: "position", type: "number", required: true, about: "0 to 1 across the page." } ],
                enabled: function() { return _editorWin.editing && !!ed() }, reason: needEdit }),
            // The right-click menu's rows (rig_menu.js) that no command above covers: each acts on the
            // selection, the same function the row runs.
            a("item.set", "Set a style of the selection", function(args) { ed().applyField(args.key, _styleValue(args.value)) },
              { args: [ { name: "key", type: "string", required: true, about: "The style field, e.g. fontSize, chipShape, hotSize, align, fill, pad." },
                        { name: "value", type: "string", required: true, about: "The new value; true, false and numbers are read as such." } ],
                enabled: selected_, reason: selectedWhy }),
            a("item.setDraw", "Set a drawing's style", function(args) { ed().applyDrawField(args.key, _styleValue(args.value)) },
              { args: [ { name: "key", type: "choice", required: true, about: "Which field.", choices: function() { return ["dash", "stroke", "headStart", "headEnd"] } },
                        { name: "value", type: "string", required: true, about: "The new value, e.g. dash, 3, solid." } ],
                enabled: selected_, reason: selectedWhy }),
            a("item.resetCell", "Reset This Cell", function() { ed().resetMemberStyle() }, { enabled: selected_, reason: selectedWhy }),
            a("item.angle", "Set the angle", function(args) { ed().setRotation(Number(args.degrees)) },
              { args: [ { name: "degrees", type: "number", required: true, about: "0 to 360." } ], enabled: selected_, reason: selectedWhy }),
            a("item.handles", "Choose the handles", function(args) { ed().setTransformMode(args.mode) },
              { args: [ { name: "mode", type: "choice", required: true, about: "Which handles show.", choices: function() { return ["resize", "shape", "tips", "skew", "bend"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("edit.pasteHere", "Paste Here", function(args) { ed().pasteAt(Number(args.x), Number(args.y)) },
              { args: [ { name: "x", type: "number", required: true, about: "Left to right, 0 to 1 of the page." },
                        { name: "y", type: "number", required: true, about: "Top to bottom, 0 to 1 of the page." } ],
                enabled: editing_, reason: needEdit }),
            a("edit.repeat", "Repeat", function() { var e = ed(); if (e && e.cmdCanRepeat()) e.cmdRepeat() },
              { enabled: function() { var e = ed(); return _editorWin.editing && !!e && !!e.cmdCanRepeat() }, reason: function() { return _editorWin.editing ? "Nothing to repeat." : NE } }),
            a("layers.show", "Show in Layers", function() { var e = ed(); e.showInLayersRequested(e.selectedId) }, { enabled: selected_, reason: selectedWhy }),
            a("leader.weight", "Leader weight", function(args) { ed().applyField("leaderWidth", Number(args.weight)) },
              { args: [ { name: "weight", type: "number", required: true, about: "0.8 to 4.0." } ], enabled: selected_, reason: selectedWhy }),
            a("leader.convertSpine", "Convert Spine", function() { ed().convertSelectedSpine() }, { enabled: selected_, reason: selectedWhy }),
            a("leader.curveSegment", "Curve or straighten this segment", function(args) {
                  var e = ed()
                  e.setSegCurve(e.currentLeader(e.nodeAt(e.selectedId)), Math.max(0, e.selectedSeg), _onArg(args, false))
              },
              { args: [ { name: "on", type: "bool", required: false, about: "True curves it, false straightens it." } ], enabled: selected_, reason: selectedWhy }),
            a("leader.curveAll", "Curve or straighten all segments", function(args) { ed().setAllSegCurve(_onArg(args, false)) },
              { args: [ { name: "on", type: "bool", required: false, about: "True curves them, false straightens them." } ], enabled: selected_, reason: selectedWhy }),
            a("leader.deleteSpine", "Delete Spine", function() { ed().deleteSelection() }, { enabled: selected_, reason: selectedWhy, destructive: true, undoable: true }),
            a("group.format", "Group format", function(args) { ed().applyFiveWayFormat(args.format) },
              { args: [ { name: "format", type: "choice", required: true, about: "The hat's format.", choices: function() { return ["plus", "mini", "radial"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("group.clearFormat", "Clear Format", function() { ed().clearGroupFormat() }, { enabled: selected_, reason: selectedWhy }),
            a("group.align", "Align members", function(args) { ed().setAlignH(args.align) },
              { args: [ { name: "align", type: "choice", required: true, about: "How members line up.", choices: function() { return ["left", "center", "right", "free"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("around.add", "Shape around the selection", function(args) { ed().addDrawAround(args.shape) },
              { args: [ { name: "shape", type: "choice", required: true, about: "The shape.", choices: function() { return ["rect", "roundrect", "ellipse", "triangle", "diamond"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("line.swapHeads", "Swap Heads", function() { ed().swapLineHeads() }, { enabled: selected_, reason: selectedWhy }),
            a("path.closed", "Close or open the path", function() { ed().togglePathClosed() }, { enabled: selected_, reason: selectedWhy }),
            a("path.smooth", "Smooth the path", function() { ed().togglePathSmooth() }, { enabled: selected_, reason: selectedWhy }),
            a("picture.choose", "Choose Image…", function() { var e = ed(); e.choosePictureRequested(e.selectedId) }, { enabled: selected_, reason: selectedWhy }),
            a("text.boxSize", "Text box size", function(args) { ed().applyTextBoxSize(Number(args.width), Number(args.height)) },
              { args: [ { name: "width", type: "number", required: true, about: "Width in pixels." },
                        { name: "height", type: "number", required: true, about: "Height in pixels." } ],
                enabled: selected_, reason: selectedWhy }),
            a("text.theme", "Text box theme", function(args) { ed().applyTextTheme(args.theme) },
              { args: [ { name: "theme", type: "choice", required: true, about: "The theme.", choices: function() { return ["gremlin", "hollow", "sheet"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("text.paintFormat", "Paint Format", function() {
                  var e = ed()
                  if (!e.textFormatClip)
                      return
                  e.applyTextFormat()
                  e.textPaintOn = true
                  e.bump()
              }, { enabled: function() { var e = ed(); return _editorWin.editing && !!e && !!e.textFormatClip }, reason: function() { return _editorWin.editing ? "Copy a format first." : NE } }),
            a("text.copy", "Copy Text", function() { ed().copyTextPlain() }, { enabled: selected_, reason: selectedWhy }),
            a("table.placeCell", "Place the cell", function(args) { ed().placeTableCell(args.place) },
              { args: [ { name: "place", type: "choice", required: true, about: "Where the cell goes.", choices: function() { return ["left", "center", "right", "top", "middle", "bottom"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("table.theme", "Table theme", function(args) { ed().setTableTheme(args.theme) },
              { args: [ { name: "theme", type: "choice", required: true, about: "The theme.", choices: function() { return ["gremlin", "hollow", "sheet"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("table.fontSize", "Table font size", function(args) { ed().setTableFont(Number(args.size)) },
              { args: [ { name: "size", type: "number", required: true, about: "8, 10, 12, 14 or 16." } ], enabled: selected_, reason: selectedWhy }),
            a("draw.tool", "Choose a drawing tool", function(args) { ed().setDrawTool(args.tool) },
              { args: [ { name: "tool", type: "string", required: true, about: "rect, roundrect, ellipse, triangle, diamond, arrow, arrow2, line, arrowline, path, pen, text, callout or table." } ],
                enabled: editing_, reason: needEdit }),
            a("selection.align", "Align the selection", function(args) { ed().alignSelection(args.edge) },
              { args: [ { name: "edge", type: "choice", required: true, about: "Which edge or centre.", choices: function() { return ["left", "center", "right", "top", "middle", "bottom"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("selection.distribute", "Space the selection out", function(args) { ed().distributeSelection(args.axis) },
              { args: [ { name: "axis", type: "choice", required: true, about: "h across, v down.", choices: function() { return ["h", "v"] } } ],
                enabled: selected_, reason: selectedWhy }),
            a("selection.turnBy", "Turn the selection by", function(args) { ed().turnSelectionBy(Number(args.degrees)) },
              { args: [ { name: "degrees", type: "number", required: true, about: "Degrees; negative turns the other way." } ],
                enabled: selected_, reason: selectedWhy }),
            a("style.apply", "Apply a saved style", function(args) {
                  var e = ed()
                  var list = e.stylesFor(e.styleKindOf(e.nodeAt(e.selectedId))) || []
                  for (var i = 0; i < list.length; i++) {
                      if (list[i].name === args.name) {
                          e.applySavedStyle(list[i])
                          return
                      }
                  }
                  return Commands.fail("not_found", "No saved style called '" + args.name + "'.")
              },
              { args: [ { name: "name", type: "string", required: true, about: "The style's name." } ], enabled: selected_, reason: selectedWhy }),
            a("help.open", "Help", function() { _editorWin.openGuide() }, { shortcut: "F1" }),
            a("shortcuts.open", "Keyboard Shortcuts…", function() { _dmCommands.openShortcuts() }, { shortcut: "Ctrl+K" }),
            a("favourite.toggle", "Favourite", function(args) { _editorWin.toggleFavourite(args.command) },
              { args: [ { name: "command", type: "string", required: true, about: "The command's id, without the window part." } ],
                enabled: function() { return _editorWin.favouritesReady }, reason: function() { return "Favourites are not available." } }),
            a("status.undo", "Undo (status line)", function() {
                  var run = _editorWin._statusUndo
                  _editorWin._statusUndo = null
                  if (run)
                      run()
              }, { enabled: function() { return !!_editorWin._statusUndo }, reason: function() { return "There is nothing to undo in the status line." } }),
            a("copyLayout.cancel", "Cancel", function() { _copyDlg.close() },
              { enabled: function() { return _copyDlg.visible }, reason: function() { return "The copy question is not open." } }),
            a("copyLayout.apply", "Copy Device Map", function(args) {
                  var row = _editorWin._copyFrom
                  var mirror = (args && args.mirror !== undefined) ? !!args.mirror : _copyMirror.checked
                  var bg = (args && args.background !== undefined) ? !!args.background : _copyBg.checked
                  _copyDlg.close()
                  _dmLayouts.copyLayoutFrom(row, mirror, bg)
              },
              { args: [ { name: "mirror", type: "bool", required: false, about: "Mirror left to right (the question's tick)." },
                        { name: "background", type: "bool", required: false, about: "Copy the background too (the question's tick)." } ],
                enabled: function() { return _copyDlg.visible }, reason: function() { return "The copy question is not open." } }),
            a("style.cancel", "Cancel", function() { _styleNameDlg.close() },
              { enabled: function() { return _styleNameDlg.visible }, reason: function() { return "The style name question is not open." } }),
            a("style.save", "Save Style", function(args) {
                  var name = (args && args.name !== undefined) ? String(args.name) : _styleName.text
                  _styleNameDlg.close()
                  _editorWin.saveStyleAs(name)
              },
              { args: [ { name: "name", type: "string", required: false, about: "The style's name; left out, what is typed." } ],
                enabled: function() { return _styleNameDlg.visible }, reason: function() { return "The style name question is not open." } }),
            a("templateName.cancel", "Cancel", function() { _templateNameDlg.close() },
              { enabled: function() { return _templateNameDlg.visible }, reason: function() { return "The template name question is not open." } }),
            a("templateName.save", "Save Template", function(args) {
                  var name = (args && args.name !== undefined) ? String(args.name) : _templateName.text
                  _templateNameDlg.close()
                  _editorWin.saveTemplateAs(name, false)
              },
              { args: [ { name: "name", type: "string", required: false, about: "The template's name; left out, what is typed." } ],
                enabled: function() { return _templateNameDlg.visible }, reason: function() { return "The template name question is not open." } }),
            a("templates.rename", "Rename Template", function(args) { _templatesDlg.renaming = args.row },
              { args: [ { name: "row", type: "string", required: true, about: "The template's name." } ],
                enabled: function() { return _templatesDlg.visible }, reason: function() { return "The Templates window is not open." } }),
            a("templates.export", "Export Template…", function(args) {
                  _templateExportFile.templateName = args.row
                  _templateExportFile.open()
              },
              { args: [ { name: "row", type: "string", required: true, about: "The template's name." } ],
                enabled: function() { return _templatesDlg.visible }, reason: function() { return "The Templates window is not open." } }),
            a("templates.delete", "Delete Template", function(args) { _editorWin.askDeleteTemplate(args.row) },
              { args: [ { name: "row", type: "string", required: true, about: "The template's name." } ],
                destructive: true, undoable: false,
                enabled: function() { return _templatesDlg.visible }, reason: function() { return "The Templates window is not open." } }),
            a("templates.import", "Import…", function() { _templateImportFile.open() },
              { enabled: function() { return _templatesDlg.visible }, reason: function() { return "The Templates window is not open." } }),
            a("templates.close", "Close", function() { _templatesDlg.close() },
              { enabled: function() { return _templatesDlg.visible }, reason: function() { return "The Templates window is not open." } }),
            a("pool.reset", "Reset", function() { _dmPool.clearPoolFilter() }),
            a("chip.add", "Add a chip from the pool",
              function(args) {
                  var e = ed()
                  var it = Commands.matchRow(_editorWin.resItems || [], args.row, function(c) {
                      return String(c.friendly || e.hardwareLabel(c.kind, c.hwId))
                  })
                  e.addChiplet(it.kind, it.hwId, e.fxToX(Number(args.x)), e.fyToY(Number(args.y)), _opts.values["chip-only"] === true)
                  _dmPool.refreshReservoir()
              },
              { args: [ { name: "row", type: "string", required: true, about: "The pool chip's shown name." },
                        { name: "x", type: "number", required: true, about: "Left to right, 0 to 1 of the page." },
                        { name: "y", type: "number", required: true, about: "Top to bottom, 0 to 1 of the page." } ],
                enabled: function() { return !!ed() && _editorWin.editing }, reason: function() { return NE } }),
            a("panels.split", "Move the Layers and Properties divider", function(args) {
                  var kept = Math.max(0.2, Math.min(0.8, Number(args.share)))
                  _editorWin.propsSplit = kept
                  _opts.setPropsSplit(kept)
              },
              { args: [ { name: "share", type: "number", required: true, about: "The Layers share of the height, 0.2 to 0.8." } ],
                enabled: function() { return _editorWin.propsShown }, reason: function() { return "The Properties panel is not shown." } }),
            a("color.pick", "Pick a color", function(args) { _colorPop.takeHex(String(args.hex)) },
              { args: [ { name: "hex", type: "string", required: true, about: "A color such as #22C55E." } ],
                enabled: function() { return _colorPop.visible }, reason: function() { return "The color picker is not open." } }),
            a("color.set", "Set the picker's hue, saturation and value", function(args) {
                  _colorPop.setHsv(args)
              },
              { args: [ { name: "hue", type: "number", required: false, about: "0 to 1." },
                        { name: "saturation", type: "number", required: false, about: "0 to 1." },
                        { name: "value", type: "number", required: false, about: "0 to 1." } ],
                enabled: function() { return _colorPop.visible }, reason: function() { return "The color picker is not open." } }),
            a("color.pin", "Pin the color picker", function(args) { _colorPop.pinned = _onArg(args, _colorPop.pinned) },
              { args: onArg, checked: function() { return _colorPop.pinned },
                enabled: function() { return _colorPop.visible }, reason: function() { return "The color picker is not open." } }),
            a("color.pickFromMap", "Pick from Map", function() { _dmPictures.startEyedropper(_colorPop.field) },
              { enabled: function() { return _colorPop.visible }, reason: function() { return "The color picker is not open." } })
        ]
        return out
    }
}
