# Edit on screen: mock-ups (2026-12-24)

The user asked on 2026-12-24: "give a mock up of what we are using for editing. I want to edit
on the screen." Their goal is that anything put into the flow can be edited in the editor:
"the goal is to have a workflow on the editor".

These are **proposals only**. Nothing here is built, and nothing is decided. Every proposal
picture is drawn on the real screenshot `today-1-editor.png` (trial build 6, run off-screen in
test mode). The controls are either cut from the program's own screenshots or drawn with the
program's measured colours, Segoe UI sizes and corner radii.

## Files

- `today-1-editor.png` / `.json`: today's Binding Flow Editor on "show everything". It shows the Setup panel, the chart with 6 bindings, the Action Library and the status bar, with the first Send OSC box selected. The JSON has every item's rectangle and the box ids.
- `today-2-box-settings-send-osc.png` / `.json` / `-dialog-alone.png`: today's box settings card for Send OSC (Label, Activate on press/release, Target, Address, Values, Cancel/OK). It floats inside the editor at (750,373).
- `today-3-box-settings-logical.png` / `.json` / `-dialog-alone.png`: today's card for Map to Logical Device. It shows the input as "Button 1 — Gear lever", and Invert activation.
- `today-4-box-settings-change-mode.png` / `.json` / `-dialog-alone.png`: today's card for Change Mode, set to Switch to mode "Combat".
- `today-5-osc-page-target.png` / `.json`: the OSC Module Setup window on its Output tab. The Mixer target (192.168.1.20:9000) is listed with Edit and Remove.
- `today-5c-osc-target-edit.png` / `.json`: the same window after Edit, with Name, Host and Port fields and Save Target / Cancel. This is the only place host and port can be edited today.
- `today-5b-osc-page.png`: the OSC page behind that window, for context.
- `proposal-A-1-settings-panel-send-osc.png`: Proposal A. A docked **Settings** panel on the right, beside the Action Library, edits the selected Send OSC box in place. It holds Label, Activate on press/release, Target, then the target's own Name / Host / Port with "Used by 3 boxes. A change here changes all 3." in the warning-note style, then Address and Values. There is no OK or Cancel.
- `proposal-A-2-settings-panel-logical.png`: Proposal A for the Map to Logical Device box (Button 4). Under the input picker sit the input's own Name "Gear lever" and Kind "Button", with "Used by 1 box (this one)." The selection on the chart and the Setup tree move to Button 4.
- `proposal-A-3-settings-panel-change-mode.png`: Proposal A for the Change Mode box (Button 5). The panel has the Mode drop-down "Combat" with Rename… and New Mode… beside it.
- `proposal-B-1-on-the-box.png`: Proposal B. The selected Send OSC box opens a small card attached under it, and the rest of the chart is dimmed. The card has Target, the target's Host and Port, "Used by 3 boxes", Address, and an "All settings…" link for the rest.
- `proposal-C-1-text-on-the-box.png`, `proposal-C-2-editing-in-place.png`, `proposal-C-3-a-wrong-address.png`: Proposal C, from a separate drawing run (its notes are that run's to add). The boxes show their target and address as text and are edited by typing on the box. C-2 shows the shared-target hint ("Mixer is used by 3 boxes. Enter changes all 3; Esc cancels."). C-3 shows a port that is out of range.
- `draw_proposals.py`: the script that drew the A and B pictures from the screenshots. It reads only the files in this folder and the Windows fonts.

In all of these pictures, the Change Mode box's summary line reads "Combat". `today-1` was taken
before `today-4` set the box to Combat, and the line was brought up to date so every picture
shows the same profile.

## Proposal A: a docked Settings panel

The editor gets a third docked panel, **Settings**. It is pinned and folded like Setup and the
Action Library. It shows the selected box's form, and selecting another box on the chart (or
its control in the Setup tree) shows that box. Each change applies at once as one Undo step,
the way the editor's other edits do, so there is no OK or Cancel. Shared items (an OSC target, a
Logical Device input, a mode) are edited under the field that picks them, with a line saying
how many boxes use them.

