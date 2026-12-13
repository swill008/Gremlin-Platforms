# Monitor sound stopped: default format set to 5.1 (2026-12-13)

**What happened.** During the Voice Settings listening test (about 13:10) the user's main monitor, an LG UltraGear
45GX950A-B on NVIDIA High Definition Audio over DisplayPort, stopped playing sound. FxSound reported it could not play
through "LG ULTRAGEAR+ (NVIDIA High Definition Audio)" ("exclusive mode or disconnected"), and Windows' own test tone
failed ("Failed to play test tone.") with FxSound off and with Gremlin closed.

**Cause (found).** Windows had the monitor's output set to a Default Format of **6 channels (5.1), 16-bit, 48 kHz**
(mask 0x3f), while Windows' mixer ran stereo and the monitor has two built-in speakers (LG: stereo speakers, 4-pole
headphone jack). Fixed by the user: Sound panel > LG ULTRAGEAR+ > Configure > **Stereo**, and Advanced > Default Format
> **2 channel, 24 bit, 48000 Hz**. The test tone and FxSound then worked.

**What changed it: unknown.** The user doesn't know. Checked and ruled out (read-only):
- Gremlin: its Device Helper only ever disables/enables two game controllers' HID devices (VID_231D, VID_352F; log
  `%USERPROFILE%\Gremlin Platforms\logs\device_helper.log`), none today; Gremlin's sound (rodio/cpal) opens devices in
  shared mode only (cpal 0.18.2 `host/wasapi/device.rs` 196/867/968) and never sets a device or format; the 2.0.0 setup
  ran no installer (setup log); the voice download only put files in the test profile's `voices` folder.
- Drivers: NVIDIA HD Audio 1.4.6.3 (2026-07-22), first installed 2026-09-02, not changed today; the monitor's endpoint
  first installed 2026-09-02; the stale duplicate endpoint is from 2026-11-24.
- Exclusive mode: off on the endpoint (unticked by the user); no audio or display events in the System log.
- Timing note: Gremlin 2.0.0's Screen Saver Mode started Windows' screen saver at 13:06:56 (real profile); if the OLED
  went to standby and dropped off DisplayPort, Windows may have re-read the monitor's audio and picked 5.1. Not verified.

**Side effect.** The lead's `pnputil /restart-device` on the NVIDIA HD Audio device (13:37, approved) could not finish
("System reboot is needed") and Windows' DeviceProperties then restarted the PC at 13:39 ("Hardware: Installation
(Planned)"). No crash. Lesson saved: warn before any device restart.

**If it happens again.** First check the endpoint's Default Format (Sound panel > Advanced) and Speaker setup
(Configure): it should be stereo for this monitor.

## Also found after the restart: installed 2.0.0 could not start (dill.dll)

At the first sign-in after the 13:39 restart, the installed 2.0.0 (started by Start with Windows, pid 25012) showed
"Gremlin-Platforms could not start. Could not load dill.dll from %LOCALAPPDATA%\Programs\Gremlin-Platforms\dill\dill.dll:
LoadLibraryExW failed" (no error code in the message). The same 2.0.0 started fine at 12:33. Read-only checks:
dill.dll is there (353,792 bytes, 2026-12-12 12:16, unsigned); it needs DINPUT8, ole32, KERNEL32, USER32, MSVCP140,
VCRUNTIME140, VCRUNTIME140_1 and the api-ms-win-crt set; System32 has msvcp140/vcruntime140/vcruntime140_1 14.51.36247
(the installer bundles VC_redist 14.52 but installs it only when missing); no Code Integrity block of dill.dll in the
last hour. The test build (wn_app, its own copy of the same dill.dll) starts and reads DirectInput normally at 13:52.
Cause not found yet. Two leads: (1) a start right after sign-in (Start with Windows) racing something DirectInput or
the runtime needs; (2) a build/runtime version mismatch (built with a newer toolset than the installed 14.51 runtime).
Also: the error text should carry the Windows error code (GetLastError) so this is diagnosable from the box alone.

Recheck 14:00: started by hand (Start menu path, real profile), the installed 2.0.0 loads dill.dll and starts
normally (pid 28580: "Initializing joystick devices", OSC, control pipe, Screen Saver Mode helper). The user reports it
also started normally when they restarted it. So the failure is tied to that one start at sign-in after the restart;
the user's guess: the program was hanging and that stopped the load. Still open: whether a start at sign-in repeats it.

Closed 14:01 (user: "its fine"): a one-off at the sign-in start after the restart; not repeated by hand. Follow-up kept as an idea, not a task: show the Windows error code in the could-not-start box.
