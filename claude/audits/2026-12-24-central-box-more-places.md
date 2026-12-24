# More places a central box could fit (scan, 2026-12-24 09:30-09:33)

The user asked at about 09:28: "are there more places that acentral gate would fit the program?"
Four Sonnet readers scanned every spec page (spec/stage2-answers) and the Stage 1 editor code on
pf/trial2; an Opus judge merged the finds, checked each in the code and sorted them. Read only;
nothing was changed. Workflow run wf_943df2ed-aac.

**Status: PARKED by the user, 09:40: "save this we wont persue it for now. maybe later, save as a
todo".** To-do item 260. The four questions put to the user (Health's Used twice box, a shared
output box in the editor, numbering the inherited-lane chip, an OSC target's "used by" list) are
not answered and not to be raised again until the user returns to it.

The approved central-box change itself (the 09:26 answers, questions-0926-central-gate-box.md)
is NOT parked; this file is only about other places.

## The judge's report

I found one place where a central box fits cleanly: Health's Why panel for "Used twice". Four more could fit, each with a catch, and the rest do not fit. I read the spec on spec-s2 and checked the code on pf-trial2 and spec-s2. Nothing was changed or committed, and no cargo was run. The effort figures are guesses because there is no timing data for this kind of work yet.

**(1) Fits well**

1. **Health's Why panel for "Used twice".** When you pick a Used-twice line, the Why panel would draw the output once and show every input that sends to it on its own numbered port.
   - The header would be the output and its mode, for example "vJoy 1 Button 5 · Combat · 3 inputs".
   - A label beside a port appears only for a row that differs, such as "inherited from Default" or "not plugged in".
   - Today the same output is repeated on N separate rows, each with its own Used-twice chip, and the rows can sit in different device groups.
   - The reason text is only "3 inputs send to vJoy 1 Button 5 in the Combat mode." and never says which inputs they are.
   - It is drawn only, saved nowhere, and read-only. The data already exists in contract G as `UsedTwice {mode, target, shown, rows}` from `used_twice_groups`.
   - Spec: 01 S161, S197 (the Why panel) and S275; 16 S264.
   - Code: `native/crates/core/src/health.rs:955` (`used_twice`, message at :993), `qml/DialogHealth.qml:541-600` (Why panel), `qml/search/SearchResultRow.qml:260` (the chip).
   - Belongs to: the Health window, after contract G's `used_twice_groups` lands (Stage 3).
   - Overlap: contract G 3.1 owns the groups, so this only draws them.
   - Effort: no timing data yet; rough guess 60-90 min.

**(2) Could fit, with a catch**

1. **A "shared output" box in the Binding Flow Editor (helps most of the four).** When two or more controls set one vJoy, Logical Device or Xbox output, the chart would draw that output once at the right as a dashed central box.
   - Each Map to vJoy (or Logical Device / Xbox) box would meet it at a numbered port.
   - A label beside a port would mark an inherited sender, for example "2 · inherited from Default".
   - A live light would show who is holding the button, for example "held by 2 of 3" (06 S191, S193). The program already counts holds per source but no screen shows it.
   - Today each box repeats the output in its own settings line, and hint 3 repeats the other senders in a note.
   - The catches:
     - Its lines are not connections, so they need the gate lines' drawn-only look and must refuse a drag (S78).
     - Because inheritance counts, the senders can be in different mode lanes.
     - It is the same finding as hint 3, so S263, S264 and S327 would change to say whether the box replaces or joins the amber mark.
   - Spec: 16 S263, S264, S327; 06 S191, S193.
   - Code: `chart.rs:726-775` (`box_json`, which writes only `mark` and `shared`).
   - Belongs to: BINDING-FLOW Stage 3, with hint 3 (contract G).
   - Effort: no timing data yet; rough guess 3-4 h.
   - The scanners' "several controls into one box" and Merge Axis candidates are a different case and are in group 3.

2. **The inherited-lane chip.** The child lane's dashed chip would number each inherited control with the same port number the parent lane's central Mode box gives that control, so you can match them by eye.
   - Today the chip is already one box with a text list ("Button 2, Button 3, X Axis · inherited from Default").
   - The catch: those paths are drawn in the parent lane, so ports on the chip would have no lines of their own. Numbering is the most it can add.
   - SCAN-EDITOR's proposed "overridden here" label is wrong. A control the child has its own bindings for is not on the chip at all (S73, S74); its parent path shows "not active" on the parent's Mode box.
   - Spec: 16 S73, S74, S102.
   - Code: `chart.rs:582-598` (`inherited_json`), `qml/FlowInheritedChip.qml`.
   - Belongs to: BINDING-FLOW Stage 2, with the 09:26 change.
   - Effort: no timing data yet; rough guess 30-45 min.

