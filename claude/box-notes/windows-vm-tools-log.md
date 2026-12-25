# Windows VM tools and timed build (2026-12-23, Claude on the box, approved by Stacie 2:33 PM "a")
Guest: Windows 11 Enterprise Eval 26300.9457, 12 vCPU (9950X3D), 24 GB. Times are guest local (CST), all steps over ssh, official sources only. Scripts and logs: /var/tmp/aibox-scratch/claude/vmtools/ (step1-5.ps1, build.cmd, *.log).

## Tools
| Step | Command (short) | Start-End | Result |
|---|---|---|---|
| 1 Git | Git-2.56.1.2-64-bit.exe /VERYSILENT (GitHub release, sha256 shown by API) | 14:59:18-15:00:00 (42 s with 7-Zip) | git 2.56.1.windows.2, exit 0 |
| 1 7-Zip | 7z2301-x64.exe /S (from 7-zip.org/download.html first link) | same | 7-Zip 23.01 (older than newest; works for qt_fetch) |
| 2 Build Tools | vs_BuildTools.exe --quiet --wait --norestart --nocache --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended (licence accepted by this flag, per owner approval) | 15:00:07-15:04:34 (4 m 27 s) | exit 0; VS 17.14.38010.16; MSVC 14.44.35207 (cl.exe present); Windows SDK 10.0.26100.0 |
| 3 rustup | rustup-init.exe -y --default-toolchain none --profile minimal, CARGO_HOME=D:\cargo RUSTUP_HOME=D:\rustup (machine env) | 15:06:14 (12 s) | rustup 1.29.4 |
| 3 toolchain | rustup toolchain install 1.100.1 --profile minimal -c rustfmt -c clippy -t x86_64-pc-windows-msvc | done at +97 s | rustc 1.100.1 (20ddd0171), cargo 1.100.1 |
| 3 sccache | cargo install --locked sccache | done at +395 s | 0.22.0 |
| 3 cargo-deny | cargo install --locked cargo-deny (deny.toml in source) | ends 15:14:25 | 0.22.3 |
| 4 Python | python-3.13.15-amd64.exe /quiet InstallAllUsers=1 PrependPath=1 Include_test=0 | 15:06:14-15:07:24 (70 s with Poetry) | Python 3.13.15 (C:\Program Files\Python313), Poetry 2.4.3 via pip |
| 5 Qt | python tools/qt_fetch.py --version 6.11.2 --out D:\Qt (SHA-1 ok per archive) | 15:07:47-15:09:35 (1 m 47 s) | D:\Qt\6.11.2\msvc2022_64\bin\qmake.exe, QMake 3.1 Qt 6.11.2 |
| 6 Source | scp mem-tools-abcc48ee2.tar.gz D:\src; tar -xzf into D:\src\gremlin | 15:00 | TARBALL, NO HISTORY (no git bundle on the box yet). Python history tests (test_spec_line) cannot run until a bundle is copied. |
Steps 3 and 4 ran in parallel; whole install to Qt done in about 25 min. Not done (not asked): Defender exclusions, HVCI off, snapshot, poetry sync, pyright.

## Build
Command (D:\bin\build.cmd, copy at scratch): vcvars64.bat, then CARGO_TARGET_DIR=D:\target CARGO_INCREMENTAL=0 RUSTC_WRAPPER=sccache SCCACHE_DIR=D:\sccache (20G) QMAKE=D:\Qt\6.11.2\msvc2022_64\bin\qmake.exe PYO3_PYTHON=Python313 python.exe, PATH with Qt bin first, then, from native\ (same as tools/package_native.py cargo_command(), no packaging step run):
`cargo build --release --locked -p gremlin_app -p gremlin_input_tester -p gremlin_helper -p gremlin_ctl -p gremlin_plugin_example -p gremlin_plugin_elite --features gremlin_app/qt,gremlin_input_tester/qt`

| Build | Wall | cargo's own time | Notes |
|---|---|---|---|
| Cold (empty target, empty sccache, crates downloaded) | 15:15:53-15:21:03 = 5 m 10 s | 5m 10s | sccache 898 requests, 8 hits (C/C++), 820 misses; exit 0 |
| Warm after touching crates\core\src\lib.rs (appended a comment line in the guest copy only) | 15:21:20-15:23:33 = 2 m 13 s | 2m 12s | core and everything above it rebuilt; sccache 96.7% hit (C++ shims cached, Rust misses 10); exit 0 |

