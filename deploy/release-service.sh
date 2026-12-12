#!/usr/bin/env bash
# Runs on the target host as the service account after the unit and image are in
# place: stop the old container, migrate the database, start the new release,
# and prove the site answers. The unit drives every setting here, so the image
# name and port have a single source of truth.
set -euo pipefail

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

unit="$HOME/.config/containers/systemd/idevgames.container"
service=idevgames.service

[[ -f "$unit" ]] || fail "$unit is missing"
image="$(sed -n 's/^Image=//p' "$unit" | head -1)"
port="$(sed -n 's/^PublishPort=.*:\([0-9][0-9]*\):[0-9][0-9]*$/\1/p' "$unit" | head -1)"
[[ -n "$image" && -n "$port" ]] || fail "$unit must set Image= and PublishPort="
podman image exists "$image" ||
    fail "$image is not in this account's storage; the image transfer did not land"

mkdir -p "$HOME/db"

# Migrate with the service stopped so nothing writes while the schema changes.
# The one-off container uses the same mounts and user mapping as the unit, so it
# touches exactly the database the service will open.
systemctl --user stop "$service" 2>/dev/null || true
echo "stopped $service"

# The image sets CMD, not ENTRYPOINT, so name the binary: a bare `migrate`
# argument would replace the whole command line with that word.
podman run --rm \
    --userns keep-id:uid=999,gid=999 \
    -v "$HOME/db:/srv/idevgames/db:Z" \
    -v "$HOME/.env:/srv/idevgames/.env:ro,Z" \
    --workdir /srv/idevgames \
    "$image" /srv/idevgames/idevgames migrate

# A unit that failed on a previous attempt stays failed until reset; otherwise
# `start` is a no-op error and the old failure masks the new release.
systemctl --user reset-failed "$service" 2>/dev/null || true
systemctl --user start "$service"

base="http://127.0.0.1:$port"
deadline=$((SECONDS + 60))
# systemd reports the unit active once conmon starts; the port may still be
# closed for a moment, so poll quietly instead of spamming curl errors.
until curl -fsS -o /dev/null "$base/" 2>/dev/null; do
    if ((SECONDS >= deadline)); then
        systemctl --user status "$service" --no-pager >&2 || true
        journalctl --user -u "$service" -n 40 --no-pager >&2 || true
        fail "$service did not answer on $base within 60s"
    fi
    sleep 1
done

body="$(curl -fsS "$base/")"
grep -q iDevGames <<<"$body" || fail "the home page did not render"

# The bundle ships inside the image; a stylesheet or icon that 404s means it did
# not travel with the binary.
css="$(grep -o '/_topcoat/assets/tailwind-[a-z0-9]*\.css' <<<"$body" | head -1)"
[[ -n "$css" ]] || fail "the home page links no stylesheet"
curl -fsS -o /dev/null "$base$css" || fail "the stylesheet $css 404s"

icon="$(grep -o '/_topcoat/assets/[a-z_-]*-[a-z0-9]*\.png' <<<"$body" | head -1)"
[[ -n "$icon" ]] || fail "the home page references no icon"
curl -fsS -o /dev/null "$base$icon" || fail "the icon $icon 404s"

status="$(curl -s -o /dev/null -w '%{http_code}' "$base/no-such-page")"
[[ "$status" = 404 ]] || fail "expected 404 for an unknown page, got $status"

echo "$service is active and serving $base"
