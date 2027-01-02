#!/bin/sh
# What WINMAC_RAYS_QUALITY turns into (rays.sh), without starting anything.
set -eu
root="$(cd "$(dirname "$0")/../../.." && pwd)"
says() { # <switches set before> -> what rays.sh leaves
  env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin WINMAC_MTL4_RT_M3=2 $1 sh -c '
    d() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }
    . "$0/tools/macos/rays.sh" 2>/dev/null
    echo "${WINMAC_MTL4_RT_M3:--} ${WINMAC_RAYS_MIN_SIZE:--} ${WINMAC_MTL4_RT_M3_REFIT_EVERY:--} ${WINMAC_RAYS_NEAR_BOUNCE:--} ${WINMAC_RT_FILL:--} ${WINMAC_AMBIENT_LEFT:--}${WINMAC_RAY_EMPTY_PROGRAMS:+ bounce}"' "$root"
}
check() { got=$(says "$1"); [ "$got" = "$2" ] || { echo "rays-quality.sh: '$1' gave '$got', not '$2'" >&2; exit 1; }; }
check "" "2 - - - - -"
check WINMAC_RAYS_QUALITY=100 "2 0.50 2 - - -"
check WINMAC_RAYS_QUALITY=95 "2 0.66 2 - - -"
check WINMAC_RAYS_QUALITY=75 "2 1.33 2 1 - -"
check WINMAC_RAYS_QUALITY=70 "2 1.50 2 1 - -"
check WINMAC_RAYS_QUALITY=50 "2 3.75 4 1 1 3"
check WINMAC_RAYS_QUALITY=25 "2 6.56 4 1 1 3"
check WINMAC_RAYS_QUALITY=20 "2 7.12 4 1 1 3 bounce"
check WINMAC_RAYS_QUALITY=10 "2 8.25 4 1 1 3 bounce"
check WINMAC_RAYS_QUALITY=5 "- - - - - 1.5"
check "WINMAC_RAYS_QUALITY=9 WINMAC_RAYS_INDOORS=3" "- - - - - 1.5"
check WINMAC_RAYS_INDOORS=4 "- - - - - 1.5"
for bad in 0 4 101 1000 x 7x ""; do check "WINMAC_RAYS_QUALITY=$bad" "2 - - - - -"; done
check "WINMAC_RAYS_QUALITY=50 WINMAC_RAYS_MIN_SIZE=0" "2 0 4 1 1 3"
new() { env -i PATH=/usr/bin:/bin $1 sh -c 'd() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }; . "$0/tools/macos/rays.sh" 2>/dev/null; echo "${WINMAC_REFLECT_NEW:--}"' "$root"; }
[ "$(new "") $(new WINMAC_REFLECT_MOST=80) $(new "WINMAC_REFLECT_MOST=80 WINMAC_REFLECT_NEW=2")" = "- 1 2" ] || { echo "rays-quality.sh: a reflection cap does not reach new pixels" >&2; exit 1; }
line() { env -i PATH=/usr/bin:/bin $1 sh -c 'd() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }; . "$0/tools/macos/rays.sh" 2>/dev/null; echo "${WINMAC_FSR4_MTL4_INLINE:--}"' "$root"; }
[ "$(line "") $(line WINMAC_MTL4_RT_M3=2) $(line "WINMAC_MTL4_RT_M3=2 WINMAC_FSR4_MTL4_INLINE=1") $(line "WINMAC_MTL4_RT_M3=2 WINMAC_RAYS_QUALITY=5")" = "- 0 1 -" ] || { echo "rays-quality.sh: FSR 4 on the wrong queue" >&2; exit 1; }
rooms() { env -i PATH=/usr/bin:/bin WINMAC_MTL4_RT_M3=2 $1 sh -c 'd() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }; . "$0/tools/macos/rays.sh" 2>/dev/null; echo "${WINMAC_AMBIENT:--}${WINMAC_AMBIENT_LEFT:--}${WINMAC_RT_FILL:--}${WINMAC_ALPHA_LIGHT:--}"' "$root"; }
[ "$(rooms "") $(rooms WINMAC_RAYS_INDOORS=1) $(rooms WINMAC_RAYS_INDOORS=2) $(rooms "WINMAC_RAYS_INDOORS=1 WINMAC_RAYS_QUALITY=50")" = "---- estimate3-0 estimate3-0 estimate310" ] || { echo "rays-quality.sh: rays only indoors have no light outdoors" >&2; exit 1; }
light() { env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin WINMAC_RAYS_INDOORS=3 $1 sh -c 'd() { eval "[ -n \"\${$1+x}\" ]" || export "$1=$2"; }; . "$0/tools/macos/rays.sh" 2>/dev/null; echo "$WINMAC_RAYS_INDOORS $((WINMAC_METAL_RT_POSITIONS_MB < 2)) ${WINMAC_AMBIENT_FILL:--}"' "$root"; }
[ "$(light WINMAC_RAYS_QUALITY=9) $(light WINMAC_RAYS_QUALITY=10)" = "4 1 - 3 0 0.9" ] || { echo "rays-quality.sh: light rays keep a scene, or rooms the sky" >&2; exit 1; }
echo "rays-quality.sh passed"
