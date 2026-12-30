# WINMAC_LIGHT_SHADERS=1 (off unless set; for M1 and M2), read by play-main-mac.sh before its defaults (d): the ways of
# translating the title's shaders that leave less work in them, as one switch. Compiled for an M2 Pro the reflections'
# program is 13 % smaller, glass 9 %, bounced light 7 % (sizes, not milliseconds). Changing it translates the shaders again.
# A switch set by itself wins. Not here: WINMAC_JOIN_READS, which needs WINMAC_METAL_BOUNDS=0, for 0.2 % more.
if [ "${WINMAC_LIGHT_SHADERS:-0}" = 1 ]; then
  d WINMAC_SHADER_CLEAN_PASSES 479; d WINMAC_RAY_QUERY_OPT 1; d WINMAC_NO_LOOP_DISCARD 1
  d WINMAC_COUNTED_LOOPS 1;         d WINMAC_FIRST_LANE 1;    d WINMAC_TYPED_FUSE 1; d WINMAC_LAZY_MAT_SINK 2
fi
