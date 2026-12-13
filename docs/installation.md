# Install and run

## Download a release

Download the latest
[Volty release](https://github.com/polterbytes/volty-rs/releases/latest).
For a standard 64-bit Windows PC, choose
`Volty-vX.Y.Z-x86_64-pc-windows-msvc.exe`. The matching `.sha256` file contains
the executable's SHA-256 checksum. The standalone executable requires the
[x64 Microsoft Visual C++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).

Save the executable where you want to keep it, then double-click it. Volty
starts in the Windows notification area. To start it automatically when you
sign in, open **Settings...** from the tray icon and enable **Start with
Windows**. This setting applies to the current Windows user and does not
require administrator privileges. If enabled, Windows starts Volty from the
executable's current location, so keep the file there. If you launch a
different Volty copy while startup is enabled, Volty asks whether to change the
startup entry to that executable; declining leaves the existing entry
unchanged. If you manually install a newer release in a different location,
launch it and confirm the change. The in-app updater replaces the executable
in place, preserving the startup path; its restart does not show a second
confirmation.

## Install through WinGet

Once the package is listed in the WinGet community source, install it with:

```powershell
winget install --id Polterbytes.Volty --exact --source winget
volty
```

Quit Volty from the tray before running
`winget upgrade --id Polterbytes.Volty --exact --source winget`. WinGet
installs the portable executable for your Windows user and handles upgrades.

## Microsoft Store

The Microsoft Store package receives updates through the Store. Volty can close for an update and asks Windows to restart it afterwards. To start this
edition at sign-in, enable **volty-rs** in **Windows Settings → Apps → Startup**.

## Ubuntu 24.04 LTS

Download one package and its matching `.sha256` file from the
[Volty releases page](https://github.com/polterbytes/volty-rs/releases).
Both builds target amd64 and install the same `volty` command.

| Build | Release file for 1.1.0 | Clicking the tray icon opens |
| --- | --- | --- |
| Full | `Volty-v1.1.0-linux-amd64.deb` | Battery history |
| Tray-only | `Volty-v1.1.0-linux-amd64-tray-only.deb` | Settings |

Both builds support monitoring, notifications, local history, Settings, About
and the capture tools. Choose the full build for `volty dashboard`, interactive
charts, CSV export from the chart and **Settings → Manage data**. The packages
are mutually exclusive. Switching builds replaces the installed package and
keeps your per-user settings and history.

In the download directory, set `file` to the package you chose, then verify
the checksum and install it.

```sh
file=Volty-v1.1.0-linux-amd64.deb
sha256sum --check "$file.sha256" && sudo apt install "./$file"
```

Open **Volty** from the applications menu or run `volty tray` as your desktop
user. The tray icon requires a desktop session with StatusNotifierItem
support, such as Waybar with the tray module, Xfce with the Status Tray
plugin, or GNOME with the AppIndicator extension enabled. Native windows
require a Vulkan driver and a Wayland or X11 session.

The tray menu lists device readings, **Settings**, **Refresh now** and **Quit**.
The full build also offers **Open dashboard**. Linux polls every 30 seconds.
Use **Refresh now** to check immediately after connecting a device. For
diagnostics, see [Linux troubleshooting](diagnostics.md#linux-desktop).

If a supported USB HID device was already plugged in, run
`sudo udevadm control --reload-rules` and reconnect the device so udev can
apply the packaged access rule.

Check the installed version with `dpkg-query -W volty` or
`dpkg-query -W volty-tray-only`. Run `volty --help` to list the commands
in your build.

- `volty status` prints live peripheral readings and their sources.
- `volty history --csv` shows samples collected while the tray was running.
- `volty dashboard` opens battery history in the full build.
- `volty settings` opens alerts, appearance, and sign-in preferences. `volty about` opens About Volty.
- `volty autostart enable` starts the installed tray at login for the current
  user. Use `volty autostart disable` to turn it off.

Quit Volty and install the newer verified `.deb` with the same `apt install`
command to upgrade. Remove the installed build with `sudo apt remove volty`
or `sudo apt remove volty-tray-only`. Both operations
preserve user data in `$XDG_STATE_HOME/volty`, which defaults to
`~/.local/state/volty` when `XDG_STATE_HOME` is unset.

## Arch Linux and Omarchy

The x86-64 Arch package installs Volty, its desktop launcher, and its udev
rules. To build the native GUI from this checkout, run `makepkg -si` in
`packaging/arch` on an up-to-date Arch system with `base-devel` installed.
Install a Vulkan driver for your GPU.

Open **Volty** from the applications menu or run `volty tray` as your desktop
user. If a supported USB device or receiver was already plugged in, reload the
udev rules with `sudo udevadm control --reload-rules` and reconnect the device.
Use `sudo pacman -R volty` to remove the package.

## Use the Windows tray app

Volty monitors supported devices while it runs. The icon shows the lowest
reported battery level by default; you can pin a device or choose a numeric
percentage icon. Hover over the icon for a compact line per device, including
its name, percentage, estimated remaining time when available, and last-seen age.
The battery icon adapts its outline for readability in light and dark Windows
themes, and percentage digits use Segoe UI. A reading is marked `stale` after
the configured stale period.

![Volty tray icon showing battery status](tray.png)

### If no battery reading appears

The tray status **No battery readings · check Monitored Devices** means Volty
has no battery readings from monitored devices right now. Right-click the icon
and open **Monitored Devices**: checked devices are monitored; uncheck a device
to exclude it, or check it to include it.

If your device is missing from the list, make sure it is on and connected, then
right-click **Show Advanced Options → Discover Devices Now** to scan again.
Volty can only read battery data that Windows exposes through a supported
interface. If the device still does not appear, check the
[tested devices and limitations](device-support.md).

Low-battery alerts are Windows notifications. They are enabled by default and
fire at 20%, 10%, and 5% once per discharge cycle. Their thresholds and repeat
cooldown are configurable.

![Volty low-battery notification](notification.png)

Right-click the icon for the compact menu: manage **Monitored Devices**, open
**Settings...**, open **About Volty**, or quit. The standalone download checks
for updates on startup and once per day while running. When a stable GitHub
release is available, Windows shows a notification and the tray item changes to
**Update available!**; selecting it asks before downloading. You can also select
**Check for Updates...** to check manually. Volty verifies the executable
against the release's SHA-256 file, then restarts through a temporary helper that
replaces the executable at its current location. The existing startup entry
keeps pointing to that same path. The destination folder must be writable by
your Windows user; if an update cannot be installed, Volty restarts the previous
version and reports the error. Existing installations must install the first
release that includes this updater manually; later releases can be installed
from the tray menu.

**Show Advanced Options** reveals manual discovery, advanced configuration
and log access, hardware capture, diagnostics, and reset. The
advanced-menu choice is saved locally; **Reset Volty** returns to the compact
menu.

The native tray menu follows the current Windows light or dark theme. The
dashboard uses the same system-aware appearance.

## Battery history dashboard

In the full build, click the tray icon or run `volty dashboard`. Select a
device to see its battery trend, estimated time remaining, activity and
individual readings. **Auto** fits the selected device’s recent readings.
Choose **24h**, **7d**, **30d** or **All** to compare devices over a fixed range.

Open **Settings → Manage data** to change monitoring or recording for a device,
review old readings and remove diagnostic files. Pausing recording keeps live
monitoring and alerts active. Turning monitoring off also stops recording.
See [Dashboard options and data controls](diagnostics.md#battery-history-dashboard).

## Tray icon settings

Open **Settings → Appearance & tray** to choose **Battery level** or
**Percentage**, show digits inside the battery or pin a device. **Automatic**
shows the lowest available monitored battery. The icon theme can follow
Windows or use automatic contrast on Linux. Light and dark overrides are
available on both platforms.

In **Settings → Battery colors**, click a swatch or type a `#RRGGBB` value.
Set the low and medium thresholds, choose a preview level and compare the
icon on light and dark backgrounds. Select **Save changes** to apply it.

## Reset Volty

On Windows, **Reset Volty** asks for confirmation, deletes `%APPDATA%\Volty\config.toml` and
`%LOCALAPPDATA%\Volty\device-state.sqlite3`, disables Windows startup, and
clears the old first-run startup preference. Volty then reinitializes with
fresh defaults, including the compact tray menu. Logs and the battery history
database are retained.
