#!/usr/bin/env bash
# Writes /srv/ai/z/projects/program-plugins/review/box-load.md for the PC lead (asked 2026-12-24 ~15:25):
# one line per helper (from limits/helpers.tsv, kept by The box) + the latest box/VM build counts and free space (util.csv).
D=/var/tmp/aibox-scratch/master/limits; OUT=/srv/ai/z/projects/program-plugins/review/box-load.md
box=$(awk -F, '$2=="box"{l=$0} END{print l}' $D/util.csv); vm=$(awk -F, '$2=="vm"{l=$0} END{print l}' $D/util.csv)
n=$(grep -c . $D/helpers.tsv)
{
echo "# The box: load (updated $(date '+%-I:%M %p') Central; written by The box)"
echo
echo "Helpers: $n of 14 running."
echo
echo "| Helper | Job | State |"
echo "|---|---|---|"
awk -F'\t' 'NF{printf "| %s | %s | %s |\n",$1,$2,$3}' $D/helpers.tsv
echo
echo "| Machine | Heavy builds / limit | CPU avg | Lowest free memory | Disk free | Sampled |"
echo "|---|---|---|---|---|---|"
echo "$box" | awk -F, -v lim="$(cat $D/box-limit.txt)" -v df="$(df -BG --output=avail / | tail -1 | tr -dc 0-9)" '{printf "| box | %s / %s | %s%% | %s GB | / %s GB | %s |\n",$3,lim,$4,$5,df,$1}'
echo "$vm" | awk -F, -v lim="$(cat $D/vm-limit.txt)" '{printf "| VM | %s / %s | %s%% | %s GB | D: %s GB | %s |\n",$3,lim,$4,$5,$8,$1}'
[ -f $D/vm-quiet.flag ] && echo && echo "VM held QUIET for: $(cat $D/vm-quiet.flag)"
echo
echo "Room: $((14-n)) helper slots free; build slots = limit - builds above."
} > "$OUT"
