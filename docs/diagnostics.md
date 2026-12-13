# Troubleshooting and diagnostics

## Linux desktop

Run `volty status` as your desktop user. It shows the source of each current
reading and prints discovery warnings in the terminal. It also works without
a display. For ongoing monitoring and recording, start `volty tray`.

- **No icon** — Check that the panel supports StatusNotifierItem and the desktop session has a D-Bus session bus. See [Linux setup](installation.md#ubuntu-2404-lts).
- **Missing device** — Wake it, check the connection and choose **Refresh now**. For Logitech USB devices, reload the packaged udev rules and reconnect the receiver. For Bluetooth devices, check that BlueZ or UPower exposes a battery reading.
- **No dashboard** — Run `volty --help`. If `dashboard` is absent, install the full package. Both editions need a Wayland or X11 display and a Vulkan driver for Settings.
- **Need a report** — Linux uses terminal commands for diagnostics. Follow the [Linux capture procedure](hardware-capture.md#linux-snapshots) and review the file before sharing it.

## Diagnose and report an issue

Choose **Show Advanced Options → Diagnose / Report an Issue** to open the
Windows Diagnose window. It shows recent app events, active configuration,
Bluetooth read status when that feature is enabled, and HID interfaces visible
to hidapi. It saves a text report under `%APPDATA%\Volty\reports` and a
machine-readable capture under `%APPDATA%\Volty\captures`.

The report includes HID IDs, usage information, and available manufacturer or
product names, but omits HID paths, serial numbers, and Bluetooth IDs or
addresses. Review both files before sharing; names and log messages may still
identify your setup. Nothing is uploaded automatically. **Copy Log** copies the
report, and **Open Issue** starts a GitHub issue draft.

To save only a capture, choose **Show Advanced Options → Save Hardware
Capture**. The tray status shows its file name and a Windows notification opens
the file. See [Hardware captures](hardware-capture.md) for its contents,
privacy properties, review steps, and submission workflow.

## Battery history dashboard

Open the battery history dashboard from the tray icon or the command line:

```powershell
volty dashboard
volty dashboard --days 14
volty dashboard --database .\battery-history.sqlite3
```

The full build starts in **Auto**. It loads up to seven days of readings for
each device, counting back from that device’s latest sample. Select an offline
mouse to see its last recorded session even when another device is reporting
now. **24h**, **7d** and **30d** count back from today. **All** shows the
retained history. Use `--days N` to start with a fixed window.

Select a time range to zoom or inspect readings, then export readings to CSV.
Open **Settings → Manage data** to pause recording, review cleanup by age or
inactivity, reset device preferences or delete diagnostic files. The tray-only
build provides `volty history --csv` for export.

Databases opened with `--database` are read-only. Raw HID traces
created with `volty hid sniff --output <path>` are stored at the selected path,
may contain button or keyboard input, and are not scanned or deleted by the
dashboard. All data stays local; nothing is uploaded.

## Memory footprint

The native GPUI dashboard runs in its own process on Windows and Linux.
Closing the window releases that process's memory. The measurements below
describe the older WebView2 dashboard.

On one Windows PC running Volty 0.17.0, the tray used **4.1 MiB of private
RAM** with the dashboard closed. Two snapshots with the seven-day dashboard
open showed **126–131 MiB total**, including the tray, the dashboard process,
and its six WebView2 processes. WebView2 accounted for most of the increase.

These figures use the Windows `WorkingSetPrivate` counter
(`Win32_PerfFormattedData_PerfProc_Process` in PowerShell), which counts
physical memory resident in RAM and private to each process. The figures
reflect snapshots on one machine and can vary with the system and workload.

## Command-line capture

From a PowerShell prompt, use the release executable or run through Cargo from
the repository root:

```powershell
volty capture
volty capture --strict
volty capture --output .\capture.volty.jsonl
volty capture inspect .\capture.volty.jsonl
volty capture replay .\capture.volty.jsonl
```

`--strict` omits model strings. `inspect` validates a saved capture and
`replay` checks whether its recorded HID or Bluetooth evidence can be decoded
again without hardware. Bluetooth evidence is recorded when the `bluetooth`
feature is enabled (the default for the tray); builds made with
`--no-default-features` can still inspect and replay Bluetooth records.

## HID diagnostics

The executable has explicit, on-demand HID++ diagnostics. They run before the
tray app's single-instance check; launching without a `hid` subcommand starts
the normal tray app.

```powershell
volty hid inspect
volty hid inspect --vid 0x046d --pid 0xc547 --usage-page 0xff00 --usage 0x0002
volty hid features --vid 0x046d --pid 0xc547 --usage-page 0xff00 --usage 0x0002 --device-index 0x01
volty hid trace .\device.hidtrace.jsonl
```

`inspect` lists matching interface IDs, usage page/usage, interface number,
bus, product name, and hidapi path. Paths appear only in this explicit command;
serial numbers are never printed. Selectors include `--vid`, `--pid`,
`--usage-page`, `--usage`, `--interface`, and `--path`. Commands opening a device
require exactly one interface match. Use `inspect` to narrow an ambiguous
selector. The USB interface number is not the HID++ `--device-index`, which
addresses a paired device behind a receiver.

`features` queries Root/FeatureSet and lists logical feature IDs with each
device's dynamically assigned runtime index, type, and version. Do not copy a
runtime index from one device to another. `volty hid raw` exists for exceptional
diagnostics but requires `--allow-state-changing` because arbitrary raw requests
cannot safely be classified as read-only. Prefer `inspect` and `features`.
Review diagnostic output before sharing it; interface paths can identify local
devices.

`sniff` is a separate, passive report-level trace for protocol investigation.
It requires `--include-input` because raw reports can contain buttons or
keystrokes, runs for at most 120 seconds, and refuses to overwrite a file.
`trace` validates the JSONL file and summarizes its report IDs and sizes. The
trace omits interface paths and serial numbers but must still be reviewed
before sharing. To record a trace, first identify one interface with `inspect`,
then run `sniff` using that interface's selectors and explicitly include input
reports. It sees input reports available to Volty, not USB traffic or
output/feature requests made by another application; see
[raw HID report traces](hardware-capture.md#raw-hid-report-traces).

For a worked Logitech example and device-development guidance, see
[HID support and adding devices](hid-battery-support.md).
For a battery support report, use the
[Hardware report issue template](https://github.com/polterbytes/volty-rs/issues/new?template=hardware-report.yml)
and attach a reviewed capture.
