#!/usr/bin/env bash
set -Eeuo pipefail

readonly ROOT=/opt/volty-e2e/guest
readonly USER_NAME=volty
readonly HOME_DIR=/home/volty
readonly DESKTOP=${1:-}

fail() { printf 'provision: %s\n' "$*" >&2; exit 1; }
[[ $EUID -eq 0 ]] || fail 'must run as root'
[[ $# -eq 1 ]] || fail 'usage: provision.sh DESKTOP (sway or xfce)'
[[ $DESKTOP == sway || $DESKTOP == xfce ]] || fail "unsupported desktop: $DESKTOP (expected sway or xfce)"
id "$USER_NAME" >/dev/null 2>&1 || fail "user $USER_NAME does not exist"
[[ $(getent passwd "$USER_NAME" | cut -d: -f7) == /bin/bash ]] || fail "$USER_NAME must use /bin/bash"
command -v sudo >/dev/null || fail 'sudo is required'
[[ -d $ROOT ]] || fail "guest assets directory missing: $ROOT"

export DEBIAN_FRONTEND=noninteractive
apt-get update
packages=(build-essential pkg-config libumockdev-dev umockdev dbus-bin dbus-user-session libglib2.0-bin libglib2.0-dev jq xdotool x11-utils x11-xserver-utils imagemagick mesa-vulkan-drivers fonts-dejavu-core dbus-x11)
if [[ $DESKTOP == sway ]]; then
  packages+=(sway waybar foot xwayland grim mako-notifier seatd)
else
  packages+=(xfce4 xfce4-panel xfce4-session xfce4-settings xfce4-terminal xfce4-notifyd lightdm xorg xserver-xorg-video-all)
fi
apt-get install -y --no-install-recommends "${packages[@]}"

install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.config"
if [[ $DESKTOP == sway ]]; then
  install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.config/sway" "$HOME_DIR/.config/waybar"
  install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.local/bin"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0644 "$ROOT/sway/config" "$HOME_DIR/.config/sway/config"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0644 "$ROOT/waybar/config" "$HOME_DIR/.config/waybar/config"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0644 "$ROOT/waybar/style.css" "$HOME_DIR/.config/waybar/style.css"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0755 "$ROOT/session-env.sh" "$HOME_DIR/.local/bin/volty-session-env"
  install -d /etc/systemd/system/getty@tty1.service.d
  cat >/etc/systemd/system/getty@tty1.service.d/override.conf <<'EOF'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin volty --noclear %I $TERM
EOF
  cat >"$HOME_DIR/.bash_profile" <<'EOF'
if [[ $(tty 2>/dev/null) == /dev/tty1 ]]; then
  export WLR_BACKENDS=headless,libinput WLR_RENDERER=pixman WLR_HEADLESS_OUTPUTS=1
  exec sway
fi
EOF
  chown "$USER_NAME:$USER_NAME" "$HOME_DIR/.bash_profile"
  systemctl daemon-reload
  systemctl enable getty@tty1.service
else
  install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.config/xfce4/xfconf/xfce-perchannel-xml"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0644 "$ROOT/xfce/xfce4-panel.xml" "$HOME_DIR/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml"
  install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.config/autostart"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0644 "$ROOT/xfce/volty-session-env.desktop" "$HOME_DIR/.config/autostart/volty-session-env.desktop"
  install -d -o "$USER_NAME" -g "$USER_NAME" "$HOME_DIR/.local/bin"
  install -o "$USER_NAME" -g "$USER_NAME" -m 0755 "$ROOT/session-env.sh" "$HOME_DIR/.local/bin/volty-session-env"
  install -d /etc/lightdm/lightdm.conf.d
  cat >/etc/lightdm/lightdm.conf.d/50-volty-autologin.conf <<'EOF'
[Seat:*]
autologin-user=volty
autologin-user-timeout=0
user-session=xfce
greeter-hide-users=true
EOF
  systemctl enable lightdm
fi

printf 'Provisioned %s for %s. Desktop login starts at boot.\n' "$USER_NAME" "$DESKTOP"
