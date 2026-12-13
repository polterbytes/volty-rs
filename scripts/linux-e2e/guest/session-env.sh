#!/usr/bin/env bash
set -Eeuo pipefail

readonly HOME_DIR=${HOME:?HOME must be set}
readonly SESSION_TYPE=${1:?usage: session-env.sh sway|xfce}
case "$SESSION_TYPE" in
  sway)
    output_width=$(swaymsg -t get_outputs -r | jq -er '[.[] | select(.active) | .current_mode.width][0]')
    export XDG_SESSION_TYPE=wayland
    export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
    export WAYLAND_DISPLAY SWAYSOCK
    WAYLAND_DISPLAY=${WAYLAND_DISPLAY:?WAYLAND_DISPLAY is missing}
    SWAYSOCK=${SWAYSOCK:?SWAYSOCK is missing}
    tray_x=$((output_width - 10))
    tray_y=16
    ;;
  xfce)
    output_width=$(xrandr --current | awk '/ connected/ { for (i = 1; i <= NF; i++) if ($i ~ /^[0-9]+x[0-9]+\+[0-9]+\+[0-9]+$/) { split($i, mode, "x"); print mode[1]; exit } }')
    [[ $output_width =~ ^[0-9]+$ ]] || { printf 'session-env: unable to determine active X output width\n' >&2; exit 1; }
    export XDG_SESSION_TYPE=x11
    export DISPLAY=${DISPLAY:?DISPLAY is missing}
    export XAUTHORITY=${XAUTHORITY:-$HOME_DIR/.Xauthority}
    export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
    tray_x=$((output_width - 10))
    tray_y=16
    ;;
  *) printf 'session-env: unsupported session: %s\n' "$SESSION_TYPE" >&2; exit 2 ;;
esac

export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=$XDG_RUNTIME_DIR/bus}"
env_file=$(mktemp "$HOME_DIR/.volty-session-env.XXXXXX")
position_file=$(mktemp "$HOME_DIR/.volty-tray-position.XXXXXX")
trap 'rm -f -- "$env_file" "$position_file"' EXIT
umask 077
printf 'export XDG_SESSION_TYPE=%q\nexport XDG_RUNTIME_DIR=%q\nexport DBUS_SESSION_BUS_ADDRESS=%q\nexport VOLTY_TRAY_X=%q VOLTY_TRAY_Y=%q\n' \
  "$XDG_SESSION_TYPE" "$XDG_RUNTIME_DIR" "$DBUS_SESSION_BUS_ADDRESS" "$tray_x" "$tray_y" >"$env_file"
if [[ $SESSION_TYPE == sway ]]; then
  printf 'export WAYLAND_DISPLAY=%q\nexport SWAYSOCK=%q\n' "$WAYLAND_DISPLAY" "$SWAYSOCK" >>"$env_file"
else
  printf 'export DISPLAY=%q\nexport XAUTHORITY=%q\n' "$DISPLAY" "$XAUTHORITY" >>"$env_file"
fi
printf '%s %s\n' "$tray_x" "$tray_y" >"$position_file"
chmod 0600 "$env_file" "$position_file"
mv -f -- "$env_file" "$HOME_DIR/.volty-session-env"
mv -f -- "$position_file" "$HOME_DIR/.volty-tray-position"
