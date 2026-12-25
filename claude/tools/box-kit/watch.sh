#!/usr/bin/env bash
# Box stability watch (Stacie 2026-12-23 ~6:50 PM: "the vm can go to 2gb before its an issue, the box I would keep a very close eye at 4gb.").
# normal: a line every 30 s; wakes the master (exits) when available memory drops under 8 GB (early warning).
# low (under 8 GB): a line every 5 s plus top users; exits when back to 8 GB or more, or when it drops under 4 GB.
# close (under 4 GB): a line every 5 s plus top users; exits when back to 4 GB or more.
L=/var/tmp/aibox-scratch/master/stability.log
mode=${1:-normal}
while true; do
  a=$(awk '/MemAvailable/{printf "%.1f",$2/1048576}' /proc/meminfo); l=$(cut -d' ' -f1 /proc/loadavg)
  s=$(awk '/SwapTotal/{t=$2}/SwapFree/{f=$2}END{printf "%.1f",(t-f)/1048576}' /proc/meminfo)
  u8=$(awk -v a="$a" 'BEGIN{print (a<8)?1:0}'); u4=$(awk -v a="$a" 'BEGIN{print (a<4)?1:0}')
  echo "$(date +%T) avail=${a}G load=$l swap=${s}G mode=$mode" >> $L
  top() { ps -eo pid,rss,comm --sort=-rss | sed -n 2,4p | awk -v t="$(date +%T)" '{printf "%s   top %s %.1fG %s\n",t,$1,$2/1048576,$3}' >> $L; }
  case $mode in
    normal) if [ "$u8" = 1 ]; then echo "LOW(<8G) $(date +%T) avail=${a}G load=$l swap=${s}G"; ps -eo pid,rss,comm --sort=-rss | head -6; exit 0; fi; sleep 30;;
    low) top; if [ "$u4" = 1 ]; then echo "CLOSE(<4G) $(date +%T) avail=${a}G"; exit 0; fi
         if [ "$u8" = 0 ]; then echo "RECOVERED(>=8G) $(date +%T) avail=${a}G"; exit 0; fi; sleep 5;;
    close) top; if [ "$u4" = 0 ]; then echo "BACK(>=4G) $(date +%T) avail=${a}G"; exit 0; fi; sleep 5;;
  esac
done
