# iDevGames.com

This is the code which runs iDevGames.com, a games programming community. We
share links to articles which interest us and periodically run games development
jams to encourage positivity and productivity.

## Hacking

This site is open-source software, and we welcome pull-requests. If you'd like
to start working on this site, either to improve it or learn from it for your
own projects, these instructions should get you going with a local copy you can
work with.

The site is server-rendered with [Topcoat](https://github.com/tokio-rs/topcoat)
and styled with Tailwind. There is no Node.js requirement: Topcoat downloads
the standalone Tailwind CLI (checksum-verified) during the build, and the
pages ship no application JavaScript.

Toolchain dependencies are Rust (1.100.1, pinned in `rust-toolchain.toml`),
the `topcoat` CLI, and a GitHub OAuth application.

First, clone the site down to your own machine.

```bash
git clone git@github.com:idevgames/idevgames.com && cd idevgames.com
```

### Rust

Install the toolchain and the CLIs the build uses:

```bash
rustup show
cargo install toasty-cli --version '^0.12'
cargo install topcoat-cli --version '^0.12'
```

Run the application's embedded migrations to create a new database or adopt a
legacy database. `DATABASE_URL` must use Toasty's SQLite URL format.

```bash
cp dotenv .env
# Fill in the GitHub and cookie settings in .env, then run:
cargo run -- migrate
```

Migration is explicit; the server does not run it on startup. Repeating the
command is safe. New development databases need no separate ORM CLI.

The easiest path is `just serve`. It builds the binary and assets, writes a
`.env` with a generated `IDG_COOKIE_SECRET` when one is missing or empty
(keeping any values you filled in), runs the migrations, and serves on
`IDG_ADDRESS`:`IDG_PORT` (http://127.0.0.1:4000 by default):

```bash
just serve
```

To drive the steps yourself:

```bash
cargo build
topcoat asset bundle
cargo run -- migrate
cargo run -- serve
```

`topcoat dev` is the hot-reloading alternative. It rebuilds on changes and
injects its live-reload script only in development; production pages contain no
script at all. Run it with the runtime variables from `.env` exported: it
launches the binary with no subcommand (which serves), and passes its chosen
`HOST`/`PORT` so the dev server can proxy to it. Ordinary `serve` runs read
`IDG_ADDRESS` and `IDG_PORT`, never silently switching to Topcoat's defaults,
and print the address they bound.

### GitHub OAuth

Managing the OAuth lifecycle with GitHub was done from these reference docs:
https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps

To log into iDevGames.com locally, first configure an application with GitHub:
https://github.com/settings/applications/new

**name**: iDevGames-your-github-alias
**homepage url**: https://www.idevgames.com/
**description**: A games development community.
**callback**: http://localhost:4000/github_callback

Note that if you use WSL2 you will have to update that callback to your VM's
current IP address. You can get that address with `hostname -I`.

The login link sends the browser to GitHub with an anti-CSRF `state` and a PKCE
challenge; the callback at `/github_callback` validates both before issuing a
private `user_id` cookie. Set `IDG_COOKIE_SECURE=true` when the site is served
over HTTPS so cookies carry the `Secure` attribute.

Finally, you'll need to configure the application. See `dotenv`, copying that
locally to a `.env` file and filling it in per the instruction in the file.

### Permissions

Now that you have all that set up you can give yourself permission to change
the resources on your local site! You can grant yourself admin permissions with
the following:

```bash
cargo run permission grant -u your_github_user_name -p admin
```

To undo that and see what the site looks like to everyone else again, use the
revoke command.

```bash
cargo run permission revoke -u your_github_user_name -p admin
```

### Browser tests

The browser suite lives in its own package (`e2e/`) so the Playwright driver
stays out of normal builds. Install browsers matching the locked driver once:

```bash
just install-browsers
```

Then run the suite. It builds the app and assets, starts a real server on
`127.0.0.1:0` with a temporary database, and stubs GitHub's OAuth endpoints
locally; it never calls live GitHub and does not need credentials.

```bash
just e2e
```

Playwright's test driver is bundled with the test tooling. It is not
JavaScript shipped by the website.

### Checks

```bash
just check   # cargo fmt, topcoat fmt, clippy, unit and CLI tests
```

## Deploying

The site runs as a container on the server under the `idevgames` account's own
systemd instance. Neither end needs root, and no registry is involved: `just
deploy` builds the image locally, copies it across with `podman image scp`, and
restarts the user service.

The image is built from `Dockerfile`, whose build and runtime stages are both
AlmaLinux 10, the server's release. The binary links against that release's
glibc, so the local machine's libc never matters.

### One-time server setup

The host needs a Linux user named `idevgames`, rootless podman, and systemd for
that user. Then, as `idevgames`:

```sh
loginctl enable-linger "$USER"
mkdir -p ~/db
vim ~/.env
```

Lingering keeps the user's service manager running after logout and across
reboots, so the container starts on boot without a login. `just deploy` enables
it too, because an account may enable lingering for itself.

`~/.env` holds secrets; the image supplies the rest. It needs at least:

```
IDG_COOKIE_SECRET=<openssl rand -base64 32>
IDG_COOKIE_SECURE=true
GH_CLIENT_ID=
GH_CLIENT_SECRET=
```

The image sets `DATABASE_URL=sqlite:/srv/idevgames/db/app.sqlite`,
`IDG_ADDRESS=0.0.0.0`, `IDG_PORT=4000`, and `IDG_MAXDBCONNS=4`. The server loads
this file with dotenvy, which never overwrites a variable that is already set, so
values from the image always win and the mounted file cannot silently redirect
the database. The image does not set `IDG_COOKIE_SECURE`; the example above sets it because
nginx serves the site over HTTPS. Leave it empty for plain HTTP.

### Deploying

```sh
just deploy
```

The recipe runs the checks and the browser suite, then:

1. Preflights the server (podman, systemd, lingering, `.env`, SELinux labels).
2. Copies `db/app.sqlite` into the local `db/` directory and verifies the copy.
3. Builds the image, tagged with a timestamp.
4. Copies it to the server with `podman image scp`, no registry.
5. Installs `deploy/idevgames.container` as a quadlet unit with that tag, and
   reloads the user systemd instance.
6. Stops the service, runs `migrate` in a one-off container against `~/db`,
   starts the service, and smoke-tests the home page, CSS, an icon, and the 404
   page over loopback.

A failed smoke test leaves the new image and the unit in place; re-running the
recipe repeats the idempotent steps. The recipe keeps the running image and two
older releases on the server and removes the rest.

The unit mounts `~/db` and `~/.env` into the container and maps the host uid
onto the image's uid 999, so database files stay owned by `idevgames` and the
backup step keeps working. The database is host state; replacing the image does
not touch it.

`systemctl --user status idevgames` (as `idevgames`) shows the service, and
`journalctl --user -u idevgames` its logs. The quadlet-generated unit cannot be
`systemctl enable`d; `[Install] WantedBy=default.target` plus lingering makes it
start on boot.

From here, the service can be served behind a reverse proxy. I use nginx.

The server renders every page itself, including error pages and the retained
`/api` compatibility endpoints, so nginx only proxies:

```
# /etc/nginx/sites-available/www.idevgames.com
server {
  server_name         www.idevgames.com;
  access_log          off;
  add_header          Permissions-Policy interest-cohort=() always;
  add_header          X-Content-Type-Options nosniff always;

  location / {
    proxy_pass              http://127.0.0.1:4000;
    proxy_set_header        Host $host;
    proxy_set_header        X-Forwarded-Proto $scheme;
    proxy_set_header        X-Forwarded-For $proxy_add_x_forwarded_for;
  }
}
```

The JavaScript policy stays minimal: pages render no scripts, and the only
runtime the application uses is any small enhancement explicitly documented in
`src/`. Keep the reverse proxy forwarding the original Host and protocol so the
built-in same-origin policy and OAuth redirects behave.

## Modification/Licensing

We want you to be able to use this software regardless of who you may be, what
you are working on, or the environment in which you are working on it - we hope
you'll use it for good and not evil! To this end, the iDevGames website source
code is licensed under the [2-clause BSD][2cbsd] license, with other licenses
available by request. Happy coding!

[2cbsd]: https://opensource.org/licenses/BSD-2-Clause

## Media

The `media/` directory holds the unreferenced video and image files that
previously lived under `react-project/`. The site does not serve or link them;
they are kept so their owner can decide what to do with them.
