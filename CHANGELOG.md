# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.2.0] - 2026-12-14

### Added

- Windows releases now include a separate tray-only standalone executable for monitoring, alerts, local history, Settings, and About without the dashboard.
- Volty now bundles compressed Inter fonts to reduce packaged application size.

### Changed

- Windows update downloads use the native system TLS implementation for more reliable update checks and downloads.
- Release builds use aggressive size optimization and binary stripping to reduce executable size.

## [1.1.0] - 2026-12-13

### Added

- Linux desktop support on Wayland and X11. Monitor supported peripherals through Logitech HID++, UPower, BlueZ and kernel power supplies. The tray records local history, sends low-battery notifications and can start at sign-in.
- Choose the full or tray-only Ubuntu 24.04 amd64 package. Both include Settings, About, hardware capture and replay. The full package adds the interactive dashboard and data management. An Arch Linux package recipe is available for Arch and Omarchy.
- Run `volty status` on Linux to see each battery reading and its source. Open Settings directly from the tray menu.
- Pick low, medium and high battery colors from swatches or enter hex values. Preview the color gradient and tray icon before saving.

### Changed

- Battery history opens in **Auto**. It fits the selected device’s latest week of recorded data, even if the device has been offline for weeks. Select **24h**, **7d**, **30d** or **All** for a fixed range.
- Find device monitoring, recording preferences and cleanup under **Settings → Manage data**. Settings now aligns labels and controls consistently at narrow and wide window sizes.
- Windows checks battery sources in parallel and tries wired devices and previously used receiver slots first to show initial readings sooner.
- The Microsoft Store edition exits cleanly when an update needs its files and registers with Windows to restart after the update.

### Fixed

- A Logitech G502 X PLUS connected over LIGHTSPEED appears once when both HID++ and UPower report it on Linux.
- The X11 dashboard displays its initial history and refreshes without requiring mouse movement or a window resize.

## [1.0.0-linux-rc.3] - 2026-12-13

### Fixed

- Volty now shows one live battery reading for a Logitech G502 X PLUS connected over LIGHTSPEED when both HID++ and UPower report it.

### Changed

- Linux now opens the native dashboard, settings, and About windows on Wayland and X11. The tray and `volty dashboard` show live readings without exporting HTML.

## [1.0.0-linux-rc.2] - 2026-12-13

### Added

- Linux release candidate for Ubuntu 24.04 LTS amd64, with live device readings, a tray icon, low-battery notifications, local history, dashboard export, and hardware capture and replay.

### Changed

- Dashboard, Settings, and About open as native windows on Wayland and X11.

## [1.0.0] - 2026-12-12

### Breaking changes

- `volty dashboard` now opens the native Windows dashboard directly. Remove `--window` from existing commands. HTML export and the `--output` and `--no-open` options have been removed. To save readings, select a time range in Battery history and export the readings as CSV.

### Added

- Compare devices on an interactive battery chart. Hover over the chart or use the arrow keys to inspect readings, charging state and available voltage. Zoom into a time range to investigate a drop.
- See estimated time remaining, charging progress and discharge rates alongside recorded history. Forecasts are shown separately from measured readings.
- Manage monitoring and history recording independently for each device. Review affected data before clearing readings or diagnostic files.

### Changed

- The dashboard, Settings and About now share one native window with light and dark themes. WebView2 is no longer required.
- Single-device history uses the full window width. Short sessions are easier to spot in long histories, and the cursor snaps to nearby readings without filling offline gaps.
- The default polling interval is now 5 seconds instead of 120 seconds. Existing custom intervals are preserved.
- Volty now records battery history in the background so database writes do not block tray interactions.

### Fixed

- Updated the portable updater to verify downloads against the current GitHub repository.

## [0.18.0-linux-rc.2] - 2026-12-05

### Added

- Linux desktop beta for Ubuntu 24.04 LTS amd64 with live peripheral battery readings, a tray icon, low-battery notifications, local history, dashboard export, and hardware capture and replay.
- The Debian package installs an application launcher and udev access rules for supported devices. Start Volty from the applications menu or run `volty tray` in a desktop session with StatusNotifierItem support.

## [0.18.0-tray-only.1] - 2026-11-29

### Added

- Published a portable Windows x64 tray-only prerelease with battery readings, alerts, native Settings, and About. Left-click the tray icon to open Settings.
- The tray-only build omits the battery dashboard, its history and data-management pages, HTML dashboard export, and in-app updates.

## [0.17.0] - 2026-11-24