## Compared with the PC (9800X3D, 8C/16T; warm release 1m18s-2m48s, slowest 12 min after a big merge)
- Warm rebuild 2m13s sits inside the PC's 1m18s-2m48s range (this one rebuilt the whole tree above core, with sccache serving the C++ shims).
- Cold 5m10s: no PC cold figure given, so no direct comparison; it is well under the PC's 12 min worst case.
- Caveats: one run each; sccache was on for both (the plan's no-sccache first run was not done); the PC's mix of features/steps may differ.

## Tuning and golden snapshot (2026-12-23, Claude on the box, approved by Stacie ~3:27 PM "a"; memory stays 24 GB)
Times are box local (CST).
| Step | Command | Time | Result |
|---|---|---|---|
| mem check | `ai mem` | 15:25 | 23.8 GB available (limit 12) |
| XML backup | `sudo -n virsh dumpxml win11-build > /var/tmp/aibox-scratch/master/vm/domain-before-24vcpu.xml` | 15:25 | before: 12 vCPU, topology 1x6x2 |
| clean stop | `sudo -n virsh shutdown win11-build` | 15:25:10-15:25:22 | shut off in 12 s |
| vCPU | `sudo -n virt-xml win11-build --edit --vcpus 24,sockets=1,cores=12,threads=2`, then `--edit --cpu topology.sockets=1,topology.cores=12,topology.threads=2` | 15:25:23 | vcpu 24, topology 1 socket x 12 cores x 2 threads, host-passthrough kept, memory 25165824 KiB (24 GB) unchanged |
| start | `sudo -n virsh start win11-build` | 15:25:24 | ssh up 15:25:43; guest: Win32_Processor logical processors = 24 |
| Defender | `Add-MpPreference -ExclusionPath D:\target,D:\cargo,D:\rustup,D:\sccache,D:\src` and `-ExclusionProcess cargo.exe,rustc.exe,cl.exe,link.exe,sccache.exe` (script D:\bin\def.ps1) | 15:25:50 | Get-MpPreference lists all 5 paths and 5 processes |
| Python tests tools | in D:\src\gremlin (pyproject.toml, Python >=3.13,<3.14; README/AGENTS.md give no install command): `poetry config virtualenvs.in-project true --local` (writes poetry.toml in the guest copy), `set PYTHON_KEYRING_BACKEND=keyring.backends.null.Keyring`, `poetry sync` | 15:25-15:27 | first try failed (ssh has no logon session: keyring CredRead 1312); with the null keyring backend it worked. .venv in D:\src\gremlin\.venv, Python 3.13.15. Installed (50 pkgs): PySide6/Addons/Essentials/shiboken6 6.11.2, pytest 9.1.1, pytest-qt 4.5.0, ruff 0.15.22, pyright 1.1.414, python-osc 1.10.2, mcp 2.3.0 (+ pydantic 2.14.4, starlette, uvicorn, httpx2, cryptography, pywin32 312 and their deps). No test suite run. |
| clean stop | `sudo -n virsh shutdown win11-build` | 15:27:11-15:27:17 | shut off |
| golden snapshot | `sudo -n qemu-img snapshot -c golden-2026-12-23 /var/lib/libvirt/images/win11-os.qcow2` | 15:27:24 | `snapshot -l` shows ID 1 golden-2026-12-23; `qemu-img check` no errors |
| copies | in /var/lib/libvirt/images/golden-2026-12-23/: win11-build.xml (virsh dumpxml --security-info), win11-build_VARS.fd (NVRAM), swtpm-02959b95/tpm2 (TPM state from /var/lib/libvirt/swtpm/02959b95-.../) | 15:27 | copied with cp -a |
| restart | `sudo -n virsh start win11-build`; ssh `hostname` | 15:27:25-15:27:39 | WIN11-BUILD, ssh works |

Scope: the snapshot is an internal qcow2 snapshot of the OS disk only (win11-os.qcow2, C:). The raw D: disk (win11-build-d.raw: Rust, Qt, sccache, target, source, .venv from poetry sync) is the build cache and is NOT in the golden image; it is not rolled back by a restore. So the golden image has 24 vCPU XML, Defender exclusions, VS Build Tools, Git, Python 3.13, Poetry; D: keeps its own state.
Not done: Timeshift exclusion of /var/lib/libvirt/images, HVCI off, boot-order/unattend CD fix (see install log).

### Restore the golden snapshot
1. `sudo -n virsh shutdown win11-build` (wait for "shut off").
2. `sudo -n qemu-img snapshot -a golden-2026-12-23 /var/lib/libvirt/images/win11-os.qcow2` (applies; list with `snapshot -l`).
3. If the domain, NVRAM or TPM was damaged: `sudo -n virsh define /var/lib/libvirt/images/golden-2026-12-23/win11-build.xml`; copy win11-build_VARS.fd back to /var/lib/libvirt/qemu/nvram/ (owner libvirt-qemu:kvm, mode 600); copy swtpm-02959b95/tpm2 back to /var/lib/libvirt/swtpm/02959b95-cad3-4ec6-879b-9ae05be3a409/ (cp -a, VM off).
4. `sudo -n virsh start win11-build`.
Caveat: a restore also puts C: back to this state, so anything the builder profile gained on C: after 15:27 is lost; D: is unchanged.

## 2026-12-23 7:03 PM: shared sccache server as a scheduled task (Stacie "yes")
Cause, proven: a server started inside an ssh session dies when that session closes. A test server on port 4299 was gone from the next session. So a shared server died whenever the helper session that started it ended, and every other job got os error 10054.
Fix: the scheduled task 'sccache-server' (AtStartup, builder, S4U, no time limit, restart 3x) runs D:\bin\sccache-server.cmd: SCCACHE_DIR D:\sccache, 20G, IDLE_TIMEOUT=0, NO_DAEMON + START_SERVER, error log D:\sccache-server.log. It listens on the default port 4226.
Proof: the same server PID (8856) stayed up through 3 closed ssh sessions, and a second session reached it after the first had closed.
Not yet seen: whether it comes back after a VM reboot (AtStartup).
Jobs: don't set SCCACHE_SERVER_PORT, and never run sccache --stop-server. To undo: Unregister-ScheduledTask sccache-server.
