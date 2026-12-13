#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"

usage() {
    cat <<'EOF'
Usage: scripts/linux-e2e.sh (--desktop sway|xfce | --all) [--deb PATH] [--artifacts DIR]
EOF
}

DESKTOP=''
RUN_ALL=0
DEB=''
ARTIFACTS=''
while (($#)); do
    case "$1" in
        --desktop) (($# >= 2)) || die '--desktop requires sway or xfce'; DESKTOP=$2; shift 2 ;;
        --all) RUN_ALL=1; shift ;;
        --deb) (($# >= 2)) || die '--deb requires a path'; DEB=$2; shift 2 ;;
        --artifacts) (($# >= 2)) || die '--artifacts requires a directory'; ARTIFACTS=$2; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; die "unknown argument: $1" ;;
    esac
done
if (( RUN_ALL )); then [[ -z $DESKTOP ]] || die 'use either --all or --desktop'; DESKTOPS=(sway xfce)
else [[ -n $DESKTOP ]] || { usage >&2; die 'choose --desktop or --all'; }; validate_desktop "$DESKTOP"; DESKTOPS=("$DESKTOP"); fi

for tool in qemu-system-x86_64 qemu-img cloud-localds ssh ssh-keygen scp tar gpg sha256sum ss flock timeout; do require "$tool"; done
[[ -d $LINUX_E2E_DIR/guest && -s $LINUX_E2E_DIR/guest/provision.sh && -s $LINUX_E2E_DIR/guest/run.sh ]] || die "guest/provision.sh and guest/run.sh must be present in $LINUX_E2E_DIR"
[[ -s $ROOT/crates/volty-tray/tests/support/g502x_hidpp.c ]] || die 'g502x_hidpp.c is missing'
mkdir -p "$CACHE_DIR/bases" "$CACHE_DIR/runs" "$CACHE_DIR/locks"
chmod 700 "$CACHE_DIR" "$CACHE_DIR/runs" "$CACHE_DIR/locks"
verify_cloud_image

if [[ -z $DEB ]]; then
    build_dir=$(mktemp -d "$CACHE_DIR/.build.XXXXXX")
    trap 'rm -rf -- "$build_dir"' EXIT
    log "building package from current checkout into $build_dir"
    bash "$ROOT/scripts/build-deb.sh" "$build_dir"
    mapfile -t debs < <(find "$build_dir" -maxdepth 1 -type f -name '*.deb' -print | sort)
    ((${#debs[@]} == 1)) || die "build did not produce exactly one deb in $build_dir"
    DEB=${debs[0]}
fi
DEB=$(realpath "$DEB")
[[ -s $DEB ]] || die "deb not found: $DEB"
[[ $(dpkg-deb -f "$DEB" Architecture) == amd64 ]] || die 'deb architecture must be amd64'

for desktop in "${DESKTOPS[@]}"; do
    DESKTOP=$desktop
    bash "$HOST_DIR/desktop.sh" "$desktop" "$DEB" "$ARTIFACTS" "${#DESKTOPS[@]}"
done