### Added

- Logitech G502 X PLUS now shares one battery history across USB and LIGHTSPEED when its HID++ unit ID is available. If both connections report in the same poll, Volty uses the USB reading.

### Fixed

- Prevented duplicate slot entries while the G502 X PLUS is connected by USB and hid invalid wired slot entries from older dashboard history.

### Documentation

- Documented G502 X PLUS support and clarified Windows installation and tray usage in the README.

## [0.16.0] - 2026-11-18

### Added

- Added an x64 Microsoft Store package with Store-managed updates and opt-in startup through Windows Settings.
- Added an x64 WinGet portable package with a `volty` command and WinGet-managed upgrades.

## [0.15.0] - 2026-11-09

### Changed

- Tray icon colors now blend smoothly between the configured red, yellow, and green percentage points.
- Refined the Settings window layout and show Windows startup errors in place of helper text.
- Ctrl+C now requests a clean shutdown when Volty is launched from a console.
- Centered percentage-only tray icon text at both supported icon sizes.

## [0.14.0] - 2026-11-07

### Added

- Added a native Settings window for battery alerts, tray icon options, selected battery, and Windows startup behavior.
- Added System, Light, and Dark app themes, editable battery color cutoffs and colors, and a live tray icon preview.

### Fixed

- Clarified what to check when Volty has no battery readings.
- Limited settings preview redraws to the affected color map and icon areas while adjusting the preview.

## [0.13.0] - 2026-11-07

### Added

- Added configurable tray icon themes (system, light, or dark), battery or percentage-only styles, and an optional percentage overlay. Theme and style choices can be saved from the advanced tray menu or set in `config.toml`.

### Changed

- Improved tray battery icon readability in light and dark themes with theme-aware outlines and Segoe UI percentage digits.

## [0.12.0] - 2026-11-07

### Changed

- Improved tray battery icon readability in light and dark themes with theme-aware outlines and Segoe UI percentage digits.

## [0.11.0] - 2026-11-06

### Added

- Added a refresh action to the battery dashboard.

### Changed

- Redesigned the dashboard with a clearer summary-first layout, responsive controls and cards, and system-aware light and dark colors.
- Native Windows tray menus now follow the system light or dark theme.

## [0.10.3] - 2026-11-02

### Changed

- Volty asks before changing an enabled Start on Boot entry to a different executable; in-app updates preserve the startup choice and do not repeat the prompt on restart.

## [0.10.2] - 2026-11-01

### Fixed

- Improved Bluetooth battery discovery by correlating connected Classic Bluetooth devices with their PnP battery endpoints.
- Reopening the dashboard now focuses and refreshes its existing window.

## [0.10.1] - 2026-11-01

### Fixed

- Update dialogs now appear above other windows and request focus, including the update progress window.

## [0.10.0] - 2026-11-01

### Added

- The native dashboard can pause or resume history recording per device, preview and remove stored history, clear device-specific Volty preferences, and manage saved captures and diagnostic reports.
- Clicking an update-available notification opens the update confirmation prompt.

### Fixed

- Updates are blocked while another Volty instance is running, preventing replacement of an executable that is still in use.
- Improved Windows window-message cleanup and corrected text termination in native error dialogs.

## [0.9.1] - 2026-11-01

### Fixed

- Avoided a spurious console-attachment error when the app is launched without a parent console, including during updater restarts.

## [0.9.0] - 2026-11-01

### Added

- Volty now checks for stable releases at startup and once per day while running. When an update is available, Windows shows a notification and the tray menu offers **Update available!**; installation still requires confirmation.
- The log now records `Volty stopped` on every clean exit, warns at startup when the previous run ended without one (killed, crashed or power loss, with its last heartbeat), and warns when the tray loop did not run for over 2.5 minutes (system sleep, suspended process or hang).

## [0.8.0] - 2026-11-01

### Added

- Added a small progress window during tray updates showing download progress, verification, and restart status.

## [0.7.0] - 2026-11-01

### Changed

- Enabled Bluetooth battery monitoring by default in the tray app. The Baseus Bass BS2 Lite is hardware-validated; broader Bluetooth support remains experimental, and BLE GATT has not been validated on hardware.

## [0.6.0] - 2026-11-01

### Added

