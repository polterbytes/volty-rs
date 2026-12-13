# Build and test

## Requirements

Build the tray application on Windows 10/11 with the `x86_64-pc-windows-msvc`
Rust toolchain. The minimum supported Rust version is 1.100.0; stable Rust is
recommended. The release executable is written to `target\release\volty.exe`.

## Build and validate

From the workspace root:

```powershell
cargo build --release --package volty-tray --locked
cargo test --workspace --all-features --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

CI also builds the tray with its default Bluetooth feature, checks the
workspace on Rust 1.100.0, and audits dependencies:

```powershell
cargo build -p volty-tray --locked
cargo check --workspace --all-features --locked
cargo audit --deny warnings
```

The audit checks the shared lockfile and fails on vulnerabilities and advisory warnings for either platform.

Protocol frame tests use mock byte buffers and do not need connected hardware.
Device communication, Windows HID parsing, Bluetooth discovery, and tray
behavior need Windows and compatible hardware. A successful diagnostic command
alone does not establish that the tray polls a device; verify it through the
normal tray path.

## Linux desktop

On Debian or Ubuntu, install `pkg-config`, `libudev-dev`, `libdbus-1-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libfontconfig-dev`, and `libvulkan-dev`.
Use a normal desktop account to check hardware access. The status command also
runs in a terminal without a graphical session.

```sh
cargo build -p volty-tray --locked
target/debug/volty status
target/debug/volty dashboard
target/debug/volty tray
target/debug/volty capture inspect tests/hardware/g502x-plus-unified.volty.jsonl
target/debug/volty capture replay tests/hardware/g502x-plus-unified.volty.jsonl
```

Run `cargo test --workspace --all-features --locked` with `dbus-daemon` and
`busctl` installed. The Linux desktop integration test starts a private bus
with a synthetic BlueZ headset and checks the CLI, running tray, history
database, and live dashboard readings. Ubuntu packaging CI also installs, upgrades,
and removes the built package. For physical device tests, follow the
[Linux capture procedure](hardware-capture.md#linux-snapshots).

### Linux packages

The default build includes the dashboard. For a tray-only development build,
run `cargo build -p volty-tray --locked --no-default-features --features bluetooth`.
The tray opens Settings. Battery history remains available through `volty history`.
Both editions need the native UI dependencies for Settings and About.

On Ubuntu 24.04 amd64, install `desktop-file-utils`, `dpkg-dev` and `jq`
alongside the build dependencies above. Run these commands from the workspace
root to create both packages and their SHA-256 files.

```sh
bash scripts/build-deb.sh dist
bash scripts/build-deb.sh dist "" tray-only
```

The second argument optionally checks the release tag against the Cargo version.
CI runs `scripts/smoke-deb.sh` separately for each package on a disposable host.
The smoke test installs, upgrades and removes the package. The two packages
conflict because both supply `/usr/bin/volty` and the same desktop launcher.

### Linux desktop E2E on a KVM host

The host runner builds the Debian package from the current checkout unless
`--deb PATH` is supplied. It boots disposable Ubuntu 24.04 guests for Sway or
Xfce, provisions a cached base image, installs the package, and saves logs and
screenshots under `artifacts/linux-e2e/`. It does not use or modify a separate
VM directory. The cache defaults to `~/volty-linux-e2e`; set
`VOLTY_E2E_CACHE` to move it. Set `VOLTY_E2E_IMAGE_DIR` to use an existing
verified image directory. If `~/volty25-vm` already contains all four expected
image and verification files, the runner detects and verifies it automatically.

On Ubuntu, install the host tools and grant the account KVM access:

```sh
sudo apt-get install qemu-system-x86 qemu-utils cloud-image-utils openssh-client openssh-server gnupg coreutils iproute2 util-linux dpkg-dev curl
sudo usermod -aG kvm "$USER"
```

Log in again after adding the KVM group. The runner uses KVM directly when
`/dev/kvm` is accessible; otherwise it requires passwordless `sudo` to start
QEMU. The host needs outbound access to Ubuntu package mirrors during guest
provisioning. Provisioning can take a while on the first run.

Fetch a current Noble cloud image and its signed checksum files, then import
Canonical's cloud image key and check its full fingerprint. The pinned
fingerprint is `D2EB44626FDDC30B513D5BB71A5D6C4C7DB87C81`.

```sh
image_dir="${VOLTY_E2E_IMAGE_DIR:-$HOME/volty-linux-e2e/images}"
mkdir -p "$image_dir"
cd "$image_dir"
curl -fLO https://cloud-images.ubuntu.com/noble/current/noble-server-cloudimg-amd64.img
curl -fLO https://cloud-images.ubuntu.com/noble/current/SHA256SUMS
curl -fLO https://cloud-images.ubuntu.com/noble/current/SHA256SUMS.gpg
gpg --keyserver hkps://keyserver.ubuntu.com --recv-keys D2EB44626FDDC30B513D5BB71A5D6C4C7DB87C81
gpg --with-colons --fingerprint D2EB44626FDDC30B513D5BB71A5D6C4C7DB87C81 | awk -F: '$1 == "fpr" { print $10; exit }'
gpg --export D2EB44626FDDC30B513D5BB71A5D6C4C7DB87C81 > verified-key.gpg
```

Confirm the printed fingerprint matches the pinned value, then run:

```sh
gpg --verify SHA256SUMS.gpg SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The runner independently checks the pinned key fingerprint, manifest
signature, and image checksum before using the image. Existing local directories
with `noble-server-cloudimg-amd64.img`, `SHA256SUMS`, `SHA256SUMS.gpg`, and
`verified-key.gpg` are supported through `VOLTY_E2E_IMAGE_DIR`.

