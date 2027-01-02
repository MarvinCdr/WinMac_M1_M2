# Ray-traced lighting on the Mac GPU's ray-tracing hardware. The title's own ray programs trace by their
# translation (WINMAC_RAY_QUERIES, crates/winmac-gpu/src/mac_switches.rs): no shader files are needed. A folder
# of replacement shaders of your own is taken with WINMAC_SHADERS_DIR=<folder> (shaders/replace/README.md).
# Not run by itself: play-main-mac.sh reads it first, on the native Metal backend (WINMAC_GPU=metal, as
# repro-native.sh and play-logged.sh start it), with RAYS=1 or RAYS=hybrid, or when a folder is given, unless RAYS=0.
# It uses play-main-mac.sh's d() and arguments. Any switch set before the launcher wins.
# The mixed, far-field screen-probe pass needs the title's BVH and its
# address views. Metal builds the other representation alongside it.
if [ "${RAYS:-}" = hybrid ]; then
  d WINMAC_BVH_BUILDER 1
  d WINMAC_STRUCTURE_VIEWS 1
  d WINMAC_BVH_BRANCH 3
  d WINMAC_METAL_RT 1
  case "$WINMAC_METAL_RT/$WINMAC_STRUCTURE_VIEWS/$WINMAC_BVH_BUILDER" in
    1/1/1|1/1/keep) ;;
    *) echo 'RAYS=hybrid requires both BVH builders and structure views. Unset WINMAC_METAL_RT, WINMAC_BVH_BUILDER and WINMAC_STRUCTURE_VIEWS.' >&2
       exit 1 ;;
  esac
else
  d WINMAC_METAL_RT only
fi
# WINMAC_RAY_EMPTY_PROGRAMS stays unset. On 22 Dec 2026 it held the world radiance cache's second tier
# (b58eb3ca6ee46427), which is faster, but rays that miss see the sky: indoors by day people glowed white and rooms
# went dark (parking garage, 15:00, Apple family 10, M5 Pro).
d WINMAC_METAL_RT_FREE 1
d WINMAC_METAL_RT_REFIT 1
d WINMAC_METAL_RT_COPY 1
d WINMAC_METAL_RT_COMPACT 1
d WINMAC_METAL_RT_ORDERED 1
# The positions' pool: 512 MiB on Macs with 24 GB or more, 256 MiB below. At full crowd, traffic and draw scale a
# city drive peaked at 276 MiB (#250, M4 Max 36 GB): 256 refused 141 copies, frames took 106-261 ms for minutes and
# interiors went black on return; 512 refused none. The Series X profile also passes 256 (#230, ~360 MiB peak).
# With no scene (WINMAC_RAYS_QUALITY under 10, WINMAC_RAYS_INDOORS=4) nothing is copied there.
case "${WINMAC_RAYS_QUALITY:-}" in [5-9]) export WINMAC_RAYS_INDOORS=4 ;; esac
if [ "${WINMAC_RAYS_INDOORS:-}" = 4 ]; then
  d WINMAC_METAL_RT_POSITIONS_MB 1
elif [ "$(sysctl -n hw.memsize 2> /dev/null || echo 0)" -ge 25769803776 ]; then
  d WINMAC_METAL_RT_POSITIONS_MB 512
else
  d WINMAC_METAL_RT_POSITIONS_MB 256
fi
# Replacements are taken only from a folder you give: WINMAC_SHADERS_DIR=<folder of sources>, which the build
# compiles (apps/winmac/build.rs; build again after changing it). Every program with a tracing replacement there
# (each <hash>.compute.views, in the folder or its rt/) is taken, or, with RAYS_PLUS=1, every replacement there.
# WINMAC_SHADER_REPLACE=<hash>[,<hash>...] set before the launcher names them yourself (needed with a folder of
# compiled shaders, WINMAC_SHADER_REPLACE_DIR). A program with a replacement taken runs it; every other ray
# program traces by its translation.
replace_dir="${WINMAC_SHADERS_DIR:-}"
picked=$(
  [ -n "$replace_dir" ] || exit 0
  for source in "$replace_dir"/*.compute.views "$replace_dir"/rt/*.compute.views; do
    [ -f "$source" ] || continue
    name=${source##*/}
    printf '%s\n' "${name%%.*}"
  done
  if [ "${RAYS_PLUS:-}" = 1 ]; then
    for source in "$replace_dir"/*.hlsl "$replace_dir"/rt/*.hlsl; do
      [ -f "$source" ] || continue
      name=${source##*/}
      printf '%s\n' "${name%%.*}"
    done
  fi
)
# Apply after both discovery paths so RAYS_PLUS cannot add the probe back.
if [ "${RAYS:-}" = hybrid ]; then
  picked=$(printf '%s\n' "$picked" | sed '/^f22a76fcb967ee59$/d')
