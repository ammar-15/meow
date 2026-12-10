#!/usr/bin/env bash
# LarpCity on macOS (Apple Silicon): runs the Windows build of larp.exe under
# Wine with a D3D12-to-Metal layer (for example D3DMetal). See docs/macos.md.
#
# Copy this file into the root of the Larp folder (next to bin/), then:
#   ./larp-mac.sh doctor                     check this Mac, Rosetta 2 and Wine
#   ./larp-mac.sh select-game "/path/to/game" the folder with game_scarlett_master.exe
#   ./larp-mac.sh shader-test                 build the game's shaders on Metal, no game start
#   ./larp-mac.sh play [auto|min|mid|high] [kbm|pad|ps]
#   ./larp-mac.sh zip-logs                    bundle the logs for a report
#   ./larp-mac.sh larp <args...>              any other larp.exe command
#
# Environment you can set first:
#   LARP_WINE    the Wine program to use (default: wine64, then wine, from PATH)
#   WINEPREFIX   the Wine prefix (default: <Larp folder>/wineprefix)
set -euo pipefail

LARP_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export LARP_ROOT
LARP_EXE="$LARP_ROOT/bin/larp.exe"
export WINEPREFIX="${WINEPREFIX:-$LARP_ROOT/wineprefix}"
# Keep Wine's own debug output down; larp's log is the one that matters.
export WINEDEBUG="${WINEDEBUG:--all}"

die() { echo "ERROR: $*" >&2; exit 1; }

find_wine() {
    if [ -n "${LARP_WINE:-}" ]; then
        [ -x "$LARP_WINE" ] || command -v "$LARP_WINE" >/dev/null 2>&1 || die "LARP_WINE=$LARP_WINE is not a program"
        echo "$LARP_WINE"
        return
    fi
    for w in wine64 wine; do
        if command -v "$w" >/dev/null 2>&1; then
            command -v "$w"
            return
        fi
    done
    die "no Wine found. Install a macOS Wine with D3DMetal (see docs/macos.md), or set LARP_WINE to its wine program."
}

# A macOS path as Wine's Windows side sees it (drive Z: is the Mac's /).
to_win() {
    local p="$1"
    printf 'Z:%s' "${p//\//\\}"
}

# The preset for this Mac's memory, as larp.exe picks it (mac.rs): under 12 GB
# min, under 24 GB mid, else high.
preset_for_memory() {
    local bytes gb
    bytes="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
    gb=$((bytes / 1073741824))
    if [ "$bytes" -eq 0 ]; then echo min
    elif [ "$gb" -lt 12 ]; then echo min
    elif [ "$gb" -lt 24 ]; then echo mid
    else echo high
    fi
}

game_dir() {
    [ -f "$LARP_ROOT/game-dir.txt" ] || die "game-dir.txt not found. Run: ./larp-mac.sh select-game \"/path/to/game\""
    local dir
    dir="$(head -n 1 "$LARP_ROOT/game-dir.txt" | tr -d '\r')"
    dir="${dir%/}"
    [ -f "$dir/game_scarlett_master.exe" ] || die "game_scarlett_master.exe not found in: $dir (run select-game again)"
    echo "$dir"
}

common_env() {
    mkdir -p "$LARP_ROOT/cache" "$LARP_ROOT/data" "$LARP_ROOT/logs" "$LARP_ROOT/mods"
    export LARP_CACHE_DIR; LARP_CACHE_DIR="$(to_win "$LARP_ROOT/cache")"
    export LARP_DATA_DIR; LARP_DATA_DIR="$(to_win "$LARP_ROOT/data")"
    export LARP_FSR_PATH; LARP_FSR_PATH="$(to_win "$LARP_ROOT/bin/fsr")"
    export LARP_SHADER_REPLACE; LARP_SHADER_REPLACE="$(to_win "$LARP_ROOT/bin/shader-replace")"
    if [ -f "$LARP_ROOT/controls.ini" ]; then
        export LARP_CONTROLS_INI; LARP_CONTROLS_INI="$(to_win "$LARP_ROOT/controls.ini")"
    fi
}

run_larp() {
    local wine
    wine="$(find_wine)"
    [ -f "$LARP_EXE" ] || die "bin/larp.exe not found. Unpack the Windows FULL release zip into $LARP_ROOT first."
    (cd "$LARP_ROOT" && "$wine" "$LARP_EXE" "$@")
}

