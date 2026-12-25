#!/bin/bash
S_BK=/e/Claude/claude/s/919146358888/scratchpad/backup_last.out
EXE='E:\RustBuild\installers\trial9\Gremlin-Platforms-R2-2.0.7-Setup-trial9-ed1a739b3.exe'
while tasklist //FI "IMAGENAME eq gremlin_platforms.exe" 2>/dev/null | grep -qi gremlin_platforms; do sleep 5; done
T=$(date +%Y%m%d-%H%M); echo "closed at $(date +%H:%M:%S); backup"
powershell -NoProfile -ExecutionPolicy Bypass -File "E:\RustBuild\stage1-backup.ps1" > $S_BK 2>&1; tail -2 $S_BK; grep -q "BACKUP OK" $S_BK || { echo "BACKUP FAILED: not installing"; exit 4; }
LOG="E:\\RustBuild\\tmp\\install-gates7-$T.log"
powershell -NoProfile -Command "Start-Process '$EXE' -ArgumentList '/SILENT','/LOG=$LOG'"
L=/e/RustBuild/tmp/install-gates7-$T.log
for i in $(seq 1 120); do grep -q "Installation process succeeded" $L 2>/dev/null && break; grep -q -i "rolling back\|aborted" $L 2>/dev/null && { echo "INSTALL FAILED"; tail -5 $L; exit 2; }; sleep 5; done
grep -q "Installation process succeeded" $L || { echo "INSTALL TIMED OUT"; tail -5 $L; exit 3; }
while tasklist 2>/dev/null | grep -qi -E "device_helper|gremlin_device_helper|Setup-trial9"; do sleep 3; done
explorer.exe 'E:\RustBuild\tmp\gremlin-start-min.lnk'; sleep 8
echo "INSTALLED $(date +%H:%M:%S) log $L"; tasklist //FI "IMAGENAME eq gremlin_platforms.exe" | grep -i gremlin
