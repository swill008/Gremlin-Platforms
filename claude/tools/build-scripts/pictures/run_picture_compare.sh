#!/bin/bash
# Picture compare for a deployed program folder.
# Usage: bash run_picture_compare.sh E:/RustBuild/<deploy-folder> [tour|stage1|flow|all] [--allow-needs T9]
#                                    [--rerun <an earlier OUT folder>]
#   tour          only the 2026-12-23 tour modules and the tour pairs (pairs-tour.json); OUT E:/RustBuild/tmp/piccmp-run
#   stage1 (flow) the Binding Flow compare: test_piccmp_stage1 (pairs-s2.json + pairs-s2b.json) and test_piccmp_t9
#                 (pairs-t9.json: Stage 2 pictures 09/10/11, the no-bands mock-1/mock-2, shots for the user's eyes);
#                 OUT is a new folder per run, E:/RustBuild/tmp/piccmp-flow-<deploy>-<HHMMSS>
#   (none) / all  every old module + tour (pairs.json); OUT E:/RustBuild/tmp/piccmp-run
#   --allow-needs T9   ONLY for a deploy older than trial 9 (the smoke): NEEDS T9 failures/missing shots are listed
#                      as expected. Never for the trial 9 run.
# Never starts the INSTALLED program: only GREMLIN_BEHAVIOUR_PROGRAM=<deploy>/app/gremlin_app.exe in test mode
# (--test-api, QT offscreen, temp USERPROFILE under TMP on E:, marker file; done by test/behaviour/harness.py Program).
# Close the real program first if its second-copy check makes the tests skip (a skip is a FAIL here). One pytest
# process at a time, one module after another.
# STRICT VERDICT (PICFIX 2026-12-24): no "|| true". piccmp_verdict.py fails the run on a module that fails or
# skips, a missing or stale shot, a missing approved picture; it prints "PICCMP VERDICT <mode>: PASS|FAIL ..." and
# the script exits with its code (0 PASS, 1 FAIL). Sheets are made for every pair that has a shot, even on FAIL.
# PICTURE STANDARD (PICFIX2 2026-12-24; the user ~18:35 "the current images of the program will be the standard ...
# lets update the tests to accpet the current images"; question 50 a "agreed" ~18:40): the drawn pictures are
# RETIRED. Every shot is compared with the standard shot of the same id in $PICCMP_STANDARD
# (default E:/RustBuild/picture-standard; masks in pictures/masks.json). Exit codes (piccmp_verdict.py):
#   0 PASS, 1 FAIL (module failed/skipped, shot missing or stale, standard shot not written),
#   3 PAUSE (shots differ from the standard or are new: side-by-sides in <out>/diffs; STOP AND ASK THE USER),
#   4 NEW-STANDARD (no standard yet: every shot taken as candidates with contact sheets; STOP AND ASK THE USER).
#   2 = usage error of this script.
# PICCMP_STANDARD=none brings back the retired drawn-picture verdict and sheets (reference only).
# PICCMP_DRAWN_SHEETS=1 also makes the retired drawn-picture sheets (for looking only; never part of the verdict).
# PICCMP_BUILD names the build in the candidates (default: the deploy folder's name).
# --rerun OUT judges an earlier run's folder again without shooting (after a masks.json edit or an accept): it reads
#   OUT/run-since.txt and OUT/run-modules.txt written by the run.
set -u
D="${1:?deployed folder, e.g. E:/RustBuild/act-stage2-deploy}"; MODE="${2:-all}"; ALLOW=""; RERUN=""
shift 2 2>/dev/null || shift $#
while [ $# -gt 0 ]; do case "$1" in
  --allow-needs) ALLOW="${2:?--allow-needs needs a name, e.g. T9}"; shift;;
  --rerun) RERUN="${2:?--rerun needs an earlier OUT folder}"; shift;;
  *) echo "unknown argument $1"; exit 2;; esac; shift; done
STD=${PICCMP_STANDARD:-E:/RustBuild/picture-standard}; BUILD=${PICCMP_BUILD:-$(basename "$D")}
REPO=${PICCMP_REPO:-/e/RustBuild/wt/act-stage2}; LOGN=${PICCMP_LOG_NAME:-PICCMP}
PY=/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
S="$(cd "$(dirname "$0")" && pwd)"
[ -f "$D/app/gremlin_app.exe" ] || { echo "PICCMP VERDICT $MODE: FAIL (no $D/app/gremlin_app.exe)"; exit 1; }
case "$MODE" in
  tour) MODS="test_piccmp_tour test_piccmp_tour_unplugged"; PAIRS="$S/pairs-tour.json"; OUT=E:/RustBuild/tmp/piccmp-run;;
  stage1|flow) MODE=stage1; MODS="test_piccmp_stage1 test_piccmp_t9"; PAIRS="$S/pairs-s2.json $S/pairs-s2b.json $S/pairs-t9.json"
    OUT="E:/RustBuild/tmp/piccmp-flow-$(basename "$D")-$(date +%H%M%S)"
    export PICCMP_HOME_ROOT=E:/RustBuild/tmp/piccmp-flow-home PICCMP_TAG=piccmp-flow
    mkdir -p /e/RustBuild/tmp/piccmp-flow-home;;
  all) MODS="test_piccmp_shots test_piccmp_plugins test_piccmp_library test_piccmp_vjoy test_piccmp_windows test_piccmp_tour test_piccmp_tour_unplugged"; PAIRS="$S/pairs.json"; OUT=E:/RustBuild/tmp/piccmp-run;;
  *) echo "unknown mode $MODE (tour, stage1, flow, all)"; exit 2;;
