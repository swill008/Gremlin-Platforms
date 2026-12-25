#!/bin/bash
# Picture gate for the install step (PICFIX2, 2026-12-24). Read-only.
# Usage: bash picture_gate.sh <deploy folder> [modes...]      (modes default: tour stage1)
# Passes (exit 0) only when, for every mode, the last picture compare of THIS deploy (same gremlin_app.exe time) said
# PASS. Otherwise prints "PICTURE GATE STOP: ..." and exits 3 = stop and ask the user (PAUSE: differences to accept
# or reject; NEW-STANDARD: no standard yet, the user looks at the contact sheets first; FAIL or no run: fix first).
# The gate files are written by run_picture_compare.sh into $PICCMP_STANDARD/gate/<deploy>-<mode>.txt.
# After the user's accept/reject, re-judge without shooting: bash run_picture_compare.sh <deploy> <mode> --rerun <out>
# Question 50 a (the user "agreed" ~18:40): "the install pauses and you get a side-by-side of each difference".
D="${1:?deploy folder, e.g. E:/RustBuild/stage1-trial9-deploy}"; shift
MODES="${*:-tour stage1}"
STD=${PICCMP_STANDARD:-E:/RustBuild/picture-standard}
exe="$D/app/gremlin_app.exe"
[ -f "$exe" ] || { echo "PICTURE GATE STOP: no $exe"; exit 3; }
now_m=$(stat -c %Y "$exe"); bad=0
for m in $MODES; do
  f="$STD/gate/$(basename "$D")-$m.txt"
  if [ ! -f "$f" ]; then echo "PICTURE GATE STOP ($m): no picture compare of this deploy yet ($f)"; bad=1; continue; fi
  v=$(sed -n 's/^verdict=//p' "$f"); em=$(sed -n 's/^exe_mtime=//p' "$f"); out=$(sed -n 's/^out=//p' "$f")
  if [ "$em" != "$now_m" ]; then echo "PICTURE GATE STOP ($m): the last compare was of another build of $D (run $out)"; bad=1
  elif [ "$v" != PASS ]; then echo "PICTURE GATE STOP ($m): verdict $v, see $out/VERDICT.md"; bad=1
  else echo "PICTURE GATE ok ($m): PASS, run $out"; fi
done
[ $bad -eq 0 ] && { echo "PICTURE GATE PASS: $MODES"; exit 0; }
echo "PICTURE GATE: stop and ask the user before installing (exit 3)"; exit 3
