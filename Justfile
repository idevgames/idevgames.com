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

release: check e2e
    cargo build --release --locked
    topcoat asset bundle --release

# Build the release as a container image and run it under this account's
# systemd on the server. Nothing needs root: podman is rootless on both ends,
# `podman image scp` copies the image without a registry, and the quadlet in
# `deploy/idevgames.container` becomes a user service the podman generator
# picks up. Lingering (enabled by the preflight) keeps it starting on boot.
#
# The database stays host state in ~/db, mounted back into the container; the
# recipe backs it up before the service stops.
#
# The release build happens inside the image, so this gates on the checks and
# the browser suite rather than compiling locally first.
deploy: check e2e
    #!/usr/bin/env nu
    let t = {
        host: "40.160.98.125"
        user: "idevgames"
        image: "localhost/idevgames"
        container: "idevgames.container"
        port: 4000
    }
    let remote = $"($t.user)@($t.host)"
    let tag = (date now | format date "%Y%m%d-%H%M%S")
    let image = $"($t.image):($tag)"
    let backup = $"db/app-((date now | format date "%s")).sqlite"
    let unit_dir = ".config/containers/systemd"
    let ssh = {|script: string| ^ssh -o BatchMode=yes $remote $script }
    let ssh_script = {|path: string| open $path | ^ssh -o BatchMode=yes $remote "bash -s" }

    print $"deploying to ($remote)"

    # Refuse to start until the account, podman, systemd, and the mounted .env
    # are all in place; nothing on the server has changed yet.
    do $ssh_script deploy/preflight.sh

    # Back up production before anything stops it, and refuse to touch the
    # server if the copy is unreadable.
    let remote_db = (do $ssh "test -f db/app.sqlite" | complete)
    if $remote_db.exit_code == 0 {
        ^scp -q $"($remote):db/app.sqlite" $backup
        let integrity = (do { ^sqlite3 $backup "pragma integrity_check" } | complete)
        if $integrity.exit_code != 0 or (($integrity.stdout | str trim) != "ok") {
            error make { msg: $"the backup in ($backup) is unreadable; nothing on the server was changed" }
        }
        print $"backed up the database to ($backup)"
    } else {
        print "no database on the server yet; nothing to back up"
    }

    # Build the image. Both stages are AlmaLinux 10, the server's release, so the
    # binary's glibc matches the host.
    ^podman build --pull=missing -t $image -f Dockerfile .
    print $"built ($image)"

    # Move it without a registry. `podman image scp` authenticates with the key
    # named on a podman system connection, not the one plain `ssh` would pick,
    # so add one. A throwaway XDG_CONFIG_HOME keeps it out of ~/.config, and
    # copying the existing containers directory keeps podman pointed at the real
    # image store instead of a fresh one.
    let isolated = (^mktemp -d | str trim)
    let real_config = ("~/.config/containers" | path expand)
    ^mkdir -p $"($isolated)/containers"
    if ($real_config | path exists) {
        ^cp -a $"($real_config)/." $"($isolated)/containers"
    }
    try {
        with-env { XDG_CONFIG_HOME: $isolated } {
            ^podman system connection add --identity ("~/.ssh/id_ed25519" | path expand) deploy $remote
            ^podman image scp --compression-format zstd $image "deploy::"
        }
    } catch {|error|
        ^rm -rf $isolated
        error make { msg: $"the image transfer failed: ($error.msg)" }
    }
    ^rm -rf $isolated

    let arrived = (do $ssh $"podman image exists ($image)" | complete)
    if $arrived.exit_code != 0 {
        error make { msg: $"($image) did not arrive on ($remote); the old release is untouched" }
    }
    print $"transferred ($image) to ($remote)"

    # Install the unit, pointing it at the release that just landed.
    let unit = ((open $"deploy/($t.container)"
        | lines
        | each {|line| if ($line | str starts-with "Image=") { $"Image=($image)" } else { $line } }
        | str join (char nl)) + (char nl))
    do $ssh $"mkdir -p ($unit_dir)"
    $unit | ^ssh -o BatchMode=yes $remote $"cat > ($unit_dir)/($t.container)"
    do $ssh "systemctl --user daemon-reload"
    print $"installed ($unit_dir)/($t.container)"

    # Stop, migrate, start, and smoke-test. Every step is idempotent, so a
    # re-run after a failure picks up where it stopped. There is deliberately
    # no automatic rollback: the migration runs before the new release starts,
    # and an older binary against the migrated schema is the riskier state.
    do $ssh_script deploy/release-service.sh

    # Keep this release plus two older ones. Pruning after the restart means
    # the image the service just stopped using is the oldest eligible one, and
    # the one now running is never a candidate.
    try {
        let old = (^ssh -o BatchMode=yes $remote "podman images --format json localhost/idevgames"
            | from json
            | sort-by Created
            | reverse
            | skip 3)
        for release in $old {
            do $ssh $"podman image rm ($release.Id)"
        }
    } catch {|error|
        print -e $"warning: could not remove old images: ($error.msg)"
    }

    print $"deployed ($image)"
    print $"the service answers on http://127.0.0.1:($t.port) on ($t.host)"
