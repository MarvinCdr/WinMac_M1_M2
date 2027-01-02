#!/bin/sh
# The second queue for ray tracing structures is on with hardware rays, from Apple family 9 on; what ray programs start behind and
# the turns of the command buffers with them on family 9 only. A value set by hand wins. Runs the launcher without Wine, with a stand-in GPU probe.
set -eu
cd "$(dirname "$0")/../../.."
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/tools/macos" "$dir/target/metal"
cp tools/macos/play-main-mac.sh tools/macos/memory-saver.sh tools/macos/light-shaders.sh tools/macos/rays.sh "$dir/tools/macos/"
cat > "$dir/tools/macos/winmac.sh" <<'STUB'
#!/bin/sh
echo "${WINMAC_MTL4_RT_QUEUE-u} ${WINMAC_MTL4_TURNS-u} ${WINMAC_MTL4_RAY_START-u} ${WINMAC_MTL4_RAY_START_AFTER_ERROR-u}"
STUB
cat > "$dir/target/metal/gpu-family" <<'STUB'
#!/bin/sh
[ -n "$TEST_FAMILY" ] || exit 1
echo "$TEST_FAMILY"
STUB
chmod +x "$dir/tools/macos/winmac.sh" "$dir/target/metal/gpu-family"
launch() { # family, then the environment
    family=$1; shift
    env -i PATH="$PATH" TEST_FAMILY="$family" WINMAC_GPU=metal "$@" \
        sh "$dir/tools/macos/play-main-mac.sh" test.exe --console series-s
}
want() { # what, then launch's arguments
    want=$1; shift
    got=$(launch "$@")
    [ "$got" = "$want" ] || { echo "ray-queue-defaults: $*: $got, not $want" >&2; exit 1; }
}
want "1 u u u" 1010 RAYS=1
# Families 7 and 8 build them on a Metal 3 queue instead (WINMAC_MTL4_RT_M3); unknown counts as those.
for family in 1007 1008 ''; do want "u u u u" "$family" RAYS=1; done
for family in 1007 1008 1010 ''; do want "u u u u" "$family" RAYS=0; done
want "1 2 6 8" 1009 RAYS=1
want "u u u u" 1009 RAYS=0
want "0 0 0 8" 1009 RAYS=1 WINMAC_MTL4_RT_QUEUE=0 WINMAC_MTL4_TURNS=0 WINMAC_MTL4_RAY_START=0
echo "ray-queue-defaults: ok"
