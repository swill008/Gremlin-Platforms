# Audit: two sticks with the same name on Home (2026-12-17)
Asked by the user: "do we not already have ids for sticks? so explain why we need this fix", then "do a code audit for this feature to see if this is a right fix." Read only; every state below was made on screen with the program of 8ae4c64d5 in a test copy with test sticks. No program code changed.

## Answer
Neither of the first two ideas is the right fix (a "2" added to the card's key; the Windows ID as the card's key). The card's key is fine. The fault is earlier: a second stick that gets its own folder "<name> (2)" is not given the name "<name> (2)".

## How it works
| Step | Owner | By |
|---|---|---|
| Two sticks with one name plugged in together: the second becomes "<name> (2)", kept by ID for good (02 S13-S16, 03 S5) | `app/src/runtime/devices.rs` `name_twins` | ID |
| A stick's folder (03 S132, S109) | `core/src/modules.rs` | ID, then name and number of controls |
| A card's key: hidden, order, size, stack, forgotten on delete | `ui/src/backends/modules.rs` `card_key`, `app/src/library_wiring.rs` `card_key` | name |
| The cards of unplugged sticks | `ui/src/backends/modules.rs` `disconnected_devices` (name = `device` in module.json), `ui/src/module_window/cards.rs` `reload` (a key already shown is skipped) | name |

Because the names are made different first, a key from the name is enough. Where that step is missed, two sticks have one name and so one key.

## Tried on screen
| State | Cards | Right? |
|---|---|---|
| Two identical sticks plugged in together, also with one or both unplugged later | "Pilot", "Pilot (2)" | Yes |
| The same stick back with a new Windows ID | one "Pilot", in its place, same folder | Yes |
| A second identical stick brought in with Import, As a new device; both unplugged | one "Pilot" | No |
| Then only the imported stick plugged in | one "Pilot"; the other stick's card is gone | No |
| A different model with the same name, plugged in alone and set up | one "Pilot"; the first stick's card is gone | No |
In the three failing states both folders, both IDs and both setups are right: nothing is lost or mixed up. The Export list says "Pilot" and "Pilot (2)", the Device Library "Pilot [7E570002]" and "Pilot [7E570003]".

## Why not the Windows ID as the card's key
A stick can come back with a new ID (03 S109). Today its card keeps its place, size, stack and hidden state, because the name is the same. With the ID as the key all of that would be lost each time. It would also throw away the saved layout of today's sticks, and the stick would still show the plain name.

## The right fix
1. One rule at the owner of twin names: a stick whose own folder is "<its name> (N)" because another device has the plain folder is named "<its name> (N)", stored by its ID like any twin. It applies when the folder is made (Import, As a new device; Save Module of another model) and at every device scan.
2. The module file of an import as a new device gets that name too ("device"), and so does the card of an unplugged stick.
3. Restore Import takes the name out again with the folder it made.
Files: `app/src/runtime/devices.rs`, `app/src/library_store.rs`, `core/src/device_pack/new_device.rs`, `core/src/device_pack/undo.rs`, `ui/src/backends/modules.rs`. The card key, the saved layout, Hide Card, Delete Device and the pages stay as they are. No conversion and no one-time code. It is what 02 S13-S15 and 03 S5, S6, S132 already ask for: a gap, no change of the spec.
Tests: the five states above as tests (the three failing ones fail on today's code), Restore Import, a name the user gave (an alias) stays, "(2)" stays when it is the only one plugged in (02 S15).

## Corrected
- "Two plugged-in sticks with the same name share one place, size and hidden state": wrong, they are named apart (said from the code, not tried then).
- "The fault needs the ID as the card's key": wrong, see above.

## Not tried
Both sticks of the failing states plugged in together after the import: from the code the second one then gets "(2)", but its module file keeps the plain name until Save Module.
