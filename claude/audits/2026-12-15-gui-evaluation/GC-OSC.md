# GC-OSC: OSC, Sound, Speech, Voice Settings (09 section 8)

Start 08:13, end 08:31 (2026-12-15). Released 2.0.2, off-screen test copy, OSC test loopback (127.0.0.1) on.
Counts (by spec statement group, see table): PASS 38, FAIL 6, NOT TESTABLE 21, NOT REACHED 6.
Screenshots: E:\GuiCheck\GC-OSC\shots\NN.png. Helper scripts: E:\GuiCheck\GC-OSC\*.py, h.sh.

Method notes: messages were sent with a raw UDP encoder (all argument types, bundles, nested bundles, malformed
datagrams) and with a 1000-message burst. Release timers needed `test.step_clock`. "last seen N min ago" showing
minutes right after a message is the known to-do 196 test-mode uptime clock (not listed as a gripe).

## Gripes, worst first

**GC-OSC-1 | Bug | medium | OSC page, incoming messages with a pattern as address**
A message whose address is itself a pattern (`/weird/*`, `/we*/1`, `/btn/[1-3]`, `/btn/{1,2}`, `/weird/?` with value 0)
is delivered to the matching exact inputs: the input is pressed or released and the Monitor shows the input.
Spec 09 S148 and decision D-OSC-WILDCARD-IN (2026-12-13) say an incoming pattern is refused ("as built").
Steps: Run; add `/weird/1` (button); send `/weird/*` with int 1. Trace: "/weird/* -> OSC Button 4 (button) from an incoming pattern",
"event OSC Button 4 pressed". Reproduced five times. Code: native/crates/app/src/osc_host.rs `OscRows::matches` (~line 275)
deliberately matches exact rows for a pattern address; the refusal in osc_manager.rs (~line 1085) only runs when no row matched.
Screenshot 27 (Monitor row "/weird/* ... OSC Button 4"). Certainty: high. Fix: refuse (and trace as BLOCKED) before matching, or change S148 and the decision.

**GC-OSC-2 | Bug | medium | OSC page and Monitor while stopped (inputs added since the last Run)**
Add inputs, save, send messages with no Run: the Monitor says "no input" and offers "Add as Input..." for an address that is already
an input, and the row stays "last seen: never". After one Run and Stop the same messages match. Spec S141/S172a: live value and
last seen work with no Run. Screenshots 24, 26 (stopped: "no input"), 27 and 31 (after a Run: matched). Rows are read into the receiver only
at construction and at Run start (osc_host.rs `reload`, called from test_mode.rs:1784); no page edit reloads them. Certainty: high that
it happens in test mode; could not prove the normal program differs (its Run start path was not traced). Fix: reload the receiver's rows when OSC's file changes.

**GC-OSC-3 | Bug | medium | Home screen, OSC card**
The OSC card's last line stays "last: -" after OSC buttons are pressed during a Run, while the Test Stick card shows "last: Button 3" the same moment.
Spec S115 says the Home OSC card's last-pressed line shows the input by its address. Card status line (S176) works: "From 127.0.0.1: /btn/1 1".
Reproduced twice (screenshots 104, 105). Certainty: high. Fix: feed OSC events to the card's last-pressed line.

**GC-OSC-4 | Bug | low-medium | OSC page, Change input rows**
A Change input shows "Pressed" (and a green row) after a repeated, unchanged value, although nothing was pressed and no release will come.
Steps: Run; send /chg/1 with 1, wait, then 1 again: the first press releases after the delay, the second message (unchanged, trace
"unchanged (no press)") turns the row to "Pressed" and it stays so until the value changes; also still "Pressed" after Stop.
Reproduced three times (values 1, 2, "a"; screenshot 59 after Stop). Code: osc_host.rs `note_live_in` sets pressed from the value for every button mode.
Certainty: high. Fix: for Change mode show the pressed state of the pulse, not of the value.

**GC-OSC-5 | Awkward | medium | Add OSC Input window, refused address**
When the typed address is refused (for example no leading "/"), an Error box opens and the Add window closes at the same time, so every
setting the user chose is lost and must be entered again. The Error box is very large (about 800x500) for a one-line message with an empty
details area and a "Copy Details" button. Steps: Add..., type `nosla`, OK. Reproduced twice (screenshots 05, 10). Certainty: high.
Fix: keep the Add window open and show the reason beside the Address field (as Change Address does).