- Added an opt-in GitHub release update check to the tray menu. Updates are checksum-verified, staged beside the per-user helper, and atomically replace the running executable after shutdown while preserving its path and Windows startup entry.
- Left-clicking the tray icon opens the local battery-history dashboard in a native WebView2 window, falling back to the default browser if WebView2 is unavailable. `volty dashboard` still writes a self-contained HTML file and opens it in the browser by default; `--window` selects the native window. Nothing is uploaded.
- XInput gamepad battery monitoring uses Windows' coarse battery levels and presents them as estimates rather than exact percentages.
- Experimental battery readings for Flydigi controllers using the vendor HID protocol, reported in 20% steps with charging state. Synthetic-tested only; no named device has been hardware-validated.
- Bounded raw HID input-report tracing for diagnostics, with capture replay support.

### Changed

- Hardware captures now preserve whether a battery percentage is exact or estimated; the capture schema also supports raw HID traces.
- Centralized the Volty application icon across native windows and added its favicon to dashboard HTML.
- Enlarged the digits in percentage tray icons.

## [0.5.0] - 2026-11-01

### Added

- **Save Hardware Capture** tray action writes a `.volty.jsonl` snapshot without opening the Diagnose window, shows the saved file name in the tray status line, and sends a clickable notification that opens the capture.

### Changed

- The tray menu now uses the compact percentage/ETA/last-seen format, shows a single status line for one monitored device instead of repeating it as a device row, and omits the pinned device from the remaining device rows. Menu item text is bounded so a long device name or error cannot stretch the popup.
- The tray menu now starts in a compact basic mode. **Show Advanced Options** reveals tray customization and technical actions; the choice persists in local state.
- Reorganized the user and developer documentation into a browsable documentation site, with installation, configuration, troubleshooting, device support, and development guides.

### Fixed

- Notification and configuration error details no longer appear as unbounded menu rows; the summary carries the configuration error and per-device notification failures are marked compactly.

## [0.4.0] - 2026-10-31

### Added

- Battery Voltage (`0x1001`) fallback for HID++ devices without Unified Battery (`0x1004`) or legacy Battery Status (`0x1000`). The percentage is estimated from a documented single-cell LiPo curve, measured millivolts are retained in `BatteryStatus` and hardware captures, and `volty capture replay` decodes them offline. This path is synthetic-tested only and not hardware-validated.
- Multiple configurable low-battery thresholds (`low_battery_thresholds`, 20/10/5 by default), each firing once per discharge cycle, with a repeat cooldown after the lowest threshold. The old singular `low_battery_threshold` key now reports the replacement setting.
- Local battery history: the tray records monitored-device samples in `%LOCALAPPDATA%\Volty\battery-history.sqlite3`, and `volty history` summarizes or exports them as CSV. Samples are deduplicated within five minutes and pruned after 30 days; nothing is uploaded.
- Tray display modes: switch between the battery glyph and a numeric percentage icon, and optionally pin the icon to one discovered device. Both choices persist in local SQLite state.
- Last-seen age and stale markers in tray status lines and tooltips. `stale_after_minutes` (15 by default) controls when a reading is marked stale, and labels refresh about once a minute.

### Changed

- Logs now use one file per local day (`volty-YYYY-MM-DD.log`) and remove daily files older than seven days. Each daily file still rotates at 5 MiB with one `.1` backup, and an existing `volty.log` is moved into the current day's file.
- Raised the minimum supported Rust version to 1.99.0 and refreshed the dependency set, including `tray-icon` 0.26, `toml` 1.1, `toml_edit` 0.25, `windows-sys` 0.61, `winreg` 0.56, `rusqlite` 0.41.1, and the `notify` 9.0 release candidate. Linux-only GTK dependencies of `tray-icon` are no longer included in `Cargo.lock`.

### Fixed

- Bluetooth battery readings now require Windows to report the device as connected. Paired-but-disconnected devices no longer keep reporting a stale PnP battery percentage or remain in the tracked-device list.

## [0.3.1] - 2026-10-29

### Changed

- The tray hover tooltip now shows one compact line per device with its name, battery percentage, and ETA when one is available, instead of falling back to summary text when the full menu labels do not fit. Charge-level wording is kept in the expanded menu only.

### Fixed

- Fixed a crash on the second Bluetooth scan: Windows Runtime was initialized and torn down for every scan while the Windows bindings cache activation factories process-wide. It now stays initialized for each scanning thread's lifetime.

## [0.3.0] - 2026-10-29

### Added

