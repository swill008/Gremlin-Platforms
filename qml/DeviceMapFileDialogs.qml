// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's file choosers: the background and overlay pictures, the PNG, JPG and PDF
// exports, and the template export and import.
// Part of DialogDeviceMappingEditor.qml (_fileDlgs); names it uses are the editor's.

import QtQuick

import Gremlin.UI

Item {
    // For the editor: its own code reaches these by these names.
    property alias bgPictureDialog: _bgPictureDialog
    property alias overlayDialog: _overlayDialog
    property alias choosePictureDialog: _choosePictureDialog
    property alias exportPngDialog: _exportPngDialog
    property alias exportJpgDialog: _exportJpgDialog
    property alias exportPdfDialog: _exportPdfDialog
    property alias templateExportFile: _templateExportFile
    property alias templateImportFile: _templateImportFile

    // Choosers open in the last folder used for their kind (01 S143).
    FilePicker {
        id: _bgPictureDialog
        kind: "picture"
        title: "Choose Background Image"
        nameFilters: ["Images (*.jpg *.jpeg *.png *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => _dmPictures.addBackgroundPicture(selectedFile)
    }

    FilePicker {
        id: _overlayDialog
        kind: "picture"
        title: "Import Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => {
            _hw.notePictureFolder(selectedFile)
            var why = _hw.pictureRefusal(selectedFile)
            if (why.length) {
                _editorWin.say(why, true)
                return
            }
            var rel = _hw.copyOverlay(selectedFile, targetName)
            var e = _ed()
            // The picture's own proportions, so its box is the picture (07 S140).
            if (rel.length && e)
                e.addOverlay(rel, _hw.imageUrl(rel), { aspect: _hw.imageAspect(rel) })
        }
    }

    // Choose Picture… on a picture whose file is missing (07 S108): the new
    // file waits in the edit like any added picture; the item keeps its
    // place (one Undo step).
    FilePicker {
        id: _choosePictureDialog
        property string nodeId: ""
        function pick(id) {
            nodeId = String(id || "")
            open()
        }
        kind: "picture"
        title: "Choose Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => {
            _hw.notePictureFolder(selectedFile)
            var e = _ed()
            var n = e ? e.nodeAt(nodeId) : null
            if (!n)
                return
            var rel = _hw.choosePictureFor(String(n.src || ""), selectedFile)
            if (rel.length)
                e.repointPicture(nodeId, rel, _hw.imageUrl(rel), _hw.imageAspect(rel))
        }
    }

    FilePicker {
        id: _exportPngDialog
        kind: "export"
        mode: "save"
        title: "Export PNG"
        defaultSuffix: "png"
        nameFilters: ["PNG image (*.png)"]
        onPicked: (selectedFile) => _dmExport.exportTo(selectedFile, "png")
    }

    FilePicker {
        id: _exportJpgDialog
        kind: "export"
        mode: "save"
        title: "Export JPG"
        defaultSuffix: "jpg"
        nameFilters: ["JPEG image (*.jpg *.jpeg)"]
        onPicked: (selectedFile) => _dmExport.exportTo(selectedFile, "jpg")
    }

    FilePicker {
        id: _exportPdfDialog
        kind: "export"
        mode: "save"
        title: "Export PDF"
        defaultSuffix: "pdf"
        nameFilters: ["PDF (*.pdf)"]
        onPicked: (selectedFile) => _dmExport.exportTo(selectedFile, "pdf")
    }

    FilePicker {
        id: _templateExportFile
        property string templateName: ""
        kind: "template"
        mode: "save"
        title: "Export Template"
        defaultSuffix: "gtemplate"
        nameFilters: ["Device map template (*.gtemplate)"]
        onPicked: (selectedFile) => {
            if (!_hw.exportTemplate(templateName, selectedFile))
                _editorWin.tellFailure("Export Failed", _hw.templateError())
        }
    }

    FilePicker {
        id: _templateImportFile
        kind: "template"
        title: "Import Template"
        nameFilters: ["Device map template (*.gtemplate)"]
        onPicked: (selectedFile) => {
            var name = _hw.importTemplate(selectedFile)
            _editorWin.refreshTemplates()
            _templatesMessage.show(name.length ? "Imported template " + name + "." : "That file isn't a device map template.",
                                   !name.length)
        }
    }
}
