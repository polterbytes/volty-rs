#!/usr/bin/env bash
set -Eeuo pipefail

usage() { echo "usage: $0 [ui-preview-executable]" >&2; exit 2; }
(( $# <= 1 )) || usage

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
binary=${1:-$root/target/ui-preview/volty}
[[ -x $binary ]] || { echo "history-render: executable not found: $binary" >&2; exit 2; }
for tool in xvfb-run timeout import convert xdotool; do
    command -v "$tool" >/dev/null || { echo "history-render: required command not found: $tool" >&2; exit 2; }
done

# Force GPUI onto the isolated X server even from a Wayland session.
unset WAYLAND_DISPLAY
exec xvfb-run -a -s '-screen 0 1280x900x24' bash -Eeuo pipefail -c '
    binary=$1
    capture=$(mktemp --suffix=.png)
    log=$(mktemp)
    app_pid=
    cleanup() {
        if [[ -n ${app_pid:-} ]]; then
            kill "$app_pid" 2>/dev/null || true
            wait "$app_pid" 2>/dev/null || true
        fi
        rm -f -- "$capture" "$log"
    }
    trap cleanup EXIT

    timeout --signal=TERM 20s "$binary" ui-preview history --theme dark --size 1100x700 >"$log" 2>&1 &
    app_pid=$!
    deadline=$((SECONDS + 18))
    while (( SECONDS < deadline )); do
        if ! kill -0 "$app_pid" 2>/dev/null; then
            cat "$log" >&2
            echo "history-render: preview exited before drawing populated history" >&2
            exit 1
        fi
        window=$(xdotool search --onlyvisible --name "Volty" 2>/dev/null | head -n 1 || true)
        if [[ -n $window ]] && import -window "$window" "$capture" 2>/dev/null; then
            # The 1100x700 window draws its custom title bar; plot pixels occupy
            # this fixed area. Loading history leaves it a single flat color.
            colors=$(convert "$capture" -crop 620x190+343+254 +repage -format "%k" info:)
            if [[ $colors =~ ^[0-9]+$ ]] && (( colors > 120 )); then
                echo "PASS: History chart rendered ($colors distinct colors in plot region)"
                exit 0
            fi
        fi
        sleep .25
    done
    echo "FAIL: History chart stayed visually empty (plot-region colors: ${colors:-unavailable})" >&2
    cat "$log" >&2
    exit 1
' _ "$binary"