cmd_doctor() {
    echo "== This Mac"
    sw_vers 2>/dev/null || echo "sw_vers not found (not macOS?)"
    echo "Chip:   $(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)"
    local bytes
    bytes="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
    echo "Memory: $((bytes / 1048576)) MB  -> preset $(preset_for_memory)"
    echo "Free disk in the Larp folder:"; df -h "$LARP_ROOT" | tail -n 1
    echo
    echo "== Rosetta 2"
    if arch -x86_64 /usr/bin/true 2>/dev/null; then
        echo "OK: x86_64 programs run."
        echo "x86 CPU features Rosetta reports (the game needs AVX2 if it uses it; look for AVX2 below):"
        arch -x86_64 /usr/sbin/sysctl -n machdep.cpu.features machdep.cpu.leaf7_features 2>/dev/null || echo "(not reported)"
    else
        echo "MISSING: install it with: softwareupdate --install-rosetta --agree-to-license"
    fi
    echo
    echo "== Wine"
    local wine
    if wine="$(find_wine 2>/dev/null)"; then
        echo "Wine:   $wine"
        "$wine" --version 2>/dev/null || true
        echo "Prefix: $WINEPREFIX"
    else
        echo "MISSING: no Wine found (see docs/macos.md)."
    fi
    echo
    echo "== larp"
    if [ -f "$LARP_EXE" ]; then
        echo "larp.exe found. Its own view (folders, and that it starts at all):"
        common_env
        run_larp config || echo "larp.exe config FAILED (exit $?). An 'illegal instruction' here points at AVX/AVX2 under Rosetta."
    else
        echo "bin/larp.exe not found yet."
    fi
}

cmd_select_game() {
    local dir="${1:-}"
    [ -n "$dir" ] || die "usage: ./larp-mac.sh select-game \"/path/to/game folder\""
    dir="$(cd "$dir" 2>/dev/null && pwd)" || die "no such folder: $1"
    [ -f "$dir/game_scarlett_master.exe" ] || die "game_scarlett_master.exe not found in: $dir"
    printf '%s\n' "$dir" > "$LARP_ROOT/game-dir.txt"
    echo "OK! Saved game folder: $dir"
}

cmd_shader_test() {
    local dir
    dir="$(game_dir)"
    common_env
    local log
    log="$LARP_ROOT/logs/larp-mac-shader-test-$(date +%Y%m%d-%H%M%S).log"
    echo "Building the game's shaders on this Mac's D3D12 (no game start). Log: $log"
    set +e
    run_larp translate "$(to_win "$dir")" --validate --pipelines --jobs 4 2>&1 | tee "$log"
    local rc=${PIPESTATUS[0]}
    set -e
    echo "translate ended with code $rc."
    return "$rc"
}

cmd_play() {
    local preset="${1:-auto}" input="${2:-kbm}"
    case "$preset" in auto) preset="$(preset_for_memory)";; min|mid|high) ;; *) die "preset must be auto, min, mid or high";; esac
    local dir
    dir="$(game_dir)"
    common_env
    export LARP_MAC_PRESET="$preset"
    export LARP_DISPLAY_MODE="${LARP_DISPLAY_MODE:-borderless}"
    case "$input" in
        kbm)
            export LARP_CONTROLS=mnk LARP_PROMPTS=keys LARP_MOUSE_CAMERA=direct LARP_KEYBOARD_DRIVING=1 LARP_VEHICLE_AUTO_CENTER=0 ;;
        pad)
            export LARP_CONTROLS=pad LARP_PROMPTS=xbox ;;
        ps)
            export LARP_CONTROLS=pad LARP_PROMPTS=playstation ;;
        *) die "input must be kbm, pad or ps" ;;
    esac
    # 8 and 16 GB Macs play as a Series S (less memory); 24 GB and more as a Series X.
    local console=series-s
    [ "$preset" = high ] && console=series-x
    local log
    log="$LARP_ROOT/logs/larp-mac-$preset-$input-$(date +%Y%m%d-%H%M%S).log"
    echo "Starting LarpCity on macOS"
    echo "Preset:   $preset ($console)   Input: $input"
    echo "Game:     $dir"
    echo "Log:      $log"
    echo "In-game:  F10 = Settings, F9 = Overlay. Input waits until the shader counter reaches 100%."
    echo
    set +e
    run_larp run "$(to_win "$dir/game_scarlett_master.exe")" --console "$console" --execute 2>&1 | tee "$log"
    local rc=${PIPESTATUS[0]}
    set -e
    if [ "$rc" -ne 0 ]; then
        echo
        echo "larp ended with code $rc. Bundling the logs for a report:"
        run_larp zip-logs || true
        echo "Send the zip named above (check it for personal information first)."
    fi
    return "$rc"
}

case "${1:-}" in
    doctor) cmd_doctor ;;
    select-game) shift; cmd_select_game "$@" ;;
    shader-test) cmd_shader_test ;;
    play) shift; cmd_play "$@" ;;
    zip-logs) common_env; run_larp zip-logs ;;
    larp) shift; common_env; run_larp "$@" ;;
    *)
        sed -n '2,17p' "$0"
        exit 2 ;;
esac
