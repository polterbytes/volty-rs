#!/usr/bin/env bash
set -Eeuo pipefail

usage() { echo "usage: $0 sway|xfce ARTIFACT_DIR" >&2; exit 2; }
[[ $# == 2 ]] || usage
desktop=${1,,}; [[ $desktop == sway || $desktop == xfce ]] || usage
artifacts=$(mkdir -p -- "$2" && cd -- "$2" && pwd)
exec > >(tee -a "$artifacts/run.log") 2>&1
fail() { echo "FAIL: $*" >&2; exit 1; }
need() { command -v "$1" >/dev/null || fail "required command missing: $1"; }
for cmd in dbus-send gdbus busctl umockdev-wrapper gcc pkg-config jq dbus-monitor convert identify compare; do need "$cmd"; done
[[ -x /usr/bin/volty ]] || fail "/usr/bin/volty is not installed"
for _ in {1..120}; do [[ -s $HOME/.volty-session-env ]] && break; sleep .5; done
[[ -s $HOME/.volty-session-env ]] || fail "timed out waiting for ~/.volty-session-env"
# shellcheck disable=SC1090
source "$HOME/.volty-session-env"
if [[ -n ${VOLTY_TRAY_X:-} && -n ${VOLTY_TRAY_Y:-} ]]; then tray_x=$VOLTY_TRAY_X; tray_y=$VOLTY_TRAY_Y
elif [[ -r $HOME/.volty-tray-position ]]; then read -r tray_x tray_y <"$HOME/.volty-tray-position"
else fail "tray coordinates missing"; fi
[[ $tray_x =~ ^[0-9]+$ && $tray_y =~ ^[0-9]+$ ]] || fail "invalid tray coordinates"
[[ -n ${DBUS_SESSION_BUS_ADDRESS:-} ]] || fail "DBUS_SESSION_BUS_ADDRESS missing"
if [[ $desktop == sway ]]; then
  for cmd in swaymsg grim jq makoctl; do need "$cmd"; done
  [[ -n ${SWAYSOCK:-} && -n ${WAYLAND_DISPLAY:-} ]] || fail "Sway session variables missing"
else
  for cmd in import xdotool; do need "$cmd"; done
  [[ -n ${DISPLAY:-} ]] || fail "DISPLAY missing for Xfce"
fi
qmp_event() {
  local event=$1 fd line
  exec {fd}<>/dev/tcp/127.0.0.1/4444 || fail "cannot connect to QEMU QMP at 127.0.0.1:4444"
  IFS= read -r -t 3 line <&"$fd" || fail "QMP greeting timed out"
  printf '%s\r\n' '{"execute":"qmp_capabilities"}' >&"$fd"
  IFS= read -r -t 3 line <&"$fd" || fail "QMP capability negotiation timed out"
  printf '%s\r\n' "$event" >&"$fd"
  while IFS= read -r -t 3 line <&"$fd"; do
    if [[ $line == *'"return"'* ]]; then exec {fd}>&-; return 0; fi
    [[ $line != *'"error"'* ]] || fail "QMP input command failed: $line"
  done
  exec {fd}>&-
  fail "QMP input command timed out"
}
sway_pointer_move() {
    local x=$1 y=$2 width height abs_x abs_y
    read -r width height < <(swaymsg -t get_outputs -r | jq -er '[.[] | select(.active) | [.current_mode.width,.current_mode.height]][0] | @tsv')
    abs_x=$((x * 32767 / (width - 1)))
    abs_y=$((y * 32767 / (height - 1)))
    qmp_event "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"abs\",\"data\":{\"axis\":\"x\",\"value\":$abs_x}},{\"type\":\"abs\",\"data\":{\"axis\":\"y\",\"value\":$abs_y}}]}}"
    sleep .25
  }
pointer_click() {
  if [[ $desktop == sway ]]; then
    local button
    sway_pointer_move "$tray_x" "$tray_y"
    grim -c "$artifacts/pointer-at-tray.png"
    [[ $1 == 3 ]] && button=right || button=left
    sleep .15
    qmp_event "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"btn\",\"data\":{\"down\":true,\"button\":\"$button\"}}]}}"
    sleep .25
    qmp_event "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"btn\",\"data\":{\"down\":false,\"button\":\"$button\"}}]}}"
  else xdotool mousemove "$tray_x" "$tray_y" click "$1"; fi
}
dismiss_menu() {
  if [[ $desktop == sway ]]; then
    sway_pointer_move 400 400
    sleep .15
    qmp_event '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":true,"button":"left"}}]}}'
    sleep .25
    qmp_event '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":false,"button":"left"}}]}}'
  else xdotool mousemove "$((tray_x > 200 ? tray_x-200 : tray_x+200))" "$tray_y" click 1; fi
}
sim_src=/opt/volty-e2e/g502x_hidpp.c
[[ -r $sim_src ]] || fail "simulator source missing: $sim_src"
pkg-config --exists umockdev-1.0 glib-2.0 || fail "umockdev development packages unavailable"
gcc -D_GNU_SOURCE -O2 -Wall -Wextra "$sim_src" -o "$artifacts/g502x_hidpp" $(pkg-config --cflags --libs umockdev-1.0 glib-2.0)
sim_fifo=$artifacts/simulator-control
mkfifo "$sim_fifo"
exec 9<>"$sim_fifo"
"$artifacts/g502x_hidpp" <&9 >"$artifacts/simulator.log" 2>&1 & sim_pid=$!
app_pid=; monitor_pid=; menu_open=0
cleanup() {
  set +e
  [[ -n ${monitor_pid:-} ]] && kill "$monitor_pid" 2>/dev/null
  [[ -n ${app_pid:-} ]] && kill "$app_pid" 2>/dev/null
  [[ -n ${sim_pid:-} ]] && kill "$sim_pid" 2>/dev/null
  [[ -n ${app_pid:-} ]] && wait "$app_pid" 2>/dev/null
  [[ -n ${monitor_pid:-} ]] && wait "$monitor_pid" 2>/dev/null
  [[ -n ${sim_pid:-} ]] && wait "$sim_pid" 2>/dev/null
  exec 9>&-; rm -f -- "$sim_fifo"
}
trap cleanup EXIT
for _ in {1..100}; do [[ -s $artifacts/simulator.log ]] && break; sleep .1; done
sim_root=$(head -n1 "$artifacts/simulator.log")
[[ -n $sim_root && -d $sim_root ]] || fail "simulator failed: $(cat "$artifacts/simulator.log")"
if [[ $desktop == sway ]]; then screenshot() { grim "$1"; }; else screenshot() { import -window root "$1"; }; fi
capture() { screenshot "$artifacts/$1.png"; }
wait_until() { local desc=$1; shift; local end=$((SECONDS+${WAIT_SECONDS:-30})); until "$@"; do (( SECONDS < end )) || fail "timed out waiting for $desc"; sleep .25; done; }
registered() { gdbus call --session --dest org.kde.StatusNotifierWatcher --object-path /StatusNotifierWatcher --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierWatcher RegisteredStatusNotifierItems 2>/dev/null | grep -q volty; }
expect_percentage() { busctl --user --json=short get-property io.github.volty.Volty /StatusNotifierItem org.kde.StatusNotifierItem VoltyLiveDevices 2>/dev/null | jq -e --argjson expected "$1" '.data | fromjson | type == "array" and length == 1 and .[0].name == "G502 X PLUS" and .[0].reading.level.Exact == $expected' >/dev/null; }
capture_pixmap() { busctl --user --json=short get-property io.github.volty.Volty /StatusNotifierItem org.kde.StatusNotifierItem IconPixmap >"$1" || return 1; }
pixmap_changed_from() { capture_pixmap "$artifacts/pixmap-current.json"; ! cmp -s "$1" "$artifacts/pixmap-current.json"; }
app_config=$artifacts/config; app_state=$artifacts/state; app_cache=$artifacts/cache
mkdir -p "$app_config" "$app_state" "$app_cache"
config_file="$app_config/volty/config.toml"
mkdir -p "$(dirname "$config_file")"
printf 'tray_icon_style = "battery"\n' >"$config_file"
app_env=(env UMOCKDEV_DIR="$sim_root" DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" XDG_CONFIG_HOME="$app_config" XDG_STATE_HOME="$app_state" XDG_CACHE_HOME="$app_cache")
"${app_env[@]}" umockdev-wrapper /usr/bin/volty tray >"$artifacts/volty.log" 2>&1 & app_pid=$!
wait_until 'StatusNotifierItem registration' registered
wait_until 'exact 63 percent live device reading' expect_percentage 63
sleep 2
capture tray-63
identify -format '%wx%h\n' "$artifacts/tray-63.png" >"$artifacts/screenshot-size.txt"
# Keep the bounded tray sample away from the adjacent clock and panel labels.
crop_icon() { local x=$((tray_x > 24 ? tray_x-24 : 0)) y=$((tray_y > 24 ? tray_y-24 : 0)); convert "$1" -crop "48x48+$x+$y" +repage "$2"; }
crop_icon "$artifacts/tray-63.png" "$artifacts/icon-63.png"
dbus-monitor --session "interface='org.freedesktop.Notifications',member='Notify'" >"$artifacts/notifications.log" 2>&1 & monitor_pid=$!
sleep .5
printf '\011' >&9
wait_until 'simulator acknowledging 9 percent update' grep -q '^ok$' "$artifacts/simulator.log"
# Request a poll before waiting so the 30-second tray interval cannot race the timeout.
gdbus call --session --dest io.github.volty.Volty --object-path /StatusNotifierItem --method io.github.volty.Volty.ReloadPreferences >/dev/null || fail "tray refresh D-Bus action failed"
wait_until 'exact 9 percent live device reading' expect_percentage 9
wait_until 'low-battery notification' grep -q 'member=Notify' "$artifacts/notifications.log"
sleep .3
kill "$monitor_pid"; wait "$monitor_pid" || true; monitor_pid=
[[ $(grep -c 'member=Notify' "$artifacts/notifications.log") == 1 ]] || fail "expected exactly one low-battery notification"
grep -q 'G502 X PLUS' "$artifacts/notifications.log" || fail "notification omitted device name"
grep -q '9%' "$artifacts/notifications.log" || fail "notification omitted 9 percent battery value"
# Dismiss the validated notification before opening the dashboard so Mako
# cannot cover its Close button during the real pointer interaction.
if [[ $desktop == sway ]]; then makoctl dismiss --all || fail "could not dismiss low-battery notification"; fi
# Open the real context menu, record it visibly, then dismiss it before screenshots.
pointer_click 3; sleep 1; capture context-menu
dismiss_menu
sleep .4
sleep 3; capture tray-9; crop_icon "$artifacts/tray-9.png" "$artifacts/icon-9.png"
capture_pixmap "$artifacts/pixmap-9.json"
if compare -metric AE "$artifacts/icon-63.png" "$artifacts/icon-9.png" null: 2>"$artifacts/icon-diff.txt"; then fail "tray pixels did not change after 63% -> 9%"; else status=$?; [[ $status == 1 ]] || fail "ImageMagick compare errored (status $status)"; fi
printf 'tray_icon_style = "percentage"\n' >"$config_file"
gdbus call --session --dest io.github.volty.Volty --object-path /StatusNotifierItem --method io.github.volty.Volty.ReloadPreferences >/dev/null || fail "tray preference reload failed"
wait_until 'percentage tray pixmap update' pixmap_changed_from "$artifacts/pixmap-9.json"
cp "$artifacts/pixmap-current.json" "$artifacts/pixmap-percentage.json"
capture tray-percentage; crop_icon "$artifacts/tray-percentage.png" "$artifacts/icon-percentage.png"
sleep 2
dashboard_open() {
  if [[ $desktop == sway ]]; then swaymsg -t get_tree -r | jq -e '.. | objects | select(.name? | strings | test("Volty"; "i"))' >/dev/null
  else xdotool search --onlyvisible --name '[Vv]olty' >/dev/null 2>&1; fi
}
dashboard_rendered() {
  local window geometry x y width height sample_width sample_height sample_x sample_y colors
  if [[ $desktop == sway ]]; then
    window=$(swaymsg -t get_tree -r | jq -r '.. | objects | select(.name? | strings | test("Volty"; "i")) | .id' | head -n1)
    geometry=$(swaymsg -t get_tree -r | jq -r --argjson id "$window" '.. | objects | select(.id? == $id) | .rect | [.x,.y,.width,.height] | @tsv' | head -n1)
    IFS=$'\t' read -r x y width height <<<"$geometry"
  else
    window=$(xdotool search --onlyvisible --name '[Vv]olty' | head -n1)
    eval "$(xdotool getwindowgeometry --shell "$window")"
    x=$X; y=$Y; width=$WIDTH; height=$HEIGHT
  fi
  [[ $x =~ ^[0-9]+$ && $y =~ ^[0-9]+$ && $width =~ ^[0-9]+$ && $height =~ ^[0-9]+$ ]] || return 1
  # Sample the central page area, away from the title bar, navigation icons,
  # desktop icons, and the window edges. A blank/transparent surface must not
  # pass merely because incidental desktop pixels vary elsewhere in the window.
  sample_width=$((width*2/3)); sample_height=$((height*2/3))
  sample_x=$((x+(width-sample_width)/2)); sample_y=$((y+54+(height-58-sample_height)/2))
  (( sample_width > 0 && sample_height > 0 )) || return 1
  screenshot "$artifacts/dashboard-render-check.png" || return 1
  colors=$(convert "$artifacts/dashboard-render-check.png" -crop "${sample_width}x${sample_height}+${sample_x}+${sample_y}" +repage -format '%k' info: 2>/dev/null) || return 1
  [[ $colors =~ ^[0-9]+$ ]] && (( colors >= 24 ))
}
pointer_click 1
wait_until 'dashboard opening' dashboard_open
wait_until 'meaningful dashboard content rendering' dashboard_rendered
# Require the content gate to pass on consecutive captures, so a transient
# expose/desktop frame cannot satisfy the wait before GPUI draws the page.
sleep 1
dashboard_rendered || wait_until 'stable dashboard content rendering' dashboard_rendered
capture dashboard
click_dashboard_close() {
  local x y width height close_x close_y
  if [[ $desktop == sway ]]; then
    local geometry
    geometry=$(swaymsg -t get_tree -r | jq -r '.. | objects | select(.name? | strings | test("Volty";"i")) | .rect | [.x,.y,.width,.height] | @tsv' | head -n1)
    IFS=$'\t' read -r x y width height <<<"$geometry"
  else
    local window
    window=$(xdotool search --onlyvisible --name '[Vv]olty' | head -n1)
    [[ -n $window ]] || return 1
    eval "$(xdotool getwindowgeometry --shell "$window")"
    width=$WIDTH; height=$HEIGHT
    [[ $width =~ ^[0-9]+$ && $height =~ ^[0-9]+$ ]] || return 1
    (( width >= 46 && height >= 49 )) || return 1
    xdotool mousemove --window "$window" "$((width - 23))" 24 click 1
    return
  fi
  [[ $x =~ ^[0-9]+$ && $y =~ ^[0-9]+$ && $width =~ ^[0-9]+$ && $height =~ ^[0-9]+$ ]] || return 1
  (( width >= 46 && height >= 49 )) || return 1
  close_x=$((x + width - 23))
  close_y=$((y + 24))
  sway_pointer_move "$close_x" "$close_y"
  qmp_event '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":true,"button":"left"}}]}}'
  sleep .15
  qmp_event '{"execute":"input-send-event","arguments":{"events":[{"type":"btn","data":{"down":false,"button":"left"}}]}}'
}
click_dashboard_close || fail "could not click dashboard Close button"
if [[ $desktop == sway ]]; then wait_until 'dashboard closing' bash -c '! swaymsg -t get_tree -r | jq -e ".. | objects | select(.name? | strings | test(\"Volty\";\"i\"))" >/dev/null'
else wait_until 'dashboard closing' bash -c '! xdotool search --onlyvisible --name "[Vv]olty" >/dev/null 2>&1'; fi
kill -0 "$app_pid" 2>/dev/null || fail "tray process exited when dashboard closed"
registered || fail "StatusNotifierItem unregistered when dashboard closed"
# Exercise persisted preferences and CLI autostart toggles without rebooting.
XDG_CONFIG_HOME="$app_config" /usr/bin/volty autostart enable
launcher="$artifacts/config/autostart/volty.desktop"
[[ -s $launcher ]] || fail "autostart enable did not create desktop entry"
grep -q '^\[Desktop Entry\]' "$launcher" && grep -q '^Exec=' "$launcher" || fail "invalid autostart desktop entry"
XDG_CONFIG_HOME="$app_config" /usr/bin/volty autostart disable
[[ ! -e $launcher ]] || fail "autostart disable left desktop entry installed"
pointer_click 3; sleep .5; capture quit-menu
dismiss_menu
sleep .3
# Validate the stable named action's ID before activation; fail if menu semantics drift.
menu_label=$(gdbus call --session --dest io.github.volty.Volty --object-path /MenuBar --method com.canonical.dbusmenu.GetProperty 3 label 2>/dev/null || true)
[[ $menu_label == *Quit* ]] || fail "menu ID 3 no longer resolves to Quit: $menu_label"
gdbus call --session --dest io.github.volty.Volty --object-path /MenuBar --method com.canonical.dbusmenu.Event 3 clicked '<0>' 0 >/dev/null
for _ in {1..80}; do kill -0 "$app_pid" 2>/dev/null || break; sleep .25; done
kill -0 "$app_pid" 2>/dev/null && fail "Volty stayed alive after Quit"
wait "$app_pid" || fail "Volty exited unsuccessfully"; app_pid=
if registered; then fail "StatusNotifierItem remained registered after Quit"; fi
"${app_env[@]}" umockdev-wrapper /usr/bin/volty tray >"$artifacts/volty-restart.log" 2>&1 & app_pid=$!
wait_until 'StatusNotifierItem re-registration after restart' registered
sleep 2; capture tray-restart; crop_icon "$artifacts/tray-restart.png" "$artifacts/icon-restart.png"
capture_pixmap "$artifacts/pixmap-restart.json"
cmp -s "$artifacts/pixmap-percentage.json" "$artifacts/pixmap-restart.json" || fail "percentage preference did not persist across restart"
kill "$app_pid" 2>/dev/null || true; wait "$app_pid" 2>/dev/null || true; app_pid=
echo "PASS: $desktop installed /usr/bin/volty end-to-end checks"
echo "Artifacts: $artifacts"