```sh
scripts/linux-e2e.sh --desktop sway
scripts/linux-e2e.sh --desktop xfce --deb /path/to/volty-tray.deb
scripts/linux-e2e.sh --all --artifacts "$PWD/artifacts/linux-e2e"
```

The base cache fingerprint includes the verified OS image and provision
scripts/configuration. Runtime test scripts and simulator source are refreshed
on each run without forcing guest reprovisioning. Each run uses a temporary
overlay and unique SSH key/known-hosts file; provisioning caches are published
only after successful provisioning and disk validation. Boot and SSH waits
have bounded timeouts. QEMU is stopped during teardown, and artifact retrieval
is best-effort if the guest becomes unreachable. `VOLTY_E2E_SSH_TIMEOUT`,
`VOLTY_E2E_BOOT_TIMEOUT`, and `VOLTY_E2E_COMMAND_TIMEOUT` tune the waits.
The dashboard check opens it from the running tray, verifies rendered content,
then clicks its in-app Close control and confirms the dashboard closes while
the tray remains registered.

## Native UI preview

Use `./scripts/ui-preview.ps1 About -Narrow -Theme Light` to preview the About section in Settings. The tray’s **About Volty** action and `volty dashboard --about` open the same section.

Use PowerShell 7 from the workspace root. The script builds incrementally with
the `ui-preview` Cargo profile, then opens the requested page in the native
Volty window with a disposable fixture. The first build prepares the preview
profile's dependency cache.

```powershell
./scripts/ui-preview.ps1 History
./scripts/ui-preview.ps1 -ScreenshotSet "target/dashboard-screenshots"
./scripts/ui-preview.ps1 Manage -Theme Light -NoBuild
./scripts/ui-preview.ps1 Cleanup -Narrow -NoBuild -Screenshot "$env:TEMP/volty-cleanup.png"
./scripts/ui-preview.ps1 Settings -Size 1024x760 -NoBuild
./scripts/ui-preview.ps1 InvalidSettings -Theme Light -NoBuild
./scripts/ui-preview.ps1 History -Empty -NoBuild
./scripts/ui-preview.ps1 History -HistoryState sparse-mouse -Size 1226x765 -NoBuild
./scripts/ui-preview.ps1 Typography -NoBuild
./scripts/ui-preview.ps1 -Stop
```

The sparse mouse fixture shows a month of short wake periods, charging and a long offline gap. Move the pointer across the chart to inspect individual readings. With the chart focused, use Left and Right to step through samples, Home and End to reach the range boundaries, and Escape to clear the cursor. **Chart view → Cursor readings** toggles the readout independently of the Readings table.

Rerun the command after a Rust or layout change. Use `-NoBuild` to switch
scenarios with the already-built executable. `-Screenshot` waits for the
requested content and saves the native window as PNG. `-Size` takes logical
pixels. It sets the dashboard client area or the Settings outer window.
`-Narrow` selects 700 × 560.

`-ScreenshotSet` builds once and captures the main dashboard pages and their
important states at Volty's default window size (1240 × 800 logical pixels, shorter on scaled displays).
The set includes both states of the hover inspector and Readings table, the
expanded chart, empty history, the cleanup confirmation, all four Settings
sections, invalid Settings, and About. Captures use the client area at the
display's DPI and include Volty's custom title bar.
Use `-Theme Light` for the light set or `-NoBuild` to reuse a current preview
build. The command prints each PNG path and closes its preview when done.

