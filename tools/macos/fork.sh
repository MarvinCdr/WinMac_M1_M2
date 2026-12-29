#!/bin/bash
# Installs and updates this fork (WinMac_M1_M2). The app's Install and Update run it; from Terminal it is the same:
#   tools/macos/fork.sh auto      everything, in one go: what this Mac needs first, the newest sources, then only the
#                                 parts that are missing or changed. Run it again at any time: it goes on from there
#   tools/macos/fork.sh install [base|arm64|fsr]   what is missing: WinMac built from these sources, native ARM64 Wine,
#                                 FSR 4; or that part alone
#   tools/macos/fork.sh update    the fork's newest sources, then what is installed is built again from them
#   tools/macos/fork.sh check     one word: new, unbuilt, current, own (commits the fork has not) or zip (no git here)
# With nothing to do both leave everything as it is. Sources change only after they are downloaded in full, and settings,
# saves and the game are never touched. The last line, after RESULT, is for the app.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:${PATH:-/usr/bin:/bin:/usr/sbin:/sbin} GIT_TERMINAL_PROMPT=0
cd "$(dirname "$0")/../.."
url=${WINMAC_FORK_URL:-https://github.com/MarvinCdr/WinMac_M1_M2.git}
# The commit whose build finished, so an update that stopped half way goes on at the next one.
built=target/fork-built
say() { echo "==> $*"; }
result() { echo "RESULT $*"; }
fail() { result "$*"; exit 1; }
quiet_game() { ! pgrep -f 'winmac[.]exe run' >/dev/null || fail "Quit the game first."; }

arm64_there() { [ -x target/wine-arm64/bin/wine ] || [ -x "$HOME/Library/Caches/winmac-macos-arm64/target/wine-arm64/bin/wine" ]; }
# As the app looks at it: a bridge older than its source is not ready.
arm64_ready() { arm64_there && [ target/metal-arm64/aarch64-windows/winmac_metal.dll -nt tools/macos/metal-bridge.sh ]; }
fsr_there() { if arm64_there; then [ -d target/metal-arm64-fsr4 ]; else [ -d target/metal-fsr4 ]; fi; }
base_there() { [ -x target/wine-cx/bin/wine ] && [ -d target/wine-cx/lib/external/D3DMetal.framework ] &&
    [ -s target/metal/x86_64-windows/winmac_metal.dll ] && [ ! -f target/engine/engine.json ]; }

state() {
    [ -e .git ] || { echo zip; return; }
    git fetch -q --no-tags "$url" refs/heads/main || return 1
    if git merge-base --is-ancestor FETCH_HEAD HEAD; then
        if [ "$(cat "$built" 2>/dev/null)" = "$(git rev-parse HEAD)" ]; then echo current; else echo unbuilt; fi
    elif git merge-base --is-ancestor HEAD FETCH_HEAD; then echo new
    else echo own; fi
}

# A folder from a ZIP becomes a checkout. Files that differ are kept in target/, as are files in the source folders that
# the new version does not have: an old patch left there would still be applied.
from_zip() {
    local git="$PWD/target/fork-git.$$" keep list
    mkdir -p target
    trap 'rm -rf "$git"' EXIT
    git init -q --bare "$git"
    export GIT_DIR=$git GIT_WORK_TREE=$PWD
    git config core.bare false
    git fetch -q --no-tags --depth 1 "$url" refs/heads/main || fail "GitHub did not answer. Nothing was changed. Try again later."
    git read-tree FETCH_HEAD
    keep=target/before-update-$(date +%Y%m%d-%H%M%S)
    list=$git/changed
    git diff --name-only --diff-filter=MT -z > "$list"
    git ls-tree -d --name-only -z FETCH_HEAD | xargs -0 git ls-files --others --exclude-standard -z -- > "$git/others"
    if [ -s "$list" ] || [ -s "$git/others" ]; then
        mkdir "$keep"
        # The first are replaced below, the others go away.
        while IFS= read -r -d '' f; do mkdir -p "$keep/$(dirname "$f")"; cp -pR "$f" "$keep/$f"; done < "$list"
        while IFS= read -r -d '' f; do mkdir -p "$keep/$(dirname "$f")"; mv "$f" "$keep/$f"; done < "$git/others"
        say "the files that changed are kept in $keep"
    fi
    git update-ref refs/heads/main FETCH_HEAD
    git symbolic-ref HEAD refs/heads/main
    git checkout-index -q -f -a
    git remote add origin "$url"
    unset GIT_DIR GIT_WORK_TREE
    mv "$git" .git
    trap - EXIT
    git update-index -q --refresh || true
}

# What Apple and Homebrew hand out themselves. What can be installed from here is; for the rest its page or installer is
# opened, and this waits until it is there: `until_there <minutes> <command>`.
until_there() {
    local end=$((SECONDS + ${WINMAC_FORK_WAIT:-$(($1 * 60))})); shift
    until "$@"; do [ $SECONDS -lt $end ] || return 1; sleep "${WINMAC_FORK_STEP:-5}"; done
}
major() { sw_vers -productVersion | cut -d. -f1; }
rosetta_there() { arch -x86_64 /usr/bin/true 2>/dev/null; }
tools_there() { xcode-select -p >/dev/null 2>&1; }
brew_there() { command -v brew >/dev/null; }
newest() { ls -t "$HOME"/Downloads/$1 2>/dev/null | head -1; }
toolkit_there() { [ -d target/wine-cx/lib/external/D3DMetal.framework ] || [ -f "${GPTK_DMG:-}" ] || [ -n "$(newest 'Game_Porting_Toolkit*.dmg')" ]; }
converter_there() { [ -f "${WINMAC_FORK_CONVERTER:-/usr/local/lib/libmetalirconverter.dylib}" ]; }
converter_here() { converter_there || [ -n "$(newest 'Metal*onverter*.pkg')" ]; }
room() { [ $(($(df -Pk . | awk 'NR == 2 { print $4 }') / 1048576)) -ge "$1" ]; }

needs() {
    base_there || room 15 || fail "WinMac needs about 15 GB free the first time. Free some space, then press the button again."
    if ! rosetta_there; then
        say "installing Rosetta 2"; softwareupdate --install-rosetta --agree-to-license || true
        rosetta_there || fail "Rosetta 2 could not be installed. In Terminal: softwareupdate --install-rosetta"
    fi
    # Both windows open at once, so that nobody waits twice.
    toolkit_there || { say "opening Apple's page: sign in, any Apple account will do, and download Game Porting Toolkit 4 into Downloads"
        open "https://developer.apple.com/games/game-porting-toolkit/"; }
    tools_there || { say "Apple's window installs the command line tools: press Install there"; xcode-select --install 2>/dev/null || true; }
    if ! tools_there; then say "waiting for the command line tools"; until_there 45 tools_there || fail "The command line tools are not there yet. Press the button again once they are."; fi
    if ! brew_there; then
        # Its installer asks for the Mac's password, so it needs a window of its own.
        mkdir -p target
        printf '#!/bin/bash\n/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"\n' > target/homebrew.command
        chmod +x target/homebrew.command
        say "Terminal installs Homebrew: type the password of this Mac there, then press Return"; open target/homebrew.command
        until_there 45 brew_there || fail "Homebrew is not there yet. Finish it in Terminal, then press the button again."
    fi
    if ! toolkit_there; then say "waiting for the Game Porting Toolkit in Downloads"; until_there 45 toolkit_there || fail "The Game Porting Toolkit is not in Downloads yet. Press the button again once it is."; fi
}

converter() {
    converter_there && return
    converter_here || { say "opening Apple's page: download Metal Shader Converter into Downloads"; open "https://developer.apple.com/metal/shader-converter/"; }
    until_there 10 converter_here || return 1
    converter_there && return
    say "Apple's installer opens: follow it to the end"; open "$(newest 'Metal*onverter*.pkg')"
    until_there 10 converter_there
}

# Everything that is installed, from the sources as they are now.
build() {
    local parts=0 before
    before=$(cat "$built" 2>/dev/null) || true
    # Files that only the app or a reader sees: the engine stays as it is.
    if [ -n "$before" ] && git cat-file -e "$before" 2>/dev/null &&
        ! git diff --name-only "$before" HEAD | grep -qvE '^(tools/macos/launcher/|tools/macos/tests/|docs/|tools/macos/fork\.sh$|[^/]*\.md$|Build Launcher\.command$)'; then
        say "only the app changed"; bash "Build Launcher.command" || fail "The app could not be built. The log says why. Update goes on from here."
        git rev-parse HEAD > "$built"
        done_as "Updated to the newest WinMac_M1_M2. Only the app changed."; return
    fi
    if base_there || [ -f target/engine/engine.json ]; then
        say "building WinMac"; WINMAC_SKIP_LAUNCHER_BUILD=1 ./setup.sh || fail "WinMac could not be built. The log says why. Update goes on from here."
        parts=1
    fi
    if arm64_there; then
        say "building the native ARM64 part"; tools/macos/setup-arm64.sh || fail "The native ARM64 part could not be built. The log says why. Update goes on from here."
        parts=1
    fi
    if [ -d target/metal-fsr4 ] || [ -d target/metal-arm64-fsr4 ]; then
        say "building FSR 4"; sh tools/macos/fsr4/install.sh || fail "FSR 4 could not be built. The log says why. Update goes on from here."
    fi
    say "building the app"; bash "Build Launcher.command" || fail "The app could not be built. The log says why. Update goes on from here."
    mkdir -p target
    if [ -e .git ]; then git rev-parse HEAD > "$built"; fi
    if [ $parts = 0 ]; then done_as "Updated. WinMac is not installed yet: open the M1-M2 page."
    else done_as "Updated to the newest WinMac_M1_M2. The first start prepares the shaders again, once."; fi
}

# `auto` goes on after a build and says all at its end.
updated=
done_as() { if [ "${after:-}" = auto ]; then updated="$* "; else result "$*"; fi; }

auto() {
    quiet_game
    needs
    # Without GitHub it goes on with the sources that are here.
    case $(state || echo offline) in
        zip|new) update auto ;;
        offline) say "GitHub did not answer: going on with the version in this folder" ;;
    esac
    ready
}

