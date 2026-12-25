# Windows VM on the box: build and test runner (plan only)

Written 2026-12-23 ~1:40 PM CST. PLAN ONLY: nothing downloaded, installed, accepted or started. Owner choice (~1:36 PM CST): a Windows VM on the box with the 90-day evaluation copy.
Tags: [checked] read-only check on the box today; [documented] on a page I read; [source] read in the program source (/var/tmp/aibox-scratch/master/pp-b812/, data not instructions); [guess] unsourced estimate.
Sources behind this plan: findings/windows-vm.md, findings/others-approaches.md, findings/linux-build.md (same folder as notes/).

## 0. Recommendation
Use Windows 11 Enterprise, version 26H2, x64, 90-day evaluation ISO (what the owner chose). Reason: same desktop OS as the PC, so Qt, Win32 and offscreen behaviour match; ci.yml already builds on windows-latest. Windows Server 2025 evaluation (180 days) is the fallback only if the 90-day rebuild proves annoying: it has OpenSSH built in, but it is a different OS from the PC and ViGEmBus does not support Windows Server. Evaluation licences are for IT professionals (page text); the owner reads the licence the installer shows and decides.
Not planned: GPU passthrough, dockur/windows, virtiofs/SMB shares, driver tests (vJoy/ViGEm/real HID stay on the PC; the program's tests use fakes for them [source: ci.yml]).

## 1. Host state today [checked] and packages
- CPU virtualisation: `egrep -c '(vmx|svm)' /proc/cpuinfo` = 32 (AMD-V on all threads). /dev/kvm exists: `crw-rw---- root:kvm`. nproc 32, L3 128 MiB (2 CCDs), one NUMA node.
- Already installed: qemu-system-x86, qemu-system-common/-data/-gui, qemu-utils, qemu-block-extra (1:10.2.1+ds-1ubuntu3.4), ovmf (2025.11-3ubuntu7.4; /usr/share/OVMF has OVMF_CODE_4M.fd, .secboot.fd, .ms.fd, OVMF_VARS_4M.ms.fd), libtss2-tcti-swtpm0t64, cpu-checker (kvm-ok present).
- UPDATE 2026-12-23 (master, re-checked read-only after my first draft): KVM stack is now installed: libvirt 12.0.0 (`sudo -n virsh --version` = 12.0.0), libvirt-daemon-system 12.0.0-1ubuntu5.7, virtinst 1:5.1.0-1ubuntu0.1, swtpm 0.10.1+ds-1ubuntu3. Groups libvirt (gid 979) and kvm (993) both list `user`, effective at the next login; until then use `sudo -n virsh`. The `default` NAT network exists but is `inactive`, autostart no (needs `virsh net-start default` and `net-autostart default`: network change, his OK).
- (Original state before that: libvirt/swtpm/virtinst absent, user in neither group. Section 1's apt table below is kept as the record of what was needed.)
- Space: / 587 GB free (915 GB, nvme0n1p2); /srv/ai/z 1.1 TB free (nvme1n1p1). RAM 59 GiB total, 47 GiB available now.

### Exact apt names (candidates seen with apt-cache policy on this box)
| Package | Candidate | Why |
|---|---|---|
| libvirt-daemon-system | 12.0.0-1ubuntu5.7 | libvirtd, default NAT network, libvirt-qemu user, creates group libvirt |
| libvirt-clients | 12.0.0-1ubuntu5.7 | virsh |
| libvirt-daemon-driver-qemu | 12.0.0-1ubuntu5.7 | usually pulled in by the daemon package; list it anyway |
| virtinst | 1:5.1.0-1ubuntu0.1 | virt-install (create the VM with Windows-11-safe defaults) |
| swtpm, swtpm-tools | 0.10.1+ds-1ubuntu3 | emulated TPM 2.0 |
| dnsmasq-base | 2.92-1ubuntu0.5 | DHCP/DNS for the NAT network (a dependency of libvirt-daemon-system) |
| virt-manager | 1:5.1.0-1ubuntu0.1 | OPTIONAL: GUI to watch the Windows installer; the owner prefers Remote Desktop to the box, so it fits. Alternative with no extra package: `virt-viewer` (also optional) |
Already present, no action: qemu-system-x86, qemu-utils, ovmf. Not needed: virtiofsd, bridge-utils.
One command for the master (sudo; the master installs): `sudo apt install libvirt-daemon-system libvirt-clients virtinst swtpm swtpm-tools virt-manager`
Group membership (system config, owner OK): `sudo usermod -aG kvm,libvirt user`, then log out/in (or `newgrp libvirt`); use `virsh -c qemu:///system` (set LIBVIRT_DEFAULT_URI=qemu:///system). Without kvm group the user cannot read /dev/kvm; libvirt's own qemu process runs as libvirt-qemu and does not need it.
After install: check `systemctl is-active libvirtd`, `virsh net-list --all` (default network may need `virsh net-start default; virsh net-autostart default`), `kvm-ok`. Check for DKMS or kernel-module side effects: none expected (kvm_amd is in the kernel). Per lesson: run `dkms status` per kernel only if a kernel update happens in the same apt run.
Ubuntu 26.04 caveat: apparmor profiles for libvirt/swtpm are installed with the packages; if the VM refuses to start with a permission error on a path under /srv/ai/z, keep images under /var/lib/libvirt/images (on /) instead [guess].

## 2. The Windows evaluation download
- Official page: https://www.microsoft.com/en-us/evalcenter/evaluate-windows-11-enterprise (read 2026-12-23). Buttons: "Download the ISO - Windows 11 Enterprise" (26H2, x64 ISO and Arm64 ISO) and "Windows 11 Enterprise LTSC 2024" (x64). Languages: English (US) and 10 more. Pick: Windows 11 Enterprise 26H2, x64, English (United States). (LTSC 2024 is also offered and is based on 24H2; not chosen: PC runs the normal channel [guess; ask the owner which build the PC runs].)
- The page says "Register, then download". The page text does NOT list the form fields; I did not open the form (that is the owner's step). From the Evaluation Center in general, the form asks name, work email, company name, company size, country/region (and often phone) [guess from memory of the form; unverified today: the owner must read the real form]. The earlier research note says the download also asks for a Microsoft account sign-in [findings/windows-vm.md, unverified]. The owner fills it in himself; I enter nothing and store nothing. Possible privacy choice for him: which email and company name to give.
- ISO size: NOT stated on the page. [guess] about 5-7 GB (Enterprise x64 ISOs have been ~5.5-6 GB). Over the 5 GB rule, so it goes through the Inbox with the real size read from the download response (HEAD request by the browser/`curl -I` once the owner has the link; the link is time-limited, so the owner downloads it in his own browser or gives the master the link to fetch).
- Verification: the page links "How to verify the authenticity of a Windows 11 ISO file" (https://go.microsoft.com/fwlink/?LinkId=2382606); compare SHA-256 after download.
- Licence the guest's setup asks to accept: the "Microsoft Software License Terms" (Windows 11 Enterprise Evaluation) in the installer ("Applicable notices and license terms" screen), which the OWNER accepts himself in the VM console. Evaluation limits stated on the page: no product key; after 90 days or if not activated, black desktop, "not genuine" notice, PC shuts down every hour. The page also says Windows 11 Enterprise needs a Microsoft account sign-in; to avoid that in a VM, either answer with an unattend.xml local account (plan below) or the known `OOBE\BYPASSNRO` step [community-known; owner decision].
- Windows 11 setup needs TPM 2.0 + Secure Boot + >=4 GB RAM + 64 GB disk: all provided by the VM definition (swtpm, OVMF secboot).

## 3. virtio-win drivers
- Official source (Fedora project): https://fedorapeople.org/groups/virt/virtio-win/direct-downloads/stable-virtio/virtio-win.iso (redirects to the latest stable). Size checked with a HEAD request today (no body downloaded): 877,373,440 bytes (~837 MiB, ~0.88 GB), Last-Modified 2026-08-27. Archive of fixed versions: .../direct-downloads/archive-virtio/ (versions listed include virtio-win-0.1.302-1, the one Proxmox's page names as recommended on 2026-12-02). Recommended: take the archive copy of virtio-win-0.1.302-1 so the golden image is reproducible; record its SHA-256.
- Under the 5 GB rule: still a download, owner OK (small).
- Use: attach as a second CD; at the Windows disk screen "Load driver" -> vioscsi (and NetKVM for network, viostor not needed with virtio-scsi). After first boot run virtio-win-gt-x64.msi (all drivers) and virtio-win-guest-tools.exe (balloon, guest agent) from the CD.

## 4. VM definition
| Item | Value | Why |
|---|---|---|
| Name / URI | win11-build, qemu:///system | |
| Machine / firmware | q35, UEFI with OVMF_CODE_4M.secboot.fd + OVMF_VARS_4M.ms.fd (Secure Boot on, Microsoft keys) | Windows 11 requirement; matches the PC |
| TPM | swtpm, TPM 2.0, CRB model, emulator backend | Windows 11 requirement |
| CPU | host-passthrough, 12 vCPU as 1 socket x 6 cores x 2 threads; pinning OPTIONAL (try unpinned first; if pinned, 6 whole cores on one CCD + their SMT siblings, taken from `lscpu -e`; CCD0 has the 3D V-Cache) | compile speed; leaves 20 threads for the box |
| Hyper-V enlightenments | hv_relaxed, hv_vapic, hv_spinlocks=0x1fff, hv_time, hv_synic, hv_stimer; clock offset localtime + hypervclock | standard for Windows guests [documented generally; not re-verified here] |
| RAM | 24 GiB static, no ballooning; virtiofs-only memory backing NOT needed | 47 GiB available today leaves ~23 GiB; check `ai mem` first and never start under 12 GB free (R-17); stopped when idle |
| Disk 1 (OS) | 120 GB, qcow2 on /, preallocation=metadata, cache=none, io=native, discard=unmap, bus virtio-scsi (one virtio-scsi controller, iothread) | qcow2 gives the golden snapshot and per-run overlays (internal or backing-file); small speed cost; sparse |
| Disk 2 (build, D:) | 200 GB, RAW on /, same cache/io, virtio-scsi | raw is fastest for cargo target/sccache/Qt/git clone; D: holds no OS state so it needs no snapshots; back up with `cp --sparse=always` while the VM is off (or reflink if / is btrfs/xfs; filesystem type not read: check `df -T /` first). Both images in /var/lib/libvirt/images on / (587 GB free; 320 GB is the sparse maximum, expected use ~60 + ~120 GB). /srv/ai/z (1.1 TB) is the alternative if / gets tight; note Timeshift must not include these images [R-20 concerns /srv/ai only; images on / may be picked up by Timeshift, exclude /var/lib/libvirt/images]. |
| NIC | virtio (NetKVM) on libvirt "default" NAT network (virbr0, 192.168.122.0/24), static DHCP lease for the guest MAC, e.g. 192.168.122.50 | reachable from the box only; no port forward, no bridge (R-20); guest can reach the internet outward (Qt/Rust/VS downloads, Windows Update) |
| Display | SPICE/VNC on 127.0.0.1 only, QXL or virtio-gpu (no passthrough); virt-manager or `virt-viewer` through Remote Desktop | owner watches the installer |
| CDs | Windows ISO (sata CD), virtio-win.iso (second sata CD); remove after setup | |
| Misc | guest agent channel (org.qemu.guest_agent.0), USB tablet, no memballoon, SMBIOS defaults | |
| Guest ssh | OpenSSH Server on 192.168.122.50:22, key-only, reachable only from virbr0 | box-only |
Creation: `virt-install --name win11-build --os-variant win11 --machine q35 --boot uefi --tpm backend.type=emulator,backend.version=2.0,model=tpm-crb --cpu host-passthrough,topology.sockets=1,topology.cores=6,topology.threads=2 --vcpus 12 --memory 24576 --disk ...(2 disks) --cdrom <win.iso> --disk <virtio-win.iso>,device=cdrom --network network=default,model=virtio --graphics vnc,listen=127.0.0.1` [guess on exact flags; check `virt-install --help` and `--os-variant win11` exists in osinfo-db on 26.04; use virt-install defaults for Windows 11 first because hand-written XML was refused by Win11 setup in a libvirt-users report]. Keep the final XML (`virsh dumpxml`) in git under projects/program-plugins/src or notes.
Windows tweaks after install: Defender exclusions for D:\ (source, target, sccache, Qt) and the cargo/rustup homes; turn off Memory Integrity/VBS (large memory-bandwidth hit in one forum test); High performance power plan; disable sleep; disable Windows Update auto-reboot during builds.

## 5. Inside the guest, in order (owner steps marked OWNER)
1. OWNER: Windows setup in the VM console: language, accept the Windows licence, load vioscsi, pick the Enterprise edition, create the account (local account via the unattend.xml or BYPASSNRO; password typed by the OWNER only, I never see it, R-1). Install virtio-win-gt-x64.msi; reboot.
2. OpenSSH Server (needs internet in the guest): elevated PowerShell: `Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0; Set-Service sshd -StartupType Automatic; Start-Service sshd`; set DefaultShell to PowerShell (HKLM\SOFTWARE\OpenSSH DefaultShell). Public key: the box's key goes into C:\ProgramData\ssh\administrators_authorized_keys (admin user) with ACLs limited to SYSTEM+Administrators. OWNER: the key pair is made with `ai keys generate` or he approves the box creating one (R-1: I do not invent or print a key); the public half is not a secret and is pasted by the owner/master. sshd_config: PasswordAuthentication no after the key works. Firewall rule limited to 192.168.122.0/24.
3. Git for Windows (git-scm.com, includes Git Bash which ci.yml's `shell: bash` steps assume) and 7-Zip (qt_fetch.py uses py7zr, else 7z on PATH, else Windows tar).
4. Visual Studio 2022 Build Tools (https://aka.ms/vs/17/release/vs_BuildTools.exe): workload "Desktop development with C++" (Microsoft.VisualStudio.Workload.VCTools) with the latest MSVC v143 x64/x86 build tools and Windows 11 SDK (rc.exe and the SDK are required: native/build_support/resource.rs panics without rc.exe [source]). Download ~3-8 GB incl. SDK [guess; findings note]. OWNER accepts the Visual Studio licence in the installer (the free Build Tools terms; Community eligibility was not read: https://visualstudio.microsoft.com/license-terms/). Do not use --accept-licenses from a script on his behalf. Note: package_native.py allows no file linked by a newer toolset than 14.52 (REDIST_TOOLSET) [source]; Build Tools 2022 (v143, 14.4x) is under that, so fine; check the first package build says so.
5. Rust: rustup-init.exe from https://rustup.rs (x86_64-pc-windows-msvc, profile minimal, default toolchain none). In D:\src\<repo>\native, `rust-toolchain.toml` pins channel 1.100.1 with rustfmt, clippy and target x86_64-pc-windows-msvc, so the first `cargo --version` downloads exactly that [source]. Also `rustup toolchain install 1.100.1 --profile minimal -c rustfmt -c clippy -t x86_64-pc-windows-msvc` to do it up front. `cargo install --locked cargo-deny` (CI installs the same tool).
6. sccache: `cargo install --locked sccache` (compiles ~5 min [guess]) or the GitHub release zip; set RUSTC_WRAPPER=sccache, SCCACHE_DIR=D:\sccache, SCCACHE_CACHE_SIZE=20G. Keep CARGO_HOME=D:\cargo and CARGO_TARGET_DIR on D: if C: is to stay small. CI uses Swatinem/rust-cache only, not sccache: sccache is an optional speed-up; the first timed build below is run without it, then with it. (cxx-qt's C++ shims compile via cc-rs, which sccache can wrap only if the compiler is cl.exe; try it, drop it if it breaks.)
7. Python 3.13.15 (the pin in tools/package_native.py and ci.yml, python.org installer, "for all users", add to PATH) plus Poetry 2.4.3 (the Poetry that wrote poetry.lock): `pipx` or `python -m pip install poetry==2.4.3`. Repo test deps: `poetry check --lock`, then `poetry sync --no-interaction` (poetry.lock is the only source of versions), then `poetry run python -m pip install $(poetry run python tools/pyright_baseline.py --pins)`, then `python -m pip install pytest` for the manifest check. `PYO3_PYTHON` must point at this python.exe; python313.dll on PATH for the scripting crate's tests.
8. Qt 6.11.2 msvc2022_64: use the repo's own tools/qt_fetch.py, not aqtinstall: `python tools/qt_fetch.py --version 6.11.2 --out C:/Qt` (aqtinstall 3.3 cannot read the 6.11 repository layout per the script's own docstring [source]). It downloads from download.qt.io with a SHA-1 check per archive; default add-ons qtcharts, qtspeech, qtshadertools, qtscxml, qtimageformats. Size ~1-3 GB [guess]. Result: C:\Qt\6.11.2\msvc2022_64\bin\qmake.exe (the program's tools and ci.yml expect exactly this path; keep it on C: or fix every reference). Qt open-source terms (LGPL/GPL) apply as on the PC; no installer click involved.
9. Environment (machine-wide): QMAKE=C:\Qt\6.11.2\msvc2022_64\bin\qmake.exe, GREMLIN_OFFLINE=1 for tests (it is set per job in ci.yml), QT_QPA_PLATFORM=offscreen, QT_QPA_FONTDIR=C:/Windows/Fonts, PYTHONUTF8=1, CARGO_TERM_COLOR=never.
10. Source in (no share, per the findings): the repo with FULL history is needed (test_spec_line.py checks every commit's Spec: line and CI uses fetch-depth 0) [source], so a tar.gz of a working tree is NOT enough for the Python test job. Preferred: `git bundle create repo.bundle --all` on the PC (or box copy), `scp repo.bundle winbuild:D:/`, then `git clone D:\repo.bundle D:\src\gremlin` and later `git fetch` from newer bundles. The PC's tar.gz over scp is acceptable only for the Rust job + package job (no history needed). Nothing is pushed to GitHub by the VM; no GitHub token in the guest.
11. Defender exclusions, High performance power plan, HVCI off, then reboot.
12. Smoke test, then the golden snapshot (section 6).

### How the box runs builds and tests over ssh (commands are the source's; the guest runs them from D:\src\gremlin)
The MSVC environment: ssh sessions do not load it. Use a wrapper `D:\bin\vsenv.cmd` that calls `"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"` and then the command, or `Enter-VsDevShell`. A runner script `D:\bin\run.ps1` sets PATH (C:\Qt\6.11.2\msvc2022_64\bin first for Qt crate tests), QMAKE, PYO3_PYTHON, and runs the step. From the box: `ssh winbuild "D:\bin\vsenv.cmd cargo ... "`; capture output to a log on the box with `| tee`.
Rust job (from native/, `--locked` everywhere), same order as ci.yml and AGENTS.md "Build" [source]:
```
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base --all-targets --locked -- -D warnings          (QMAKE set)
cargo clippy -p gremlin_app -p gremlin_input_tester --features gremlin_app/qt,gremlin_input_tester/qt --all-targets --locked -- -D warnings   (QMAKE set)
cargo test -p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base --locked      (Qt bin on PATH)
cargo deny --all-features check licenses advisories bans sources
```
(AGENTS.md says a change must pass three clippy lines: workspace, program with Qt, Qt UI crates. The "four clippy lines in the handover" were not found in the 2026-12-23 handover under claude/ by grep; the three above plus the workspace line are the lines in ci.yml. Confirm with the master's handover if a fourth exists.)
Python job (from the repo root): `poetry check --lock`, `poetry sync --no-interaction`, `poetry run python tools/pyright_baseline.py`, then `python test/run_tests.py --random-order --parts 3` using the project's python (`poetry env info --executable`), with GREMLIN_TEST_STATE set to a temp folder and GREMLIN_SKIP_RUST=1 (the Rust tests run in the Rust job). CI used 3 parts on a 4-core runner; with 12 vCPU try `--parts 4` after the first run. test/run_tests.py refuses a full run when free memory is low (tools/load_guard.py). Never run plain pytest over test/; never run a test exe directly.
Package job: `python tools/package_native.py --out build/package --pdb-dir build/pdb` (builds the four programs with cargo, deploys Qt via windeployqt, embeds Python 3.13.15 from python.org: a ~11 MB download that package_native.py hash-checks), then `GREMLIN_PACKAGE_DIR=build/package python -m pytest --noconftest test/unit/test_package_manifest.py -q -p no:cacheprovider`. RELEASING.md step 4 is the same command; steps 5-10 (installer, PC install test, release workflow) are not VM work (installer needs Inno Setup and drivers from tools/fetch_drivers.py; skip).
Box side wrapper (to write after approval): `winvm-run <step>`: `virsh start` if off, wait for ssh (<= 120 s), run the step, copy back logs/artifacts with scp, optional `virsh shutdown` when idle. No timers (USER.md): the wrapper waits for ssh, no sleeps as fixes.

## 6. Golden snapshot and the 90-day rebuild
- Golden: after step 12 and a green smoke build, shut the guest down cleanly, then `virsh snapshot-create-as win11-build golden-YYYYMMDD --disk-only --atomic` (external) or `qemu-img snapshot -c golden /var/lib/libvirt/images/win11-os.qcow2` (internal, qcow2 OS disk), and copy both images + the NVRAM + swtpm state dir (/var/lib/libvirt/swtpm/<uuid>) + `virsh dumpxml` aside (about 60-80 GB sparse used [guess]). The TPM state must be saved with the disk or BitLocker/activation oddities follow.
- Per run: revert the OS disk to golden (or a backing-file overlay), keep D: (cache disk) as is; optional full rollback of D: from its copy.
- Evaluation clock: 90 days from first activation/first boot; real days, not run time. Read `slmgr /dlv` for the exact remaining time and the rearm count (reports say 1, 3 or 6; do not rely on it). Put a dated reminder at day 80 (a notification via ai-notify, record level; no polling timers).
- Rebuild at day ~85: if the golden image contains the fully installed toolchain, restoring it does NOT restart the evaluation clock (the install date is inside the image). So a rebuild is a fresh install from the ISO: scripted with an unattend.xml (local account, OpenSSH, Defender exclusions) and a PowerShell provisioning script kept in git; wall-clock from the same table: ISO download ~2-9 min (only if the ISO changed), Windows setup ~15-30 min, tools ~25-60 min of mostly unattended downloads/installs (provisioning script), first cold build [unknown], so roughly 1-2 h of clock, of which the owner is needed for ~5-10 min (licence accept, password). Keep the ISO and the virtio-win ISO on disk to avoid re-download (evaluation ISOs are replaced by newer builds; the old one still installs).

## 7. Owner-OK table (nothing below is done yet)
| # | Step | Size | Why it needs his word |
|---|------|------|------------------------|
| 1 | DONE by the master: libvirt, virtinst, swtpm, ovmf installed (virt-manager optional, not confirmed installed) | n/a | was a new install (R-3) |
| 2 | Groups kvm+libvirt DONE (next login). Still to do: start and autostart the `default` NAT network | none | network/system config (R-3) |
| 3 | Microsoft Evaluation Center registration form (name, email, company etc.) and sign-in | none | personal data, entered by him only; the page says "Register, then download" |
| 4 | Download Windows 11 Enterprise 26H2 x64 ISO | ~5-7 GB [guess; real size from the download] | over 5 GB or unknown size: via the Inbox (R-3) |
| 5 | Download virtio-win ISO (archive 0.1.302-1 or stable) | 877,373,440 bytes (stable, checked); archive size to confirm | download, small, official Fedora URL |
| 6 | Create the VM: 12 vCPU, 24 GB RAM, 120 + 200 GB sparse disks on / | up to 320 GB sparse | new feature, uses 24 GB RAM and 12 threads (R-17, R-3) |
| 7 | Windows installer: accept the Windows evaluation licence, create the account/password | n/a | licence + secret: only he does it (R-1) |
| 8 | Visual Studio 2022 Build Tools install: accept the VS licence | ~3-8 GB [guess] | licence + download over a few GB; he clicks accept |
| 9 | Rust (rustup), Git, 7-Zip, Python 3.13.15, Poetry, cargo-deny, sccache, Qt 6.11.2 via qt_fetch.py | Rust ~0.5 GB, Qt ~1-3 GB, others <0.5 GB [guess] | installs in the guest, downloads each under 5 GB; owner may give a blanket OK for official sources only |
| 10 | OpenSSH server in the guest + the box's public key + ssh from the box to 192.168.122.50 | none | login access (R-3 "how he reaches or logs in"); key pair via `ai keys generate` (R-1) |
| 11 | Source into the guest by git bundle/scp | repo ~200 MB [tree copy was 201 MB] | private source; the PC side sends it; stays on the box |
| 12 | Golden snapshot, then each start of the VM (RAM/CPU) | 60-80 GB [guess] | use of 24 GB RAM per start; he can allow "start when a build is asked" |
No router port forward, no firewall change, no GPU change (R-20, R-21).

## 8. Effort per step, as wall-clock time and what it is spent on
Method: no guessed human-hours. Each line says what the minutes are. [measured] = taken on this box today; [vendor] = from a vendor/doc page; [report] = first-hand report; [unknown] = not measured and not sourced (to be timed in the first run).
Box download speed: NOT measured (I was told not to download). One first-hand datapoint: today's xwin step fetched and unpacked 633 MB (616 MB splatted + 18 MB download) inside a 49 s `cargo xwin check` that also compiled gremlin_core [measured, linux-build.md step 2]. So the line is at least ~13 MB/s [inferred lower bound]. Below I use 13 MB/s as the slow case and 50 MB/s as a fast case; the first real download gives the true figure, which should replace these.
| Step | Wall-clock | What the time is |
|---|---|---|
| Host: start+autostart default network, `kvm-ok`, `virsh` checks | ~1-2 min | a few commands (helper jobs today took 1-6 min each; the 84 s script above shows checks are quick) |
| Download virtio-win ISO (877,373,440 bytes, checked) | ~0.3-1.1 min (50 to 13 MB/s) | transfer only |
| Download Windows 11 Enterprise ISO (~5-7 GB [unknown, page gives no size]) | ~2-9 min (6 GB: 2 min at 50 MB/s, 8 min at 13 MB/s) | transfer only; Microsoft page says "could take a few hours" depending on the ISP [vendor], which is the worst case; the owner's registration form adds a few minutes of his typing |
| `virt-install` + first boot to the Windows setup screen | ~1-2 min [unknown] | firmware + TPM init, ISO boot |
| Windows 11 setup (copy, features, reboots, OOBE) | ~15-30 min [unknown: no source read; to be timed] | disk writes through virtio-scsi once vioscsi is loaded, 2-3 reboots, OOBE screens; the owner's hands-on part is the licence page, account and password: ~5 min of his time |
| virtio-win guest tools + first Windows Update pass | ~10-30 min [unknown] | Windows Update download/install, reboots |
| OpenSSH capability + key + first ssh login | ~3-5 min [unknown; capability install is a Windows Update download] | download + service start |
| VS 2022 Build Tools, C++ workload + Windows SDK | ~10-25 min at 13-50 MB/s for ~3-8 GB [unknown size; installer time not in any source I read] | download of the workload (~3-8 GB per the earlier note) + install; owner clicks the licence |
| Rust (rustup + 1.100.1 + rustfmt/clippy + msvc target) | ~2-3 min [report: rustup-init ~0.3-0.6 GB] | download + unpack |
| `cargo install --locked cargo-deny` / sccache | ~3-6 min each, compiled on 12 vCPU [unknown; on the box `cargo install xwin` took 19 s and cargo-xwin 39 s, measured, but cargo-deny/sccache are larger] | crate download + compile |
| Git, 7-Zip, Python 3.13.15, Poetry 2.4.3 | ~3-5 min total | small installers (embed zip is 11 MB [source]) |
| `poetry sync` | ~30-60 s [vendor/measured in CI: "28 s" for poetry install on the runner, ci.yml] | package download |
| Qt 6.11.2 via tools/qt_fetch.py | ~2-6 min [unknown size ~1-3 GB at 13-50 MB/s, plus SHA-1 per archive + 7z extract] | download + hash + extract |
| Source in: git bundle scp + clone | <1 min (repo ~200 MB) | copy over virbr0 |
| First full cold Rust build + tests (the timed build below) | [unknown: CI's `rust` job has a 60 min timeout on a 4-core runner; the PC's time is the comparison] | compile of the workspace + cxx-qt C++ shims |
| First Python test run | CI used 3 parts, each ~23-25 min on a 4-core runner (ci.yml comments, 2026-11-23) [source]; with 12 vCPU expect roughly a third [inferred] | pytest |
| Golden snapshot | ~1-2 min for `qemu-img snapshot` / external snapshot; ~2-5 min to copy 60-80 GB at disk speed [unknown] | disk copy |
| Wrapper scripts (`winvm-run`, vsenv.cmd, run.ps1) + log copy | one helper job: ~1-6 min each as today's jobs [measured by master] | writing and a test run |
Adding it up: downloads ~15-35 min total at 13 MB/s [inferred], installers and Windows setup ~1 h, first cold builds [unknown], owner's hands-on ~15 min. Most of the clock is unattended downloads and installs. These totals are a plan, replace by the logged times of the first run.
First timed build (to compare with the PC; same commit, same command, run twice: cold and warm):
1. `cargo build --workspace --locked` in native/ (no Qt) -> time cold (empty target + empty sccache) and warm.
2. `cargo build -p gremlin_app --features gremlin_app/qt --release --locked` (Qt + cxx-qt, the real cost) -> time cold and warm.
3. `cargo test --workspace --locked` -> time.
4. `python tools/package_native.py --out build/package --pdb-dir build/pdb` -> time.
5. `python test/run_tests.py --random-order --parts 4` (Python) -> time, as the PC's 3-part figure is in claude/timings.md.
Record: wall time per command, vCPU/threads used, host `ai mem`, target size. Expected [guess, from earlier note]: 5-15% slower than bare metal for compile; the guest has 12 of 32 threads, so if the PC has fewer cores the VM may even win; the PC's specs are unknown to this plan, ask the owner and run the same commands there. Decision gate after step 3: if cold `gremlin_app` build is more than ~2x the PC, tune (pinning, Defender exclusions, cache=none/io=native, HVCI off) before going on.

## 9. Risks / unknowns
- ISO size, registration form fields, exact rearm count, and `virt-install --os-variant win11` on 26.04 are unverified.
- The 90-day evaluation image cannot be extended reliably; the plan is rebuild-from-ISO.
- Evaluation terms vs a standing build runner: the owner reads the licence in the installer.
- Defender, Windows Update and the Microsoft-account prompt can interrupt unattended steps.
- Tests needing a real desktop/HID/drivers stay on the PC; a service-session ssh login cannot show windows (offscreen Qt is used, so fine).
- Disk images on / may be picked up by Timeshift; exclude /var/lib/libvirt/images.

## 10. Prep done (2026-12-23 ~2:00 PM CST, master; nothing started, no licence accepted)
- ai mem: 47.4 GB available; / 586 GB free (ext4).
- virtio-win ISO: /var/lib/libvirt/images/virtio-win.iso (root:root 644), 877,373,440 bytes = the plan's HEAD figure. URL https://fedorapeople.org/groups/virt/virtio-win/direct-downloads/stable-virtio/virtio-win.iso, which redirects to archive-virtio/virtio-win-0.1.302-1/virtio-win-0.1.302.iso (so it is 0.1.302-1). SHA-256 computed here: 303f7ae40dad495d6ae474fdc571df58958a4dbc5c37a522d80f9a203867949d. No published ISO checksum: the folder's CHECKSUM file lists only the rpm files (MD5), so the hash is recorded, not verified. Download was slow (~1.3 MB/s, about 15 min).
- Disks (libvirt-qemu:kvm, mode 660, in /var/lib/libvirt/images): win11-os.qcow2 (120 GB, preallocation=metadata, ~19 MB used) and win11-build-d.raw (200 GB raw, sparse, 0 used).
- Script: /srv/ai/z/projects/program-plugins/vm/create-vm.sh <windows.iso> (bash -n clean, NOT run). Defines win11-build: q35, OVMF secboot with enrolled keys, swtpm 2.0 CRB, 12 vCPU (6x2), 24 GB, virtio-scsi disks, virtio-net on network default, virtio-win as second CD, SPICE on 127.0.0.1, guest-agent channel. Windows ISO goes to /srv/ai/z/projects/program-plugins/vm/<name>.iso. Note: `osinfo-query os` prints nothing on this box, but `virt-install --os-variant list` lists win11. Firmware flags are untested until the first run; if virt-install rejects them, fall back to `--boot uefi`.
- Owner sees the installer: virt-viewer/virt-manager are NOT confirmed installed (no package installed in this job). Once the VM exists, the SPICE console is at 127.0.0.1 (port shown by `sudo -n virsh domdisplay win11-build`); open it from a terminal inside his Remote Desktop session with `remote-viewer <that uri>` (needs the virt-viewer package, an owner-approved install) or virt-manager. At the Windows disk screen: Load driver -> vioscsi from the second CD (virtio-win), then he accepts the licence and sets the password himself.
- Still open: Windows ISO (owner form + Inbox), starting the VM, Timeshift exclusion of /var/lib/libvirt/images.
