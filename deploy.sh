#!/bin/bash

set -o xtrace
set -e

SERVICE_SU_USER=xpm
SERVICE_HOST=mysteriouspants.com
SERVICE_USER_NAME=idevgames
SERVICE_USER_DIR=/home/idevgames
SERVICE_NAME=idevgames

# backup the prod database
scp ${SERVICE_USER_NAME}@${SERVICE_HOST}:${SERVICE_USER_DIR}/db/app.sqlite "$(pwd)/db/app-$(date +%s).sqlite"

ssh ${SERVICE_SU_USER}@${SERVICE_HOST} sudo apt-get install libssl3 libsqlite3-0

# the main reason for containerizing the build is so that we can
# target the os the idevgames server runs rather than whatever your
# local machine happens to be running
podman run --rm --name idevgamesc \
  -u "$(id -u "${USER}"):$(id -g "${USER}")" \
  -v "$(pwd):/src:Z" \
  -w /src \
  rust:1.100.1 \
  sh -c "cargo build --release --locked && cargo install topcoat-cli --version '^0.12' --locked && topcoat asset bundle --release"

# deploy the build and its matching assets if successful. The bundle directory
# must travel with the binary from the same profile.
ssh ${SERVICE_SU_USER}@${SERVICE_HOST} sudo systemctl stop ${SERVICE_NAME}
ssh ${SERVICE_USER_NAME}@${SERVICE_HOST} mkdir -p ${SERVICE_USER_DIR}/db
rsync -avzr target/release/idevgames ${SERVICE_USER_NAME}@${SERVICE_HOST}:${SERVICE_USER_DIR}/idevgames
rsync -avzr --delete target/release/assets/ ${SERVICE_USER_NAME}@${SERVICE_HOST}:${SERVICE_USER_DIR}/assets/
ssh ${SERVICE_USER_NAME}@${SERVICE_HOST} chmod +x ${SERVICE_USER_DIR}/idevgames
ssh ${SERVICE_USER_NAME}@${SERVICE_HOST} ${SERVICE_USER_DIR}/idevgames migrate
ssh ${SERVICE_SU_USER}@${SERVICE_HOST} sudo systemctl start ${SERVICE_NAME}
