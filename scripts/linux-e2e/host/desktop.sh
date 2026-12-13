#!/usr/bin/env bash
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"
desktop=$1
DESKTOP=$desktop
DEB=$2
ARTIFACTS_ARG=$3
ALL_COUNT=$4
BASE=$CACHE_DIR/bases/$DESKTOP.qcow2
BASE_META=$CACHE_DIR/bases/$DESKTOP.fingerprint
LOCK=$CACHE_DIR/locks/$DESKTOP.lock
exec 9>"$LOCK"
flock 9

prepare_vm() {
    local disk=$1 dir=$2 mode=$3
    DESKTOP=$desktop
    VM_PIDFILE=$dir/qemu.pid
    SSH_KEY=$dir/id_ed25519
    KNOWN_HOSTS=$dir/known_hosts
    new_ssh_key "$SSH_KEY"
    create_cloud_init "$dir" "$mode"
    start_vm "$disk" "$dir/seed.img" "$dir/serial.log"
}

create_cloud_init() {
    local dir=$1 mode=$2
    cat > "$dir/user-data" <<EOF
#cloud-config
users:
  - name: volty
    gecos: Volty E2E
    shell: /bin/bash
    groups: [sudo]
    sudo: ALL=(ALL) NOPASSWD:ALL
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$SSH_KEY.pub")
ssh_pwauth: false
disable_root: true
package_update: false
EOF
    printf 'instance-id: volty-e2e-%s-%s\nlocal-hostname: volty-e2e\n' "$desktop" "$mode" > "$dir/meta-data"
    cloud-localds "$dir/seed.img" "$dir/user-data" "$dir/meta-data"
}

copy_payload() {
    mapfile -t opts < <(ssh_opts)
    mapfile -t scp_options < <(scp_opts)
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" ssh "${opts[@]}" "$VM_USER@127.0.0.1" 'mkdir -p /tmp/volty-e2e-payload'
    tar -C "$ROOT" -czf "$work/payload.tar.gz" scripts/linux-e2e
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" scp "${scp_options[@]}" "$work/payload.tar.gz" "$VM_USER@127.0.0.1:/tmp/volty-e2e-payload/scripts.tar.gz"
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" scp "${scp_options[@]}" "$ROOT/crates/volty-tray/tests/support/g502x_hidpp.c" "$VM_USER@127.0.0.1:/tmp/volty-e2e-payload/g502x_hidpp.c"
    remote 'sudo mkdir -p /opt/volty-e2e; sudo tar -xzf /tmp/volty-e2e-payload/scripts.tar.gz -C /opt/volty-e2e --strip-components=2; sudo install -m644 /tmp/volty-e2e-payload/g502x_hidpp.c /opt/volty-e2e/g502x_hidpp.c; sudo chown -R root:root /opt/volty-e2e; sudo chmod -R a+rX /opt/volty-e2e'
}

run_remote() {
    local cmd=$1
    mapfile -t opts < <(ssh_opts)
    remote "$cmd"
}

collect_artifacts() {
    [[ -n ${work:-} && -s ${VM_PIDFILE:-} ]] || return 0
    local opts scp_options target
    mapfile -t opts < <(ssh_opts)
    mapfile -t scp_options < <(scp_opts)
    if (( ALL_COUNT > 1 )); then target=${ARTIFACTS_ARG:-$ROOT/artifacts/linux-e2e}/$desktop
    else target=${ARTIFACTS_ARG:-$ROOT/artifacts/linux-e2e}; fi
    mkdir -p "$target"
    OUTPUT_DIR=$target
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" ssh "${opts[@]}" "$VM_USER@127.0.0.1" 'sudo journalctl -b --no-pager > /home/volty/artifacts/system-journal.log; sudo cat /var/log/cloud-init.log > /home/volty/artifacts/cloud-init.log; sudo chown volty:volty /home/volty/artifacts/system-journal.log /home/volty/artifacts/cloud-init.log' >/dev/null 2>&1 || true
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" scp "${scp_options[@]}" -r "$VM_USER@127.0.0.1:/home/volty/artifacts/." "$target/" 2>/dev/null || true
    cp "$work/serial.log" "$target/qemu-serial.log" 2>/dev/null || true
}

fingerprint=$(sha256sum \
    "$LINUX_E2E_DIR/guest/provision.sh" \
    "$LINUX_E2E_DIR/guest/session-env.sh" \
    "$LINUX_E2E_DIR/guest/sway/config" \
    "$LINUX_E2E_DIR/guest/waybar/config" \
    "$LINUX_E2E_DIR/guest/waybar/style.css" \
    "$LINUX_E2E_DIR/guest/xfce/xfce4-panel.xml" \
    "$LINUX_E2E_DIR/guest/xfce/volty-session-env.desktop" \
    "$IMAGE_SOURCE/$IMAGE_NAME" | sha256sum)
