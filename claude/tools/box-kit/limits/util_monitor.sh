#!/usr/bin/env bash
# Build-load monitor for the box and its VM (Stacie 2026-12-24: the heavy-build limit is dynamic and mine to manage;
# "keep the heavy build work going ... it needs to stay steady"). Same shape as the PC lead's util_monitor.sh.
# Each loop measures for a full minute (1-s samples) on BOTH machines at once, keeps a 2-loop window, and moves each
# machine's limit (limits/<m>-limit.txt, 4..8) by one step. Only decisions are printed (each line is an event for main);
# every loop is appended to limits/util.csv.
D=/var/tmp/aibox-scratch/master/limits
K=/srv/ai/secrets/win11-build_ed25519
B64=$(cat "$D/vm-measure.b64")
CSV="$D/util.csv"
[ -f "$CSV" ] || echo "time,machine,builds,cpu_avg,min_free_gb,first_free_gb,last_free_gb,d_free_gb,limit" > "$CSV"
MIN=4; MAX=8
# Floors: VM guest free (Stacie: the VM can go to 2 GB, watch closely at 4 GB) and box MemAvailable (R-17: 12 GB).
VM_FLOOR=4; VM_BUILD=6; BOX_FLOOR=12; BOX_BUILD=6; D_STOP=15
declare -a VCPU VMIN BCPU BMIN
declare -A LAST
say() {  # key text: print at most once per 5 min per key (decisions that change the limit always print)
  local k=$1; shift; local n; n=$(date +%s)
  if [ -z "${LAST[$k]}" ] || [ $((n-${LAST[$k]})) -ge 300 ]; then LAST[$k]=$n; echo "$*"; fi
}
first=1

box_measure() {  # prints: cpu_avg min_free first_free last_free builds
  read -r _ u n s i w q sq st _ < /proc/stat; t1=$((u+n+s+i+w+q+sq+st)); i1=$((i+w))
  mn=999; f0=""; fl=""
  for _ in $(seq 60); do
    m=$(awk '/MemAvailable/{printf "%.2f",$2/1048576}' /proc/meminfo); [ -z "$f0" ] && f0=$m; fl=$m
    awk -v a="$m" -v b="$mn" 'BEGIN{exit !(a<b)}' && mn=$m
    sleep 1
  done
  read -r _ u n s i w q sq st _ < /proc/stat; t2=$((u+n+s+i+w+q+sq+st)); i2=$((i+w))
  cpu=$(awk -v t=$((t2-t1)) -v id=$((i2-i1)) 'BEGIN{printf "%.1f", (t>0)?100*(t-id)/t:0}')
  # heavy builds: cargo / cargo-xwin processes, not `cargo fmt`, not a cargo whose parent is cargo or cargo-clippy
  nb=0
  for p in $(pgrep -x cargo; pgrep -x cargo-xwin); do
    cl=$(tr '\0' ' ' < /proc/$p/cmdline 2>/dev/null); pp=$(awk '{print $4}' /proc/$p/stat 2>/dev/null)
    pn=$(cat /proc/$pp/comm 2>/dev/null)
    case " $cl " in *" fmt "*) continue;; esac
    case "$pn" in cargo|cargo-clippy|cargo-xwin) continue;; esac
    nb=$((nb+1))
  done
  echo "$cpu $mn $f0 $fl $nb"
}

