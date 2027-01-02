#!/bin/zsh
# Every patch of tools/macos/patches goes into the original CrossOver sources, one on top of the other, as
# build-crossover-wine.sh puts them. Needs the sources setup.sh downloaded; nothing is built.
set -eu
cd "${0:A:h}/../../.."
tar=(target/crossover/crossover-sources-*.tar.gz(N))
(( ${#tar} )) || { echo "SKIPPED wine-patches-stack: no CrossOver sources here"; exit 0; }
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
files=($(grep -h '^+++ ' tools/macos/patches/*.patch | awk '{sub(/^b\//, "", $2); print "sources/wine/" $2}' | sort -u))
tar -xzf "$tar[-1]" -C "$tmp" $files 2> /dev/null || true      # a file that a patch makes is not in there
for p in tools/macos/patches/*.patch; do
  patch -d "$tmp/sources/wine" -p1 -f -s < "$p" > "$tmp/log" 2>&1 || { echo "FAIL wine-patches-stack: ${p:t}"; cat "$tmp/log"; exit 1; }
done
echo "PASS wine-patches-stack"
