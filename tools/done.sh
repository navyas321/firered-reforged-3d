#!/bin/bash
# Every *.done and *.time file under a folder with its file time and its first line (R5: a tool, no PR).
#   bash tools/done.sh <folder>      (one level of folders below it too)
D=${1:?a folder}
[ -d "$D" ] || { echo "no folder $D"; exit 2; }
out=""
for f in "$D"/*.done "$D"/*.time "$D"/*/*.done "$D"/*/*.time; do
  [ -f "$f" ] || continue
  out+="$(date -r "$f" '+%m-%d %H:%M')  ${f#$D/}  $(head -n1 "$f" | cut -c1-100)"$'\n'
done
if [ -z "$out" ]; then echo "no .done or .time files under $D"; else printf '%s' "$out" | sort; fi
