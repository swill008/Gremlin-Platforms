# Elite binds tools: how they decide two commands conflict (research C1)

Clock: started 19:00, finished 19:04 (shell clock). Read-only research; no repository files edited.
Line numbers are from the files as fetched with `gh api` on 2026-12-20 (copies kept in E:\RustBuild\tmp: vc_*.py, ei_*.java, jc_bindings.go, mw_*.ts, er_*.py, bs_audit.py, bw_index.html).

## 1. Summary table

| Tool | Detects key conflicts between commands? | Rule | Contexts | Wording shown | Source |
|---|---|---|---|---|---|
| VoidCompass | YES, whole-file scan (`rules.scan`) plus "does this new key clash" check. The older `elite_binds.clashes()` only checks one Void Compass hotkey against Elite binds, not Elite vs Elite | Same exact chord (key plus exactly its modifiers), same tap/hold, AND "live together" (context test) AND not a Frontier-rebind-check-exempt pair. Modifier shadow reported separately | ui, buggy (SRV), humanoid (on foot), ship; plus "sub-state" screens (cameras, scanners, wheels, store, Galnet, multicrew, colonisation placement) that clash only with the game's own warned pairs | "CLASHES n: Two controls live at the same time on one input: pressing it does both. BLOCKING ones stop the crew's menu and map moves." Row text e.g. "X and Y share a key and may interfere" | vc_rules.py:1-15, 123-162, 235-264; vc_helm.js:450 |
| EliteIntel / BindForge | YES (`BindingConflictScanner`, `BindingConflictRules`) | Identical chord in both slots, same hold; two actions conflict only if they share a context. Plus Frontier's own measured group-pair rebind matrix (adds conflicts only) | ui (Interface Mode), buggy, humanoid, ship; "sub-state" (any "Cam" name, Wheel, Emote, Vanity, Galnet, MultiCrew, Store, CommanderCreator, scanner/placement groups); "own screen" groups | Spoken: "Commander, N binding conflicts detected. Some controls may not work. Open BindForge, then Bind Editor, then Anomalies." Log: "Binding conflicts, these pairs share a key (N): A + B, ..." | ei_BindingConflictRules.java:178-187, 457-505; ei_BindingConflictScanner.java:1-52; gui.properties speech.bindingConflicts |
| JACoB | NO key-vs-key conflict check. Only (a) a duplicated XML element (same action twice) and (b) Elite's own `BindingLoadingErrors.log` "multiple entries of binding" | Not a key rule at all. For its own auto-bind it just avoids every chord already used anywhere (flat, no context) | none | Error string "active preset X contains duplicate binding elements (...)", "Elite reported duplicate bindings for the active preset (...)" | jc_bindings.go:97-117, 507-560, 598-604, 668-679, 945-973, 1197-1235 |
| marwatk/elite-dangerous-bindings (web editor) | YES, context table | Same input + same modifiers + same hold/tap, AND the two actions' context lists overlap; a "shared by design" pair list is not a conflict | 17 contexts (table below); `ui-panel` is separate from ship/galaxy-map/etc. | UI: "Conflict" label on row; README: "flags when the same physical control (with the same modifiers) is bound to more than one command in the same context" | mw_analysis.ts:42-70, 93-144; mw_contexts.ts:11-127 |
| Bindwing | YES (simple) | Same input, same modifier signature, same EDRefCard group | EDRefCard groups only (Ship, SRV, UI, Camera ...) | "conflicts with another {group} control on {key}" | bw_index.html:538-556, 583 |
| bindsmith | YES but "global" (no context) | Same (device, key) on two actions, ignores modifiers. The marwatk prior-art note says this "produces many false positives" | none ("mode-awareness lands with the mode map") | "conflicts (one control, many actions): dev key -> a, b" | bs_audit.py:7-8, 105-115, 61-63; mw_prior.md:57 |
| EDRefCard / edrefcard2 | NO key conflict check | Only "misconfiguration" = digital command on a full analogue axis | n/a (it has a Group field, used for layout only) | "Misconfiguration detected ... analogue controls configured incorrectly" | er_bindings.py:121-131, 497-498; (marwatk analysis.ts:146 names it as EDRefCard's check) |

## 2. How the user's 335 compares

Every tool that checks context treats General's Interface Mode (UI_ keys, CycleNextPanel...), the cameras (anything with "Cam"), Galaxy Map, Free Camera, Holo-Me and Store as NOT live together with Ship/SRV/On foot flight keys. None of them treats "General" as "heard everywhere".
- W = UI Panel Up vs Move Forward: not a conflict in VoidCompass (context ui vs ship, vc_rules.py:158 `context_of(a) != context_of(b)`), not in EliteIntel (contextOf ui vs ship, ei_BindingConflictRules.java:279, 462), not in marwatk (`ui-panel` vs `ship`, mw_contexts.ts:94, 124-127).
- W = Galaxy Cam Translate Forward vs Move Forward: not a conflict in VoidCompass (sub-state, vc_rules.py:144), EliteIntel (contains "Cam", ei_BindingConflictRules.java:486) or marwatk (`galaxy-map` context; the map-camera family has no overlap with `ship`).
- The ONE case they all flag: map camera (Cam Translate/Pitch/Yaw/Zoom, GalaxyMapHome) vs UI_* keys, because inside the galaxy/system map both are live (vc_rules.py:111-112, 149; ei_BindingConflictRules.java:351-353, 394-399). They also flag UI_Select vs QuickComms, and panel-focus/map-open keys vs UI_* (vc_rules.py:25-31; ei_BindingConflictRules.java:50-56, 335-337, 375-377). EliteIntel and VoidCompass call these "blocking".
- Within General, Frontier's own rebind check (measured in game 2026-07-30) says: Interface Mode conflicts only with Holo-Me, Playlist, Store Camera; Camera Suite and Free Camera conflict only with Holo-Me, Playlist, Store Camera; Galaxy Map conflicts only with Playlist; Holo-Me with Playlist; System Colonisation Facility Placement with nothing (ei_GameConflictMatrix.java:29-38; ei_ConflictMatrix.md General table, lines 19-30; mirrored in vc_rules.py:62-66). So even the game does not warn about Interface Mode vs Galaxy Map or vs Camera Suite.
- Typical count: not stated by any tool. EliteIntel's own comments give one data point: an earlier rule "turned a commander's whole interface layout ... into thirteen warnings, all wrong" and was withdrawn (ei_BindingConflictRules.java:69-73). A second: "a commander reassigning their controls produced fifty-one lines" of generic overlaps in one burst (ei_KeyBindCheck.java around line 85-90 comment). Tests that pin exact counts for a real file: not found.

## 3. Details with file:line

### 3.1 VoidCompass (insert3coins/VoidCompass)
- Two checkers exist. (a) `src/voidcompass/core/elite_binds.py:435-448` `clashes(control)`: given ONE of Void Compass's own hotkeys/pad/joystick controls, lists every Elite action with exactly that chord, all four sections, no context test ("What a control already does in Elite"). Used so a Void Compass hotkey is refused if Elite already uses it (dashboard_controller_mixin.py, html_dashboard.py "A binding that clashes is refused"). It does not compare Elite commands with each other.
- (b) The Helm binds editor: `src/voidcompass/helm/rules.py` `scan(binds)` (235-264) is called from dashboard_helm_mixin.py (`"conflicts": rules.scan(binds)`).
- Rule (rules.py:4-15 docstring): "Elite fires a binding on its exact chord ... bare 6 and Ctrl+Alt+6 are two controls. Two slots clash when they hold the same chord, with the same tap or hold, in controls that are live together. The one exception is a modifier shadow." Code: `same = chord_a == chord_b`, `if same and hold_a != hold_b: continue` (243-245); skip when `safe_overlap` (249).
- `safe_overlap(a,b) = not game_warns(a,b) and safe_shadow(a,b)` (161-162). `safe_shadow`: blocking pairs are never safe; if either is a sub-state action it is safe; else safe if `context_of(a) != context_of(b)` (153-158).
- `context_of` (123-138): ui if UI_* or in _INTERFACE_MODE; else by Frontier section from the name table: srv -> buggy, onfoot -> humanoid, ship -> ship; else "Buggy"/"Humanoid" in the name, else ship. NOTE: everything else in General (Camera Suite, Free Camera, Galaxy Map...) falls to "ship" here, but they are almost all caught by `_sub_state` first.
- `_sub_state` (141-145): "Cam" in the tag, GalaxyMapHome, "Wheel", HumanoidEmote*, Vanity*, GalnetAudio*, MultiCrew*, Store*, or group in `_MODAL_GROUPS` (Full Spectrum System Scanner, Detailed Surface Scanner, System Colonisation Facility Placement; line 32).
- Game's own check: `_GAME_WARNS` (52-92), "tested pair by pair in game (2026-07-30). It only ever adds a conflict." Compared only within one section (98-99).
- Blocking set (148-150): map camera vs UI_*, UI_Select vs QuickComms, interface switch (Focus*Panel, GalaxyMapOpen, SystemMapOpen) vs UI_*.
- Wording: `describe()` (170-181): curated lines (44-50), map-vs-UI "share a key: in the galaxy and system maps both are live, so map movement and panel moves fight each other", switch-vs-UI "...the panel and map keys stay live while a panel is open, so moving through a panel also switches it", else "{A} and {B} share a key and may interfere". Shadow text (184-187). UI card (web/dashboard/helm.js:444-450): "CLASHES n" / "MODIFIER SHADOWS n" / "RESERVED KEYS n", with the sentence quoted in the table.
- Group names: see 4.1.

### 3.2 EliteIntel BindForge (SudoKrondor/EliteIntel, app/src/main/java/elite/intel/bindforge/rules/)
- BindingConflictScanner.java:1-52: exact chord, "two bindings conflict only when they share the identical key-set, within the same active context"; both Primary and Secondary slots scanned; hold is separate; modifier shadow as in VoidCompass; context filtering "delegated to BindingConflictRules".
- BindingConflictRules.java:20 class doc: "Two actions can only conflict when they share both a context and an exact chord." `isSafeOverlap` (178-187): screens verdict first (off-the-game's-screen controls, own-screen groups, context-dependent pairs), then `!GameConflictMatrix.warns && isSafeShadow`. `isSafeShadow` (272-280): three blocking exceptions unsafe, screens verdict, `isSubStateModeAction` safe, else `!contextOf(a).equals(contextOf(b))`.
- `contextOf` (457-469): ui / buggy / humanoid / ship from the name table's section; GENERAL and OTHER fall to the name ("Buggy", "Humanoid", else ship). Doc comment 437-456.
- `isSubStateModeAction` (481-504): contains "Cam" (matches every camera family; comment 482-485), GalaxyMapHome, "Wheel", HumanoidEmote*, Vanity*, GalnetAudio*, MultiCrew*, Store*, CommanderCreator*, plus modal scanner/placement groups.
- Own-screen groups (244-246): Free Camera, Store Camera, Multi-Crew, Holo-Me, Full Spectrum System Scanner, Detailed Surface Scanner, System Colonisation Facility Placement; "a screen of its own clashes only inside itself" (252-257). The comment dates it "Krondor, 2026-12-03".
- Context-dependent pairs never clash (194-199): Reload/Toggle Tool Mode; Interact/ConflictContextualUI/MissionHelp. Controls off the game's screen never clash (210-216).
- Ship/SRV pairs: the doc (EliteDangerous-ConflictRules.md:104-112) says users lay the same key out on purpose in every vehicle, flagging would be a false positive.
- Wording: `describe()` 122-141 (curated 95-104; map-vs-UI; switch-vs-UI; else "X and Y share a key and may interfere"). Voice/log in KeyBindCheck.java:41-115; i18n gui.properties `speech.bindingConflicts` and `speech.bindingConflictsBlocking` (quoted in the table; the blocking text says "Your galaxy map movement and your interface navigation are on the same key ... Route plotting cannot work until the map and the interface have separate keys"). The Bindings tab lists the same under Bind Editor > Anomalies.
- Documentation, with the lessons: docs/02-features/bindforge/domain-knowledge/EliteDangerous-ConflictRules.md §1-3b (two-level model: sections never cross-conflict, subgroups within a section partly do) and EliteDangerous-ConflictMatrix.md.

### 3.3 JACoB (pseudo6626/JACoB, internal/bindings/bindings.go)
- No pairwise key conflict code found. `inspectBindingFile` (507-560) counts depth-1 XML elements with the same name; any name seen twice goes in `DuplicateElements` (556). `loadLoaderDiagnostics` (572-604) parses Elite's `BindingLoadingErrors.log` with regex `multiple entries of binding "..."` (dupRE, line ~590). `MouseGUI` is whitelisted as non-fatal (97-117). Used to refuse cloning a malformed preset (668-679).
- Auto-assign: `used` map of every chord anywhere in the active presets (945-947), `candidateChords(used)` (1203-1235) hands out unused chords (A-Z, 0-9, F1-F12, arrows... with Ctrl/Alt/Shift pools), error "not enough collision-free keyboard chords for unbound Elite commands" (973). Flat: it avoids all used chords regardless of context.
- gh code search for "conflict" in the repo found only the SDK error code ACTION_CONFLICT (tab action calls), unrelated to binds.

### 3.4 marwatk/elite-dangerous-bindings (Angular editor), src/app/core/binds/
- analysis.ts: `triggerKey` = input + sorted modifiers + hold|tap (42-45). `judgePair` (61-70): no overlap of contexts -> none; `hideIfSameAs` specialisation -> none; SHARED_BY_DESIGN pair -> "shared" (not a conflict); else conflict. `findConflicts` / `analyseOverlaps` (93-144); `conflictsFor` for live warnings while binding (167-182).
- `contextsOverlap` (contexts.ts:124-127): `global` overlaps everything; else any shared context.
- Result: "Conflict" is per shared context, label from CONTEXT_LABELS (e.g. "ship flight").
- Note it keeps "Derived from EDRefCard's group and Frontier's section names, with explicit rules where those are too coarse (EDRefCard's 'Camera' covers four separate cameras...)" (contexts.ts:6-8).

### 3.5 Bindwing, bindsmith, EDRefCard: see table rows; Bindwing index.html:538-556 (group + modifier signature), bindsmith audit.py:105-115 (global), EDRefCard bindings.py:405-416 and 497-498 (misconfiguration = analogue only).

## 4. Context tables (copied)

### 4.1 VoidCompass / EliteIntel (the same table, from the game's Controls screen: data/helm/control_names.txt in VoidCompass; bindings/ed_control_names.properties in EliteIntel; counts from VoidCompass's file)
Sections: General, Ship, SRV, On foot.
- General: Interface Mode (11), Galaxy Map (20), Camera Suite (16), Free Camera (36), Holo-Me (4), Playlist (4), Store Camera (6), System Colonisation Facility Placement (28)
- Ship: Mouse Controls (9), Flight Rotation (10), Flight Thrust (10), Alternate Flight Controls (6), Flight Throttle (13), Flight Landing Overrides (18), Flight Miscellaneous (7), Targeting (14), Weapons (6), Cooling (2), Miscellaneous (22), Mode Switches (17), Headlook Mode (15), Multi-Crew (19), Fighter Orders (8), Full Spectrum System Scanner (24), Detailed Surface Scanner (16)
- SRV: Driving (22), Driving Targeting (1), Drive Throttle (6), Driving Miscellaneous (8), Driving Mode Switches (11), Driving Turret Controls (11)
- On foot: On Foot (59), On Foot Emotes (8), On Foot Miscellaneous (2), On Foot Mode Switches (6)

Their runtime contexts: `ui` = UI_Up/Down/Left/Right/Select/Back/Toggle, CycleNextPanel, CyclePreviousPanel, CycleNextPage, CyclePreviousPage (vc_rules.py:30-31; ei_BindingConflictRules.java:80-83); `buggy` = section SRV; `humanoid` = section On foot; `ship` = section Ship and anything else. Blocking exceptions: map camera (CamTranslate*, CamPitch*, CamYaw*, CamZoom*, GalaxyMapHome) vs UI_*; UI_Select vs QuickCommsPanel (3 spellings); Focus{Left,Comms,Radar,Right}Panel (+_Buggy/_Humanoid variants), GalaxyMapOpen*, SystemMapOpen* vs UI_*.

Game's own rebind warnings (same in both, vc_rules.py:62-92 / ei_GameConflictMatrix.java:29-78; source data ei_ConflictMatrix.md):
- General: Interface Mode x {Holo-Me, Playlist, Store Camera}; Galaxy Map x Playlist; Camera Suite x {Holo-Me, Playlist, Store Camera}; Free Camera x {Holo-Me, Playlist, Store Camera}; Holo-Me x Playlist.
- Ship: main flight cluster (Mouse Controls, Flight Rotation, Thrust, Alternate Flight, Throttle, Flight Miscellaneous, Targeting, Weapons, Cooling, Miscellaneous, Mode Switches) mostly warn pairwise; Multi-Crew warns with nearly all (a Frontier bug per the doc); Flight Landing Overrides warns only with Mouse Controls, Mode Switches, Multi-Crew; Full Spectrum System Scanner warns with nothing; Detailed Surface Scanner with Weapons and Mode Switches; Headlook Mode with Mode Switches and Multi-Crew (and Mouse Controls not).
- SRV: Driving, Driving Targeting, Drive Throttle, Driving Miscellaneous, Driving Mode Switches all pairwise; Driving Turret Controls only with Driving Mode Switches.
- On foot: On Foot, On Foot Mode Switches, On Foot Emotes pairwise.
- Sections are never compared with each other (ei_GameConflictMatrix.java:18-19 and 97).

### 4.2 marwatk contexts (mw_contexts.ts:11-28, labels 30-48)
global (everywhere), ship (ship flight), srv (SRV driving), srv-turret (SRV turret), head-look (head look mode), on-foot, on-foot-wheel (on-foot wheels), ui-panel (cockpit panels), galaxy-map, fss (FSS scanner), surface-scanner, camera-suite, free-camera, store, placement (settlement placement), multicrew, holo-me.
Assignment: regex rules (57-87), then section names Free Camera / Camera Suite / Store Camera / Galaxy Map / Interface Mode (-> ui-panel) / Driving Turret Controls (89-96), then EDRefCard group (98-110: Ship, Fighter -> ship; SRV -> srv + srv-turret; OnFoot; Multicrew; Galaxy map; UI -> ui-panel; Holo-Me; Head look; Scanners -> fss; Camera -> free-camera), default ship. `global` = Pause, FriendsMenu, HMDReset, OculusReset, MicrophoneMute, GalnetAudio_*. Only these `global` commands overlap every context. NOTE the ui-panel context does NOT overlap ship or galaxy-map.
Shared-by-design pairs: 33 listed (mw_contexts.ts:134-169).

### 4.3 EDRefCard groups (er_bindingsData.py; counts of controls): Camera 58, Fighter 8, Galaxy map 20, Head look 9, Holo-Me 4, Misc 14, Multicrew 16, OnFoot 62, SRV 49, Scanners 30, Ship 110, UI 11. Used by Bindwing as its conflict group (bw_index.html:552).

## 5. Not found / not verified
- A tool that treats General as active in every area: none found. Our rule (in_use.rs:144-146, "a == general || b == general") is the unusual one.
- Counts of conflicts on a typical real file: not stated by any of these tools; no test in the repos pins one that I read. EliteIntel's test files (BindingConflictRulesTest etc., ei_tree.txt) were not read.
- Whether ship and SRV (and other sections) cross-conflict in the real game: the EliteIntel doc marks it unresolved (EliteDangerous-ConflictRules.md:83-112), not verified by me.
- Not read in full: EDBV, spidererrol, mholtmanns editor, drraccoony/EliteBindings, bicarbon8/e-d-controls, brammmers/edrefcard2 conflict code. GitHub code-search rate limit (10/min) was hit, so those repos were not searched; they are only named in the marwatk prior-art list. bindsmith's mode map (said to be planned) not checked. JACoB: only internal/bindings/bindings.go read; other Go files not scanned for conflict logic (a repo-wide code search for "conflict" found only SDK error codes).
- VoidCompass `catalog.section_of`/`lookup` data file line numbers: group counts above were computed from data/helm/control_names.txt, not cited per line.
- EliteIntel KeyBindCheck line numbers for the "fifty-one lines" comment are approximate (85-90).