**GC-OSC-6 | Awkward | low-medium | Change Address dialog, duplicate address**
Typing an address already used (`/btn/1`) is accepted by the dialog; it closes and the refusal "/btn/1 is already in the list." shows afterwards in a red bar
that the OSC Monitor panel half covers. A bad format (`xyz`) is caught inside the dialog with an error line and a greyed OK (good), so spec S152
("error line inside the dialog, not after it closes") holds for format only. The dialog also has no Cancel button (Esc only).
Screenshots 71-75. Reproduced twice. Fix: check duplicates live; add Cancel.

**GC-OSC-7 | Awkward | low-medium | OSC Module Setup window (opened by OSC Setup...)**
(a) Its title is "Input Module Setup" and its intro says "Press a control on the device to claim it for this module...", which cannot be done for OSC
(screenshots 29, 40). (b) At its opening size 980x640 the tab area is only about 250 px high: the Server tab shows Enabled, Host, Port, the PC address and
Auto-release, and "Pad address-only messages" and the whole "Allowed senders" box are below the fold with no scroll bar showing; the device list above shows
5 of 10 rows in a fixed box. Spec S116 "No tab needs a long half-page scroll". Enlarged to 1200x900 everything fits. Reproduced twice. Certainty: high.
Fix: OSC title and intro; give the tabs the height (or collapse the device list).

**GC-OSC-8 | Wording | low-medium | Feedback editor (OSC page pane)**
The "Off" and "On" value fields carry the placeholders "Min" and "Max", so the two pairs look the same (screenshot 82). A user cannot tell that Off/On
replace Min/Max for on-off sources (S121). Fix: placeholders "Off value" / "On value" (or "e.g. #333333").

**GC-OSC-9 | Wording | low | Text to Speech action editor**
The mode box ("Queue Back") has no label; Rate and Pitch both read 0.00 (looks like zero speed) with no unit or range; "Volume (%)" is 100 here but "Volume" is 50 in the
Play Sound action beside it, without a unit (screenshot 100). Spec S187 says each action's rate scales the master Speed 0.5x-2.0x. Fix: label the mode, show rate as a multiplier.

**GC-OSC-10 | Missing | low | OSC Module Setup > Discovery tab**
Two bare checkboxes ("Announce this PC", "Find OSC devices") with no sentence saying what each does, that it uses the local network, or that nothing is announced until ticked
(screenshots 49, 51). After ticking Announce nothing shows that it is announcing. Fix: one explanatory line each and a status line.

**GC-OSC-11 | Wording | low | Options > OSC**
The page says "OSC settings are in OSC > Module Setup." twice (card subtitle and body), and the path does not exist: the window is opened from Tools > Input Module Setup or the
OSC page's "OSC Setup..." and is titled "Input Module Setup" (screenshot 90). Fix: one line, the real path.

**GC-OSC-12 | Wording | low | Monitor values and log text**
A Nil argument shows as "None" in the Monitor Values column (Python spelling); a blob as "<4 bytes>". The system log text for a malformed packet is the library's own
English ("OSC Packet should at least contain an OscMessage or an OscBundle.", "Could not get the date from the datagram") and includes no address of the program's setting.
Fix: program wording ("empty value", "not an OSC packet").

**GC-OSC-13 | Awkward | low | OSC Monitor panel**
(a) With a filter that matches nothing the header says "Nothing matches" but the list still says "No OSC messages yet" (screenshot 60). (b) After folding and unfolding the panel
the list is not scrolled to the newest message and the first row is clipped under the header (screenshot 61). (c) The red Clear button looks destructive, yet it clears without a question (by design, S91).
Certainty: high for a and b. Fix: "No messages match the filter"; scroll to the end on show.

**GC-OSC-14 | Awkward | low | Import OSC messages**
OK is enabled with an empty box and answers "Added 0, skipped 0" (screenshot 20). Skipped lines give no reason for duplicates and stray brackets: of 3 skipped, only
`noslash` is explained, while `/Btn/1` (duplicate) and `/br/]x` (S147 says a stray "]" is refused "saying where") show nothing. The text box shows only 4 lines. The result bar sits under the Monitor panel and loses its fourth line.
Fix: disable OK when empty; list every skipped line with its reason.

**GC-OSC-15 | Awkward | low | Listening for OSC box**
Shows "Input host: All addresses on this PC" and "Input port: 8001" with "Send the OSC packet to the input host and port.", but not an address the user can type into the sender
(the Server tab does list them). In test mode the port is also not the real one (loopback), so the box cannot be judged there (screenshot 86). Fix: show the PC's addresses with the port.

