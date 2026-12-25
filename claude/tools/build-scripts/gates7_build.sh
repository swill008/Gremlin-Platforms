#!/bin/bash
WT=/e/RustBuild/wt/pf9-gates7
echo "lead: gates7 release build + installer + post-build (no pictures) of $(git -C $WT rev-parse --short HEAD) $(date +%H:%M:%S)"
WT=$WT TD=E:/RustBuild/j3 bash /e/RustBuild/stage1-trial9-build.sh > /e/RustBuild/tmp/gates7-release.out 2>&1; tail -3 /e/RustBuild/tmp/gates7-release.out
if grep -q "BUILD FAILED" /e/RustBuild/tmp/gates7-release.out; then echo "RELEASE FAILED"; exit 3; fi
WT=$WT TD=E:/RustBuild/j3 bash /e/RustBuild/stage1-inst-t9.sh > /e/RustBuild/tmp/gates7-inst.out 2>&1; grep -E "manifest check exit|Successful compile|trial9-.*\.exe$|== END" /e/RustBuild/tmp/gates7-inst.out | tail -5
echo "== INSTALLER READY $(date +%H:%M:%S)"
WT=$WT bash /e/Claude/claude/s/386170182178/scratchpad/postbuild-s1-trial9.sh --only 1,2,3,4,5,6,8 > /e/Claude/claude/s/919146358888/scratchpad/postbuild_gates7.out 2>&1; echo "postbuild rc=$?"
grep -E "^  [a-z_0-9-]+ +[0-9]+ |[0-9]+ failed, [0-9]+ passed.* in |POSTBUILD summary" /e/Claude/claude/s/919146358888/scratchpad/postbuild_gates7.out | tail -12
echo "GATES4 BUILD END $(date +%H:%M:%S)"
