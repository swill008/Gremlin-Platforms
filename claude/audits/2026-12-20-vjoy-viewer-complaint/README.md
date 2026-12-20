# vJoy Viewer / Output View / Auto Mapping Tool complaint (2026-12-20)

A diagnostics bundle from another person who uses the program
(`Gremlin-Platforms diagnostics 2026-12-20 0744.zip`, program 2.0.6, profile
"New Expanded Test Profile", running). It was unzipped to
`E:\RustBuild\tmp\diag-2026-12-20-0744\` and read as data; nothing in it was run.
Read-only study, planning only: no code, spec or build changes.

The complaint:

1. vJoy axes Slider 1 and Slider 2 show in the vJoy Output View, but not in the vJoy Viewer.
2. None of the buttons the profile adds show in the vJoy output view.
3. The Profile Switch (Change Mode) doesn't show up as expected.
4. (added by the user) vJoy 1 shows everywhere in the program but not in the Auto Mapping Tool.

Code read: plugins/base and plan/program-plugins (the viewer, Output View and
pairing files are the same on both).

## What the bundle holds

**vJoy devices** (`devices.json`, `tester/expected.json`):

| vJoy | Id | Axes | Buttons | Hats | Output module | Fed by (profile) |
|---|---|---|---|---|---|---|
| 1 | F6397690-…-8004 | 8 | 128 | 1 | **none** | nothing |
| 2 | 4405B630-…-8009 | 8 | 52 | 1 | "vJoy 2" | EVO L (Run), EVO R (Power) |
| 3 | 36EE2550-…-8002 | 8 | 53 | 1 | "vJoy 3" | EVO R (Run), EVO L (Extra) |
| 4 | F96ACA30-…-8001 | 8 | 66 | 1 | "vJoy 4" | S-TECS throttle (Run) |

**Profile**: modes Run, Power (child of Run) and Extra (child of Run). 159 Map to
vJoy actions and 2 Change Mode actions:

- EVO R button 5: Change Mode, Temporary, to **Power**. EVO L button 5: Change
  Mode, Temporary, to **Extra**.
- Run: EVO L axes 1-6 → vJoy 2 axes 1-6, buttons 1-4 and 6-29 → vJoy 2 buttons
  1-4 and 6-29, hat 1 → vJoy 2 hat 1. EVO R does the same onto vJoy 3. The throttle
  sends axes 1-5 and buttons 1-42 to vJoy 4.
- Power: EVO R buttons 1, 3, 4, 6-22 → **vJoy 2 buttons 30-49** (the other stick's vJoy).
- Extra: EVO L buttons 1, 3, 4, 6-22 → **vJoy 3 buttons 30-49**; EVO L axis 2 →
  **vJoy 2 axis 7 (Slider 1)**; EVO R axis 2 → **vJoy 3 axis 7 (Slider 1)**.
- Nothing in any mode sends to axis 8 (Slider 2) of any vJoy.
- Every target exists on its device (vJoy 2 has 52 buttons, vJoy 3 has 53, all have 8 axes).

Axis 7 is "Slider 1" and axis 8 is "Slider 2" (the one axis-name table, 02 S150;
`native/crates/core/src/health.rs` `axis_long_name`).

**Not in the bundle**: the module files (`modules\<device>\module.json`), so the
claims of vJoy 2, 3 and 4 and of the sticks **cannot be read**. The program log
says the user changed them: `logs/logs.txt` has Configure Module `update` and
`saveClaim` for vJoy 2, vJoy 3 and EVO R. Save Diagnostics doesn't include
module files (01 S132). Diagnostic logs were at Warning, so there is no runtime
trace. The repeated `Invalid button index requested` errors in `system.log` are
dated 2026-10-03 (the old Python program, when the vJoy devices had fewer
buttons). They aren't from this session.

## Which source each view reads (code)

| View | Lists | Source |
|---|---|---|
| vJoy Viewer (`qml/DialogInputViewer.qml`, `InputViewerCard.qml`) | One card per connected **source** device with vJoy wires; one row per claimed source input that has a Map to vJoy, showing its **first** vJoy target | `native/crates/core/src/module_pairing.rs` `viewer_device_rows`, `module_pair_rows`; items from `native/crates/app/src/viewer_owners.rs` `items` (every mode) |
| Output View (`qml/OutputModuleView.qml`) | The output module's **claimed** outputs that the vJoy device has; with no claims, every control of the vJoy (03 S116) | `ModuleClaimedInputModel` → `native/crates/ui/src/input_viewer_window/claimed.rs` `reload` (claim rows, kept only when `DeviceShape::hid_index` ≥ 0) |
| Auto Mapping Tool, output list | The vJoy **output modules**, by vJoy number (03 S119) | `native/crates/ui/src/backends/auto_mapping.rs` `output_module_rows` / `modules(Kind::Output)` → `registry.vjoy_modules()` → `native/crates/core/src/modules.rs` `vjoy_module_objects` (module files only) |
| Sending (runtime) | Sends to a vJoy output only when its output module claims it and the device has it; anything else is not sent, logged once per Run (06 S47) | output layer claim cache |

`module_pair_rows` (module_pairing.rs:220-289) walks the profile's inputs of the
device **in every mode, in profile order**. It keeps `seen` per source input and
takes `maps.first()`, so each source input gives one row with its first target.
The Run bindings come first in this profile's file, so the Run target wins. No
code in the viewer reads the active mode (the word "mode" doesn't appear in
`module_pairing.rs`, `input_viewer_window.rs`, `InputViewerCard.qml` or
`DialogInputViewer.qml`). The output chip and bar read the live value of that
row's own target (`InputViewerCard.qml` `vjAxis(vjoyGuid, vjoyInput)`, `vjoyButtonValue`).
This matches the spec. 03 S122 (D-03-VJOY-VIEWER-QUICK, 2026-10-12): "a quick
'did it register' check, not a full binding list: no hats row and no extra chips
for second targets or modes."

## Each point explained

**1. Slider 1 / Slider 2 in the Output View but not in the vJoy Viewer.**

- *Verified:* the Output View shows Slider 1 and Slider 2 because the output module
  claims them (or claims nothing, which shows every control). The view lists
  claims, not bindings.
- *Verified:* Slider 2 (axis 8) isn't in the vJoy Viewer because no binding in any
  mode sends to it. That is correct.
- *Verified:* Slider 1 (axis 7) is sent only in Extra mode, from EVO L axis 2 and
  EVO R axis 2. Those same source axes send to Y Axis in Run. The viewer keeps
  only the first target per source input, so its row reads "vJoy 2 · Y" /
  "vJoy 3 · Y" and Slider 1 never appears, whatever mode is active.

**2. Buttons the profile adds don't show in the vJoy output view.**

- *Verified, if "output view" means the vJoy Viewer:* the added buttons (vJoy 2
  and vJoy 3 buttons 30-49) are all Power or Extra mode targets of stick buttons
  that already send to buttons 1-22 in Run. For the same reason as point 1, none
  of them can appear. In Power or Extra mode, pressing such a stick button lights
  its source chip, but the output chip stays dark: the chip still watches the
  Run target, which isn't being pressed.
- *Unverified, if it means the Output View:* the Output View lists the claimed
  buttons, so buttons 30-49 are missing only if the vJoy 2 / vJoy 3 modules don't
  claim them. The module files aren't in the bundle, so this can't be checked.
  If they aren't claimed, the program **also doesn't send them** (06 S47). That
  would be the larger fault for the user: the Power and Extra buttons wouldn't
  reach the game. Map to vJoy should show the red ⚠ "can't be sent" on those
  actions (05 S137). That check isn't confirmed on their PC.

**3. Profile Switch (Change Mode).**

- *Verified:* the Change Mode on button 5 of each stick has no vJoy target, so it
  has no row in the vJoy Viewer (the viewer lists only Map to vJoy wires). The
  viewer shows nothing about the active mode, so switching to Power or Extra
  changes nothing in it. The bars and chips keep showing the Run targets
  (point 2). From the viewer it looks as if the mode switch did nothing.
- *Unverified:* whether the mode change itself worked on their PC. The logs are
  at Warning and there's no trace, so a mode change wrote nothing.

**4. vJoy 1 missing from the Auto Mapping Tool.**

- *Verified:* the tool's output list is `vjoy_module_objects()`, which lists only
  vJoy devices that have an output module file. `devices.json` lists output
  modules for vJoy 2, 3 and 4 only; vJoy 1 has none. Home and the other pages list
  the vJoy devices themselves, so vJoy 1 shows there. Its Output View shows every
  control, as S116 says for a vJoy with no module.
- This matches 03 S119 ("one vJoy output module per vJoy"), and it's also
  consistent: with no output module, nothing can be sent to vJoy 1 (06 S47), so
  mapping onto it would make bindings that don't send. But the tool doesn't say
  why vJoy 1 is missing.
- *Unverified:* why vJoy 1 has no module (never made, or deleted; History isn't in
  the bundle), and the exact steps by which a user makes an output module for a
  vJoy that has none.

## Plan (planning only; needs the user's answers)

Questions 1 and 4 change spec statements (03 S122 / D-03-VJOY-VIEWER-QUICK and
03 S119), so the spec is updated with the user's answer first. Question 2
changes 01 S132. Question 3 is a new feature and goes to the New features batch.

1. **vJoy Viewer and modes (changes 03 S122).**
   - a) (recommended) Each row shows its target **in the mode that is active now**
     (with inheritance from the parent mode), and the rows change when the mode
     changes. The card header names the active mode ("Mode: Power"). This makes
     Slider 1 and buttons 30-49 appear while Extra or Power is on, and makes the
     mode switch visible.
   - b) One chip per target in every mode, each marked with its mode ("Power ·
     vJoy 2 · 30"). Shows everything at once, but this is the full binding list
     S122 chose not to be.
   - c) Leave it as is.
2. **Get the claims, and put module files in the diagnostics (changes 01 S132).**
   - a) (recommended) Ask the person now for `modules\vJoy 2\module.json` and
     `modules\vJoy 3\module.json` to settle point 2. Also add every module file
     (`module.json` only, no pictures or maps) to Save Diagnostics.
   - b) Only ask the person for the two files.
3. **Bound but not claimed outputs on the Output View (New features batch; only if
   question 2 shows buttons 30-49 unclaimed).**
   - a) (recommended) The Output View lists outputs that a binding sends to but
     the module doesn't claim, greyed out with "not claimed, not sent". It has a
     **Claim** button that adds them to the module's claims.
   - b) Leave it to the ⚠ on each Map to vJoy action (05 S137).
4. **vJoy 1 in the Auto Mapping Tool (changes 03 S119).**
   - a) (recommended) List every vJoy device. One with no output module reads
     "vJoy 1 (no output module)". Generating onto it makes its output module
     first, with the claims "Also claim the matching outputs" adds (03 S120).
   - b) Keep the list to vJoy devices with modules, and add a line under it:
     "vJoy 1 has no output module, so nothing can be sent to it."

5. **A warning on the vJoy's own Home card (raised by the user 2026-12-20; new,
   changes 03).** 03 S78a already gives the *source* card (the stick) a red outline
   and "⚠ n bindings can't be sent" when its Map to vJoy targets an unclaimed
   output. The vJoy card itself says nothing.
   - a) (recommended) The vJoy card gets the same red outline when bindings send
     to it that it doesn't claim, or when it has no output module: "⚠ n outputs
     used but not claimed" or "⚠ No output module: nothing is sent", with a
     **Claim them** / **Set up** link. A vJoy that nothing sends to and that has
     no module gets only a grey line "No output module yet" (no red, since nothing
     is wrong).
   - b) A red outline whenever the vJoy has no module or claims nothing, bound or not.
   - c) Text only, no outline.

6. **Undo after the Auto Mapping Tool (reported by the person 2026-12-20: "made
   changes, Undo stays grey").** Verified in code: the tool's Create puts its
   actions into the open profile in memory and makes **no Undo step and no History
   entry**. Its result says "…not saved yet. Use File › Save Profile to keep
   them, or load the profile again to undo." (`native/crates/core/src/auto_mapping.rs:27`
   `NOT_SAVED_NOTE`; the window's note "Nothing is saved yet. To undo this, reload
   the profile without saving." in `qml/DialogAutoMappingTool.qml:260`; spec 08 S97). So Edit › Undo and the page's Undo stay grey after it, by spec. After
   File › Save, History has the changed inputs. An input entry always allows both
   restores (`history.rs` `describe`, `can = (true, true)`). The whole-profile save
   entry allows Restore to before only when a copy from before was kept ("Not
   kept." otherwise), and while the profile runs History shows only "The profile
   is running." (08 S100). The bundle's state.txt says the profile was running.
   *Unverified:* which button he means (Edit › Undo, the page's Undo, or History's
   Restore to before this change) and which History entry he picked. Ask for a
   screenshot and his `history` folder.
   **User, 2026-12-20: it was History that was grey; there is no way back to
   before the Auto Mapping Tool was used.** Verified in code:
   - History's **Restore to before this change** is enabled only by the entry's
     `canRestoreBefore` (`qml/DialogHistory.qml:696`), not by the Run.
   - A save of the profile writes one entry per changed input ("Added the actions
     of EVO L Button 3 in Run", always restorable, one input at a time, into the
     open profile) plus one "Saved <file> (N inputs)" entry
     (`native/crates/core/src/history_profile.rs` `record_save`). That entry's
     Before is the file as it was before the save; when there was none (the first
     save of a new profile) it reads "Not kept." and the button is grey
     (`history.rs` `describe`). Even when it can be restored, it writes a copy
     next to the profile and doesn't change the open profile.
   - The claims "Also claim the matching outputs" wrote are a separate module-file
     entry.
   - So there is no single History point "before the Auto Mapping Tool": an
     auto-map run becomes up to one entry per input (about 100 here), and the
     obvious "Saved …" entry may be grey.
   - *Unverified:* which entry he picked. His `history\profile.jsonl` would show it.

   - a) (recommended) One Create is one change everywhere. It is **one Undo
     step** in the open profile, and **one History entry** at once (a group
     entry, as the Device Library's are, titled "Auto Mapping Tool: made N actions
     in <mode>"). Its **Restore to before this change** puts back every input it
     touched and the claims it added, in one step. Changes 08 S97 and the History
     pages of 08.
   - b) Only the Undo step (Edit › Undo), with History unchanged.
   - c) Keep 08 S97, but say plainly in the result that History and Undo can't
     take it back as one step, and offer a **Reload Profile** button.

**User answer, 2026-12-20 (question 6): a)** ("ok add that"). One Auto Mapping
Tool run is one Undo step and one History group entry whose Restore to before puts
back every input and the claims it added. To be built with the batch when the
user says build; the spec (08 S97 and History) is updated then, before the code.

**User answers, 2026-12-20 ("approve all as recommended, lets discuss 3 more"):**
question 1 a) (vJoy Viewer follows the active mode), question 2 a) (module files
in Save Diagnostics), question 5 a) (warning on the vJoy's own card: red only when
something is lost, grey line otherwise; draw the three states for approval
first). Decisions only: the build waits for the user's word, the spec is updated
first. **Still open:** question 3 (Output View lists bound but unclaimed outputs),
under discussion.

**User answer, 2026-12-20 (question 4):** the Auto Mapping Tool must show every
available vJoy device. In this setup nothing is bound to vJoy 1, and it still has
to be offered (direction of option a; the spec 03 S119 is changed when the build
is approved). The user is gathering more information from the person: the module
files of every input module and every output module, and the items in "What to
ask the person for" below.

**Cause confirmed by the person, 2026-12-20 (as relayed by the user):** the vJoy
output module's claims were not set, which is why the outputs didn't show and the
Auto Mapping Tool didn't offer them. Not yet checked from his files. What this
settles and what it leaves:

- Point 2 (Output View) and point 4 (Auto Mapping Tool): the cause is the missing
  claims or module. The program gap that remains is that nothing told him: the
  Output View doesn't list bound but unclaimed outputs (question 3), and the Auto
  Mapping Tool hides a vJoy that has no module (question 4, answered: list every vJoy).
- Unclaimed outputs are also not sent (06 S47), so his Power and Extra bindings
  did nothing in the game until he claimed them.
- Points 1 and 3 (vJoy Viewer and modes) are not caused by claims. The viewer
  shows only the first output of each stick input whatever is claimed, so
  Slider 1 and buttons 30-49 still won't show there after claiming (question 1).

### The person's exported devices (2026-12-20 07:58-08:00, read as data)

Three `.gmap` files (EVO R, EVO L, S-TECS; all modes ticked), unzipped to
`E:\RustBuild\tmp\gmap-2026-12-20\`. Verified from them:

| Module | Claims |
|---|---|
| vJoy 2 output | buttons 1-51, axes 1-8, hat 1 |
| vJoy 3 output | buttons 1-51, axes 1-8, hat 1 |
| vJoy 4 output | buttons 1-42, axes 1-5, no hats |
| EVO R / EVO L input | buttons 1-29, axes 1-6, hat 1 |
| S-TECS input | buttons 1-42, axes 1-5 |

- By 07:58, everything the profile sends to is claimed, including vJoy 2/3
  buttons 30-49 and Slider 1/2. So the "not claimed" he reported was before he
  claimed them in Module Setup (the 07:3x `saveClaim` lines in `logs.txt`). Nothing
  is blocked from sending now, and the Output View of vJoy 2/3 should list buttons
  1-51 and all 8 axes.
- His screenshot (Device Bindings, EVO R, Run mode, profile now saved as "New test
  122026.xml") shows no red ⚠. That matches: all targets are claimed. Button 5 now
  switches to **Extra** (it was Power in the bundle's profile), so he has edited
  the profile since.
- What still doesn't show after claiming is the vJoy Viewer part (points 1-3):
  it shows Run targets only. Question 1 a) (approved) fixes that.
- Small finding: vJoy 2's friendly names call **button 3 "Axis 3"**
  (`friendly["button:3"] = "Axis 3"`), so that button is labelled "Axis 3" on its
  chips. Probably a mistaken rename; tell him.

### The person's vJoy output modules (exported 08:41-08:44, read as data)

Four `.gmap` files, unzipped to `E:\RustBuild\tmp\gmap-2026-12-20-vjoy\`:

| Output module | Claims | Note |
|---|---|---|
| vJoy 1 | buttons 1-128, axes 1-8, hat 1 | **exists now**; it was missing at 07:44 (`devices.json`) |
| vJoy 2 | buttons 1-51, axes 1-8, hat 1 | button 3 named "Axis 3"; has a photo |
| vJoy 3 | buttons 1-51, axes 1-8, hat 1 | |
| vJoy 4 | buttons 1-42, axes 1-5, no hat | |

- vJoy 1 was exported, so it has a module file now: Export refuses a device
  without one (08 S51). He made it between 07:44 and 08:44 (how is unverified).
  With a module, vJoy 1 now meets the Auto Mapping Tool's rule and should be
  listed there. Ask him to confirm. The approved question 4 still matters: a vJoy
  with no module must be listed too, as the user decided.
- vJoy 2 and 3 match the stick exports. Everything the profile sends to is
  claimed, so nothing is blocked.

### The person's vJoy Viewer screenshot (2026-12-20, after claiming)

- It confirms the cause of points 1-3. Each stick card lists buttons 1-4 and 6-29,
  each with its Run target only, and axes X-Rz with their Run targets. There's no
  Slider 1, no buttons 30-49, and **no button 5**.
- Button 5 is missing because its only action is Change Mode. The viewer lists
  only inputs with a Map to vJoy (`module_pairing.rs` `module_pair_rows`: a row
  needs `maps.first()`), so a mode-switch button never gets a chip. The approved
  question 1 a) (rows follow the active mode) does **not** add it: it needs its own
  decision (question 7).
- vJoy 2's button 3 name "Axis 3" was fixed by the person (user, 2026-12-20).

7. **The mode-switch button in the vJoy Viewer (changes 03 S122).**
   - a) (recommended) An input whose action is Change Mode gets a chip like the
     others, its partner showing the target mode ("5 → Extra"), lit while
     pressed. The card header shows the active mode (as in question 1 a). One rule
     for every card.
   - b) No chip; only the "Mode: <name>" in the card header (question 1 a) shows
     that the switch worked.

**User answers, 2026-12-20 ("approve the mode button chip and the Claim button as
recommended"):** question 3 a) (greyed "bound but not claimed, so not sent"
section on the Output View with a **Claim** button; 03 S115 becomes read-only
except for Claim) and question 7 a) (Change Mode chip "5 → Extra" in the vJoy
Viewer). All seven questions are now decided. Build waits for the user's word,
and the spec is updated first.

**What the approved changes still won't show** (told to the user 2026-12-20; no
decision asked yet):
- Hats: the vJoy Viewer has no hats row (03 S122). The EVO hats → vJoy hat show
  only on the Output View.
- A second vJoy target of one input in the same mode: still one chip (S122).
- Inputs with no vJoy or mode action (Macro, keyboard keys, Map to Xbox, Send OSC):
  not in the vJoy Viewer by design. Xbox has its own Output View.
- Source inputs the stick's module doesn't claim: not listed (and not run, 06 S33).
- A very short press can be missed on the output chip: the output side is read
  by a 50 ms poll (open gap UP-VIEWER-OUTPUT-POLL, 02); the input chip holds
  100 ms.
- The Output View shows what each vJoy output does, live, in every mode, but it
  doesn't name the active mode (from the QML read: no mode on that page;
  unverified on screen).

**User, 2026-12-20: "add the hats row and the quick tap fix too".** Approved:
- **Hats row in the vJoy Viewer** (changes 03 S122, which said "no hats row"): each
  mapped hat shows its direction and its vJoy hat's direction, following the active mode.
- **Quick-tap fix** (closes gap UP-VIEWER-OUTPUT-POLL, 02): today the output side
  is `pair_poll_vjoy` (`input_viewer_window.rs:556`), which reads only the current
  `vjoy_state` every 50 ms, so a press and release between two reads is never
  seen. Proposed design (to confirm at build): the output layer, which owns the
  vJoy writes, keeps a "pressed since last read" mark per button and hat. The
  poll reads and clears it, so a tap shorter than 50 ms still lights the chip for
  the 100 ms hold. The viewer still reads only through the output module (layer
  rule).

8. **Showing a mode change in every viewer (asked 2026-12-20, "suggestions here?").**
   Viewers: vJoy Viewer cards, the vJoy Output View, the Xbox Output View.
   - a) (recommended) Each viewer's header shows **Mode: <name>**, plus "(held)"
     for a Temporary change. When the mode changes, the header briefly
     highlights in the info colour (about 1.5 s) and reads "Run → Extra", then
     settles to "Mode: Extra". The rows that depend on the mode change at the
     same moment (question 1). One shared mode notice feeds every viewer, so
     they can't disagree.
   - b) The "Mode: <name>" label only, no highlight.
   - c) One program-wide line in the status bar ("Mode changed: Run → Extra")
     instead of each viewer.

### Code check for the mode pill (question 8c, 2026-12-20)

- **The user can rename an action:** verified. Every action's header has an
  editable name field (`qml/ActionNode.qml:185-200`, `action.actionLabel`), saved
  as the `action-label` property; Change Mode's default is "Change Mode".
- **What a mode change carries today:** only the new mode's name. The Change Mode
  action pushes `Request::SwitchMode(name)` / `TemporaryMode(name)` /
  `ReleaseTemporary(name)` (`native/crates/actions/src/change_mode.rs:73-95`). The
  wiring records each change as a plain name (`mode_changes: Vec<String>`,
  `native/crates/core/src/wiring.rs` `drain_mode_changes`). The window gets
  `on_mode_changed(name)` (`native/crates/app/src/main_run.rs:271`). There's no
  previous mode, no "temporary" mark, and no cause.
- **What the action could pass along:** at the press, the action has the event
  (`Event.device_guid`, `identifier`) and its own XML element (so its
  `action-label`).
- So the pill needs a small change on the runtime path. A mode change becomes a
  record (new mode, previous mode, temporary or not, and the cause when there is
  one: device, input, action name). The Change Mode action fills in its cause.
  Scripts, start-up and a temporary release give none. The viewers remember
  nothing themselves. Touches `change_mode.rs`, `wiring.rs` (Request,
  `mode_changes`), `main_run.rs` and the notice to the windows. Effort: one Rust
  port agent, 5-10 min (timings.md); its tests must cover the hot path, since
  `wiring.rs` is the input thread's owner.
- "Run → Extra" alone also needs the previous mode, and "(held)" needs the
  temporary mark, so this record is needed for question 8 a) whichever wording 8c
  picks. Only the cause part is extra for 8c a).

**User answers, 2026-12-20 ("approved as recommend"):** 8 a) (header "Mode: <name>",
"(held)", pill "Run → Power" for about 1.5 s; needs the mode-change record), 8b a)
(the three viewers, the main window's Mode box, the Device Mapping Editor in
Follow the Program), 8c a) (the pill names the cause: the action's own name, else
device and button; "script" or "Mode list" when no button; no pill at Run start).
Also approved: a note to the person; pictures of the remaining screen changes
before any spec edit; an end-to-end test on a copy of his exported devices in a
test home (not committed); records committed; his unzipped data deleted once the
build's tests no longer need it. Save Diagnostics with selectable, fuller parts is
a new feature: to-do 212 (DIAG-EXPORT). The batch is to-do 211 (VIEWER-COMPLAINT).

### Pictures for approval (2026-12-20, `mockups/`)

1-6 mode header and pill (his vJoy Viewer screenshot); 7 Change Mode action named
"Boost" (his Device Bindings screenshot, user name hidden); 8-10 the Home vJoy card's
three states and 11 the Output View's not-claimed section with Claim (the user's
own running 2.0.6, Home and vJoy 1's Output View, captured 2026-12-20); 12 the
vJoy Viewer card held in Extra with the hats row and button 5 in its place in the button list (partner "Extra"; user 2026-12-20: "the button 5 is not shown in the list like the rest")
(his screenshot). Pictures 11 and 12 use example data: the not-claimed buttons
and the Slider 1 target are drawn to show the idea.

### Mode-added outputs (raised by the user 2026-12-20: "a mode switch button adds axis")

- Covered by question 1 a): an input whose output changes with the mode (EVO R
  axis 2: Y in Run, Slider 1 in Extra).
- Not yet planned: (A) an input that sends only in a non-Run mode; (B) a row whose
  output is of another kind than its input. Code read, not run: a viewer row keeps
  no output kind (`module_pairing.rs` `PairRow`), and the card reads the output by
  the input's kind (`InputViewerCard.qml` `vjButton` / `vjAxis`). So a button sent
  to vJoy Slider 1 would read vJoy *button* 7.

9. **A row in a mode where its input sends nothing.** a) (recommended) Keep the
   row, output dimmed "— in Run"; it lights at the switch (pictures 13, 14). b) Hide
   it and show it when the mode is on.
10. **An output of another kind than its input.** a) (recommended) The row keeps
    its output's kind, reads the right vJoy value, and draws the partner for that
    kind (a small axis bar for a button sent to an axis, picture 15; a chip for an
    axis sent to a button). b) Fix the reading only, partner as text.
    c) (raised by the user 2026-12-20: "can we show the axis in the main view? for
    add the slider 1 and 2 in the view?") Every vJoy axis that is sent to gets a
    full row under Mapped axes, whatever the input: "B7 → vJoy 3 Sl2" with
    full-length bars, and the button's chip names its axis ("7 | Sl2"); picture 16.

### His setup as drawn (2026-12-20, from his 07:58 exports)

- In the exports, **EVO R button 5 is Temporary → Extra and EVO L button 5 is
  Temporary → Power** (the bundle's profile at 07:44 had them the other way
  round). EVO R: Run axes 1-6 → vJoy 3, hat → vJoy 3 hat 1, buttons → vJoy 3 same
  numbers; Power: buttons 1, 3, 4, 6-22 → vJoy 2 buttons 30-49; Extra: axis 2 →
  vJoy 3 Slider 1. EVO L mirrors it onto vJoy 2 (Run) and vJoy 3 buttons 30-49 and
  vJoy 2 Slider 1 (Extra).
- Picture 12 is his EVO R card with Extra held, faithful to the export. Picture 16
  adds an invented row (B7 → Slider 2) to show question 10 c). Picture 17 is his
  EVO R card while EVO L button 5 holds Power: buttons that go to the other vJoy
  are labelled "vJoy 2 B30", the program's own wording (first drawn as "2·30", which read as a clock time, then "v2 30"), a new idea to approve (question 11).

11. **A button chip whose output is on another vJoy than the card's usual one.**
    a) (recommended) The partner names the vJoy in the program's wording, "vJoy 2 B30", whenever the card sends
    to more than one vJoy (picture 17). b) Number only, as today ("30").

**User answer, 2026-12-20 (question 11): "lets use the v2 xx layout for these
chips".** A chip whose output is on another vJoy than the card's usual one reads
"v2 30" (vJoy 2, button 30), a little wider than the plain chips; picture 17.

### Everything as recommended (2026-12-20)

His EVO R card with every recommendation and answer applied: picture 1 (Run),
picture 12 (EVO R button 5 holds Extra), picture 17 (EVO L button 5 holds Power,
"v2 30" chips). Questions 9 and 10 never arise with his profile (every input
sends in every mode, and no button sends to an axis), so pictures 18 (Run) and 19
(Extra) add one example binding, not his: in Extra, button 7 sends to vJoy 3
Slider 2 instead of vJoy 3 button 7. Picture 18 shows the kept, dimmed row (9 a);
picture 19 shows it lit as a full axis row, with chip 7 naming S2 (10 a).

**User answers, 2026-12-20 ("approve all as recommended"):** question 9 a) (a row
whose input sends nothing in the active mode stays, dimmed "— in <mode>", and
lights at the switch) and question 10 a) (every vJoy axis an input sends to gets a
full row under Mapped axes; a button's chip names its axis; the row keeps its
output's kind so the right vJoy value is read). **All questions are decided.**
Pictures to build from: 1, 12, 17, 18, 19 (with 8-11 for Home and the Output
View, 2-6 for the mode pill). Build waits for the user's word; the spec is updated
first.

### What to ask the person for

1. The whole `C:\Users\<user>\Gremlin Platforms\modules` folder, or at least every
   `module.json` (vJoy 2, 3, 4, EVO L, EVO R, S-TECS) and the list of folder names,
   to see whether a vJoy 1 folder exists at all.
2. `C:\Users\<user>\Gremlin Platforms\history\modules.jsonl`: the claim changes,
   and whether a vJoy 1 module was ever made or deleted.
3. A traced run: on the Debug tab, tick EVO R and EVO L for tracing. Start the
   profile, hold EVO R button 5 (Power) and press EVO R button 15, then hold EVO L
   button 5 (Extra) and move EVO L axis 2. Then Save Diagnostics with the profile
   box ticked. The OUTPUT lines (06 S86) say whether vJoy 2 button 30 and vJoy 2
   axis 7 were written or blocked ("not claimed").
4. Screenshots: the vJoy Viewer in Run and while holding button 5; the Output View
   of vJoy 2 and vJoy 3; a Power-mode Map to vJoy action (is the red ⚠ shown?); the
   Auto Mapping Tool's output list.
5. Optional, from the game side: Windows' Game Controllers test (joy.cpl) on
   vJoy 2 while holding EVO R button 5 and pressing button 15, to check that
   button 30 really lights.
6. In their own words: by "vJoy output view", do they mean the vJoy Viewer
   (toolbar) or the Output View (Home card)? And what did they expect to see after
   pressing button 5?

Efforts (claude/timings.md, rules of thumb):

- Questions 1, 3 and 4: one Rust port agent each, 5-10 min ("Rust port agent").
  Then one batch build and the full suites, about 7 min (2026-12-19 "lead checks"
  row). Then package and install, about 3-6 min ("installer and install" rows).
  For all three together, about 25-35 min end to end.
- Question 2 a): asking the person needs no code. Adding module files to the
  bundle is an agent fix, 3-8 min ("Agent fix"), and rides in the same batch.
- Updating the spec and the program map is lead work, which has no timing data
  yet: rough guess 5 min.