On Linux, `scripts/linux-e2e/history-render.sh` starts the populated History
preview under a fresh Xvfb display and checks that the chart region contains
rendered pixels. It sends no input and does not resize the window. It needs
`xvfb-run`, ImageMagick (`import` and `convert`), `xdotool`, and `timeout`; by
default it uses `target/ui-preview/volty`, or you can pass another prebuilt executable:

```sh
cargo build --locked --profile ui-preview -p volty-tray --features ui-preview
scripts/linux-e2e/history-render.sh
scripts/linux-e2e/history-render.sh /path/to/volty
```

The render wait is bounded. This check is useful on Linux builders where the
native preview can remain on “Loading history…” even though its window opened.

`Typography` compares the current Inter treatment with Verdana and other
weights, sizes, contrasts, and fonts using the selected theme.

The native dashboard uses GPUI. Release builds need the Windows SDK's
`fxc.exe`, which GPUI locates automatically or via `GPUI_FXC_PATH`.

The launcher restarts the preview executable for this checkout. Volty's
installed tray, dashboard, and Settings can stay open. Every launch starts
with fresh sample history, live device states, and preferences. Cleanup,
device controls, and Settings saves use the disposable profile. The startup
checkbox and test-notification command simulate their effects for UI testing.

For a visual change, rebuild and capture the affected scenario. For fixture
or isolation changes, also run the focused tests. Run the workspace checks
above before handing off a set of changes.

```powershell
cargo test -p volty-tray --features ui-preview --locked dashboard::preview
```

### Manage data

Open **Settings → Manage data** in the full build. It uses the native dashboard shell, navigation, palette, typography, and DPI scaling. It shares Battery history’s device icons, series colors, battery indicator, table cell layout, and row highlighting. The device picker now uses the same inventory and selected identity as the other pages.

Settings and Manage data share the responsive settings row, text field, and toggle. Manage data also reuses the dashboard’s background workers, refresh signals, and confirmation dialog. The dialog now shows the retention period, affected counts and device names, and the permanence warning. Cleanup rechecks the affected device identities, reading counts, and time bounds inside the deletion transaction.

The new page-specific pieces are the searchable, sortable inventory table, device detail and cleanup layouts, and overview counters. The diagnostic list uses the supplied file icon and the existing file deletion operations. Inactive-device cleanup removes history. Forget device also clears stored monitoring, recording, and tray preferences.

## README visuals

After editing `crates/volty-tray/assets/volty-icon.svg`, regenerate the Windows
icon, dashboard and MSIX artwork, and documentation logos from the workspace
root:

```powershell
uv run scripts/render-brand.py
```

The renderer test generates temporary PNG previews for the README hero and tray
icon comparison without launching the tray app:

```powershell
cargo test -p volty-tray generates_readme_graphics_from_the_icon_renderer -- --nocapture
```

To refresh the checked-in images after inspecting the previews, direct the same
test to `docs`:

```powershell
$env:VOLTY_VISUAL_OUTPUT_DIR = (Resolve-Path docs).Path
cargo test -p volty-tray generates_readme_graphics_from_the_icon_renderer -- --nocapture
Remove-Item Env:VOLTY_VISUAL_OUTPUT_DIR
```

The test uses the Windows Segoe UI font and the current dashboard preview.

## Hardware reports and contributions

When reporting a device, attach a reviewed `.volty.jsonl` capture to the
[Hardware report issue](https://github.com/polterbytes/volty-rs/issues/new?template=hardware-report.yml).
The [capture guide](hardware-capture.md) explains what is recorded and how to
review it. Device support is added to the documented support table only after a
real reading and offline replay are confirmed.

Use read-only diagnostics when inspecting hardware. Avoid arbitrary
`volty hid raw` requests and state-changing commands when validating battery
support. For passive report-level protocol discovery, use the finite,
explicitly opted-in `volty hid sniff` trace; it records raw input data and
cannot observe traffic sent by another process. For implementation details,
start with the [architecture guide](architecture.md) and
[HID support and adding devices](hid-battery-support.md). Bluetooth availability
and tested hardware are summarized in the [device support guide](device-support.md).

## Release

Update the workspace version, move `[Unreleased]` changelog entries under the
release version and date, then tag the commit `vX.Y.Z`. The Windows release
workflow checks the tag against the tray package version and publishes the
standalone executable and its SHA-256 checksum. The tray updater expects those
versioned asset names.