esac
if [ -n "$RERUN" ]; then OUT="$RERUN"; [ -f "$OUT/run-since.txt" ] || { echo "PICCMP VERDICT $MODE: FAIL (no $OUT/run-since.txt to rerun)"; exit 1; }; fi
mkdir -p "$OUT"
export PYTHONUNBUFFERED=1 PYTHONUTF8=1 TMP=E:/RustBuild/tmp TEMP=E:/RustBuild/tmp PICCMP_OUT="$OUT" PICCMP_W=2000 PICCMP_H=1200
export GREMLIN_BEHAVIOUR_PROGRAM="$D/app/gremlin_app.exe" GREMLIN_RESOURCE_DIR="$D/res"
export PYTHONPATH="E:/RustBuild/wt/act-stage2/test;E:/RustBuild/wt/act-stage2/tools/gremlin_mcp;E:/RustBuild/wt/act-stage2"
cd "$REPO" || exit 2
if [ -n "$RERUN" ]; then
  SINCE=$(cat "$OUT/run-since.txt"); RCS=$(cat "$OUT/run-modules.txt" 2>/dev/null); MODS=""
  echo "PICCMP rerun $(date +%H:%M:%S) mode=$MODE out=$OUT since=$SINCE modules=$RCS standard=$STD"
else
  SINCE=$("$PY" -c "import time; print(time.time() - 2)")
  echo "$SINCE" > "$OUT/run-since.txt"
  RCS=""
fi
echo "PICCMP start $(date +%H:%M:%S) mode=$MODE deploy=$D out=$OUT allow-needs=${ALLOW:--} standard=$STD build=$BUILD"
for m in $MODS; do
  echo "PICCMP module $m start $(date +%H:%M:%S)"
  "$PY" -m pytest -v -rA -p conftest -p no:cacheprovider --junitxml="$OUT/junit-$m.xml" "$S/$m.py" 2>&1 | "$PY" tools/agent_log.py "$LOGN"
  rc=${PIPESTATUS[0]}
  echo "PICCMP module $m rc=$rc end $(date +%H:%M:%S)"
  RCS="$RCS$m=$rc,"
  echo "$RCS" > "$OUT/run-modules.txt"
done
VA=(--mode "$MODE" --out "$OUT" --since "$SINCE" --modules "$RCS" --pairs $PAIRS --standard "$STD" --build "$BUILD")
[ -n "$ALLOW" ] && VA+=(--allow-needs "$ALLOW")
"$PY" "$S/piccmp_verdict.py" "${VA[@]}" > "$OUT/verdict.txt" 2>&1
vrc=$?
if [ "$STD" = none ] || [ "${PICCMP_DRAWN_SHEETS:-0}" = 1 ]; then   # retired drawn-picture sheets, reference only
  "$PY" "$S/make_sheets.py" "$OUT/pairs-run.json" "$OUT/sheets" 2>&1 | "$PY" tools/agent_log.py "$LOGN"
fi
mkdir -p "$OUT/sheets"; cp -p "$OUT/VERDICT.md" "$OUT/sheets/VERDICT.md" 2>/dev/null
# gate file for the install step (picture_gate.sh): this deploy + mode, the exe's time, the verdict, the run folder
if [ "$STD" != none ]; then
  G="$STD/gate"; mkdir -p "$G"
  printf 'verdict=%s\nrc=%s\nout=%s\ndeploy=%s\nexe_mtime=%s\nwhen=%s\nline=%s\n' \
    "$(case $vrc in 0) echo PASS;; 3) echo PAUSE;; 4) echo NEW-STANDARD;; *) echo FAIL;; esac)" "$vrc" "$OUT" "$D" \
    "$(stat -c %Y "$D/app/gremlin_app.exe")" "$(date '+%Y-%m-%d %H:%M:%S')" "$(tail -1 "$OUT/verdict.txt")" \
    > "$G/$(basename "$D")-$MODE.txt"
fi
"$PY" tools/agent_log.py "$LOGN" < "$OUT/verdict.txt"
echo "PICCMP end $(date +%H:%M:%S) verdict rc=$vrc (0 PASS, 1 FAIL, 3 PAUSE, 4 NEW-STANDARD) report $OUT/VERDICT.md"
exit $vrc
