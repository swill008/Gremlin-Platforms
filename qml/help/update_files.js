// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help chapter: the one-time update window (16 S277-S314). Files saved before
// the Binding Flow Editor use the old layout; the window zips them, converts
// them and offers to delete the originals. Written to
// claude/plans/help-style-guide.md.

.pragma library

var chapter = { id: "update-files", title: "Update your files" }

function _how(items) {
    return "<h4>How to</h4><ol><li>" + items.join("</li><li>") + "</li></ol>"
}

function _see(items) {
    return "<h4>What you see</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _good(items) {
    return "<h4>Good to know</h4><ul><li>" + items.join("</li><li>") + "</li></ul>"
}

function _link(id, title) {
    return "<a href=\"topic:update-files-" + id + "\">" + title + "</a>"
}

function topics() {
    var main = "Update your files"
    var questions = "Common questions"
    return [
        {
            id: "update-files-window",
            section: main,
            title: "Update your files for the Binding Flow Editor",
            body: "<p>Bindings are now saved as boxes and connections. Files saved before that use the old layout, and they have to be converted before the program can open them.</p>"
                + "<p>The window <b>Update your files for the Binding Flow Editor</b> opens at the start of the program when your data folder holds such a file. Nothing changes until you choose <b>Save Zip and Convert</b>.</p>"
                + _see([
                    "The files in groups, each with its count: <b>Profiles (n)</b>, <b>Device Library configurations (n)</b>, <b>Recovery copies (n)</b> and <b>OSC (1)</b>.",
                    "A group with no files is left out. A configuration shows as the device name, then the configuration name, and an autosaved one is marked \"autosaved\".",
                    "A path box with the suggested zip name, in your Documents folder.",
                    "The buttons <b>Choose…</b>, <b>Save Zip and Convert</b> and <b>Not Now</b>."
                ])
                + _good([
                    "The window finds a file by its shape. That finds profiles of older versions, configurations, Device Packs, recovery copies and the OSC module file. A file already in the new layout is never listed.",
                    "The window comes back at every start while a file is left that isn't converted.",
                    "If the program starts minimized to the tray or at Windows start-up, the window doesn't open. The tray says \"Your files need updating.\", and the window opens when you open the main window."
                ]),
            related: ["update-files-convert", "update-files-clean-up", "update-files-not-now"]
        },
        {
            id: "update-files-convert",
            section: main,
            title: "Save the zip and convert",
            body: "<p>The zip keeps your original files, in case you want to go back to an older version. The program converts only after the zip is saved and checked.</p>"
                + _how([
                    "Check the path of the zip, or choose <b>Choose…</b> to pick another place.",
                    "Choose <b>Save Zip and Convert</b>.",
                    "Wait while the window shows the file being done and \"n of m\". You can't choose <b>Not Now</b> or close the window until it is done.",
                    "Read the report."
                ])
                + _see([
                    "<b>Save Zip and Convert</b> is grayed out while the path box is empty or the place can't be written to, and a line says which.",
                    "It is also grayed out when the zip is inside the <b>Old layout (before Binding Flow)</b> folder. Deleting the old files would remove the zip too.",
                    "When every file passed, you see \"All n files were converted and checked.\" in green and \"The originals are saved in &lt;zip path&gt; (&lt;size&gt;).\" with <b>Show Zip File</b>.",
                    "Each file shows a green check mark and \"same controls, actions and outputs\"."
                ])
                + _good([
                    "The zip holds every original with its place in the data folder. Unzipping it over the data folder puts the old files back as they were.",
                    "The program reads the zip back first. If it is damaged or short, the window says so and nothing is moved or converted.",
                    "The originals then move to a folder called <b>Old layout (before Binding Flow)</b> in the data folder.",
                    "Each converted file is written under its old name in its old place.",
                    "A crash or a power cut never leaves a file half written. At the next start the window lists any file left and goes on.",
                    "Each converted file is read again and compared with its original. A file counts as converted only when it has the same controls, the same actions with the same settings, and the same outputs.",
                    "Opening a converted profile doesn't mark it changed, and a conversion adds no History entry."
                ]),
            related: ["update-files-window", "update-files-kept-by-hand", "update-files-clean-up"]
        },
        {
            id: "update-files-kept-by-hand",
            section: main,
            title: "What the converter keeps and changes",
            body: "<p>The converter doesn't change what a binding does. Every press gives the same result as before.</p>"
                + _see([
                    "Where the converter kept a behavior by hand, the file's line says so in amber, for example \"1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)\".",
                    "A file with no such case shows no extra words.",
                    "If a file can't be converted, it stays in the old layout in its old place, with the reason in plain words. The report says, for example, \"7 of 9 files were converted and checked.\""
                ])
                + _good([
                    "An action used in several places that keeps a memory (Tempo, Smart Toggle) becomes one box for each place. Each place then behaves as it did. The copies carry their own copies of anything with a memory below them.",
                    "An action that keeps no memory (a Map to vJoy, a key) becomes one box with several connections coming in.",
                    "The Reference action no longer exists. Each Reference becomes a connection into the shared box, or a copy for that place.",
                    "An OSC Feedback row that named a split Tempo or Smart Toggle covers all its copies, and is on when any copy is on. The window then lists <b>OSC (1)</b>.",
                    "A failed file's original is also in the zip."
                ]),
            related: ["update-files-convert", "binding-flow-editor-share-box"]
        },
        {
            id: "update-files-clean-up",
            section: main,
            title: "Delete the old files or keep them",
            body: "<p>After the report, the window asks \"The old files are no longer needed by this version. Delete them to clean up?\"</p>"
                + _see([
                    "A small line says they are in the zip, and that keeping them does no harm because this version never reads them again.",
                    "A box names the folder <b>Old layout (before Binding Flow)</b> with its file count and size.",
                    "A red <b>Delete Old Files…</b> button, and <b>Keep Them</b> as the main button."
                ])
                + _how([
                    "To keep them, choose <b>Keep Them</b>. The window closes and the folder stays where it is.",
                    "To delete them, choose <b>Delete Old Files…</b>. A box asks once more and says how many files go to the Recycle Bin, and that they also stay in the zip.",
                    "Choose <b>Delete</b>, or <b>Cancel</b> to leave the window as it was."
                ])
                + _good([
                    "<b>Delete</b> sends that folder, and nothing else, to the Recycle Bin and closes the window.",
                    "If a file failed, the question is still offered for the files that were converted. <b>Delete Old Files…</b> then removes only their originals, and the window says so."
                ]),
            related: ["update-files-convert", "update-files-window"]
        },
        {
            id: "update-files-not-now",
            section: main,
            title: "Not Now, and old files that turn up later",
            body: "<p><b>Not Now</b>, or closing the window, leaves every file as it is. The program starts with a new empty profile, and the window comes back at the next start.</p>"
                + _good([
                    "Your last profile stays the last profile used.",
                    "You can open an old-layout file from outside the data folder, such as a Device Pack on the desktop. The program opens the same window with that one file and converts it in its own place. Its original goes into the zip only, with no Old layout folder and no clean-up question.",
                    "If you choose <b>Not Now</b> for such a file, nothing opens. The program says once \"This file uses the old layout. Update it to open it.\" with the button <b>Update Files…</b>, which opens the window again.",
                    "A profile the program opens by itself (auto-load, the Load Profile action, the command line, the control API) never opens the window. It gives the same message instead.",
                    "A History entry in the old layout is kept as it was. It shows and compares as if it had been saved in the new layout, and a restore writes the new layout."
                ]),
            related: ["update-files-window", "update-files-q-old-layout"]
        },
        {
            id: "update-files-q-old-layout",
            section: questions,
            title: "Why does the program say \"This file uses the old layout\"?",
            body: "<p>The file was saved before bindings became boxes and connections. The program can't open it until it is converted.</p>"
                + _how([
                    "Choose <b>Update Files…</b> in the message.",
                    "In the window, choose <b>Save Zip and Convert</b>."
                ])
                + _good([
                    "A profile of any other version than the current one says \"This profile is of version N; only version 17 can be read.\"",
                    "Your original is kept in the zip you choose."
                ]),
            related: ["update-files-window", "update-files-not-now"]
        }
    ]
}
