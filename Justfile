set shell := ["nu", "-c"]

install-tools:
    cargo install toasty-cli --version '^0.12'
    cargo install topcoat-cli --version '^0.10'

test:
    cargo check
    cargo clippy
    cargo fmt --check
    cargo test

release: test
    podman build -t idevgames .
    podman push idevgames docker-archive:target/container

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
