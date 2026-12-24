# Trial build 8: what changed and what to check (2026-12-24)

Trial 8 is the Stage 1 build plus the first fix round. Installed on your PC as trial 8b (e4b1c5eb3, the same fixes plus their test fixes) at 14:37. "Result" is filled in after the install: Works / Doesn't work /
Not checked yet. Items marked "next build" are written or being written and come with trial 9.

| # | What you should see | In trial 8? | Result |
|---|---|---|---|
| 1 | Text on the chart is sharp at every zoom | yes | Works (lead check C8-LIVE, your program, 50/100/200%) |
| 2-4 | Opening a page or the editor by a device's name works, also for the THQ stick; a missing device says "not found" | yes | Works (by shown name incl. THQ one or two spaces; a missing device says not found) |
| 5 | The Action Library's "Plain actions" group starts closed | yes | Works |
| 6 | Keyboard Shortcuts shows the whole key column | yes | Doesn't work: keys wrap inside the column ('Ctrl+ / Z'); fix written (KEYSFIX), check in trial 9 |
| 10 | The tray reports "Your files need updating." while the update window waits | yes | Works (lead, at the 8b install 14:37) |
| 11 | The update window is only as tall as its content | yes | Works (lead, at the 8b install: 900x438) |
| 12 | Two controls on one Smart Toggle: either one switches it off and the vJoy button is released | yes | Works (test copy: either control switches it off, vJoy button released) |
| 13 | A Smart Toggle switching off lights its output box and names it in the status bar | yes | Works (test copy: output box lit, status bar names it) |
| 16 | A lit box is never hidden under an open side panel | yes | Doesn't work: with the panels unpinned, a lit lane runs under the Setup panel and the Action Library (FIX-LIST 58) |
| 17 | A shared Chain, Tempo or Double Tap never leaves a vJoy button held | yes | Doesn't work: a shared Tempo and a shared Double Tap still leave vJoy buttons held after overlapping presses; a shared Chain is fine (FIX-LIST 57) |
| 18 | The Setup list shows only the controls each stick claims (EVO R: 29 buttons, not 128) | yes | Works (EVO R 29 buttons, 6 axes, 1 hat) |
| 19 | Saving a profile opened with unreadable characters asks first | yes | Works (test copy: it asks first) |
| 20-21 | The binding pages' Undo bar says why it's greyed; a missing vJoy output shows one warning sign | yes | 20 works in part: Undo is refused with 'Close the box's settings to undo.' but the bar's tool tip still reads 'Undo Insert ...' (FIX-LIST 64); 21 works (one warning mark) |
| 22-24 | A shared box's settings say "Shared with ..."; greyed editor commands say why; Move Earlier/Later grey out at the ends | yes | 22 works ('Shared with Test Stick Button 8 (Default)...'); 23 works; 24 in part: connections grey at the ends, but a control box's Move Earlier/Later stay on at the ends (FIX-LIST 59) |
| 25-26 | Order numbers don't cover a Tempo's "short"/"long"; every gate sits on its path's line | yes | 25 works (the badge covers nothing) but the connection lines run through 'short'/'long' (FIX-LIST 62); 26 in part: the gate is on its line, but an unknown box has no 'can't run' mark (FIX-LIST 60) |
| 29-31 | Control API answers (load warnings, place numbers from 1, a refused import writes no History entry) | yes | Works (test copy) |
| 34-35 | A Change Mode naming a missing mode is marked and listed in Health; Health's loop fix reads one way | yes | 34 works (marked, Health lists it) but its settings show a blank 'Switch to mode' with no words about the missing mode (FIX-LIST 63); 35 in part: health.list's fix text is shorter than the Why's (FIX-LIST 61); 'vJoy 9 is not Found.' has a capital F (FIX-LIST 65) |
| 37 | Changing Options > Add Action Menu updates an open editor at once | yes | Works (test copy: the open editor updates at once) |
| 45 | No "found: you pressed it" words; the green outline stays | yes | Works (no words; the green outline stays after release) |
| 50 | Double-clicking a Claim gate brings Module Setup up on its own | yes | Needs you: Module Setup opens as its own window; please double-click a Claim gate and see that the main window stays behind |
| 43, 47 | Every chart item (gates included) selectable and movable, place kept; Tidy only when chosen; a free control box from the Setup list | next build | |
| 46, 51, 52 | Lit input/output boxes in their own colour; every active control and its Setup row lit (held stays lit); the list scrolls to it; View > Fade Highlights | next build | |
| 48, 49 | The plain wheel zooms; no blank menu right of the chart | next build | |
| 53 | Dragging an Action Library row onto a control or the chart | next build (until then: right-click the control box's out point > Insert) | |
| 44 | Stage 2: right-click a Mode box to make a central box | Stage 2 | |

Checked 2026-12-24 15:00-15:20 (PC clock) by the lead's checkers: C8-LIVE and C8-LIVE2 on your installed program (your words: "you run the tests", "you can stop my profile and check these", "you can add them that is fine"), C8-COPY and C8-COPY2 on test copies; each result verified against its pictures and answers. Files: E:/RustBuild/tmp/check-stage1/RESULTS8B-*.md.

Kept in flowtest.xml at your word ("leave it in my test profile so I have something to play with. so save it for me"), all on VKBsim Gladiator EVO R Button 1, Default mode: a Tempo box (500 ms) as its second connection; on the Tempo's short point a Change Mode (to Default: the profile has only one mode, so it can't name a missing one); on its long point a Map to vJoy to vJoy 9 Button 30 (vJoy 9 doesn't exist, so Health lists it). Saved; the Run started again.
