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

Put the built program on a machine and run it. If you're patching it for
iDevGames use, then the process of deploying is very complicated: poke
mysteriouspants until he does it (he hasn't set up automation because things
seldom change).

If you're, for some reason, doing this yourself, these are mysteriouspants'
notes on the matter. They may be of some help for you!

Prepare the server

```sh
ssh mysteriouspants.com:
    # create user
    sudo adduser --disabled-password idevgames
    # enable ssh for this user - this is how we rsync new releases up
    sudo mkdir -p ~idevgames/.ssh
    sudo cp ~/.ssh/authorized_keys  ~idevgames/.ssh/authorized_keys
    sudo chown idevgames:idevgames ~idevgames/.ssh/authorized_keys
    sudo vim /etc/systemd/system/idevgames.service
```

The service file ought to look like this:

```
[Unit]
Description=iDevGames Web Server
After=network.target

[Service]
type=simple
User=idevgames
WorkingDirectory=/home/idevgames
ExecStart=/home/idevgames/idevgames serve
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Add necessary environment variables.

```sh
ssh idevgames@mysteriouspants.com:
  vim .env
```

The necessary environment variables are this:

```
DATABASE_URL=sqlite:db/app.sqlite
IDG_PORT=4000
IDG_MAXDBCONNS=4
IDG_ADDRESS=127.0.0.1
IDG_COOKIE_SECRET=$(openssl rand -base64 32)
IDG_COOKIE_SECURE=true
GH_CLIENT_ID=
GH_CLIENT_SECRET=
```

Before deploying a database migration:

1. Stop the old service so it cannot write during the migration.
2. Back up `db/app.sqlite` and test the migration against a copy.
3. Install the new binary and run `/home/idevgames/idevgames migrate` from
   `/home/idevgames`, with the production environment loaded.
4. Check the command's applied/skipped counts and inspect the migrated data.
5. Start the new service. Do not delete the backup until verification passes.

Finally, run `deploy.sh` locally to build a release build, bundle the matching
assets, rsync both the binary and its `assets/` directory up, and kick the
service on. The bundle must come from the same build profile as the binary:
rendering an asset missing from the bundle fails at request time. You should
mark the service to start on boot as well. Because wild reboots happen.

```sh
local:
    ./deploy.sh
ssh mysteriouspants.com:
    sudo systemctl enable idevgames
```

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
