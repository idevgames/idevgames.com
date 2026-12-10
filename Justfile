set shell := ["nu", "-c"]

install-tools:
    cargo install toasty-cli --version '^0.12'
    cargo install topcoat-cli --version '^0.12'

check:
    cargo fmt --check
    topcoat fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test --lib --bins

build:
    cargo build --locked
    topcoat asset bundle

test: check

install-browsers:
    cargo build
    cargo run --manifest-path e2e/Cargo.toml --example install-browsers -- chromium --with-deps

e2e:
    cargo build --locked
    topcoat asset bundle
    cargo test --manifest-path e2e/Cargo.toml -- --test-threads=1

release: check
    cargo build --release --locked
    topcoat asset bundle --release
    podman build -t idevgames .
    podman push idevgames docker-archive:target/container

# The systemd deployment in deploy.sh stays authoritative for production.
deploy: release
    #!/usr/bin/env nu
    let target = {
        su_user: "xpm"
        host: "mysteriouspants.com"
        service_user: "idevgames"
        service_user_dir: "/home/idevgames"
        service_name: "idevgames"
    }

    echo $target.host

    # backup the prod database
    scp $"($target.su_user)@($target.host):($target.service_user_dir)/db/app.sqlite" $"(pwd)/db/app-$(date now | into int).sqlite"

    # prepare target host
    # TODO: install Podman, configure systemd service to run a Podman container