fingerprint=$(printf '%s\n' "$fingerprint" | sha256sum | cut -d' ' -f1)
if [[ ! -s $BASE || ! -s $BASE_META || $(cat "$BASE_META") != "$fingerprint" ]] || ! qemu-img check "$BASE" >/dev/null 2>&1; then
    log "provisioning Ubuntu 24.04 base for $DESKTOP"
    work=$(mktemp -d "$CACHE_DIR/.base-$DESKTOP.XXXXXX")
    trap 'stop_vm; rm -rf -- "$work"' EXIT
    qemu-img convert -p -O qcow2 "$IMAGE_SOURCE/$IMAGE_NAME" "$work/base.qcow2"
    qemu-img resize "$work/base.qcow2" "${VOLTY_E2E_DISK_SIZE:-30G}"
    prepare_vm "$work/base.qcow2" "$work" base
    wait_for_ssh || { tail -n 100 "$work/serial.log" >&2 || true; die 'provisioning guest SSH did not become available before timeout'; }
    wait_for_boot || { tail -n 100 "$work/serial.log" >&2 || true; die 'provisioning guest boot/cloud-init did not complete before timeout'; }
    mapfile -t opts < <(ssh_opts)
    copy_payload
    run_remote "sudo bash /opt/volty-e2e/guest/provision.sh '$DESKTOP'"
    ssh "${opts[@]}" "$VM_USER@127.0.0.1" 'sudo reboot' >/dev/null 2>&1 || true
    sleep 5
    wait_for_ssh || { tail -n 100 "$work/serial.log" >&2 || true; die 'guest SSH did not return after desktop provisioning reboot'; }
    wait_for_boot || { tail -n 100 "$work/serial.log" >&2 || true; die 'guest did not finish booting after desktop provisioning reboot'; }
    ssh "${opts[@]}" "$VM_USER@127.0.0.1" 'sudo cloud-init clean --logs --seed --configs ssh_config && sudo rm -f /home/volty/.ssh/authorized_keys /etc/ssh/ssh_host_* && sudo sync'
    stop_vm
    qemu-img check "$work/base.qcow2" >/dev/null
    mv -- "$work/base.qcow2" "$BASE"
    printf '%s\n' "$fingerprint" > "$work/fingerprint"
    mv -- "$work/fingerprint" "$BASE_META"
    rm -rf -- "$work"
    trap - EXIT
fi

run_id="$(date -u +%Y%m%dT%H%M%SZ)-$$-$RANDOM"
work=$(mktemp -d "$CACHE_DIR/runs/$desktop-$run_id.XXXXXX")
trap 'collect_artifacts || true; stop_vm; rm -rf -- "$work"' EXIT
qemu-img create -f qcow2 -F qcow2 -b "$BASE" "$work/guest.qcow2" >/dev/null
prepare_vm "$work/guest.qcow2" "$work" run
mapfile -t opts < <(ssh_opts)
mapfile -t scp_options < <(scp_opts)
log "waiting for $desktop guest SSH on localhost:$SSH_PORT"
wait_for_ssh || { tail -n 100 "$work/serial.log" >&2 || true; die 'guest SSH did not become available before timeout'; }
wait_for_boot || { tail -n 100 "$work/serial.log" >&2 || true; die 'guest boot/cloud-init did not complete before timeout'; }
# Runtime tests and simulator changes must reach even a cached desktop.
copy_payload
log "installing deb and running $desktop E2E"
timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" scp "${scp_options[@]}" "$DEB" "$VM_USER@127.0.0.1:/tmp/volty-e2e.deb"
remote 'sudo DEBIAN_FRONTEND=noninteractive apt-get update && sudo DEBIAN_FRONTEND=noninteractive apt-get install -y /tmp/volty-e2e.deb'
remote 'mkdir -p /home/volty/artifacts'
set +e
if [[ $desktop == sway ]]; then
    timeout "${VOLTY_E2E_COMMAND_TIMEOUT:-1800}" ssh "${opts[@]}" \
        -R "127.0.0.1:4444:$work/qmp.sock" -o ExitOnForwardFailure=yes \
        "$VM_USER@127.0.0.1" "bash /opt/volty-e2e/guest/run.sh $desktop /home/volty/artifacts"
else
    remote "bash /opt/volty-e2e/guest/run.sh $desktop /home/volty/artifacts"
fi
result=$?
set -e
collect_artifacts || log 'could not retrieve all guest artifacts'
stop_vm
rm -rf -- "$work"
trap - EXIT
(( result == 0 )) || die "$desktop E2E failed with status $result; artifacts saved under $OUTPUT_DIR"
log "$desktop E2E passed; artifacts: $OUTPUT_DIR"
