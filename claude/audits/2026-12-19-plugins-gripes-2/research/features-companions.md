# Elite Dangerous companion apps: keybind features

Agent F-COMPANION, 2026-12-19. Read-only web research (search results plus a few page fetches). Anything marked "unverified" came from a search summary or a forum post, not the tool's own documentation. Several official pages returned 404 (bindED docs site, EDCoPilot site) so EDCoPilot is thinly covered.

## Table (app x features)

| App | Reads Elite binds to press the right key | Detects missing / unbound | Auto-bind or generate binds | Profile sharing | Per-ship / per-mode | Overlay / cheat sheet | Notes |
|---|---|---|---|---|---|---|---|
| bindED (VoiceAttack plugin) | Yes: stores the keyboard binds as VoiceAttack variables; takes the newest .binds file by default, can be pointed at one file | Partly: variables are empty for unbound commands (unverified detail) | No | No | No | No | Watches the Bindings folder and reloads on change; non-US keyboard layout quirks documented |
| HCS VoicePacks (VoiceAttack profiles) | Yes, keyboard binds only (forum claim: joystick/throttle binds not covered) | Unverified | No | Ships ready-made profiles (e.g. "Singularity") | Voice commands per ship/mode | No | Rely on the game's bind file; unverified whether they use bindED |
| EDVA (VoiceAttack profile) | Via bindED | Unverified | No | Open GitHub profile | Unverified | No | Commands, plugins, soundfiles |
| EDDI / ShipComputer | Not researched in depth; EDDI is journal/state driven, not binds driven | n/a | n/a | n/a | n/a | n/a | Left as gap (no source fetched) |
| EDCoPilot | Own settings file `EDCoPilot.ini` has a keybind section (e.g. ToggleUI) edited by hand; could not confirm it reads Elite's file | Unverified | No | No | No | In-game overlay (general knowledge, unverified) | Official page not reachable |
| Stream Deck Elite plugin (v1.2.0, Frontier forum thread) | Yes: reads the binds file, also searches the Steam library for the default binds file | Reports "file not found" for Custom.4.0.binds; no per-command warning found | No | No | Unverified | Buttons are the display | Needs admin rights in some setups; default KeyboardMouseOnly file lives in a Steam ControlSchemes folder |
| GameGlass Elite | Ships its own .binds profile the user selects in Options > Controls | Fixed set, no detection | Yes, two ways: (1) its profile file that overwrites itself with defaults, (2) click an empty secondary field in Elite, press the GameGlass button, the key is filled in | Google Sheet of required binds | Per-dashboard | The dashboard itself | Warns that the profile replaces itself with their defaults, so do not edit it |
| EDRefCard (web) | Parses an uploaded .binds file | Shows unbound; unknown controllers reported with a reference code | No | Public cards by link (forum-reported) | Per mode groups on the card | Printable reference card | Cannot tell a remapped key from the real device; 32 button limit noted; parse errors on some entries (Next Page, Prev Page, advanced camera mode) |
| edkbmap (web) | Visualizes current binds | Unverified | No | No | No | Keyboard picture plus manual-style listing | Very short description |
| EliteBinding (.NET library) | Loads Custom.x.binds | Yes: `NoDevice` lists controls with no device | No | No | No | No | Filter by device ID; MIT |
| Thrustmaster TARGET | Joystick binds work by loading the TARGET profile before the game; key assignments need an extra file | No | No | Profiles shared in forums | Per-mode scripts | No | Forum statement, unverified |
| VKB / Virpil / X56 | Binds files shared on EDRefCard and forums; no vendor-side Elite tooling found | No | No | Users share .binds (e.g. CH Products maps on GitHub) | Device-dependent profile hidden when device is unplugged | No | Game ignores a shared file until the file name matches the profile name inside it |

## Sources

- bindED: https://github.com/alterNERDtive/bindED , https://github.com/alterNERDtive/bindED/wiki/Keyboard-Layouts , release post https://forums.frontier.co.uk/goto/post?id=8975738
- HCS VoicePacks: https://hcsvoicepacks.com/products/z , https://forums.frontier.co.uk/threads/how-to-get-voiceattack-to-work-with-hotas-controls.561614/
- EDVA: https://github.com/ArNeo-VR/EDVA ; EliteVA (VoiceAttack plugin on EliteAPI): https://www.github.com/Somfic/EliteVA
- EDCoPilot keybind section: https://steamcommunity.com/app/359320/discussions/0/604149124789448938
- Stream Deck plugin thread: https://forums.frontier.co.uk/threads/v1-2-0-elgato-stream-deck-button-plugin-for-elite-dangerous.534521/latest
- GameGlass: https://support.gameglass.gg/en/articles/8014885-elite-dangerous-keybind-setup
- EDRefCard: https://forums.frontier.co.uk/threads/edrefcard-v1-4-new-hosting-new-maintainers-the-follow-on-to-edrefcard-makes-a-printable-reference-card-of-your-controller-bindings.627609/page-12
- edkbmap: https://github.com/ondras/edkbmap
- EliteBinding: https://github.com/trasa/EliteBinding
- CH Products maps: https://github.com/domdavis/ch-products-elite-map
- Backup advice: https://forums.frontier.co.uk/threads/psa-back-up-your-bindings.535168/post-8236917

## Ideas we don't have yet

1. Unbound report: a list of every command with no key and no device (EliteBinding's NoDevice idea), grouped by area, with a one-click "map a control to it".
2. Keyboard layout warning: bindED documents trouble on non-US layouts. Show a notice when the system layout is not US and check that the key we press matches what Elite shows.
3. Watch the Bindings folder and reload automatically when Elite saves (bindED does this). We import on demand; a live "Changed in Elite" banner would follow from it.
4. Default-file lookup: find the default binds file in the Steam ControlSchemes folder as well as the user Bindings folder (the Stream Deck plugin does this), and show a clear "file not found" cause (wrong path, admin rights).
5. Fill a bind from the app: GameGlass's flow of "click the empty field in Elite, press the button" suggests a guided "bind this in Elite now" step that tells the user which field to click and confirms the file changed.
6. Printable or on-screen reference card of the mapped controls (EDRefCard, edkbmap): per device, per mode, with our controls' names beside Elite's.
7. Device-not-recognized handling: EDRefCard users hit "unknown controller" reports; we can show devices in the binds file that are not plugged in (Elite hides such profiles when a device is missing) and offer to swap them for ours (we already swap hardware).
8. Binds-file name check: shared files are ignored unless the file name matches the profile name inside; warn on import.
9. Per-ship or per-mode saved selections (VoiceAttack packs vary commands by ship/mode); offer named bind sets switched with Gremlin mode.
10. Share a bind set: a single exported file (binds plus our control map) for a given device, like the CH Products repo, with the 32-button limit checked on import.
11. Parse-error log: surface Elite's BindingLoadingErrors.log and entries that break parsers (Next Page, Prev Page, advanced camera mode) so the user knows why a bind did not load.
12. Remapped-key caution: a key produced by another driver looks like a keyboard key to Elite; note when our output is a vJoy button versus a keyboard key.

## Gaps

EDDI, ShipComputer, EDCoPilot and VKB/Virpil vendor software were not confirmed from primary pages. Thrustmaster TARGET detail is a forum summary.
