# WINMAC_MEMORY_SAVER=balanced|fps (off unless set; for Macs with 16 GB), read by play-main-mac.sh before its defaults (d).
# After how Florida Driving Sim holds back on these Macs (NOTICE). `balanced` keeps the world and the lighting as chosen:
# streamed textures hold no level over 1024 texels, unused ones are let go, and caches are small. `fps` goes further: 512
# texels, at most a quarter of the crowds and traffic, at most half the draw distance. Neither changes ray tracing.
# It wins over WINMAC_METAL_GOVERNOR=0, which shared 16 GB configs carry; the other switches set by hand win over it.
case "${WINMAC_MEMORY_SAVER:-0}" in
  0) ;;
  balanced|fps)
    export WINMAC_METAL_GOVERNOR=1
    d WINMAC_METAL_GOVERNOR_RESIDENT 1
    d WINMAC_KEPT_MIPS_MB 320;         d WINMAC_DSTORAGE_MEMCACHE_MB 128
    d WINMAC_SPILL_SHADERS 1;          d WINMAC_LEAN_SHADERS 1
    d WINMAC_IDLE_TEXTURE_MEMORY 60;   d WINMAC_METAL_SLOT_TRIM 60
    if [ "$WINMAC_MEMORY_SAVER" = fps ]; then
      d WINMAC_METAL_MAX_TEX_DIM 512
      at_most() { export "$1=$(awk -v now="$(printenv "$1")" -v most="$2" 'BEGIN { print (now == "" || now + 0 > most + 0) ? most : now }')"; }
      at_most WINMAC_CROWD_DENSITY 0.25; at_most WINMAC_TRAFFIC_DENSITY 0.25; at_most WINMAC_DRAW_SCALE 0.5
    else
      d WINMAC_METAL_MAX_TEX_DIM 1024
    fi
    echo "memory saver: $WINMAC_MEMORY_SAVER (textures up to $WINMAC_METAL_MAX_TEX_DIM, crowds ${WINMAC_CROWD_DENSITY:-default}, traffic ${WINMAC_TRAFFIC_DENSITY:-default}, draw distance ${WINMAC_DRAW_SCALE:-default})" >&2 ;;
  *) echo "WINMAC_MEMORY_SAVER=$WINMAC_MEMORY_SAVER is not balanced or fps: it does nothing." >&2 ;;
esac
