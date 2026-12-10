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

run: serve

# `just serve` (and `just run`) start a locally usable site: it builds the
# binary and assets, writes a `.env` with a generated cookie secret when one is
# missing or empty, migrates the database, and serves on IDG_ADDRESS:IDG_PORT.
serve: build
    #!/usr/bin/env nu
    # Serve locally with a working environment: `serve` needs a cookie secret,
    # and a bare `dotenv` symlink leaves it empty. Create a real `.env` once,
    # keeping any values already filled in; later runs reuse it.
    let generated_secret = (openssl rand -base64 32 | str trim)
    if not (".env" | path exists) or ((".env" | path type) == "symlink") {
        open dotenv
            | str replace --regex "(?m)^IDG_COOKIE_SECRET=.*$" $"IDG_COOKIE_SECRET=($generated_secret)"
            | str replace --regex "(?m)^IDG_COOKIE_SECURE=.*$" "IDG_COOKIE_SECURE="
            | save --force .env
        print "created .env with a generated IDG_COOKIE_SECRET"
    } else {
        let contents = (open .env)
        let secret_line = ($contents | lines | where ($it | str starts-with "IDG_COOKIE_SECRET=") | get 0? | default "IDG_COOKIE_SECRET=")
        let secret_value = ($secret_line | str replace "IDG_COOKIE_SECRET=" "")
        if ($secret_value | str trim | is-empty) {
            let filled = if ($contents | str contains "IDG_COOKIE_SECRET=") {
                $contents | str replace --regex "(?m)^IDG_COOKIE_SECRET=.*$" $"IDG_COOKIE_SECRET=($generated_secret)"
            } else {
                $contents + (char nl) + $"IDG_COOKIE_SECRET=($generated_secret)" + (char nl)
            }
            $filled | save --force .env
            print "filled the empty IDG_COOKIE_SECRET in .env"
        }
    }
    # The database must exist and be migrated before the server reads it.
    # `migrate` is explicit and idempotent, so running it here is safe.
    if ("db/app.sqlite" | path exists) and ((ls db/app.sqlite | get 0.size) == 0b) {
        rm db/app.sqlite
    }
    cargo run -- migrate
    cargo run -- serve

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
