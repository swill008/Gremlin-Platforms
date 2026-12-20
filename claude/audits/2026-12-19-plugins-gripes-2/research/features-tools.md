# Elite Dangerous keybind tools: features (F-TOOLS, 2026-12-19)

Method: README/page reads only, nothing downloaded or run. "Not stated" means the page I read did not say; it may still exist.

## Tool x features

| Tool | What it is | Features (one line each) | Source |
|---|---|---|---|
| EDRefCard (edrefcard.info; repo richardbuckle/EDRefCard, archived) | Web page: upload binds file, get printable card | Printable reference card per controller; 101 controllers (VKB, VIRPIL, Thrustmaster, X56, Xbox...); 13 command-category toggles (Ship, SRV, On foot, UI, Galaxy map...); colour coding by modifier or type; QWERTY/QWERTZ/AZERTY keyboard card; custom title; EN/DE/FR; public catalogue plus unlisted share link; "Find a card" by controller and play style; "New controller" tool moves binds to another device layout; text list view. Conflicts/unbound list: not stated. | https://edrefcard.info , https://github.com/richardbuckle/EDRefCard , forum https://forums.frontier.co.uk/threads/edrefcard-v1-4-new-hosting-new-maintainers-the-follow-on-to-edrefcard-makes-a-printable-reference-card-of-your-controller-bindings.627609/ (403 to my fetch) |
| ED:Bindings (ghorsey/edbindings) | Small Windows app | Read binds file; search; filter; map device codes to friendly labels via JSON files in a DeviceMappings folder (X56 etc.); shows bindED/VoiceAttack variable names | https://github.com/ghorsey/edbindings |
| edkbmap (ondras) | Web app (GitHub Pages) | Visual keyboard layout of current binds; manual-style listing | https://github.com/ondras/edkbmap |
| bindED (Guntereno original, alterNERDtive rewrite) | VoiceAttack plugin | Reads binds into VoiceAttack variables; auto-detects the right binds file; watches the Bindings folder and reloads on change; non-US keyboard layouts via a layout variable; lets voice commands press the game's own keys | https://github.com/alterNERDtive/bindED , https://github.com/alterNERDtive/bindED/wiki/Keyboard-Layouts |
| EliteIntel / BindForge (SudoKrondor) | Voice companion with a controls tab | Edit controls for keyboard, mouse, HOTAS, pedals from outside the game; backups. Detail page 404'd; the repo mentions a "bindforge-simplification-review.md" and a tab tour on elite-intel.org | https://github.com/SudoKrondor/EliteIntel |
| KeybindsBackup (Spacejock) | Windows backup utility | Quick backup of binds; optional automatic backup on each run; rename custom binds file and fix the title inside so Elite's controller dropdown shows it. Also notes: a custom file loads only if all its devices are connected; BindingLoadingErrors.log in the Bindings folder names the bad device | https://www.spacejock.com/KeybindsBackup.html |
| nohboardKeybinder (testfax) | NohBoard overlay helper | Import binds file, pair matched keys/mouse buttons with overlay items; shows matched binds; no joystick support | https://github.com/testfax/nohboardKeybinder |
| Elite-Binds (ngollan) | XML schema for binds files | Documents the format; author notes much redundancy | https://github.com/ngollan/Elite-Binds |
| edkb (VictorWesterlund), Keyboard/HOTAS sheet generator thread | Others in search results | Not read in detail | https://github.com/VictorWesterlund/edkb , https://forums.frontier.co.uk/threads/elite-dangerous-default-context-controller-bindings-helpcard.215704 |

## Quick comparison

| Feature | EDRefCard | ED:Bindings | edkbmap | bindED | BindForge | KeybindsBackup | Ours today |
|---|---|---|---|---|---|---|---|
| Printable card | yes | no | manual-style list | no | no | no | no |
| Search | no | yes | no | no | ? | no | yes |
| Device labels | 101 controllers | JSON labels | no | no | ? | no | yes (our devices) |
| Edit binds | no | no | no | no | yes | no | yes |
| Backup | no | no | no | no | yes | yes (auto) | yes (backup/undo/history) |
| Share/publish | yes | no | no | no | ? | no | no |
| Move binds to a new device | yes | no | no | no | ? | no | partly (swap hardware) |
| Watch folder, auto reload | no | no | no | yes | ? | no | not stated |
| Voice link | no | var names | no | yes | yes | no | no |

## Ideas we don't have yet

1. Printable reference card / PDF export of our own layout (EDRefCard's core feature), with category toggles and colour by modifier.
2. Keyboard-layout view (QWERTY/QWERTZ/AZERTY) showing which keys are bound, with free keys visible.
3. "Move my binds to a new controller" using a per-device standard layout (EDRefCard's New controller).
4. Share/import: export a binds set as a file or link, browse others' by controller and play style.
5. Auto-backup on every run plus rename of custom binds files (title inside updated so the Elite dropdown shows the name).
6. Watch the Bindings folder and reload on change (bindED); we show "Changed in Elite" but live watching is not stated.
7. Device-connected check: warn when a binds file lists a device that is not plugged in, and read BindingLoadingErrors.log (Spacejock note).
8. Per-device friendly-label files users can edit/share (ED:Bindings DeviceMappings).
9. Non-US keyboard layout setting so pressed keys match what the game expects (bindED troubleshooting).
10. Unbound-commands list (none of the tools clearly offers it, so ours could lead).
11. Voice trigger of a command (bindED/BindForge); only if the user wants it.