fi
picked=$(printf '%s\n' "$picked" | sort -u | paste -sd, -)
# Eight more compute programs that do not trace are taken too where the folder holds a replacement for them.
if [ "${RAYS_PLUS:-}" != 1 ] && [ -n "$picked" ]; then
  for more in 34fb51b8a0312e82 2dc364df5d3278b8 940c2635dc1312f4 f0c91b4d2578f5bf 0908c3a85098c08c a25ed0e3d4d521ba eae3498e6553afa8 b1317a69b11072be; do
    [ -f "$replace_dir/$more.compute.hlsl" ] && picked="$picked,$more"
  done
fi
[ -n "$picked" ] && d WINMAC_SHADER_REPLACE "$picked"
# The title's ray programs as host ray queries. Not for RAYS=hybrid, where one pass walks the title's own structure
# and the rest need replacements. WINMAC_RAY_QUERIES=0 set before the launcher leaves tracing to replacements alone.
if [ "${RAYS:-}" != hybrid ]; then
  d WINMAC_RAY_QUERIES 1
fi
# With the console's structure builder not called, tracing counts as held back, so the launcher's WINMAC_RAY_SKIP
# (default activate,shadow) would leave out the screen probes' ray choice in every frame; 0 runs it. And the two
# stand-ins for rays that never hit are off: WINMAC_AMBIENT (an even fill light) and WINMAC_ALPHA_LIGHT (clears the
# fog and glass light volume). WINMAC_AMBIENT=estimate WINMAC_ALPHA_LIGHT=0 put the launcher's back.
d WINMAC_RAY_SKIP 0
# WINMAC_REFLECT_MOST=<thousands of rays> (opt-in, any ray mode): pixels that just came on screen go round the cap unless they follow the budget too.
if [ -n "${WINMAC_REFLECT_MOST:-}" ]; then d WINMAC_REFLECT_NEW 1; fi
# WINMAC_RAYS_QUALITY=<5-100> (opt-in, for M1 and M2 with WINMAC_MTL4_RT_M3): how much of the scene rays get, as one number.
# Unset, rays run in full. At 100, meant to look as good as that, objects under half a metre are left out of what rays meet and
# what bends is brought up to date every second time. The size grows as the number falls (1.5 m at 70, so people stay in down to
# there, 3.75 m at 50, 8.25 m at 10; past 10 m walls go and rays see the sky), and from 55 down what bends is brought up to date every fourth time; from 75 down bounced
# light leaves out the far world; from 50 down light that rays bring in is held to three times the picture's estimate, for a
# room that lost a wall; from 20 down bounced light is that estimate alone (its rays meet nothing) and reflections, glass and the
# sun's shadows keep the scene; under 10 no scene is built: WINMAC_RAYS_INDOORS=4. A switch set by
# itself wins.
rays_quality="${WINMAC_RAYS_QUALITY:-}"
case "$rays_quality" in
  ""|[5-9]|[1-9][0-9]|100) ;;
  *) echo "WINMAC_RAYS_QUALITY=$rays_quality is not a number from 5 to 100: rays run in full." >&2
     rays_quality= ;;
