# Wording used by input remappers to catch a stick/key input (W-REMAP, 2026-12-19)

Read-only web research. Quotes are exact and under 15 words. Anything not found is "not confirmed".

## Table

| Tool | Start word (button/action) | Waiting prompt | Cancel / clear | Caught |
|---|---|---|---|---|
| UCR (.NET) | "Click to bind" (button label) | "Press input device" (label while in bind mode) | not confirmed (no Clear/Cancel string in that file) | label becomes the bound input's name (`BoundName()`) |
| x360ce | "Record" (drop-down item next to a button name) | the target button blinks; "Click to record" in info bar; "Remap All" shows red square and "STOP" | "Clear" option (added 4.17.12.0 on Trigger/Thumb pages); "STOP" for Remap All | not confirmed (picture shows what the game receives) |
| reWASD | no button: press the physical control; needs "Hook controller buttons" in Preferences | "Press the button you want to add a mapping to" | Device detection: "Cancel" at the start; "Unmap" for keys | "reWASD will pick the needed button at a glance"; detection: device "will light up for 2 seconds" |
| VoiceAttack | check "When I press button", open Joystick Buttons window (via "[...]" button), then refresh | no prompt confirmed; refresh icon, then press the physical button | not confirmed | the button is "recognized in the window" |
| Steam Input | no press-to-catch found; you "click on any of the controller regions" | not confirmed | not confirmed ("Clear", "Unbound" absent from Steamworks page) | not confirmed |
| DS4Windows | no press-to-catch found; click the control on the controller image | not confirmed | not confirmed | not confirmed |
| Thrustmaster TARGET GUI | no press-to-catch found; pick control in "SELECT CONTROL" (3D picture or "List") | not applicable | not confirmed | not confirmed |
| VKBDevCfg / Virpil VPC | not confirmed | not confirmed | not confirmed | not confirmed |
| Elite helpers (EDRefCard, EliteIntel, BindForge, Add-on Helper) | not confirmed | not confirmed | not confirmed | not confirmed |

## Pattern across the confirmed tools

- Verbs for the start: "Bind" (UCR, as "Click to bind"), "Record" (x360ce), or no verb at all, just press (reWASD).
- Waiting text names what the user must do: "Press input device" (UCR), "Press the button you want..." (reWASD). A blinking target is used by x360ce.
- None of the confirmed tools uses "Listen", "Detect" (as a button) or "Learn". reWASD's "Device detection" is a separate wizard, not a control picker.

## Sources

- UCR: `UCR/ViewModels/ProfileViewModels/DeviceBindingViewModel.cs`, property `BindButtonText`, lines ~74-82 (line numbers approximate): https://raw.githubusercontent.com/Snoothy/UCR/master/UCR/ViewModels/ProfileViewModels/DeviceBindingViewModel.cs. Wiki: https://github.com/snoothy/ucr/wiki/Getting-Started ("Click to bind", "use the menu from the three dots"). Third-party tutorial says "Select Binding" starts listening: https://medium.com/@thedoteater/ucr-x360-controller-support-for-multiplayer-from-single-hid-tutorial-c4801663b89f (from a search summary; page not opened).
- x360ce: https://x360ce.com/ ("select the [Record] option", "Click to record", "Clear option", "STOP"); https://www.hitboxarcade.com/blogs/smash-box/x360ce-for-smash-box ("select "Record."", button "will start blinking").
- reWASD: https://help.rewasd.com/types-of-mappings/controller-mapping.html ("Press the button you want to add a mapping to", "Hook controller buttons"); https://help.rewasd.com/interface/device-detection.html ("You need to press digital buttons...", Cancel, "light up for 2 seconds").
- VoiceAttack: DCS forum guide https://forum.dcs.world/applications/core/interface/file/attachment.php?id=154652 (quoted via search summary); help section named "Joystick Button Recognition" (developer reply, https://groups.google.com/g/voiceattack/c/ZMOTMMB315w). Official help PDF https://www.voiceattack.com/help could not be read as text.
- Steam: https://partner.steamgames.com/doc/features/steam_controller/getting_started_for_players ("click on any of the controller regions").
- TARGET: https://support.thrustmaster.com/en/kb/1853-en/ (SELECT CONTROL / List; via search summary).

## Not confirmed

- VoiceAttack: exact waiting prompt, clear/cancel and caught wording (help PDF unreadable; only forum paraphrase).
- Steam Input (current client UI), DS4Windows, TARGET, VKBDevCfg, Virpil VPC: no press-to-catch wording found. DS4Windows raw XAML paths returned 404; the user guide link also 404.
- x360ce: source resource file path not found (404); "Record" caught text not confirmed. GitHub code search was rate-limited.
- Elite helpers (EliteIntel, BindForge, Add-on Helper): search found nothing on them; EDRefCard has none (per brief).
- UCR: Clear/Cancel wording not confirmed.
