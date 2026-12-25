# Trial 9: package the final trial 9 branch from TD/release and make the installer (no install).
WT=${WT:-/e/RustBuild/wt/pf9-t9final}; TD=${TD:-E:/RustBuild/j3}
source /e/RustBuild/j3env.sh
cd "$WT" || exit 9
PY=/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
H=$(git rev-parse --short HEAD)
mkdir -p installer/drivers && cp -n /e/Users/Stacie/Documents/GitHub/Gremlin-Platforms/installer/drivers/*.exe installer/drivers/
echo "== package $H $(date +%H:%M)"
"$PY" tools/package_native.py --out dist/gremlin_platforms --skip-cargo --release-dir $TD/release --python-cache /e/Users/Stacie/Documents/GitHub/Gremlin-Platforms/build/python-embed --pdb-dir E:/RustBuild/stage1-pdb 2>&1 | tail -4
echo "== manifest check (ci.yml package job) $(date +%H:%M)"
GREMLIN_PACKAGE_DIR="$(cygpath -w "$PWD/dist/gremlin_platforms")" "$PY" -m pytest --noconftest test/unit/test_package_manifest.py -q -p no:cacheprovider -v 2>&1 | tail -15; echo "manifest check exit ${PIPESTATUS[0]}"
echo "== installer $(date +%H:%M)"
powershell -NoProfile -ExecutionPolicy Bypass -File installer/build_installer.ps1 2>&1 | tail -4
mkdir -p /e/RustBuild/installers/trial9
for f in dist/*Setup*.exe; do b=$(basename "$f" .exe); cp "$f" "/e/RustBuild/installers/trial9/${b}-trial9-$H.exe"; done
ls -la /e/RustBuild/installers/trial9/; sha256sum /e/RustBuild/installers/trial9/*.exe
echo "== END $(date +%H:%M)"
# Picture gate (question 50 a, the user "agreed" ~18:40): the installer may be built, but the INSTALL waits until this says PASS.
# PAUSE / NEW-STANDARD = show the user the side-by-sides or contact sheets first; accept/reject with pictures/piccmp_standard.py.
echo "== picture gate $(date +%H:%M)"
bash /e/Claude/claude/s/386170182178/scratchpad/pictures/picture_gate.sh "${DEPLOY:-E:/RustBuild/stage1-trial9-deploy}" tour stage1 \
  && echo "PICTURE GATE: PASS - install may go ahead on the user's word" \
  || echo "PICTURE GATE: NOT PASSED - do NOT install; the user looks at the pictures first"