decide() {  # machine builds cpu1 cpu2 min1 min2 first last floor build dfree
  local m=$1 nb=$2 c1=$3 c2=$4 n1=$5 n2=$6 f0=$7 fl=$8 floor=$9 bsz=${10} dfree=${11}
  local lf="$D/$m-limit.txt" lim; lim=$(cat "$lf" 2>/dev/null || echo $MIN)
  local avg; avg=$(awk -v a="$c1" -v b="$c2" 'BEGIN{printf "%.0f",(a+b)/2}')
  local low; low=$(awk -v a="$n1" -v b="$n2" 'BEGIN{print (a<b)?a:b}')
  local fall; fall=$(awk -v a="$f0" -v b="$fl" 'BEGIN{printf "%.1f",a-b}')
  local fast; fast=$(awk -v d="$fall" -v l="$fl" -v fl="$floor" 'BEGIN{print (d>=4 && l-2*d<fl)?1:0}')
  local now; now=$(date +%H:%M:%S)
  if awk -v l="$low" -v f="$floor" 'BEGIN{exit !(l<f)}'; then
    echo "$now $m OVER-LOADED: free memory ${low} GB is under the ${floor} GB floor (builds $nb, cpu ${avg}%). Start nothing; step a build back if it keeps falling."
    [ "$lim" -gt "$MIN" ] && echo $((lim-1)) > "$lf"; return
  fi
  if [ "$m" = vm ] && [ -n "$dfree" ] && awk -v d="$dfree" -v s="$D_STOP" 'BEGIN{exit !(d<s)}'; then
    echo "$now vm DISK: D: ${dfree} GB is under ${D_STOP} GB. Start nothing; delete finished jobs' target dirs."; return
  fi
  if [ "$m" = vm ] && [ -n "$dfree" ] && awk -v d="$dfree" 'BEGIN{exit !(d<20)}'; then
    say vm-disklow "$now vm DISK LOW: D: ${dfree} GB (under 20 GB). Delete finished jobs' target dirs."
  fi
  if [ "$avg" -gt 99 ] || [ "$fast" = 1 ]; then
    if [ "$lim" -gt "$MIN" ]; then echo $((lim-1)) > "$lf"; echo "$now $m LIMIT LOWERED to $((lim-1)): cpu ${avg}% / free ${low} GB / falling ${fall} GB a minute (builds $nb). Start nothing new until it rises."; fi
    return
  fi
  if [ "$nb" -ge "$lim" ] && [ "$avg" -lt 75 ] && awk -v l="$low" -v f="$floor" -v b="$bsz" 'BEGIN{exit !(l>=f+b)}'; then
    if [ "$lim" -lt "$MAX" ]; then echo $((lim+1)) > "$lf"; echo "$now $m LIMIT RAISED to $((lim+1)): builds $nb at the limit, cpu ${avg}%, lowest free ${low} GB. Start one more heavy job."; fi
    return
  fi
  if [ "$nb" -lt "$lim" ] && [ "$avg" -lt 70 ] && awk -v l="$low" -v f="$floor" -v b="$bsz" 'BEGIN{exit !(l>=f+b)}'; then
    say "$m-under" "$now $m UNDER-USED: builds $nb of limit $lim, cpu ${avg}%, lowest free ${low} GB. Start the next approved heavy job."
  fi
}

while true; do
  tmp=$(mktemp -p "$D"); (timeout 90 ssh -i "$K" -o BatchMode=yes -o LogLevel=ERROR builder@192.168.122.232 \
    "powershell -NoProfile -EncodedCommand $B64" 2>/dev/null | tr -d '\r' | grep -E '^[0-9.,]+ [0-9.,]+ [0-9.,]+ [0-9.,]+ [0-9]+ [0-9.,]+$' | tr -d ',' > "$tmp") &
  sp=$!
  read -r bc bmin bf0 bfl bnb <<< "$(box_measure)"
  wait $sp; read -r vc vmin vf0 vfl vnb vd < "$tmp"; rm -f "$tmp"
  t=$(date +%H:%M:%S)
  echo "$t,box,$bnb,$bc,$bmin,$bf0,$bfl,,$(cat $D/box-limit.txt)" >> "$CSV"
  [ -n "$vc" ] && echo "$t,vm,$vnb,$vc,$vmin,$vf0,$vfl,$vd,$(cat $D/vm-limit.txt)" >> "$CSV"
  echo "$bnb" > "$D/box-builds.txt"; [ -n "$vc" ] && echo "$vnb" > "$D/vm-builds.txt"
  BCPU=("${BCPU[@]: -1}" "$bc"); BMIN=("${BMIN[@]: -1}" "$bmin")
  [ -n "$vc" ] && { VCPU=("${VCPU[@]: -1}" "$vc"); VMIN=("${VMIN[@]: -1}" "$vmin"); }
  if [ ${#BCPU[@]} -ge 2 ]; then
    if [ "$first" = 1 ]; then
      echo "$t FIRST READINGS (2-min window): box builds $bnb, cpu ${BCPU[0]}%/${BCPU[1]}%, lowest free ${BMIN[0]}/${BMIN[1]} GB, limit $(cat $D/box-limit.txt) | vm builds ${vnb:-?}, cpu ${VCPU[0]:-?}%/${VCPU[1]:-?}%, lowest free ${VMIN[0]:-?}/${VMIN[1]:-?} GB, D: ${vd:-?} GB, limit $(cat $D/vm-limit.txt)"
      first=0
    fi
    decide box "$bnb" "${BCPU[0]}" "${BCPU[1]}" "${BMIN[0]}" "${BMIN[1]}" "$bf0" "$bfl" "$BOX_FLOOR" "$BOX_BUILD" ""
    [ ${#VCPU[@]} -ge 2 ] && decide vm "$vnb" "${VCPU[0]}" "${VCPU[1]}" "${VMIN[0]}" "${VMIN[1]}" "$vf0" "$vfl" "$VM_FLOOR" "$VM_BUILD" "$vd"
  fi
done
