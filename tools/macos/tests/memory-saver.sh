#!/bin/sh
# What WINMAC_MEMORY_SAVER turns into (memory-saver.sh), without starting anything.
set -eu
root="$(cd "$(dirname "$0")/../../.." && pwd)"
check() { # <switches set before> <governor, texture cap, crowds, traffic, draw distance after>
  got=$(env -i PATH=/usr/bin:/bin $1 sh -euc '
    d() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }
    . "$0/tools/macos/memory-saver.sh" 2>/dev/null
    echo "${WINMAC_METAL_GOVERNOR:--} ${WINMAC_METAL_MAX_TEX_DIM:--} ${WINMAC_CROWD_DENSITY:--} ${WINMAC_TRAFFIC_DENSITY:--} ${WINMAC_DRAW_SCALE:--}"' "$root")
  [ "$got" = "$2" ] || { echo "memory-saver.sh: '$1' gave '$got', not '$2'" >&2; exit 1; }
}
check "" "- - - - -"
check WINMAC_METAL_GOVERNOR=0 "0 - - - -"
check "WINMAC_MEMORY_SAVER=0 WINMAC_CROWD_DENSITY=1" "- - 1 - -"
check WINMAC_MEMORY_SAVER=more "- - - - -"
check "WINMAC_MEMORY_SAVER=balanced WINMAC_METAL_GOVERNOR=0 WINMAC_DRAW_SCALE=0.7" "1 1024 - - 0.7"
check WINMAC_MEMORY_SAVER=fps "1 512 0.25 0.25 0.5"
check "WINMAC_MEMORY_SAVER=fps WINMAC_CROWD_DENSITY=0.1 WINMAC_TRAFFIC_DENSITY=1 WINMAC_DRAW_SCALE= WINMAC_METAL_MAX_TEX_DIM=256" "1 256 0.1 0.25 0.5"
# The game's start reads it before its own defaults.
awk '/memory-saver.sh/ { seen = 1 } /^d WINMAC_CROWD_DENSITY/ { exit !seen }' "$root/tools/macos/play-main-mac.sh" || { echo "memory-saver.sh: play-main-mac.sh reads it too late" >&2; exit 1; }
echo "memory-saver.sh passed"