**GC-OSC-16 | Awkward | low | Save confirmations**
File > Save and Save Module open a modal "Saved / Saved to the profile." (or "...module file.") needing OK, in addition to the status bar text (screenshots 26, 54).
Possibly the shared pattern. Fix: status bar only.

**GC-OSC-17 | Looks | low | Page bar at 1400 px wide while running with the pane open**
"Profile running: stop it to edit" is cut to "stop it t...", and the Find box to "Address, custom name, or gr..." (screenshot 57). The action pane at default Monitor height
shows only about 270 px (Send OSC editor needs scrolling). Fix: put the lock note on its own line or in the pane.

**GC-OSC-18 | Looks | low | Add OSC Input window**
Empty "Parameters:" and "Source:" labels with nothing after them until a message is captured; later "Source:" and "Source value:" both appear (screenshots 04, 68). Both Add dialog sizes exceed a 1000x600 pop-out Monitor window with Encoder or Message + data (title and OK cut off, screenshot 69_oscMessageData). Titles differ: "OSC Input Mapper" (Add), "OSC Input Settings" (Edit), "New OSC messages:" (Import); OK is grey/blue differently in Add and Import. The yellow help panel is dense text.

**GC-OSC-19 | Looks | low | Qt warnings caused (qt.log)**
`qt.qml.binding.removal ... ControlFindBar.qml:78` (CheckBox checked binding overwritten, three times) and `PlaySoundAction.qml:105` (JGTextField text binding overwritten when a file is chosen).
Harmless on screen but they are binding bugs. Certainty: high (log lines).

**GC-OSC-20 | Wording | low | Voice Settings**
Card title "Voice settings" under page title "Voice Settings" (capitals differ). Engine list shows "Piper (offline, download)" without the size still to download (S182 says marked with the size).
In test mode the Piper voice list is empty and no Download row appears; that is a test-mode fake (options_host.rs:306 `fake_voices`), so S183-S186 could not be judged.

**GC-OSC-21 | Looks | low | OSC rows, live display**
The axis row shows the scaled -1..1 value ("0.80") not the number the sender sent (0.9, range 0 to 1); an encoder row shows the raw last tick ("-5") not the axis position; a no-value message clears the number.
Probably as specified (S41, S141) but a user will read "0.00" for a sent 0.5. Fix: show "0.5 -> 0.00" or label the scale.

Not-reproduced / cleared during testing: auto-release "never happens" was my script's mistake (step_clock call quoting); it works (checked: /btn/1 no value, /trig/1, /chg/1 release after the step).