- Added `volty capture` for read-only hardware snapshots, with `--output` and `--strict` (privacy profile) options. The tray Diagnose action writes the same `.volty.jsonl` format.
- Hardware captures can now include Bluetooth evidence: capture-local `bt-N` device records plus raw Windows battery-property and GATT Battery Level payloads. `volty capture replay` re-decodes that evidence without hardware in default builds. Captures never contain Bluetooth addresses or opaque Windows device ids; recording requires a tray build with the opt-in `bluetooth` feature.
- Added `volty capture inspect` and `volty capture replay` for offline schema checks and decoder/reading verification, plus synthetic and reviewed hardware fixtures under `tests/hardware`.
- Generic HID capture samples now include charging and discharging state bits so layout replay can reproduce the normalized battery state without full input reports.
- Snapshot capture now uses previously discovered HID++ slots when available, avoiding a full multi-slot probe on the common path.
- Documented the hardware capture format and workflow, and added a **Hardware report** issue template for device-specific battery behavior.
- The Diagnose window now also saves a redacted `.volty.jsonl` diagnostic capture for local review; captures are not uploaded automatically.

### Changed

- Added a tested-device table to the README with each device's connection, battery backend, verified functionality, and support status. The table tracks verified, experimental, and known-unsupported hardware and is the place to add newly tested devices.
- `volty-bluetooth` now keeps the pure property and GATT decoders available by default and gates the Windows backend behind its default `windows-backend` feature. The tray enables that backend only with its opt-in `bluetooth` feature, so hardware capture replay works in default builds.
- Corrected the HID support documentation to describe generic HID battery support as implemented, name the Logitech G502 X Superlight RGB as the current primary use case, and remove stale "Logitech-only" claims. No new hardware validation is claimed.
- Hardened CI: Clippy, tests, and builds run with `--locked`, tests use `--all-features`, a Rust 1.89.0 MSRV job checks the workspace, and an Ubuntu job runs `cargo audit --deny warnings` against `Cargo.lock`.
- **Breaking:** introduced the `BatteryProvider` trait in `volty-battery`. A provider yields readings keyed by a stable `DeviceId` plus a `DeviceLabel` and `BatteryStatus`; the tray polls a list of providers (`HidProvider`, and `BluetoothProvider` with the `bluetooth` feature) instead of hard-coding the HID query and a Bluetooth branch.
- **Breaking:** `BatteryStatus.source` is now a plain `&'static str` label set by each backend; the transport-specific `BatterySource` enum is removed from `volty-battery`.
- **Breaking:** renamed the HID catalog vocabulary to be device-neutral: `MouseModel` → `HidBatteryDevice`, `SUPPORTED_MICE` → `SUPPORTED_HID_DEVICES`, `resolve_mouse_model` → `resolve_hid_device`, `AmbiguousMouseModel` → `AmbiguousHidDevice`, `LogitechHidppMouse` → `LogitechHidppDevice`.
- Extracted a `DeviceSession` from the tray `App`: the poller, latest/pending readings, discovered devices and ETA state now live behind one service that the UI consumes.
- `volty-hid` command/profile code (`volty hid` diagnostics, TOML profiles) is behind the new `profile` feature, so protocol-only consumers no longer pull in `toml`. The tray enables it.
- Documented the provider model, stable identity, the Bluetooth promotion criterion (one trustworthy Windows reading with a stable id) and the Windows-only platform scope in the README and `docs/`.
- Reuse one HID context for device opens instead of re-enumerating all HID devices per query.
- Persist recent-device order once per session and run SQLite in WAL mode, removing a synced write per poll.
- Skip redundant tray icon, tooltip and menu updates when nothing changed.
- Track a long-run discharge rate per device (percent lost over the time Volty was running and watching it, excluding downtime, gaps, charging and level increases), persist it in the local state, and use it for the battery ETA right after startup until the recent-window estimate is available.
- Track log file size in memory instead of querying file metadata on every log line.
- The tray loop now blocks on a Win32 event plus the message queue (`MsgWaitForMultipleObjects`) instead of sleeping and polling; poll results and config-file changes wake it. Idle wakeups drop to zero.
- **Breaking:** removed the `ui_poll_interval_ms` config key (the loop is event-driven); remove it from `config.toml`, as unknown keys are a config error.
- Added generic HID battery support: any HID interface whose report descriptor declares a battery level (Generic Device Controls *Battery Strength*, or Battery System relative/absolute state of charge, or remaining ÷ full-charge capacity) is now read through the Windows HID parser and shown as "HID Battery", with charging state when the Battery System page reports it. Vendor-defined pages are skipped, probe results are cached per interface and dropped when the device disappears.
- HID++ polls cache each slot's battery feature index and unified-battery capabilities, so a steady-state poll is one transaction instead of three or four; a failed cached read rediscovers the layout. Discovery of an empty slot now gives up after 1 s instead of 2 s.
- Trace-level strings are no longer formatted unless the log level is `trace`; as a result, trace lines from HID discovery no longer appear in the diagnostics window at lower log levels.

