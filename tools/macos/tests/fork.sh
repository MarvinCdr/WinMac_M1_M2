#!/bin/bash
# tools/macos/fork.sh against a stand-in fork and stand-in builds, offline.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d); work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t HOME="$work/home" WINMAC_FORK_URL="$work/fork"
# A game that runs on this Mac does not stop the test, and an old macOS leaves out the optional parts.
pgrep() { return 1; }; sw_vers() { echo 15.0; }; export -f pgrep sw_vers
# Nothing is opened or installed for real: what would be is written down, and `have` says what the Mac has.
have="$work/have"; opened="$work/opened"; mkdir "$have"; : > "$opened"; touch "$have"/{rosetta,tools,brew}
arch() { [ -e "$have/rosetta" ]; }; brew() { :; }; open() { echo "open $*" >> "$opened"; }
softwareupdate() { echo rosetta >> "$opened"; touch "$have/rosetta"; }
xcode-select() { if [ "$1" = --install ]; then echo tools >> "$opened"; touch "$have/tools"; else [ -e "$have/tools" ]; fi; }
command() { if [ "$*" = "-v brew" ]; then [ -e "$have/brew" ]; else builtin command "$@"; fi; }
xcrun() { [ -e "$have/metal" ]; }; xcodebuild() { [ "$1" = -version ] || touch "$have/metal"; }
export have opened WINMAC_FORK_WAIT=0 WINMAC_FORK_STEP=1 WINMAC_FORK_CONVERTER="$have/converter"
export -f arch brew open softwareupdate xcode-select command xcrun xcodebuild
bad() { echo "fork.sh: $*" >&2; exit 1; }
is() { local got; got=$(cd "$1" && bash tools/macos/fork.sh $2 2>&1 | tail -1) || true; case $got in *"$3"*) ;; *) bad "$2 in ${1##*/} said '$got', not '$3'" ;; esac; }
f="$work/fork"
mkdir -p "$HOME" "$f/tools/macos/fsr4" "$f/patches"
cp "$here/fork.sh" "$f/tools/macos/"
printf '/target/\n/winmac.toml\n/calls\n' > "$f/.gitignore"
for s in setup.sh tools/macos/setup-arm64.sh tools/macos/fsr4/install.sh "Build Launcher.command"; do
    printf '#!/bin/bash\necho "%s" >> calls\n[ ! -e target/break ]\n' "${s##*/}" > "$f/$s"; chmod +x "$f/$s"
done
echo 1 > "$f/version"; echo old > "$f/patches/old.patch"
(cd "$f" && git init -q -b main && git add -A && git commit -qm one)
there() { mkdir -p "$1"/target/wine-cx/{bin,lib/external/D3DMetal.framework} "$1/target/metal/x86_64-windows"; printf '#!/bin/sh\n' > "$1/target/wine-cx/bin/wine"; chmod +x "$1/target/wine-cx/bin/wine"; echo x > "$1/target/metal/x86_64-windows/winmac_metal.dll"; }

git clone -q "$f" "$work/clone"; there "$work/clone"
(cd "$f" && git archive HEAD) | (mkdir "$work/zip" && tar -xC "$work/zip"); there "$work/zip"
git clone -q "$f" "$work/own"; there "$work/own"; (cd "$work/own" && echo mine > mine && git add mine && git commit -qm mine)
(cd "$f" && echo 2 > version && git rm -q patches/old.patch && mkdir -p patches && echo new > patches/new.patch && git add -A && git commit -qm two)