3. **The OSC target "used by".** The target in OSC's Targets list would show one read-only box or list of every Feedback row and Send OSC box that sends to it, with the OSC output switch (09 S94) drawn once above it.
   - Today every Feedback row repeats "<kind> → <target>", and nothing gathers them.
   - The catches:
     - The rows are saved and edited one by one, under their inputs (S153, S154).
     - The target is saved and edited in its own list (S96).
     - This is really a grouped "used by" list rather than a chart.
     - How many rows a typical target has is a guess.
   - Spec: 09 S94, S96, S153, S154.
   - Code: `qml/OscFeedbackSection.qml:311-313`.
   - Belongs to: OSC Module Setup, outside BINDING-FLOW.
   - Effort: no timing data yet; rough guess 60 min.

4. **History, where one change to a shared box becomes one entry per control.** The Before/After pane would draw the changed box once, with a port for each control that reaches it.
   - The catches:
     - S142 and S40 keep one entry per control on purpose, because a restore is per input. The list itself stays as it is.
     - It is not built yet (BINDING-FLOW Stage 1).
     - The pane's drawing is a guess; I did not read it.
   - Spec: 08 S142, S40.
   - Belongs to: the History window, after Stage 1.
   - Effort: no timing data yet; rough guess 90 min.

**(3) Doesn't fit**

- **The pieces of the same 09:26 change.** The low-zoom fold (16 S102), the row hover picture (S121) and the central Pause box are not new places:
  - S102 and S121 are part of the approved central-box change.
  - The Pause box was already decided at 09:26 (answer 4), so SCAN-ACTIONS' "Pause as a third gate" is not new.
- **Several controls into one shared box, and Merge Axis / Dual Axis Deadzone.** These are already one box. S69 draws a box reached from two modes once, with the other connection crossing lanes and the "shared" mark (`chart.rs:766-774`). The box is also saved and edited as a box of its own (S10).
- **The vJoy Viewer card.** It already applies the rule in list form:
  - The usual vJoy is left off the plain chips, and only a row on another vJoy gets "v2 30" (03 S157, `module_pairing.rs:361`, `:489`).
  - A chart would be too much for a quick check window.
- **The Xbox Output View.** It is already grouped: each Xbox control is one row, with one line under it per source binding (03 S139, S140). I checked the spec here but not the QML line numbers.
- **"Shared with A, B" in a box's settings dialog.** It already names everyone once, in one line (05 S62, `action_editors/base.rs:356-365`).
- **"Bound but not claimed", "Driven by" and the Bindings strip.**
  - "Bound but not claimed" (03 S158) is already one header with a count.
  - "Driven by" is one line per card.
  - The Bindings strip is a per-row list.
  - Find uses… (01 S163) already lists the inputs of one output.
- **The Trace Path row** (06 S196). It already writes the claim and mode once per event. The per-binding lines differ in their reasons and stay in time order, as do rounds and Wait loops (16 S108).
- **Screen Saver Mode** (12 S4, S9). Nothing is repeated: Hold is already one status row, and the device list is a saved checkbox list.
- **The Elite plugin** (15 S34, S47-S49). Conflicts come in pairs, the vJoy feeds are only drop-down labels, and plugin windows can use only the shared pieces (S8). I checked the spec here but not the QML lines.
- **Export/Import vJoy moves** (08 S64, S121, S149). This is a rare one-time question.
- **Items saved and edited per row.** Module Setup claims, Manage Modes' "Inherits from", Profile Settings vJoy, Auto-load, the Library pages, the Before-you-insert box and its Create checkboxes, and changing an input's kind (16 S326). The HidHide rows are unverified.
- **Library flows** are copied in, not linked (16 S188), so nothing shared is left to draw.
- **The mode shown in five windows.** The sameness is across windows, not inside one screen.
- **Dropped as guesses with no spec or code behind them:** Change Mode boxes "pointing at" a lane (no such line exists) and "used by N" on the Setup tree's outputs.

**Related to the approved 09:26 change.** The 09:26 record lists S70, S72, S75, S107 and S109 as changing. These statements also describe gates drawn on each path and are not on that list:

- **S71:** a path that ends only at an Xbox pad has no Claim gate, so the record needs to say how its line passes the central Claim box.
- **S73:** its gate words become port labels.
- **S95:** the Mode gates follow the current mode.
- **S99:** the layout order "control, then its gates, then steps".
- **S102:** the per-path "Mode · Claim" fold below 60%.
- **S121:** the hover picture of one binding has a single path, so either a one-port central box or the old two gates.

The edit-on-chart contract says the gates "are not boxes and are unchanged" (line 79). It needs a line on the central boxes too.

Start 09:30, end 09:33.
