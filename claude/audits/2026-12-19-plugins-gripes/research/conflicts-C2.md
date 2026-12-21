# C2: do other programs / Elite itself treat shared keys as conflicts? (2026-12-20, 19:00-19:15)

## A. Frontier's shipped default keyboard preset
File: D:\SteamLibrary\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes\KeyboardMouseOnly.binds
(found via HKCU\Software\Valve\Steam SteamPath + libraryfolders.vdf line with "359320" under path D:\\SteamLibrary).
Counted with E:\RustBuild\tmp\c2count.py (keyboard slots only, Primary+Secondary, key+modifier set as identity).
- 72 distinct key(+modifier) combos bound; 56 of them are bound to 2 or more commands. 343 command pairs share a key.
- Yes: Frontier's own default binds W to UI_Up, ForwardKey, CamTranslateForward (Galaxy Map), MoveFreeCamForward, HumanoidForwardButton, BuggyPitchUpButton.
  (KeyboardMouseOnly.binds, Key_W entry; output of the script.)
- Main examples (key -> commands):
  - Key_A: YawLeftButton (ship), SteerLeftButton, BuggyRollLeftButton (SRV), HumanoidStrafeLeftButton (on foot), UI_Left, CamTranslateLeft (Galaxy Map), MoveFreeCamLeft, ExplorationFSSRadioTuningX_Decrease
  - Key_S: BackwardKey, BuggyPitchDownButton, HumanoidBackwardButton, UI_Down, CamTranslateBackward, MoveFreeCamBackwards
  - Key_Space: HumanoidJumpButton, VerticalThrustersButton (SRV), UI_Select, FixCameraWorldToggle
  - Key_Q/E: LeftThrust/RightThrust (ship), Humanoid panel/interact, CyclePrevious/NextPanel (UI), CamYawLeft/Right, RollCamera, RotateSettlement
  - Key_Up/Down/Left/Right arrows: IncreaseEnginesPower (ship), IncreaseEnginesPower_Buggy (SRV), UI_Up, FreeCamZoomIn
  - Key_1..4: FocusLeftPanel etc. (ship), same _Buggy (SRV), Humanoid weapon select (on foot)
  - Key_Numpad_1..6: Fighter orders (ship) AND VanityCamera (Camera Suite)
- Conclusion: the game ships with the same key used across contexts on purpose; the game decides by the current mode.
  Counting all shared keys is therefore not a conflict test. (Several shared pairs are even same-area: e.g. Key_Enter QuickCommsPanel / _Buggy / _Humanoid, one per context.)
- Caveat: 10 command ids in this older preset are not in our commands.json (Humanoid*Module*, FocusDistance*, ToggleVanityCamera*...); skipped in pair counts.
- Also: Frontier's in-game binding screen warns on a duplicate only within the same context (not verified from source; I did not find a Frontier doc; EDRefCard has no such check, see B).

## B. Contexts and other programs
EDRefCard (github.com/richardbuckle/EDRefCard, www/scripts/bindingsData.py, fetched via gh api; local copy E:\RustBuild\tmp\edref_data.py):
- Every command has 'Group' and 'Category'. Groups (count of commands): Ship 110, OnFoot 62, Camera 58, SRV 49, Scanners 30, Galaxy map 20, Multicrew 16, Misc 14, UI 11, Head look 9, Fighter 8, Holo-Me 4. (grep of 'Group' in file.)
- Examples: line 65 CamTranslateUp 'Group': 'Galaxy map' / 'Category': 'UI'; line 121 SteeringAxis 'Group': 'SRV'; line 434 UI_Up 'Group': 'UI'; line 371 PhotoCameraToggle 'Group': 'Camera'.
- Does EDRefCard check conflicts? Not found: grep for conflict/clash/collision/duplicate in www/scripts/bindings.py gives nothing relevant; it draws every command bound to a key on the keyboard image, coloured by group (bindings.py ~lines 247-290, 504-529). Its only warnings are for misconfigured analogue axes (bindings.py:497-500). Its 'HideIfSameAs' (bindings.py:406-413) only hides a redundant context-specific copy (e.g. SteerLeftButton hidden if same as YawLeftButton, data line 122); that is the opposite of a conflict: the game itself reuses one key for the ship and SRV versions.
- EliteIntel ActionCatalog/ED:Bindings (source of our commands.json, per its "about" line 3): not checked further; "not verified" whether they warn.
- Contexts (my reading; community/Frontier-forum docs not fetched, so "which are active together" is not verified):
  | Context | Our area/group | Active together with |
  |---|---|---|
  | Ship flight (rotation, thrust, throttle, weapons, targeting, misc, mode switches, head look) | ship | Head look, Fighter/Multicrew when applicable; UI panels only when a panel is focused (not verified) |
  | Scanners (FSS, DSS) | ship | only while the scanner is open |
  | SRV | srv | not with ship/on-foot |
  | On foot | on-foot | not with ship/SRV |
  | UI panels (Interface Mode) | general | when a UI panel/menu is open |
  | Galaxy/System map camera | general / Galaxy Map | only while the map is open |
  | Camera Suite / Free Camera | general | only in photo camera mode |
  | Holo-Me, Store Camera, Colonisation placement | general | only in their own screens |

## C. The user's file
E:\RustBuild\testdata\elite-bindings-2026-12-20\Custom.4.2.binds (keyboard slots only):
- 71 key combos bound, 53 shared by 2+ commands, 368 command pairs (all ids known to commands.json). Our tab shows 335, so the plugin's pair rule differs slightly from mine (e.g. it may skip some commands, count per key not per modifier set, or dedupe) - not investigated.
- Pairs that remain under context rules:
  | Rule | Pairs |
  |---|---|
  | Same area (ship/srv/on-foot/general; "general" treated as one area) | 84 |
  | Same area AND same group | 7 |
  | Strict: same area for ship/srv/on-foot; for "general" only the same group (each general group = own context) | 22 |
  | No context rule (all shared keys) | 368 |
- Strict rule used: contexts = area for ship, srv, on-foot; each "general" group (Interface Mode, Galaxy Map, Camera Suite, Free Camera, Holo-Me, Store Camera, Playlist, Colonisation) its own context.
  Caveat: ship has sub-modes (e.g. FSS scanner vs flight) that this rule still lumps together, so 22 is an upper bound for that rule; a finer ship sub-context rule would cut it further.
- Default preset under the same rules: 343 / 74 / 7 / 22 (so the 22 left in the user's file equals what Frontier's own preset has).
Script: E:\RustBuild\tmp\c2count.py (run `python -I`).
