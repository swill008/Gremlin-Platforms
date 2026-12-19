# Answers for the gripes + step 2 build (2026-12-19)

User: "do all of the plan. use multiple agents and code studys." and "as long as you have a backup its fine."

| # | Question | Answer (user's words) | Meaning |
|---|---|---|---|
| 1 | Send Once (focus problem) | "why woudl I want this?" | explained; open |
| 2 | Backup | "ok" | only the files being changed, to `<plugin data>\backups\<date-time>\`, last 30 kept |
| 3 | Which controls Rebind writes | "everthing" | keyboard, mouse, vJoy and physical sticks from the start (the stick naming is checked in the game by the user) |
| 4 | Keys the popup can't catch | "b" | no Choose key… list |
| 5 | Undo for Elite writes | "ok and undo in right click menu." | Undo button in the Elite window, History Restore, and Undo in the right-click menu |
| 6 | Same-model stick, stand-ins | "I dont understand this question. the intent is to swap the device with mine If Im importing a keybind. so what is a stand in?" | explained; open |
| 7 | Free vJoy buttons for stand-ins | "same question, what is this for? and why is it done this way?" | explained; open |
| 8 | Search index change for recommendations | "ok" | make the change (plugin link and stick code in the index) |
| 9 | Compare view shared | "what is the impact here? what merges? where does the owner live?" | explained; open |
| 10 | Details layout (gripe 2) | "ok" | one box per section, text wraps, heading line kept |

User 2026-12-19: "when Im doing this, elite may be up, so why would that matter when binding? can we not just have a button that is claimed say its been claimed, and I can choose to use the exising vjoy cliam/ button or what ever? we can show the user its in use, then say so with a quick way to change my binding, or thiers. thoughts?"
- 7: instead of silently picking free vJoy buttons, show when a control or vJoy button is already in use (by which command), with quick choices: use it anyway, change mine, change theirs. Proposed to the user; answer pending.
- Writing while Elite is running: explained (Elite re-reads keybinds when its Controls screen opens and rewrites them when you save there); proposed: allow it with a notice; answer pending.

User 2026-12-19: "12, I dont need a notice. 7, use the actual images and edit a image so I can see it. 1, ok 6, we can show thiers vs mine. I can choose to replace thiers with mine via the gui. such as a drop down, or other means. what do you suggest? 9, why can the plugin not do this? what do we benefit from doing it this way?"
- 12: writing to Elite is allowed while Elite runs; no notice.
- 1: Send Once left out.
- 7: picture on the real screenshot requested; answer pending the picture.
- 6: theirs vs mine shown; the user replaces theirs with theirs/mine in the window; design proposed; answer pending.
- 9: explained; answer pending.

User 2026-12-19: "7 ok 6, do an image 9, ok"
- 7: the amber "already used" box with Use Anyway / Change Mine / Change <command>, as in plg-shots/mock/7-in-use.png, in Map to Control, Rebind and Choose your controls.
- 9: the plugin draws its own Compare; the Library is untouched.
- 6: picture requested; answer pending.

User 2026-12-19 on 6: "no, I need a gloabal change for the hardware used. if it uses stick xxx, then I can swap stick xxx [mine] for it." / "can this not be on the main screen? Im not sure I want a dedicated screen to do this swap." / "lets put it up top, as it should be step 1"
- 6: no separate Choose your controls screen. In the Elite window: a Keybinds bar at the top (picker Your keybinds / imported ones, Import Keybinds…, Make Active, "Active in Elite: …"); right under it, for imported keybinds only, the **Their hardware** section (step 1): one line per device in their file with its command count and a drop-down of the user's devices (or "Nothing: leave these empty"); keyboard needs none; their vJoy stays vJoy. The swap is global (every command, every area). The command list then shows theirs → mine per row; a row is changed with Press to Bind Control (exceptions). Pictures: plg-shots/mock/6c-swap-in-main-window.png (hardware section to move to the top).

All answers are in.