### Fixed

- HID device identity no longer depends on the Windows interface path. Ids are now `hid:{stable key}#{slot}` where the key is derived from VID/PID, interface number, usage page/usage and a hash of the serial number (identical twins are split deterministically). The slot cache, monitor flags and low-battery alert de-duplication therefore survive USB re-enumeration instead of splitting.
- Bluetooth PnP battery reads now request the correct `DEVPKEY_Device_BatteryLevel` property (`{104EA319-6EE2-4701-BD47-8DDBF425BBE5}, 2`). The previous key never contained a value, so devices that expose `System.Devices.BatteryLife` only through a PnP node produced no reading. Validated with a Baseus Bass BS2 Lite headset; the opt-in Bluetooth feature remains off by default while BLE GATT and broader hardware coverage are unverified.

### Migration

- Local state schema version 2: the `recent_devices` table is keyed by `interface_key` instead of `interface_path`. On first start the old path-keyed table is dropped and existing `hid:` entries are removed from monitored-device flags and notified discharge cycles, so per-device monitor choices and alert latches for HID devices reset once. Bluetooth ids are unchanged.

## [0.2.1] - 2026-10-28

### Changed

- Refreshed the README: added CI/release/license badges, corrected the tray menu action name (**Discover Devices Now**), documented per-device monitoring, log rotation, MSRV, the CI check commands, and the release procedure.
- Introduced this changelog's release workflow: user-facing changes are recorded under `[Unreleased]` and moved under a version heading on release.

- Split `volty-hid` (`interface`, `hid`, `device`), the Bluetooth backend (`budget`, `winrt`, `classic`, `setupapi`, `ble`) and the About/Diagnose windows into focused modules; no function in non-test code exceeds 100 lines.
- Added a Windows CI workflow (fmt, clippy `-D warnings`, tests, Bluetooth build); releases are now gated on the same checks.
- Unified crate licensing and shared dependency versions via the workspace manifest; internal crates are `publish = false`.
- Added an MIT `LICENSE` file; `volty-hid` is now MIT-only like the rest of the workspace.
- Added unit tests for tray menu logic, notification latches, local state, and extracted Win32 layout helpers.
- Enabled workspace lints (`undocumented_unsafe_blocks`, `unsafe_op_in_unsafe_fn`, `dbg_macro`, `todo`, `unimplemented`) and documented the safety invariant of every `unsafe` block.

### Fixed

- Hardened Win32/SetupAPI FFI: clipboard memory and locks are released through RAII guards, wide strings with interior NULs are rejected, API-reported buffer sizes are bounded, and window-state/`SetStdHandle`/monitor-lookup error paths no longer lose or misreport errors.
- Split the tray application into focused modules (`app/*`, `tray/*`, shared `win32` helpers) and decomposed the monolithic event loop and device query.
- Bluetooth scans now share a single overall time budget across the classic, SetupAPI, and BLE phases; partial results are kept with a warning.
- The log file now rotates at 5 MiB, keeping one `.1` backup.
- Resolved all Clippy warnings and removed runtime `unwrap` panics in HID selection and report parsing.

## [0.2.0] - 2026-10-26

### Added

- Added Windows Bluetooth battery monitoring and device discovery, including support for compatible headphones.
- Added SQLite-backed monitored-device preferences and recent-device state with prioritized HID polling.
- Added a tray action to reset Volty configuration and local state.
- Added a configurable UI polling interval and sustained-run performance assessment.

### Changed

- Restored Ctrl+C handling when launched from a terminal while keeping Explorer launches console-free.
- Improved Bluetooth discovery, HFP service handling, and diagnostics.
- Consolidated battery readings in the shared `volty-battery` crate and refined HID++ battery support.
- Refined battery notification and configuration handling, About-window layout, and font rendering.
- Updated device-support and Bluetooth documentation.

## [0.1.0] - 2026-10-26

### Added

- Initial portable Windows system-tray battery monitor with Logitech HID++ 2.0 support.
- Dynamic percentage tray icon, configurable battery thresholds and color coding, and threshold notifications.
- Native diagnostics window with HID details, log copying, and GitHub issue draft support.
- Sleep and reconnect handling for supported wireless devices.