## Coverage (S number: result, evidence)
S1 PASS stopped message seen, no action (shots 24). S2 NOT TESTABLE (loopback pauses Enabled). S3 NOT TESTABLE host/port (paused). S4 NOT TESTABLE (paused). S5 NOT REACHED. S6 PASS Port 8001, target 8000 shown (shot 29, 40). S7 NOT TESTABLE (needs a held port). S8 PASS default host blank. S9 PASS "Default 127.0.0.1:8000".
S10 PASS rows "Button n - /addr" with live line (shot 23). S11 PASS locked while running (shot 57). S12 PASS Add creates and selects. S13 PASS Add/Import; Listen selection could not prove. S14 NOT REACHED. S15 PASS /AX/1 = /ax/1 (t8). S16 PASS all four modes, source, range, trigger. S16a NOT REACHED. S17 PASS Listen fills and closes (shot 87). S18 NOT TESTABLE. S19 NOT REACHED (Bulk). S20 NOT REACHED. S21 PASS Stop in the box. S22 PASS with GC-OSC-14. S23 PASS suffixes A B BNP C E and unknown (shot 23). S24 NOT REACHED. S25 PASS blank/no slash/duplicate refused (GC-OSC-5, 6). S26 PASS delete + shared question + Undo (shot 79). S27 NOT REACHED (Clear shown red in menu). S28 NOT REACHED. S29 NOT REACHED. S30 NOT REACHED (Appearance button only). S31 NOT REACHED. S32 NOT TESTABLE no scroll check off-screen; tint works. S33 NOT REACHED. S34 PASS empty state "No OSC inputs yet" (shot 01). S35 PASS "OK".
S36 PASS press/release by value. S37 PASS no match ignored, /noop ignored. S38 PASS int, float, bool, 0.0, "0", text, int64, double, blob, char, Nil, Impulse, two values. S39 PASS no-value press then release after 250 ms (t5). S39a PASS (GC-OSC-4 display). S39b NOT REACHED. S39c PASS trigger/data not deeply; NOT REACHED for data mode values. S39d NOT REACHED. S40 NOT REACHED. S40a PASS "Stop: 3 held inputs released" in trace. S41 PASS scaling, clamp, text/no value ignored (t8). S42 NOT REACHED. S43 NOT TESTABLE.
S44-S48 PASS module file saved, `*` in title, History entries in log; S45 NOT REACHED; S48 NOT TESTABLE.
S90 PASS 200 rows, in and out, matched input (shots 24, 61). S91 PASS Pause/Resume, Clear, filter, Show outgoing (GC-OSC-13). S92 PASS Add as Input... with values (shot 68). S93 NOT REACHED. S94 NOT REACHED (switch seen). S95 PASS Reply to sender default (shot 82). S96 PASS edit target, bad host/port/blank refused (shots 44-47). S97 PASS address and Copy shown. S98 PASS Send OSC float on press (recv.log). S99 NOT REACHED (only Auto). S100 PASS press only default. S101 PASS Out rows. S102 PASS switches shown. S103 PASS OSC input source. S104 PASS feedback follows (recv.log). S105 PASS resend at Run start. S106 PASS sync resends. S107 PASS file. S108-S110 NOT REACHED beyond Auto/axis display. S111 PASS fields shown (shot 69). S112-S114 NOT TESTABLE network; toggles work (shot 51). S115 FAIL Home card last line (GC-OSC-3); Monitor shows "OSC Button 1" by design. S116 FAIL height (GC-OSC-7). S117 PASS OSC Setup... S118 PASS pane closed with no row selected. S119-S125 NOT REACHED (Companion buttons present). S122 PASS clipboard text produced. S126 NOT REACHED. S127 PASS dark look follows (judged). S128 NOT REACHED (Help is another agent's).
S129 PASS pane on Add Action. S130 PASS "Add Action". S131 PASS Undo of delete. S132 PASS no Hide system name. S133 PASS mixed group. S134 PASS settings line. S135 PASS menu rows present (Clear in Add Inputs). S136 PASS Find placeholder and filters. S137 PASS fold/unfold. S138 PASS Pop out and back. S139 NOT TESTABLE port closing. S140 PASS hidden while running. S141 PASS live value/last seen (GC-OSC-4 exception). S142-S144 NOT TESTABLE port holder; check line not reached. S145 PASS Send Test Press shows "Pressed (test)". S146 NOT REACHED. S147 PASS pattern input shows "0 addresses seen"; stray "]" NOT REACHED. S148 FAIL (GC-OSC-1). S149 NOT REACHED. S150 NOT REACHED. S151 NOT REACHED. S152 FAIL partly (GC-OSC-6).
S153 PASS feedback under input. S154 PASS tab keeps switches (shot 48). S155-S156 PASS add/edit with Undo bar text. S157-S158 NOT REACHED. S159 NOT REACHED. S160 NOT TESTABLE (paused by loopback, per spec note). S161 PASS invert box shown; deadzone fields shown. S162 NOT REACHED (TouchOSC). S163 NOT REACHED. S164 PASS dropdown shown. S165 PASS targets in Listening box.
S166-S172 PASS trace lines for receive/inputs/output; malformed log capped (3 then "(further lines like this not logged until the next Run)"); S167-S171 NOT REACHED. S172a PASS stopped receive works (shot 24).
S173-S174 NOT REACHED. S175 PASS full name under title and (card tooltip NOT REACHED). S176 PASS From.../Listening on... S177 NOT REACHED. S178-S180 PASS switch, status line in Trace, Monitor, Home card; "Test message received in 15 ms."
S49-S55 NOT TESTABLE (sound and speech are recorded by fakes; no API call reads the record; editor only). S50 editor reviewed. S56-S61 NOT TESTABLE playing; editor GC-OSC-9. S61 PASS offered on buttons.
S181 PASS section present. S182 PASS four engines (size missing, GC-OSC-20). S183-S186 NOT TESTABLE (fake voices in test mode). S187 PASS sliders 0.5-2.0x and 0-100% shown. S188 PASS button runs; speech NOT TESTABLE. S189 NOT TESTABLE. S190 PASS ask once, Cancel/Esc keeps engine (shot 95). S191-S192 NOT TESTABLE. S193 NOT REACHED.

## Already known
To-do 196 (OSC last seen follows uptime in test mode): seen as "last seen 6 min ago" right after a message; 12a Esc on error dialogs: Esc closed the error and the Add window.

## Works especially well
Context menu and shared action pane; Undo bar with "Last change"; the Monitor tooltip with full values/sender/input; target and sender validation messages; the 1000-message burst with no loss or hang;
the Microsoft online confirmation text; the OSC test mode switch and status line.
