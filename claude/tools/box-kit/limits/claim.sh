#!/usr/bin/env bash
# Claim a heavy-build slot before starting a cargo build/check/clippy/test.
# Usage: bash /var/tmp/aibox-scratch/master/limits/claim.sh vm|box <your-name>
# Exit 0 = go (a claim is recorded for 3 min, until the monitor's own count sees your build);
# exit 1 = no room now (wait for a free slot, then run it again).
# Why: helpers that read the count file at the same moment all saw room and started together
# (2026-12-24 10:54: VM 7 builds against a limit of 4). The lock makes the check-and-claim one step.
set -u
side=${1:?vm or box}; who=${2:?your name}
D=/var/tmp/aibox-scratch/master/limits
mkdir -p "$D/claims/$side"
exec 9>"$D/claims/$side.lock"
flock 9
now=$(date +%s)
for f in "$D/claims/$side"/*; do
  [ -e "$f" ] || continue
  [ $((now - $(stat -c %Y "$f"))) -gt 180 ] && rm -f -- "$f"
done
lim=$(cat "$D/$side-limit.txt" 2>/dev/null || echo 4)
# Quiet VM (timing-sensitive runs): while limits/vm-quiet.flag exists, refuse every VM claim except from the
# name written in the flag file (the run that asked for quiet).
if [ "$side" = vm ] && [ -f "$D/vm-quiet.flag" ] && [ "$(cat "$D/vm-quiet.flag")" != "$who" ]; then echo "WAIT: the VM is quiet for $(cat "$D/vm-quiet.flag") (a timing-sensitive run); retry later"; exit 1; fi
# VM disk guard (13:20, the lead: "don't start a new build that would take D: under 20 GB"): refuse a VM claim while the
# last measured D: free (util.csv, vm row, d_free_gb) is under 22 GB.
if [ "$side" = vm ]; then
  dfree=$(awk -F, '$2=="vm"{d=$8} END{print d+0}' "$D/util.csv")
  if awk -v d="$dfree" 'BEGIN{exit !(d>0 && d<22)}'; then echo "WAIT: vm D: free ${dfree} GB is under 22 GB (disk guard); tell main if this lasts"; exit 1; fi
fi
cnt=$(cat "$D/$side-builds.txt" 2>/dev/null || echo 0)
# A claim counts as pending until the build count has had time to see its build: claims made after the count
# file was written, or up to 20 s before it (a build starts seconds after GO; the count is taken when the file
# is written). Fix 15:56: the earlier "90 s whatever the count" counted running builds twice and starved helpers.
cf=$(stat -c %Y "$D/$side-builds.txt" 2>/dev/null || echo 0)
pending=0
for f in "$D/claims/$side"/*; do
  [ -e "$f" ] || continue
  [ "$(stat -c %Y "$f")" -ge $((cf - 20)) ] && pending=$((pending + 1))
done
if [ $((cnt + pending)) -lt "$lim" ]; then
  echo "$who $(date +%H:%M:%S)" > "$D/claims/$side/$who.$now"
  echo "GO: $side builds $cnt + $pending just claimed, limit $lim"
  exit 0
fi
echo "WAIT: $side builds $cnt + $pending just claimed, limit $lim"
exit 1
