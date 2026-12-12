#!/usr/bin/env bash
# Runs on the target host as the service account, before anything is replaced.
# Everything here is rootless: podman in this account's storage, a user systemd
# instance, and a lingering login session. Root is never needed.
set -euo pipefail

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

command -v podman >/dev/null || fail "podman is not installed for $USER"
command -v curl >/dev/null || fail "curl is required for the post-deploy smoke test"
command -v systemctl >/dev/null || fail "systemd user tools are missing"

systemctl --user show --property=Version >/dev/null 2>&1 ||
    fail "no systemd user instance for $USER; log in as $USER (or start one) and retry"

# Lingering keeps this account's user manager alive across reboots, so the
# generated container service starts without anyone logging in. An account may
# enable lingering for itself, so this needs no privilege.
if [[ "$(loginctl show-user "$USER" -p Linger --value)" != yes ]]; then
    loginctl enable-linger "$USER" ||
        fail "could not enable lingering for $USER; the service would not start on boot"
    echo "enabled lingering for $USER"
fi

# The image carries non-secret defaults (database path, bind address); the
# mounted file carries the secrets. The server refuses to start without the
# cookie secret, and an empty OAuth client simply means nobody can log in, so
# check every one of them here rather than after the old release is gone.
[[ -f "$HOME/.env" ]] ||
    fail "$HOME/.env is missing. It must define IDG_COOKIE_SECRET plus GH_CLIENT_ID and GH_CLIENT_SECRET (see README)."
for name in IDG_COOKIE_SECRET GH_CLIENT_ID GH_CLIENT_SECRET; do
    grep -q "^$name=..*" "$HOME/.env" ||
        fail "$name is empty in $HOME/.env; see the Deploying section of README.md"
done

mkdir -p "$HOME/db" "$HOME/.config/containers/systemd"

# With SELinux enforcing, the container cannot read paths still labelled for the
# user's home. `:Z` on the unit's volumes relabels them on first run; doing the
# database directory here means the migration container can open it too.
if command -v selinuxenabled >/dev/null && selinuxenabled; then
    chcon -R -t container_file_t "$HOME/db"
fi

printf 'preflight ok: %s@%s, podman %s\n' "$USER" "$(hostname)" "$(podman --version | awk '{print $3}')"