esac
if [ -n "$rays_quality" ]; then
  if [ "$rays_quality" -lt 10 ]; then
    unset WINMAC_MTL4_RT_M3
  else
    if [ "$rays_quality" -ge 70 ]; then rays_cm=$((50 + (100 - rays_quality) * 100 / 30)); else rays_cm=$((150 + (70 - rays_quality) * 45 / 4)); fi
    d WINMAC_RAYS_MIN_SIZE "$(printf '%d.%02d' $((rays_cm / 100)) $((rays_cm % 100)))"
    if [ "$rays_quality" -ge 60 ]; then d WINMAC_MTL4_RT_M3_REFIT_EVERY 2; else d WINMAC_MTL4_RT_M3_REFIT_EVERY 4; fi
    if [ "$rays_quality" -le 75 ]; then d WINMAC_RAYS_NEAR_BOUNCE 1; fi
    # The irradiance cache's gather and its shadows, and the primary probes. Without WINMAC_RT_FILL's hold this darkens rooms (above).
    if [ "$rays_quality" -le 20 ]; then d WINMAC_RAY_EMPTY_PROGRAMS b58eb3ca6ee46427,f607780aa8e502d0,3592426e3e9142d8; fi
  fi
  if [ "$rays_quality" -le 50 ] && [ "$rays_quality" -ge 10 ]; then
    d WINMAC_RT_FILL 1
    d WINMAC_AMBIENT_LEFT 3
    d WINMAC_AMBIENT_SETTLE 1500,50
  fi
fi
# With the scene built for rays on the Metal 3 queue, FSR 4 runs there too (same picture): with it in line on the Metal 4 queue
# the GPU failed as the world appeared in 3 of 20 starts on an M2 Pro, against 2 of 76 (cause not known).
case "${WINMAC_MTL4_RT_M3:-}" in 1|2) d WINMAC_FSR4_MTL4_INLINE 0 ;; esac
# WINMAC_RT_FILL=1 (local, opt-in): keep the screen estimate on with rays, as a cap: what the title's resolve left
# counts up to WINMAC_AMBIENT_LEFT times the estimate (1.5), reflections held to WINMAC_AMBIENT_REFLECT of the light
# around (0.5). On an M1/M2 without WINMAC_MTL4_RT_M3 the rays hit nothing and indoor light is the sky's: the cap
# brings rooms back to their own light. The launcher drops WINMAC_AMBIENT with Hardware rays, so this has its own name.
# WINMAC_RAYS_INDOORS=1|2|3 (opt-in; 2: fewer still on foot; 3: only the stored light's rays stop, no estimate): rays run only while the camera is in a room (crates/winmac-gpu/src/rays_indoors.rs), and
# outdoors the same estimate takes their place, with up to WINMAC_AMBIENT_LEFT times as much of the title's own open sky (without
# it the streets look as with no rays). The title blends that over frames, and it is dark where a car stood in the last ones:
# WINMAC_AMBIENT_FILL gives those places what surfaces that face the same way have. The light volume of smoke, fog and
# glass is cleared there, as with no rays: rays that miss fill it with open sky, and smoke in the shade was white.
case "${WINMAC_RAYS_INDOORS:-0}" in
  # No scene: the streets have the title's own light with the whole sky, rooms the estimate alone, which holds that sky back.
  4) unset WINMAC_MTL4_RT_M3; export WINMAC_AMBIENT=estimate; d WINMAC_ALPHA_LIGHT 0
    d WINMAC_AMBIENT_LEFT 1.5; d WINMAC_AMBIENT_REFLECT 0.5; d WINMAC_AMBIENT_SETTLE 1500,50 ;;
  1|2|3) export WINMAC_AMBIENT=estimate; d WINMAC_ALPHA_LIGHT 0
    d WINMAC_AMBIENT_LEFT 3; d WINMAC_AMBIENT_FILL 0.9; d WINMAC_AMBIENT_SETTLE 1500,50 ;;
esac
if [ "${WINMAC_RT_FILL:-0}" = 1 ]; then
  export WINMAC_AMBIENT=estimate
  d WINMAC_AMBIENT_LEFT 1.5
  d WINMAC_AMBIENT_REFLECT 0.5
fi
d WINMAC_AMBIENT ''
d WINMAC_ALPHA_LIGHT ''