# A checkout: an update that stops goes on at the next one, and then there is nothing to do.
is "$work/clone" check new
touch "$work/clone/target/break"; is "$work/clone" update "could not be built"; is "$work/clone" check unbuilt
rm "$work/clone/target/break"; is "$work/clone" update "Updated to the newest"
[ "$(cat "$work/clone/version")" = 2 ] || bad "the sources stayed old"
rm "$work/clone/calls"; is "$work/clone" update "Nothing to do"; [ ! -e "$work/clone/calls" ] || bad "it built again with nothing to do"
# Local work stays as it is.
is "$work/own" update "changes of its own"; [ "$(cat "$work/own/version")" = 1 ] && [ -e "$work/own/mine" ] || bad "own work changed"
(cd "$f" && echo 3 > version && git commit -qam three)
echo edited > "$work/clone/version"; is "$work/clone" update "changed here"; [ "$(cat "$work/clone/version")" = edited ] || bad "an edit was lost"
# A ZIP: it becomes a checkout, what differed is kept, an old patch goes, own files and the build stay.
echo edited > "$work/zip/version"; echo keep > "$work/zip/notes.txt"; echo keep > "$work/zip/winmac.toml"
is "$work/zip" check zip; (export WINMAC_FORK_URL="$work/nowhere"; is "$work/zip" update "did not answer"); [ ! -e "$work/zip/.git" ] && [ "$(cat "$work/zip/version")" = edited ] || bad "a failed download changed the folder"
is "$work/zip" update "Updated to the newest"
[ "$(cat "$work/zip/version")" = 3 ] && [ ! -e "$work/zip/patches/old.patch" ] && [ -e "$work/zip/notes.txt" ] && [ -e "$work/zip/winmac.toml" ] || bad "the ZIP was not updated well"
[ "$(cat "$work"/zip/target/before-update-*/version)" = edited ] && [ -e "$(ls -d "$work"/zip/target/before-update-*)/patches/old.patch" ] || bad "what differed was not kept"
is "$work/zip" check current
[ -z "$(cd "$work/zip" && git status --porcelain --untracked-files=no)" ] || bad "the new checkout is not clean"
# Install: nothing where all is there, what is missing where it is not, and never while the game runs.
rm -f "$work/zip/calls"; is "$work/zip" install "Nothing to do"; [ ! -e "$work/zip/calls" ] || bad "it installed again"
is "$work/zip" "install other" "no part called"; is "$work/zip" "install fsr" "Nothing to do"
rm -r "$work/zip/target/wine-cx/bin"; is "$work/zip" "install arm64" "M1-M2 first"; touch "$work/zip/target/break"; : > "$work/any.dmg"
(export GPTK_DMG="$work/any.dmg"; is "$work/zip" install "could not be built"; rm "$work/zip/target/break"; is "$work/zip" install "Everything is installed.")
rm -r "$work/zip/target/wine-cx/lib"; is "$work/zip" install "Game Porting Toolkit"
grep -q "open https://developer.apple.com/games" "$opened" || bad "Apple's page was not opened"
# auto on a new Mac: it installs what it can, opens the rest, waits for it, updates and builds, all in one go.
git clone -q "$f" "$work/auto"; (cd "$f" && echo 4 > version && git commit -qam four)
rm "$have"/*; : > "$opened"; printf '#!/bin/bash\necho base >> calls\nmkdir -p target/wine-cx/{bin,lib/external/D3DMetal.framework} target/metal/x86_64-windows\nprintf "#!/bin/sh" > target/wine-cx/bin/wine; chmod +x target/wine-cx/bin/wine; echo x > target/metal/x86_64-windows/winmac_metal.dll\n' > "$f/setup.sh"
printf '#!/bin/bash\necho fsr >> calls; mkdir -p target/metal-fsr4\n' > "$f/tools/macos/fsr4/install.sh"; (cd "$f" && git commit -qam five)
sw_vers() { echo 27.0; }; is "$work/auto" auto "Homebrew is not there yet"
grep -q rosetta "$opened" && grep -q tools "$opened" && grep -q homebrew.command "$opened" || bad "a requirement was not asked for"
touch "$have/brew"; mkdir -p "$HOME/Downloads"
(export WINMAC_FORK_WAIT=20; (sleep 2; touch "$HOME/Downloads/Game_Porting_Toolkit_4.dmg") & cd "$work/auto"; bash tools/macos/fork.sh auto > "$work/said" 2>&1 & sleep 5; touch "$have/converter"; wait)
tail -1 "$work/said" | grep -q "Optional, not installed: native ARM64\|Everything is installed" || bad "auto said $(tail -1 "$work/said")"
[ "$(cat "$work/auto/version")" = 4 ] && [ "$(sort -u "$work/auto/calls" | tr '\n' ' ')" = "base fsr setup-arm64.sh " ] || bad "auto built $(tr '\n' ' ' < "$work/auto/calls")"
mkdir -p "$work/auto/target/wine-arm64/bin" "$work/auto/target/metal-arm64/aarch64-windows" "$work/auto/target/metal-arm64-fsr4"; cp "$work/auto/target/wine-cx/bin/wine" "$work/auto/target/wine-arm64/bin/"
touch "$work/auto/tools/macos/metal-bridge.sh"; sleep 1; echo x > "$work/auto/target/metal-arm64/aarch64-windows/winmac_metal.dll"
rm "$work/auto/calls"; is "$work/auto" auto "Nothing to do"; [ ! -e "$work/auto/calls" ] || bad "auto built with nothing to do"
# A change of the app alone builds the app alone; anything else builds the engine.
(cd "$f" && mkdir -p tools/macos/launcher && echo 1 > tools/macos/launcher/A.swift && echo 1 > README.md && git add -A && git commit -qm app)
is "$work/auto" auto "Only the app changed. Everything is installed"; [ "$(cat "$work/auto/calls")" = "Build Launcher.command" ] || bad "an app change built $(tr '\n' ' ' < "$work/auto/calls")"
rm "$work/auto/calls"; (cd "$f" && echo 5 > version && git commit -qam engine); is "$work/auto" update "Updated to the newest"; grep -q base "$work/auto/calls" || bad "an engine change did not build it"
pgrep() { return 0; }; is "$work/zip" update "Quit the game"; is "$work/zip" install "Quit the game"; is "$work/zip" auto "Quit the game"
echo "fork.sh passed"