- **Good:** there is room for the whole form, so every field a box has is editable in one place, the Values included. The chart stays visible and is not dimmed. The panel is always in the same place. It reuses each action's own form (FlowBoxSettings content), so every box kind works, including future ones.
- **Costs:** it takes about 400 px of chart width, so on a small window it has to fold or overlap. The eye moves between the box and the panel. There are three panels on screen at once.

## Proposal B: a card on the box

Selecting a box opens a small card attached under it, and the rest of the chart dims slightly.
The card holds the few fields people change most (for Send OSC: Target, Host, Port, Address),
and "All settings…" opens the whole form. Esc or a click on the chart closes it. Each change
is one Undo step.

- **Good:** you edit where you are looking, and the window layout does not change. It is quick for small changes.
- **Costs:** it covers the boxes under it. It only has room for some fields, so each kind of box needs a chosen "quick" set and there are two ways to edit the same box. Placing it near window edges and at other zoom levels needs care.

The two can be combined: B's "All settings…" could open A's panel.

## Questions to settle before either is built (change control)

1. **The spec changes.** Both proposals replace today's floating, non-modal card with Cancel/OK (FlowBoxSettings.qml: spec 16 S83-S85, S87, S92 and 05 S26, S194). In particular, "OK applies the settings as one Undo step; Cancel changes nothing" becomes "each change is one Undo step". Both proposals also add a second place to edit OSC targets, Logical Device inputs and modes. The user has to approve the spec change first.
2. **Whose Undo holds a shared-item change.** An OSC target and a Logical Device input belong to their module (the OSC Module Setup window has its own History, Undo and Save Module). A mode belongs to the profile. Changing them from the editor needs one rule for which Undo and which save they go through.
3. **Changing a Logical Device input's Kind** (Button, Axis, Hat) while boxes use it as a button. This needs a rule: refuse, warn, or convert.

## Program files each proposal would touch

These file names come from the Stage 1 editor tree (branch `bf/edframe`). The Rust owner of box
edits sits behind `_editor.editBox` and the editor's Undo, and is not in that tree. It is to be
traced when a brief is written.

Proposal A:
- `qml/WindowBindingFlowEditor.qml`: adds the Settings panel to the right-hand dock beside FlowLibraryPanel. Selection fills the panel instead of opening the floating card.
- `qml/FlowBoxSettings.qml`: reused as the panel's content. OK, Cancel, the × "ask first" step and the floating placement go, and each change is sent as its own Undo step.
- `qml/FlowPanelState.qml`: the pin and fold state for the third panel.
- `action_plugins/send_osc/SendOscAction.qml`: the target's Name / Host / Port and the "Used by" note under Target.
- `qml/OscOutputTab.qml`: its target form (Name, Host, Port, Save Target) becomes one shared piece, used by the OSC page and the panel.
- `action_plugins/map_to_logical_device/MapToLogicalDeviceAction.qml`, `qml/LogicalDeviceSelector.qml`, `qml/LogicalPage.qml`: the input's Name and Kind under the picker, using the Logical Device page's own rename.
- `action_plugins/change_mode/ChangeModeAction.qml`, `qml/DialogManageModes.qml`: Rename… and New Mode… beside the Mode drop-down, using Manage Modes' own steps.
- `qml/help/binding_flow_editor.js`, spec pages 16 and 05, and the program map pages for these files.

Proposal B:
- `qml/WindowBindingFlowEditor.qml`: the card anchored under the selected box, and dimming the rest of the chart.
- A new card file for the quick fields (for example `qml/FlowBoxQuickCard.qml`), or a declared "quick" field list in each action's form.
- `qml/FlowBoxSettings.qml`: kept (or replaced by A's panel) for "All settings…".
- The same OSC target, Logical Device and Manage Modes files as A, plus Help, spec and map.
