# Glossary rows proposal (Stage 1 words)

Proposal only, written 2026-12-24 from GLOSSARY-AUDIT (stage 1 tree `pf/trial2`). `claude/glossary.md` is NOT edited; the user decides each row.

## Decisions for the user (text faults left as they are)

1. **The zip's default file name** "Gremlin Platforms old layout N.zip" (`native/crates/app/src/converter_host.rs:232`). The program's name is **Gremlin-Platforms**. It is a file name, so it is lower priority. Decide whether the name keeps the space or becomes "Gremlin-Platforms old layout N.zip", and record it either way.
2. **Zoom to Fit versus Fit.** The menu says **Zoom to Fit** (`qml/FlowMenuBar.qml:264`); glossary row 293 says **Fit**. Suggestion: change the glossary to **Zoom to Fit**, which matches Zoom to Selection and Zoom In/Out.

## New words with no glossary row

| Idea | Use | Instead of | File:line |
|---|---|---|---|
| Binding Flow Editor menu bar | File, Edit, View, Insert, Arrange, Help. Built items: Close (Ctrl+W), Select All, Duplicate (Ctrl+D), Delete, Insert > Action…, Keyboard Shortcuts… (Ctrl+K), Help (F1) |  | `FlowMenuBar.qml:35-282` |
| View menu items | Zoom In, Zoom Out, Reset View (100 %), Show Everything, Show Only the Picked Control, Follow Presses, Setup, Action Library, Reset Panels | Show All, Focus control, Auto-follow | `FlowMenuBar.qml:91-158` |
| Arrange menu items | Align Left/Center/Right/Top/Middle/Bottom, Distribute Across, Distribute Down, Zoom to Selection (Ctrl+2), Zoom to Fit (Ctrl+1). Glossary row 293 only says Align, Distribute and Fit | Distribute Horizontally/Vertically | `FlowMenuBar.qml:231-264; native/crates/ui/src/flow_editor_window/edits.rs:207-212, 814-815` |
| Follow Presses | the editor shows the control you press. Clear it and the status bar reads "Pressed: <name> · <label> (not shown)" | Follow input (the Input Tester's switch) | `flow_editor_model.rs:1129; FlowMenuBar.qml:125` |
| Setup panel | Setup: left panel with the control tree; box Find a control…; filter All / Bound / Not bound; lists Modes, Outputs. Glossary row 291 names only the "Setup tree" | Controls panel, Tree | `FlowSetupPanel.qml:91,128,142; WindowBindingFlowEditor.qml:418` |
| Canvas menu | right-click Move Earlier, Move Later, Edit Settings…, Duplicate, Delete. Move Earlier / Move Later change the numbered order of connections leaving one point. Undo labels read "Add connection A → B", "Delete connection", "Move N boxes" | Move Up/Down, Reorder | `FlowCanvasMenu.qml:64-99; edits.rs:239-341,653-655,725` |
| Box settings dialog | Label, Activate on press, Activate on release, OK / Cancel, Close. Control box: Activate between (Anywhere / Above / Below), "when entered from", "Activate on", Note. "Activate" is new as a verb; the glossary bans it only for starting the profile | Trigger on press (the OSC row uses "Trigger on message") | `FlowBoxSettings.qml:219-310; FlowControlSettings.qml:52-118` |
| Status bar | "View 100%", "Showing: everything (N devices, N modes, N bindings)", "Showing: <device> (N controls)", "Showing: <device> · <control>", "Mode <name>", "Editing: <action> (OK is one Undo step)". The glossary's "Preview · Mode <name>" is stage 3 |  | `native/crates/ui/src/flow_editor_window/status.rs:29-96` |
| Lane titles | "Mode <name> · inherits from <parent>", "<mode>'s own", "your control", the chip "<controls> · inherited from <parent>", "they run <parent>'s paths above". The glossary has the first and the inherited chip, not the other three |  | `chart.rs:317-318,596-597; FlowLane.qml:41` |
| Live lights (profile running) | "Last move" / "Last press" / "Last release", "<word>: <control> in N ms end to end", "not run: <reason>", "round N", "stopped here: <reason>", "found: you pressed it". Glossary row 297 has "not run: …", "round 3" and the end-to-end time |  | `native/crates/ui/src/flow_editor_window/lights.rs:26,70-72,86,139,154,165` |
| Loop refusal text | "These boxes loop without a Wait box, so the profile leaves them out." |  | `chart.rs:33` |
| Library panel | "Plain actions (N)", "Fits: <control> (a button)" and "Fits: any control" (in glossary). Not in glossary: "<name> doesn't fit <control>: it takes a button or an axis.", tooltips "Show every action" / "Show only what fits the picked control", hint "Drag a row onto the chart or onto a control's box." |  | `library_panel.rs:30-34,107,139; FlowLibraryPanel.qml:145,280` |
| Library item descriptions | the one-line what_it_does texts, e.g. "Waits, then continues, once or several times." They are outside the glossary (the Deadzone wording in them is fixed) |  | `native/crates/actions/src/*.rs` |
| Hover picture and path line | "Edit in Flow Editor", "Double-click the row or press Enter to open it in the Binding Flow Editor.", "Pause", "joins ▸", "↩ repeats" |  | `BindingHoverPicture.qml:167,191-196; BindingPathLine.qml:108,164` |
| Keyboard Shortcuts window for the editor | groups Keys and Mouse. Lines such as "Draw a connection", "Place a Plain action", "Double-click a Claim gate" open Module Setup |  | `FlowShortcuts.qml:34-52` |
| Keyboard page order item | By Key Name. Glossary row 179 says "menu Order › By Your Name"; By System Name and By Address are the sibling labels |  | `KeyboardPage.qml:105,416; control_menu.js:39` |
| Convert window sentences | INTRO "Bindings are now saved as connections between boxes. These files use the old layout and have to be converted before they can be opened; nothing changes until you choose Save Zip and Convert." Also ZIP_PROMPT, CHECK_STEP, HISTORY_NOTE, CLEANUP_QUESTION and CLEANUP_NOTE; "Delete the old files?"; "go to the Recycle Bin. They also stay in the zip at …"; "The originals are saved in …"; "1 shared <name> kept as N boxes (each keeps its own memory, as before)"; "Input not kept (its bindings reach nothing): <input>"; "1 <name> that no binding used is kept as a box nothing reaches (it never runs)"; "The work couldn't be started: <reason>"; "Zip files (*.zip)"; file dialog "Save the original files as a zip". The glossary row 300 has the window title, the buttons and two lines |  | `convert_window.rs:25-54,236,348-352,448-451,487-518,557,616-618; ConvertFilesWindow.qml:153-154` |
| Box (core term) | a drawn action, or a control, in the Binding Flow Editor; "gate" is a box that tests mode or claim. No plain definition of Box exists yet |  | `FlowBoxSettings.qml; FlowCanvasMenu.qml ("Delete Box")` |
| Lane (core term) | one mode's strip of the chart; appears only inside a row today |  | `FlowLane.qml; chart.rs` |
| Box settings window vs action editor | "Edit Settings…" on a box opens the box's settings window. Glossary row 298 says double-click opens "that action's own editor", and the action editor row means the pane beside Device Bindings. Say whether the box's settings window is also an "action editor" |  | `FlowCanvasMenu.qml:64-99` |

Paths for `FlowMenuBar.qml` and the like are under `qml/`; Rust files under `native/crates/ui/src/` unless a crate is named.