ready() {
    if base_there && [ -e .git ] && [ "$(state 2>/dev/null || true)" = unbuilt ]; then after=auto; build; fi
    install
}

update() {
    local now changed
    quiet_game
    xcode-select -p >/dev/null 2>&1 || fail "Apple's command line tools are missing. In Terminal: xcode-select --install"
    now=$(state) || fail "GitHub did not answer. Nothing was changed. Try again later."
    case $now in
        current) result "You have the newest WinMac_M1_M2. Nothing to do."; return ;;
        own) result "This folder has changes of its own that WinMac_M1_M2 does not have, so nothing was changed."; return ;;
        zip) say "getting the newest sources"; from_zip ;;
        new)
            changed=$(git status --porcelain --untracked-files=no | cut -c4- | head -5)
            [ -z "$changed" ] || fail "These files were changed here, so nothing was updated: $(echo $changed)"
            say "getting the newest sources"
            git merge -q --ff-only FETCH_HEAD || fail "The new sources could not be put in place. Nothing was changed. The log says why." ;;
    esac
    # The new version builds itself, with its own copy of this script.
    if [ "${1:-}" = auto ]; then exec bash tools/macos/fork.sh ready; fi
    exec bash tools/macos/fork.sh build
}

install() {
    local later=() did=0 only=${1:-}
    quiet_game
    case $only in ""|base|arm64|fsr) ;; *) fail "There is no part called $only." ;; esac
    # The other two are built with what the first one brings.
    [ -z "$only" ] || [ "$only" = base ] || base_there || fail "Install WinMac M1-M2 first."
    if ! base_there; then
        needs
        say "building WinMac, about an hour the first time"
        WINMAC_SKIP_LAUNCHER_BUILD=1 ./setup.sh || fail "WinMac could not be built. The log says why. Install goes on from here."
        if [ -e .git ]; then git rev-parse HEAD > "$built"; fi
        did=1
    fi
    if [ "${only:-arm64}" = arm64 ] && ! arm64_ready && [ "$(major)" -ge 27 ]; then
        if ! arm64_there && ! room 20; then later+=("native ARM64 Wine (it needs about 20 GB free)")
        elif converter; then
            say "building the native ARM64 part"
            if tools/macos/setup-arm64.sh; then did=1; else later+=("native ARM64 Wine (it stopped, the log says why)"); fi
        else later+=("native ARM64 Wine (install Apple's Metal Shader Converter first)"); fi
    fi
    if [ "${only:-fsr}" = fsr ] && ! fsr_there && [ "$(major)" -ge 26 ]; then
        # The download needs Xcode itself, not only the command line tools.
        if ! xcrun metal --version >/dev/null 2>&1 && xcodebuild -version >/dev/null 2>&1; then
            say "downloading Apple's Metal toolchain"; xcodebuild -downloadComponent MetalToolchain || true
        fi
        if xcrun metal --version >/dev/null 2>&1; then
            say "installing FSR 4"
            if sh tools/macos/fsr4/install.sh; then did=1; else later+=("FSR 4 (it stopped, the log says why)"); fi
        else later+=("FSR 4 (it needs Xcode from the App Store: open it once, then press the button again)"); fi
    fi
    if [ ${#later[@]} -gt 0 ]; then result "${updated}WinMac is installed. Optional, not installed: $(printf '%s; ' "${later[@]}" | sed 's/; $//')."
    elif [ $did = 0 ]; then result "${updated}Everything is installed. Nothing to do."
    else result "${updated}Everything is installed."; fi
}

case ${1:-} in
    check) state ;;
    install) install "${2:-}" ;;
    auto|update|build|ready) "$1" ;;
    *) sed -n '3,9p' "$0" >&2; exit 2 ;;
esac
