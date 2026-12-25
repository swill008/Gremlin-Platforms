# Windows VM unattended install log (win11-build), 2026-12-23

Owner approval (Stacie, 2026-12-23 ~2:33 PM CST, answer "a"): accept both Microsoft licences, local account 'builder' with no password, box logs in over ssh with a key kept in /srv/ai/secrets.
Times are CST (box clock). No secret is in this file; the private key is only at its path.

## Result
- Windows 11 Enterprise Evaluation installed unattended (build 10.0.26300.9457, EditionID EnterpriseEval, image index 1, the only image in install.wim). Evaluation expires 3/23/2027 2:49 PM (slmgr /xpr).
- VM IP 192.168.122.232 (DHCP on network default, MAC 52:54:00:f6:5d:88, hostname WIN11-BUILD). Not a static lease yet.
- ssh from the box works with the key only: `ssh -i /srv/ai/secrets/win11-build_ed25519 builder@192.168.122.232`.
- First try 14:37; successful run started 14:40:54; ssh up 14:56:53 (16 min for the good run, ~23 min from the first start).

## Steps and what each showed
1. ssh key: /srv/ai/secrets exists, drwx------ user:user. Made /srv/ai/secrets/win11-build_ed25519 (+ .pub), ed25519, no passphrase, comment win11-build, both mode 600 user:user. Only the .pub went into the guest.
2. Answer file: /var/tmp/aibox-scratch/master/vm/unattend/autounattend.xml (source files in unattend/src/: autounattend.xml, guard.cmd, setup.ps1). Well-formed (python3.13 -I xml.dom.minidom; passes windowsPE, offlineServicing, specialize, oobeSystem).
   - windowsPE: en-US; AcceptEula true; no product key; InstallFrom /IMAGE/INDEX 1; disk 0 wiped GPT: EFI 300 MB FAT32, MSR 16 MB, Windows NTFS rest (C:).
   - OS disk identified by size: RunSynchronous runs guard.cmd from the unattend CD. It drvloads vioscsi, runs `diskpart list disk`, and lets setup go on only if disk 0 is the single "120 GB" disk; otherwise `wpeutil shutdown` before any disk is touched.
   - offlineServicing: vioscsi + NetKVM (w11\amd64, D:-G:) injected into the installed image.
   - specialize: ComputerName WIN11-BUILD, Central Standard Time. oobeSystem: HideEULAPage, HideOnlineAccountScreens, HideWirelessSetupInOOBE, HideLocalAccountScreen, HideOEMRegistrationScreen, ProtectYourPC 3; local account builder in Administrators, empty password; AutoLogon builder (LogonCount 9999).
   - FirstLogonCommands: copy setup.ps1 from the unattend CD to C:\setup and run it (log C:\setup\firstlogon.log): power never sleep + hibernate off; CD letters moved D:/E:/F: -> R:/S:/T:; virtio-win-gt-x64.msi and qemu-ga-x86_64.msi (/qn); the one RAW 200 GB disk -> GPT, NTFS, D:, label BUILD; OpenSSH Server via Add-WindowsCapability (GitHub Win32-OpenSSH zip fallback, not needed); .pub into C:\ProgramData\ssh\administrators_authorized_keys, icacls SYSTEM + Administrators only; PasswordAuthentication no, PubkeyAuthentication yes; sshd Automatic + running; OpenSSH-Server-In-TCP rule disabled, new rule sshd-box-only: inbound TCP 22 from 192.168.122.1 only.
3. ISO: xorriso present (genisoimage absent). /var/lib/libvirt/images/unattend.iso, volume UNATTEND, libvirt-qemu:kvm 644, holds autounattend.xml, guard.cmd, setup.ps1 (setup.ps1 contains the public key, not the private one).
4. VM: before the change setup was at "Select language settings" (nothing installed). Destroyed; persistent XML saved as /var/tmp/aibox-scratch/master/vm/dom-before.xml / dom-after.xml. Removed `<boot dev='hd'/>`; boot order 1 = Windows ISO (sdc), 2 = OS disk (sda); unattend.iso added as SATA CD sde.
   - Try 1 (14:37:28): guard used findstr, which setup's WinPE does not have -> guard powered the VM off (fail-safe worked; disks untouched).
   - Try 2 (14:38:08): setup error 0x80070103 - 0x40031. Cause taken as: WinPE DriverPaths held viostor (no matching device) and vioscsi (already loaded by the guard's drvload) -> "no better driver" error. Fix: WinPE DriverPaths keep only NetKVM; the guard loads vioscsi. OS disk still 18.9 MiB, build disk empty after this try.
   - Tries 3-4 (14:39:14, 14:40:01): Enter keys sent too early, missed "Press any key to boot from CD" (OVMF showed "No bootable option"). Reset.
   - Try 5 (14:40:54): keys every 0.5 s for 30 s. Boot from CD worked; the late Enter keys pressed setup's Cancel button and opened "Are you sure you want to quit?" with No focused; one Enter chose No. Install continued (16% -> 35%).
5. Setup: rebooted from disk ~14:44, OOBE "Good things coming your way", builder logged on 14:48, first-logon script 14:48:35-14:56:52 (Add-WindowsCapability OpenSSH.Server took ~8 min). No setup screen asked for input. DHCP lease 192.168.122.232.
   - Build disk during setup: only a 4-byte MBR disk signature at offset 440 (Windows stamps blank disks); no partition table until setup.ps1 made D:.
6. ssh test 14:57:
   ```
   Microsoft Windows [Version 10.0.26300.9457]
   win11-build\builder
   0  QEMU QEMU ...  Healthy Online 120 GB GPT
   1  QEMU QEMU ...  Healthy Online 200 GB GPT
   ```
   Checks over ssh: sshd and QEMU-GA Automatic/Running; sshd_config lines 1-2 PasswordAuthentication no / PubkeyAuthentication yes; firewall sshd-box-only RemoteAddress 192.168.122.1, OpenSSH-Server-In-TCP disabled; C: Windows NTFS 127.6 GB, D: BUILD NTFS 214.7 GB; standby AC 0 (never). Login without the key (keyboard-interactive/password, empty password) -> "Permission denied (publickey,keyboard-interactive)".
   ssh client note: "connection is not using a post-quantum key exchange algorithm" (Windows OpenSSH is older than the box's client); harmless on virbr0.

## Left open
- Boot order still puts the Windows ISO first and the unattend CD is still attached: a key pressed at "Press any key to boot from CD" on any reboot would restart setup and wipe disk 0. Detach unattend.iso (and the Windows ISO) or put the OS disk first: a VM config change, not done.
- No static DHCP lease (plan wanted e.g. 192.168.122.50); today's lease is 192.168.122.232.
- AutoLogon for builder stays on (LogonCount 9999).
- Not done (later steps of the plan): Defender exclusions, HVCI off, Windows Update policy, Build Tools/Rust/Python/Qt, golden snapshot, Timeshift exclusion of /var/lib/libvirt/images.
- Scratch: /var/tmp/aibox-scratch/master/vm/ (screenshots shot-*.png, dom XMLs, answer files).
