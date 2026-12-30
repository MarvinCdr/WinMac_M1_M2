#!/bin/sh
# What WINMAC_LIGHT_SHADERS turns into (light-shaders.sh), without starting anything.
set -eu
root="$(cd "$(dirname "$0")/../../.." && pwd)"
check() { # <switches set before> <clean passes, ray queries, loop discards after>
  got=$(env -i PATH=/usr/bin:/bin $1 sh -euc '
    d() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }
    . "$0/tools/macos/light-shaders.sh"
    echo "${WINMAC_SHADER_CLEAN_PASSES:--} ${WINMAC_RAY_QUERY_OPT:--} ${WINMAC_NO_LOOP_DISCARD:--}"' "$root")
  [ "$got" = "$2" ] || { echo "light-shaders.sh: '$1' gave '$got', not '$2'" >&2; exit 1; }
}
check "" "- - -"
check "WINMAC_LIGHT_SHADERS=0 WINMAC_SHADER_CLEAN_PASSES=223" "223 - -"
check WINMAC_LIGHT_SHADERS=1 "479 1 1"
check "WINMAC_LIGHT_SHADERS=1 WINMAC_SHADER_CLEAN_PASSES=223 WINMAC_NO_LOOP_DISCARD=0" "223 1 0"
# The game's start reads it before its own defaults.
awk '/light-shaders.sh/ { seen = 1 } /d WINMAC_SHADER_CLEAN_PASSES/ { exit !seen }' "$root/tools/macos/play-main-mac.sh" || { echo "light-shaders.sh: play-main-mac.sh reads it too late" >&2; exit 1; }
echo "light-shaders.sh passed"
