# Windows VM win11-build: Microsoft Defender Antivirus turned off

Done 2026-12-23 23:52-23:56 UTC (5:52-5:56 PM Central). Owner's instruction (Stacie, 2026-12-23 ~5:52 PM, relayed): "stop using the virus scanner. disable it via the settings." Scope: Defender inside the VM only; nothing on the box changed. No reboot. Test baseline processes, D:\src, D:\target, D:\runs not touched.

## Before
Get-MpComputerStatus: AMRunningMode Normal, RealTimeProtectionEnabled True, IsTamperProtected True, BehaviorMonitorEnabled True, OnAccessProtectionEnabled True.

## Steps (screenshots in /var/tmp/aibox-scratch/master/vm/defender/)
| Shot | What it showed / what was done |
|---|---|
| shot-0.png | Black screen (display asleep); woke it with a Shift key |
| shot-1.png | builder desktop, unlocked (session 1, console, Active) |
| shot-2.png | Windows Security > Virus & threat protection settings opened via a one-shot schtasks /IT task (created, run, deleted) |
| shot-3.png | Window maximized (Win+Up) |
| shot-4..7.png | Tab focus moved down to the Tamper Protection toggle |
| shot-8.png | Space on Tamper Protection: UAC consent prompt (Windows Security, Verified publisher: Microsoft Windows); no password asked |
| shot-9.png | Alt+Y = Yes; Tamper Protection Off |
| shot-10..11.png | Focus on Automatic sample submission toggle |
| shot-12.png | Automatic sample submission Off (no new UAC prompt) |
| shot-13..14.png | Focus on Cloud-delivered protection toggle |
| shot-15.png | Cloud-delivered protection Off (no new UAC prompt) |
| shot-16.png | Focus on Real-time protection toggle |
| shot-17.png | Real-time protection Off (no new UAC prompt); Dev Drive protection greyed Off as a result |

Only one UAC prompt appeared (the first toggle); the app kept its elevation for the next three.

## Policy over ssh (script: /var/tmp/aibox-scratch/master/vm/defender/policy.ps1)
- Set-MpPreference -DisableRealtimeMonitoring $true: succeeded ($? True).
- HKLM\SOFTWARE\Policies\Microsoft\Windows Defender: DisableAntiSpyware = 1 (DWORD; ignored on newer builds per the brief).
- ...\Windows Defender\Real-Time Protection: DisableRealtimeMonitoring = 1, DisableBehaviorMonitoring = 1, DisableOnAccessProtection = 1, DisableScanOnRealtimeEnable = 1 (all DWORD, read back as 1).

## After: Get-MpComputerStatus (5 s after the policy write)
```
AMRunningMode             : Normal
AMServiceEnabled          : True
AntivirusEnabled          : True
RealTimeProtectionEnabled : False
IsTamperProtected         : False
BehaviorMonitorEnabled    : False
OnAccessProtectionEnabled : False
IoavProtectionEnabled     : False
NISEnabled                : False
```
Get-MpPreference: DisableRealtimeMonitoring True, DisableBehaviorMonitoring True, MAPSReporting 0 (cloud off), SubmitSamplesConsent 0.

## Notes
- The Defender service itself still runs (AMRunningMode Normal, AntivirusEnabled True): scanning on file access is off, but on-demand / scheduled scans and definition updates can still run. Scheduled scans were not changed (not in the brief).
- Staying off across a reboot is unverified: no reboot was done (test baseline running). Check Get-MpComputerStatus after the next planned reboot.
