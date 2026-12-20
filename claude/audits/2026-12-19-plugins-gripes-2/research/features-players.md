# Elite Dangerous players: keybind pain points (F-PLAYERS, 2026-12-19)

Method: 5 web searches, search-result summaries only (no thread was opened in full; Reddit was not reached, results were mostly Frontier forum threads and Steam). "How often" is judged by how many separate threads the search returned, not a count. Treat ranks as a rough guide.

## Ranked pain points

1. Keybinds "reset" or vanish when a device is not plugged in at game start, or after an update
   - What: Elite loads defaults/keyboard-only when a device named in the file is missing; users think the binds were wiped. Often the file failed to load, not erased.
   - How often: by far the most common (about 10 distinct threads in two searches).
   - Sources: https://forums.frontier.co.uk/threads/what-causes-joystick-settings-to-reset.635895 ; https://forums.frontier.co.uk/threads/my-joystick-bindings-reset.564929 ; https://forums.frontier.co.uk/goto/post?id=8865630 ; https://forums.frontier.co.uk/goto/post?id=9694828 (lost six months of work after Odyssey)
   - Ours: partly. Backup/undo/history and "make keybinds active" restore a file. Not seen: warning before launch that a device in the active file is not connected.

2. "Failed to find GUID for device" / BindingLoadingErrors.log not understood
   - What: players are told to read the log, but few know it exists. Device ID changes after plugging into another port or changing hardware.
   - How often: common, recurring answer in reset threads.
   - Sources: https://forums.frontier.co.uk/threads/fixing-disappearing-custom-binds-due-to-failed-to-find-guid-for-device-bind-loading-error.631419 ; https://forums.frontier.co.uk/threads/what-causes-joystick-settings-to-reset.635895
   - Ours: "swap their hardware for yours" covers the fix. Unknown whether we read BindingLoadingErrors.log and show it in plain words.

3. No safe backup, or backups overwritten (Horizons vs Odyssey files, version suffix)
   - What: advice is to copy and rename Custom.*.binds by hand; going back to Horizons or an update can overwrite. Wrong version suffix (3.0 vs 4.0/4.1) means the file does not load.
   - How often: very common (PSA threads, many replies).
   - Sources: https://forums.frontier.co.uk/threads/psa-back-up-your-bindings.535168/post-8236917 ; https://forums.frontier.co.uk/threads/backing-up-key-bindings.418801 ; https://forums.frontier.co.uk/goto/post?id=9178536 ; https://forums.frontier.co.uk/threads/odyssey-and-horizons-custom-binds-file-question.581699/latest
   - Ours: covered (import/store, backup, history). Check: automatic backup on every change of the game's file by anyone (not just by us), and clear handling of both file generations.

4. Interface (menu) controls shared across ship, SRV and on foot; Odyssey on-foot binds hard to set
   - What: HOTAS and gamepad clash on shared interface binds; players ask for an on-foot interface mode key; copy keyboard defaults to HOTAS by hand.
   - How often: common.
   - Sources: https://forums.frontier.co.uk/threads/separate-control-schemes-for-travel-modes-but-still-shared-interface-controls-really-fd.575771 ; https://forums.frontier.co.uk/threads/please-re-introduce-interface-mode-key-binding-for-on-foot-gameplay.628040 ; https://forums.frontier.co.uk/threads/control-bindings-for-odyssey-on-foot-question.574903/
   - Ours: partly. Command lists by area and "already used" box help; not known whether on foot is a full area or whether shared-interface overlap is explained.

5. Finding the right command / unbound commands discovered in combat; no overview
   - What: the Controls screen has no search and no "show me what is unbound". Third-party tools exist for exactly this: bindED reports binds without a keyboard shortcut; EDRefCard and edkbmap print or draw references.
   - How often: medium; shown by the number of tools built for it.
   - Sources: https://github.com/alterNERDtive/bindED/wiki/Keyboard-Layouts ; https://forums.frontier.co.uk/threads/edrefcard-v1-4-new-hosting-new-maintainers-the-follow-on-to-edrefcard-makes-a-printable-reference-card-of-your-controller-bindings.627609/page-12 ; https://github.com/ondras/edkbmap
   - Ours: search and Find uses cover finding. NOT covered: an "unbound commands" report, printable reference card.

6. Keyboard layout issues (non-US)
   - What: Elite writes key names by position/scancode; tools that press keys (VoiceAttack, bindED) need a layout table to send the right character.
   - How often: low to medium; only one dedicated page found, no player threads seen.
   - Sources: https://github.com/alterNERDtive/bindED/wiki/Keyboard-Layouts
   - Ours: unknown whether our key press uses scancodes with the user's layout. Worth a check.

7. Voice/macro tools (VoiceAttack voicepacks) writing their own binds files or fighting for the same keys
   - What: voicepacks create their own custom binds files; near-duplicate files to track; Galaxy Map pan binds differ from Interface Left/Right.
   - How often: medium.
   - Sources: https://forums.frontier.co.uk/threads/psa-about-hcs-voicepacks-in-odyssey-and-how-to-set-up-your-keyinds-in-the-new-setup.587858 ; https://forums.frontier.co.uk/threads/help-with-keybinds-in-odyssey-horizons.579343
   - Ours: conflict box helps only for keys we see; not for a voice tool's keys.

8. Sharing binds with friends / swapping between controller and HOTAS
   - What: hardware-specific IDs make a friend's file useless on other sticks; players switch between gamepad and HOTAS in game.
   - How often: low to medium.
   - Sources: https://forums.frontier.co.uk/goto/post?id=8863886 ; https://forums.frontier.co.uk/threads/help-with-keybinds-in-odyssey-horizons.579343
   - Ours: covered by import and "swap their hardware for yours"; compare covers the diff.

9. Too many sticks / device order changes (re-enumeration)
   - What: plugging/unplugging controllers changes the HWID. No source on device order itself was found.
   - How often: appears inside items 1 and 2; no separate threads found.
   - Sources: https://forums.frontier.co.uk/threads/what-causes-joystick-settings-to-reset.635895
   - Ours: vJoy order and swap hardware cover it.

Not found in this pass: modifier/shift-layer complaints, Reddit threads, Stream Deck/sharing sites with numbers. Say so rather than guess.

## Ideas we don't have yet (check against the plugin first)

- Pre-launch health check: compare devices named in the active binds file with devices connected now, and warn in plain words (covers items 1 and 2).
- Read BindingLoadingErrors.log and show each error with a one-click fix (swap hardware, restore backup).
- Automatic snapshot of the game's binds files when the game's file changes outside our tool (an update or a voicepack), with "restore" in one click.
- "Unbound commands" report (by area, optionally only the ones you listed as needed), like bindED's report.
- Printable or image reference card per area, from the active file (EDRefCard replacement, includes our vJoy buttons).
- Shared-interface overlap view: show where ship, SRV and on-foot interface binds are shared or clash across devices.
- Check key presses use the user's keyboard layout (scancodes) so non-US players get the right key.
- Detect a voicepack's own binds file and offer to compare, so duplicates are visible.
- Export a friend-ready file with device IDs stripped to placeholders, to be filled by "swap hardware".
