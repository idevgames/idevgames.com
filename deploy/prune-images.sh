#!/usr/bin/env bash
# Runs on the target host as the service account after a successful deploy.
# Keeps the release the unit is running plus N older ones, and removes the rest.
#
# Removing by tag rather than by image id matters: `podman image rm <id>` refuses
# an id that carries several tags, and every release tag here points at the same
# id, so id-based removal would either fail or (with --force) strip the tag the
# unit currently needs. Tags are creation timestamps, so they sort by age.
set -euo pipefail

unit="${1:-$HOME/.config/containers/systemd/idevgames.container}"
keep_older="${2:-2}"

[[ -f "$unit" ]] || { echo "error: $unit is missing" >&2; exit 1; }

live="$(sed -n 's/^Image=//p' "$unit" | head -1)"
[[ -n "$live" ]] || { echo "error: $unit must set Image=" >&2; exit 1; }

# Split localhost/repo:tag into the pieces `podman image ls` and `rm` want.
repository="${live%:*}"
live_tag="${live##*:}"

mapfile -t tags < <(
    podman image ls --format '{{.Tag}}' "$repository" |
        grep -v -x '<none>' |
        grep -v '^$' |
        grep -v -F -x "$live_tag" |
        sort -r
)

stale=("${tags[@]:$keep_older}")
if ((${#stale[@]} == 0)); then
    echo "no old releases to remove; keeping $live and ${#tags[@]} older"
    exit 0
fi

for tag in "${stale[@]}"; do
    echo "removing $repository:$tag"
    podman image rm "$repository:$tag"
done
