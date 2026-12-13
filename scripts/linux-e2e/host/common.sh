#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
LINUX_E2E_DIR=$ROOT/scripts/linux-e2e
HOST_DIR=$LINUX_E2E_DIR/host
CACHE_DIR=${VOLTY_E2E_CACHE:-$HOME/volty-linux-e2e}
IMAGE_NAME=noble-server-cloudimg-amd64.img
UBUNTU_IMAGE_KEY_FINGERPRINT=D2EB44626FDDC30B513D5BB71A5D6C4C7DB87C81
if [[ -n ${VOLTY_E2E_IMAGE_DIR:-} ]]; then
    IMAGE_SOURCE=$VOLTY_E2E_IMAGE_DIR
elif [[ -s $HOME/volty25-vm/$IMAGE_NAME && -s $HOME/volty25-vm/SHA256SUMS && -s $HOME/volty25-vm/SHA256SUMS.gpg && -s $HOME/volty25-vm/verified-key.gpg ]]; then
    IMAGE_SOURCE=$HOME/volty25-vm
else
    IMAGE_SOURCE=$CACHE_DIR/images
fi
VM_USER=volty
SSH_CONNECT_TIMEOUT=${VOLTY_E2E_SSH_TIMEOUT:-600}
BOOT_TIMEOUT=${VOLTY_E2E_BOOT_TIMEOUT:-900}

die() { printf 'linux-e2e: %s\n' "$*" >&2; exit 1; }
log() { printf 'linux-e2e: %s\n' "$*" >&2; }
require() { command -v "$1" >/dev/null 2>&1 || die "required command not found: $1"; }

validate_desktop() {
    case "$1" in sway|xfce) ;; *) die "desktop must be sway or xfce (got '$1')" ;; esac
}

as_qemu() {
    if [[ -r /dev/kvm && -w /dev/kvm ]]; then "$@"; else sudo -n setpriv --reuid="$(id -un)" --regid=kvm --init-groups "$@"; fi
}

verify_cloud_image() {
    local image=$IMAGE_SOURCE/$IMAGE_NAME sums=$IMAGE_SOURCE/SHA256SUMS sig=$IMAGE_SOURCE/SHA256SUMS.gpg key=$IMAGE_SOURCE/verified-key.gpg gnupg
    [[ -s $image && -s $sums && -s $sig && -s $key ]] || die "Ubuntu cloud image and verification files are required in $IMAGE_SOURCE (see docs/development.md)"
    mkdir -p "$CACHE_DIR"
    gnupg=$(mktemp -d "$CACHE_DIR/.gnupg.XXXXXX")
    chmod 700 "$gnupg"
    if ! gpg --batch --homedir "$gnupg" --import "$key" >/dev/null 2>&1 ||
       [[ $(gpg --batch --homedir "$gnupg" --with-colons --fingerprint | awk -F: '$1 == "fpr" { print $10; exit }') != "$UBUNTU_IMAGE_KEY_FINGERPRINT" ]] ||
       ! gpg --batch --homedir "$gnupg" --verify "$sig" "$sums" >/dev/null 2>&1 ||
       ! (cd "$IMAGE_SOURCE" && sha256sum --check --status --ignore-missing SHA256SUMS) ||
       ! grep -Eq "[[:space:]*]${IMAGE_NAME//./\\.}([[:space:]]|$)" "$sums"; then
        rm -rf -- "$gnupg"
        die "Ubuntu cloud image signature or SHA256 verification failed"
    fi
    rm -rf -- "$gnupg"
}

new_ssh_key() {
    local key=$1
    ssh-keygen -q -t ed25519 -N '' -C volty-linux-e2e -f "$key"
    chmod 600 "$key"
}

new_ssh_port() {
    local port
    for _ in {1..100}; do
        port=$((22000 + RANDOM % 20000))
        if ! ss -Hln "sport = :$port" | grep -q .; then printf '%s\n' "$port"; return; fi
    done
    die 'could not find an unused localhost SSH port'
}

ssh_opts() {
    printf '%s\n' -p "$SSH_PORT" -i "$SSH_KEY" \
        -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new \
        -o UserKnownHostsFile="$KNOWN_HOSTS" -o ConnectTimeout=5 \
        -o ServerAliveInterval=15 -o ServerAliveCountMax=4
}

scp_opts() {
    printf '%s\n' -P "$SSH_PORT" -i "$SSH_KEY" \
        -o BatchMode=yes -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new \
        -o UserKnownHostsFile="$KNOWN_HOSTS" -o ConnectTimeout=5 \
        -o ServerAliveInterval=15 -o ServerAliveCountMax=4
}

wait_for_ssh() {
    local deadline=$((SECONDS + SSH_CONNECT_TIMEOUT)) opts
    mapfile -t opts < <(ssh_opts)
    while (( SECONDS < deadline )); do
        if ssh "${opts[@]}" "$VM_USER@127.0.0.1" true >/dev/null 2>&1; then return 0; fi
        sleep 2
    done
    return 1
}

start_vm() {
    local disk=$1 seed=$2 serial=$3
    local -a input_devices=()
    if [[ $DESKTOP == sway ]]; then
        input_devices=(-device qemu-xhci -device usb-tablet -qmp "unix:$(dirname -- "$disk")/qmp.sock,server=on,wait=off")
    fi
    SSH_PORT=$(new_ssh_port)
    : > "$KNOWN_HOSTS"
    as_qemu qemu-system-x86_64 \
        -name "volty-linux-e2e-$DESKTOP" -enable-kvm -cpu host -m "${VOLTY_E2E_MEMORY:-4096}" -smp "${VOLTY_E2E_CPUS:-4}" \
        -drive "file=$disk,if=virtio,format=qcow2" \
        -drive "file=$seed,if=virtio,format=raw,readonly=on" \
        "${input_devices[@]}" \
        -netdev "user,id=net0,hostfwd=tcp:127.0.0.1:$SSH_PORT-:22" -device virtio-net-pci,netdev=net0 \
        -display none -serial "file:$serial" -monitor none -daemonize -pidfile "$VM_PIDFILE"
}

stop_vm() {
    if [[ -s ${VM_PIDFILE:-} ]]; then
        local pid
        pid=$(cat "$VM_PIDFILE")
        if [[ $pid =~ ^[0-9]+$ ]] && kill -0 "$pid" 2>/dev/null &&
           tr '\0' ' ' <"/proc/$pid/cmdline" 2>/dev/null | grep -Fq "volty-linux-e2e-$DESKTOP"; then
            as_qemu kill -TERM "$pid" 2>/dev/null || true
            for _ in {1..20}; do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
            kill -0 "$pid" 2>/dev/null && as_qemu kill -KILL "$pid" 2>/dev/null || true
        fi
        rm -f -- "$VM_PIDFILE"
    fi
}

remote() {
    local opts
    mapfile -t opts < <(ssh_opts)
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" ssh "${opts[@]}" "$VM_USER@127.0.0.1" "$@"
}

wait_for_boot() {
    local deadline=$((SECONDS + BOOT_TIMEOUT)) opts
    mapfile -t opts < <(ssh_opts)
    while (( SECONDS < deadline )); do
        if timeout 20 ssh "${opts[@]}" "$VM_USER@127.0.0.1" 'cloud-init status --wait >/dev/null 2>&1 && (systemctl is-system-running --wait >/dev/null 2>&1 || test "$(systemctl is-system-running 2>/dev/null)" = degraded)' >/dev/null 2>&1; then
            return 0
        fi
        sleep 3
    done
    return 1
}
