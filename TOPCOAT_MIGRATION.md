# iDevGames Topcoat migration plan

## Objective

Replace the Create React App frontend with server-rendered Topcoat pages, replace Bootstrap/SCSS with Tailwind CSS, and add browser tests written in Rust with `playwright-rs`.

The goal is to **minimize production browser JavaScript**, with zero as a desirable outcome where it comes naturally, not a hard requirement. The current features—links, pagination, OAuth redirects, and admin forms—should work with ordinary HTML. Prefer no handwritten JavaScript, but allow a small, localized Topcoat runtime enhancement when it is substantially simpler or materially improves the interaction; do not build an elaborate server-only workaround just to avoid a script. `playwright-rs` still runs Microsoft's Node.js-based Playwright driver during tests, which does not add JavaScript to the shipped website. Topcoat's development-only live-reload script is acceptable, but must render nothing in production.

This plan completes the migration already started in `Cargo.toml`, `build.rs`, and `src/views/mod.rs`; it is not a greenfield rewrite. Keep the SQLite database, Toasty models/migrations, domain operations, and administrative CLI unless a task explicitly changes them.

## Decisions and constraints

| Area | Decision |
|---|---|
| Framework | **Upgrade to Topcoat 0.12.1 before feature migration**, the latest release verified during planning, with the matching 0.12 CLI. Topcoat is experimental; pin this version during implementation and handle later upgrades separately. |
| Toolchain | Pin a toolchain satisfying Topcoat 0.12.1's Rust **1.99** minimum and `playwright-rs` 0.22's Rust **1.95** minimum. Record the selected version in `rust-toolchain.toml` and `rust-version` in `Cargo.toml`. |
| Rendering | One Topcoat server renders full HTML documents. Avoid React hydration, Redux, Formik, a client router, and a general-purpose client state layer. Start without signals/shards/procedures or handwritten browser scripts; introduce them only for a documented, localized benefit. |
| JavaScript | Start with ordinary anchors, GET navigation, HTML forms, and POST/Redirect/GET; leave Topcoat's runtime unused while it provides no benefit. A small runtime-generated interaction is acceptable when it avoids disproportionate complexity or adds clear value. Document the reason and test it rather than treating zero JavaScript as an absolute gate. `topcoat::dev::script()` may be included because it emits a script only under `topcoat dev`. |
| Styling | Use Topcoat 0.12.1's Tailwind integration. Its default standalone Tailwind version is **4.3.2**, with checksum verification supplied by Topcoat; no npm Tailwind installation or JavaScript CSS build is needed. Preserve the current visual design rather than redesigning the site during the framework migration. |
| Persistence | Preserve schema, records, timestamps, permissions, taxonomies, icon filenames, five-item pages, and descending `shared_on` ordering. Database migration remains the explicit `idevgames migrate` command. |
| URLs | Preserve existing public paths, including zero-based page indexes and `showHidden=true` in browser URLs. Add real 400/401/403/404 responses instead of reproducing blank SPA states. |
| API | Treat `/api` as potentially consumed outside this repository. Migrate its current behavior to Topcoat and retain it for the first cutover; remove it only after an explicit consumer/access-log review. Do not keep Rocket solely as a second production server. |
| Deployment | Keep the complete `deploy.sh`/systemd path authoritative for this migration. Repair and test the Dockerfile as an equivalent packaging path, but do not replace production deployment with the unfinished `just deploy` workflow. |
| Scope | Fix defects directly encountered in migrated behavior (pagination, missing error pages, date handling, OAuth state). Do not add Markdown rendering, snippet deletion UI, new taxonomies, a new visual theme, or a database rewrite. Unused media remains unless its owner removes it separately. |

## Current-state inventory

### Browser behavior to preserve

| Existing route | Target behavior |
|---|---|
| `/` | Header/footer; five newest public `udevgames` snippets; five newest public `links` snippets; More links; admin-only New links; existing About, Community, Discord, and footer copy. |
| `/snippets/{taxonomy}/page/{page}` | Server-side list, five records per zero-based page, working first/middle/last pagination, empty state, and optional admin-only `?showHidden=true`. |
| `/snippets/{taxonomy}/{snippet_id}` | Compact snippet permalink with icon, sharer/date, external title, summary, permalink, and admin Edit link. Preserve the existing ID-based lookup contract; taxonomy is not an authorization boundary. |
| `/snippets/{taxonomy}/new` | Admin-only create form, initially hidden with Safari icon. Validate on the server and redirect to the new edit page after success. |
| `/snippets/{taxonomy}/{snippet_id}/edit` | Admin-only edit form with all existing fields. Preserve creator/creation timestamp, advance update timestamp, and remain on the edit page after a successful save with visible confirmation. |
| `/github_callback?code=...&state=...` | Server-only OAuth callback. Validate state, exchange the code, load the existing local user, establish the session, clear OAuth temporary state, and redirect home. |
| New internal auth routes | A normal login link targets a server route that redirects to GitHub; logout is a POST form followed by a 303 redirect. No callback JavaScript or session bootstrap request. |
| Unknown or missing resources | Render a branded error page with the correct status and a useful home/list link. |

The existing `description` field remains persisted and editable but is not added to public output. Snippet text remains escaped. External links must be safe absolute HTTP(S) URLs on input; do not emit an executable link for an unsafe legacy value.

### Assets, styling, and metadata

- Preserve the dark `rgb(48,48,48)` outer page, white outer text, light content panel, dark panel text, approximately 960px content width, padding/rounded corners, header overlap, responsive columns, centered muted footer, and 24px snippet icons.
- Move `header_small.png` and `discord.svg` out of the React component tree into application-owned assets. Register all twelve filenames from `react-project/src/icons.ts` in a typed Rust icon registry mapping database filenames to static `asset!` declarations. Do not construct asset paths from untrusted database strings.
- Preserve `favicon.ico`, `logo192.png`, `logo512.png`, `robots.txt`, and a web manifest at stable public URLs. Replace the manifest's “React App”/“Create React App Sample” identity. Keep unreferenced MP4s and `cmdr.png` out of the migration's deletion set.
- Port `lang="en"`, UTF-8, viewport, title `iDevGames`, description `Community and resources for hobby video game developers`, theme color, favicon, apple-touch icon, and manifest link. Use Topcoat 0.12.1's `Metadata` and `metadata::tags()` for common page fields, request-specific snippet titles, and inherited defaults; render any unsupported stable links directly in the root layout. Do not expand this into a broader SEO project.
- Remove Bootstrap class/mixin usage rather than shipping Bootstrap alongside Tailwind. Keep complete Tailwind class names as literals in Rust views; never assemble utility names dynamically.

### Existing implementation and test liabilities

- `src/views/mod.rs` is only an unmounted Tailwind layout; Rocket in `src/cli/serve.rs` still serves the entire JSON API.
- The Dockerfile bundles assets but copies only the binary into its runtime stage. The matching `assets/` directory is mandatory.
- `App.test.tsx` is stale CRA boilerplate and supplies no useful migration oracle. The Rust model, migration, CLI, and controller tests contain the useful behavior contracts.
- The React single-snippet and OAuth callback components can issue repeated requests; server rendering must not preserve those loops.
- React sends `showHidden`, while Rocket declares `show_hidden`. Standardize browser pages on `showHidden`; retain the current API spelling while the compatibility API exists.
- The homepage More link currently skips page zero and the pager's last-page disabled condition is off by one. Use correct zero-based bounds and non-link controls at boundaries.
- Date-only form strings currently pass through browser-local/UTC conversions. Use an explicit `jiff::civil::Date` at the HTML boundary and define stored timestamps as midnight UTC, avoiding timezone-dependent day shifts.
- README references obsolete Brunch/watch scripts and an inconsistent OAuth callback. There is no checked-in CI configuration.

## Target structure

Use module routing and `href!` for internal links/actions. A possible concrete layout is:

```text
src/
  lib.rs                    # reusable application composition; existing db/models/GitHub client
  main.rs                   # environment, CLI, and process startup only
  application_context.rs    # shared Db + GitHub client
  web.rs                    # router factory, root layout, homepage, auth routes, error fallback
  web/
    snippets.rs             # shared list/form components and taxonomy module
    snippets/
      taxonomy.rs           # {taxonomy}; new and snippet_id children
      taxonomy/
        page.rs             # static page segment
        page/number.rs      # {page}: zero-based integer
        new.rs              # GET form + POST create
        snippet_id.rs       # {snippet_id}: detail + edit child
        snippet_id/edit.rs  # GET form + POST update
    api.rs                  # compatibility endpoints, removed only after review
  styles.css                # Tailwind import, source directives, small theme tokens
  assets/                   # hashed images/icons used through asset!
  public/                   # only stable-name public documents/icons
tests/
  e2e/                      # Rust Playwright harness and browser specifications
examples/
  install-browsers.rs       # crate-matched Playwright browser installation
```

Exact filenames may follow existing Rust module conventions, but preserve these boundaries: CLI versus HTTP composition, domain operations versus form decoding, public pages versus authorization helpers, and browser tests versus application startup.

Construct one testable `ApplicationContext` and Topcoat `Router`. Register the database/GitHub client with router-builder `.with(...)`, cookies and their persisted key, the `AssetBundle`, and the existing bind settings. Keep `IDG_ADDRESS`, `IDG_PORT`, `IDG_MAXDBCONNS`, `IDG_COOKIE_SECRET`, `GH_CLIENT_ID`, and `GH_CLIENT_SECRET`; bind a `tokio::net::TcpListener` explicitly rather than silently switching to Topcoat's `HOST`/`PORT` defaults. Log the actual bound address so tests can use port zero.

Disable default Topcoat features and initially enable only the required server features (`asset`, `compression`, `cookie`, `discover`, `metadata`, `router`, `serve`, `view`, `tailwind`, plus `fs` only if stable public files need it). This avoids shipping an unused browser runtime without forbidding a later, justified `runtime` feature for a specific interaction.

## Implementation to-do list

### 0. Upgrade Topcoat before feature migration

- [ ] Upgrade both runtime and build dependencies from Topcoat 0.10.0 to **0.12.1**, update `Cargo.lock`, and install the matching `topcoat-cli` 0.12 in `Justfile` and `Dockerfile`. Pin Rust 1.99 or newer and run the existing Rust checks before changing application behavior.
- [ ] Port the existing skeleton using the [0.12 upgrade guide](https://github.com/tokio-rs/topcoat/releases/tag/v0.12.0) and review [0.11's release notes](https://github.com/tokio-rs/topcoat/releases/tag/v0.11.0): require `cx: &Cx` first in handlers/components, unify router state with `.with(...)` and `context`/`try_context`, replace `.cookies()` with `CookieLayer`, use named `href!` arguments, use generated path-parameter accessors and `else` parse-error clauses, replace any cookie macros with builders, and add `RuntimeLayer` only if a feature later needs it. Use 0.12.1 documentation for all subsequent work.
- [ ] Rebuild the existing Tailwind stylesheet and asset bundle, run the current server/tests, and keep Rocket serving the application until its replacement is ready. Make this upgrade a separate reviewable change from the React migration.

### 1. Baseline, contracts, and toolchain

- [ ] Confirm `rust-toolchain.toml`, Cargo `rust-version`, Topcoat 0.12.1, `topcoat-cli` 0.12, and `playwright-rs` 0.22 work together. Keep further dependency upgrades out of feature commits.
- [ ] Record seeded reference pages/screenshots at desktop and mobile widths before deleting React. Use deterministic snippet fixtures, not the production database or remote GitHub.
- [ ] Turn the route/form/asset inventories above into executable compatibility checks. Reuse the fixtures and assertions in `src/controllers/tests.rs`; replace the stale React test rather than repairing it.
- [ ] Review production access logs or known consumers for `/api`. Until that produces evidence that removal is safe, keep the compatibility API and its current methods/statuses/JSON field names.
- [ ] Extract reusable application/router construction from `main.rs` without changing the `serve`, `migrate`, `permission`, or `snippet` CLI interfaces.

**Gate:** the selected Rust toolchain and existing Rust domain/database tests pass; the compatibility contract is written down.

### 2. Topcoat foundation and Tailwind

- [ ] Replace Rocket startup with the Topcoat router factory and explicit `IDG_ADDRESS`/`IDG_PORT` listener. Load `AssetBundle` from the directory deployed beside the executable and fail clearly if it is absent or mismatched.
- [ ] Build the root HTML layout with the existing metadata, header, semantic `main`, footer, session slot, escaped content, and branded error boundary/catch-all 404.
- [ ] Add `src/styles.css` as an explicit Tailwind input with `@import "tailwindcss" source(none);` and an `@source` limited to application Rust files. Add only theme tokens needed by the current design.
- [ ] Link `topcoat::tailwind::stylesheet!()` in the layout. Keep `build.rs` using the matching Topcoat build dependency; pin/check the Tailwind CLI download for release platforms or provide a verified executable through `TAILWIND_CLI`.
- [ ] Translate the outer shell, content panel, grid, typography, pagination, forms, focus states, and icon sizing to Tailwind. Use `class!` with whole literal alternatives for conditionals; do not introduce a parallel custom SCSS framework.
- [ ] Add `topcoat fmt --check` to formatting checks and configure `rustfmt.toml` for edition 2024. Use `topcoat fmt --rustfmt` for writes.
- [ ] Include only `topcoat::dev::script()` for optional development reloads. Verify production pages do not load an unused client runtime; record and test any intentional runtime script and the interaction it supports.

**Gate:** a styled, server-rendered homepage and branded 404 work on a fresh page load with browser JavaScript disabled; the generated CSS contains the used utilities.

### 3. Read-only pages and assets

- [ ] Implement the homepage's two independent taxonomy lists through shared query/presentation code, retaining five-item limits, ordering, public visibility, static copy, and More/New visibility.
- [ ] Implement taxonomy lists and snippet permalinks with typed path/query extraction. Keep page indexes zero-based, make the homepage More link target page zero, and correct previous/current/next bounds.
- [ ] Render empty lists and unknown routes deliberately. Reject malformed IDs/page values with 400 and missing or publicly hidden snippets with 404; never leak hidden counts or records to anonymous/non-admin users.
- [ ] Implement pagination as ordinary links, with disabled boundary/current states rendered as non-links and appropriate `aria-current`/labels. Preserve `showHidden=true` across admin pagination without exposing it as a public bypass.
- [ ] Migrate branding and all registered snippet icons to content-hashed Topcoat assets; map stored filenames through the Rust registry and define a safe unknown-icon presentation. Preserve stable public favicon/manifest/robots URLs.
- [ ] Format display dates from `jiff` values without browser locale/timezone dependence. Add focused Rust tests for midnight-UTC form conversion and pagination boundaries.
- [ ] Migrate the compatibility JSON list/detail endpoints to the same domain operations so HTML and API visibility rules cannot diverge.

**Gate:** every existing public deep link renders complete HTML directly, hidden resources remain private, assets return 200, and mobile/desktop references have been reviewed.

### 4. Server-side authentication and admin forms

- [ ] Port `MaybeUser`/admin checks into request-context helpers used by every protected HTML handler and compatibility mutation. UI-hidden controls are supplementary; server authorization remains authoritative.
- [ ] Register Topcoat cookies with a persisted `cookie::Key` derived from `IDG_COOKIE_SECRET` exactly as Rocket derives it (enable the shared cookie crate's key-expansion feature if required). Never generate a new deployment key at startup.
- [ ] Before removing Rocket, add a compatibility test using a real Rocket-issued private `user_id` cookie and prove Topcoat can read it. Preserve cookie name/value and use `Path=/`, `HttpOnly`, `SameSite=Lax`, and `Secure` in production; support local HTTP explicitly. Clear invalid/stale sessions without turning them into admin access.
- [ ] Replace login's JSON round trip with a server redirect to HTTPS GitHub OAuth. Generate an unguessable `state`, store it in a short-lived private cookie, require it on callback, consume it once, and reject missing/mismatched state without setting a user session. Add PKCE for the confidential server flow and keep return navigation fixed to a local route.
- [ ] Move token exchange/user lookup behind configurable endpoints defaulting to GitHub, so browser tests can use a local stub without real credentials. Check HTTP errors and OAuth error payloads; never log authorization codes, access tokens, client secrets, or private cookie values. Continue permitting only existing local GitHub user records.
- [ ] Implement logout as POST, remove the private cookie with matching path/domain, and use 303 POST/Redirect/GET. Retain Topcoat's default origin policy and test rejection of cross-origin mutations; do not disable it.
- [ ] Build accessible create/edit forms with labels, help text, native required/url/date controls, icon select, hidden checkbox, and submit buttons. Model an omitted checkbox explicitly (for example, `Option<bool>`) because browsers omit unchecked values.
- [ ] Validate title, sharer, absolute HTTP(S) URL, date, summary, taxonomy, and registered icon on the server. On invalid input, re-render status 422 with entered values, safe field errors, `aria-describedby`/invalid state, and no database write. Native HTML validation is only a convenience.
- [ ] Route create/update through existing `SnippetInput` and model methods. On success use 303: create goes to its edit page; update returns to its edit page with a saved indicator. Preserve creator/created timestamp and default-hidden creation. Prevent refresh resubmission through PRG rather than JavaScript.
- [ ] Keep the compatibility session/create/update/delete JSON endpoints behaviorally equivalent until their removal is approved. Share validation and authorization with HTML handlers rather than maintaining two rule sets.

**Gate:** anonymous, non-admin, admin, stale-cookie, and OAuth-failure cases have correct statuses and visibility; baseline admin workflows complete with JavaScript disabled, and any intentional client enhancement has a specific reason and coverage.

### 5. Rust Playwright harness

- [ ] Add `playwright-rs = "0.22"` and the required Tokio features to an isolated E2E target/package. Keep the large driver download out of normal production and unit-test builds (for example, a feature-gated root integration-test target or a non-default workspace member).
- [ ] Add `examples/install-browsers.rs` using `playwright_rs::install_browsers`/`install_browsers_with_deps`, as in the official 0.22 example. Do not add `@playwright/test`, an npm Playwright version, `setup-node`, or handwritten JavaScript fixtures.
- [ ] Implement a Rust test fixture that creates a temporary migrated SQLite database, seeds anonymous/non-admin/admin users and deterministic snippets, starts the actual application on `127.0.0.1:0`, parses the logged bound address, and waits for readiness with a bounded probe rather than sleeps.
- [ ] Start a local Rust HTTP stub for GitHub authorize/token/user endpoints. Drive the real redirects/cookies and test both known and unknown users; never call live GitHub in CI.
- [ ] Launch a fresh `Playwright` and browser within each Tokio test runtime. Do not cache a `Browser` across `#[tokio::test]` runtimes; `playwright-rs` documents that this deadlocks. Use isolated browser contexts and guarantee browser/server cleanup on failures.
- [ ] Add `just e2e` to build the app/assets, install no packages implicitly, and run only the E2E target. Add a separate documented browser-install command. Cache the crate-matched Playwright driver and browser builds in CI.
- [ ] Use role/label/text locators and auto-retrying `expect` assertions; no `page.evaluate`, arbitrary JavaScript predicates, fixed sleeps, or DOM state injection. Capture trace/screenshot plus server stdout/stderr on failure and ignore generated artifacts.
- [ ] Use JavaScript-disabled contexts for baseline core workflows. Track production script requests and explain any intentional ones rather than requiring their absence at all costs. Do not run the JavaScript-disabled checks through `topcoat dev`, which intentionally injects development JavaScript.

### 6. Browser specification checklist

- [ ] **Homepage:** complete SSR HTML with JS disabled; both taxonomy sections; five-item descending order; exact static/external links; escaped snippet content; admin-only New/Edit controls; no request loop.
- [ ] **Navigation/assets:** logo/home, More, permalink, external title, favicon/manifest/robots, CSS, every registered icon, direct deep-link refresh, meaningful titles/metadata, branded unknown-route 404.
- [ ] **Lists:** empty, one-page, first/middle/last, and out-of-range pages; correct More destination; no clickable disabled page controls; hidden filtering and totals for anonymous/non-admin/admin; malformed IDs/pages; hidden/missing permalink 404s.
- [ ] **Authentication:** login redirect parameters, state success/mismatch/replay, known/unknown GitHub user, OAuth server failure, logout, stale/tampered cookie, and preservation of a Rocket-issued session across cutover.
- [ ] **Authorization:** anonymous and non-admin direct GET/POST to create/edit and API mutations return 401/403 as appropriate; no hidden-record disclosure; admin succeeds; cross-origin mutation is rejected.
- [ ] **Forms:** every field and all twelve icon choices; default-hidden create; unchecked checkbox update; invalid/missing values and unsafe URLs return 422 with preserved input and no write; create/edit persistence, creator/timestamps, saved confirmation, PRG reload without duplicate creation, and failed-save display.
- [ ] **Dates:** create/edit/display round trips under at least two browser timezones produce the same civil date and UTC timestamp.
- [ ] **Compatibility API:** existing session/list/detail/create/update/delete requests and JSON names retain current behavior while the API is supported; explicitly cover `show_hidden` API versus `showHidden` HTML query names.
- [ ] **Responsive/accessibility:** desktop and narrow mobile screenshots, no horizontal overflow, keyboard-only navigation, visible focus, labelled controls/errors, useful alt text, and semantic navigation/main landmarks. Add reviewed screenshot baselines only after layout stabilization.
- [ ] **Minimal-JS/production smoke:** baseline critical flows work with JavaScript disabled; any intentional script request supports a documented interaction and has tests; no development-only script is present in production.

Run Chromium for every change affecting these behaviors. Run the full critical-path suite in Chromium, Firefox, and WebKit before cutover and on scheduled/release CI; use the crate installer so engine builds match the locked `playwright-rs` driver.

### 7. Removal, packaging, and cutover

- [ ] Once all routes and tests pass, delete `react-project/`, both npm manifests/lockfiles, CRA/Jest/Bootstrap/SCSS/Redux/Formik code, and obsolete frontend build steps. Remove Rocket controllers/request guards after their Topcoat replacements and compatibility tests are in place; remove the Rocket dependency and unused React-only serialization/dependencies.
- [ ] Remove no longer used files/scripts only when their ownership is clear. Retain database migrations/fixtures, unrelated media, and working permission/snippet CLI behavior. Delete obsolete documentation rather than preserving alternate frontend instructions.
- [ ] Update `README.md`, `dotenv`, `Justfile`, `clean.sh`, and `.gitignore`: Rust/Topcoat setup, explicit migration, `topcoat dev`, Tailwind/assets, browser installation, E2E commands, `/github_callback`, and no Node requirement for production/development. Document that Playwright's test driver is bundled and is not website JavaScript.
- [ ] Make the Docker build self-contained and locked: copy the actual source/assets/migrations before `cargo build --release --locked`, run `topcoat asset bundle --release`, then copy **both** the release binary and matching `target/release/assets/` into the runtime image. Run as an unprivileged user and smoke-test the container's HTML/CSS/icon/404 routes.
- [ ] Adapt `deploy.sh` to bundle and rsync the binary together with its assets, eliminating the React static build. Keep the production database backup, service stop, explicit migration, and restart order. Do not invoke deployment as a test.
- [ ] Replace nginx SPA fallback/static-root routing with reverse proxying to Topcoat (including `/api` while retained), or explicitly proxy only assets to a separately deployed bundle. Forward Host/protocol consistently and preserve the existing permissions policy; set security headers compatible with the actual, minimal script policy.
- [ ] Add CI for `cargo fmt --check`, `topcoat fmt --check`, `cargo clippy`, focused/unit Rust tests, Tailwind/release asset bundling, container smoke tests, and E2E. Keep browser installation explicit and locked to `Cargo.lock`.
- [ ] Dry-run the complete release artifact against a copy of the production database. Verify old private-cookie login, public deep links, assets, admin CRUD, OAuth callback configuration, and rollback before stopping the old service.
- [ ] Cut over with the database backup retained. Smoke-test production anonymously and as an editor, then monitor 4xx/5xx, OAuth failures, missing assets, and unexpected JavaScript/API traffic.
- [ ] Roll back by restoring the previous binary/static bundle and configuration; restore the database backup only if the release included a data migration or post-cutover writes must be discarded. Keep rollback compatible with any newly written snippet rows.
- [ ] After one stable release and an API-consumer review, either document continued `/api` support or remove its compatibility handlers and tests as a separate, explicit change.

## Verification commands

The final command names may change with the selected E2E target layout, but the Justfile should provide equivalents of:

```sh
# Fast/static and domain checks
cargo fmt --check
topcoat fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --bins

# One-time browser installation for the locked driver
cargo run --example install-browsers --features e2e -- --with-deps chromium

# Build, matching assets, and real-browser tests
cargo build --locked
topcoat asset bundle
just e2e

# Release packaging, exercised before deployment
cargo build --release --locked
topcoat asset bundle --release
```

Do not make every unit-test invocation download or launch browsers. Do not use the legacy stale Jest test as a gate, and do not run `deploy.sh` in CI.

## Risks and explicit acceptance gates

| Risk | Mitigation / acceptance evidence |
|---|---|
| Topcoat 0.12.1 is experimental and has a high Rust minimum | Upgrade before feature work, pin toolchain/framework/CLI, use 0.12.1 documentation, isolate framework composition, and handle later upgrades separately. |
| Asset rendering panics when the binary and bundle differ | Bundle with the same profile/build, deploy both atomically, fail startup clearly, and test the actual container/release artifact. |
| Existing editors are logged out or sessions become forgeable | Test a Rocket-generated cookie with the unchanged secret before cutover; use the same cookie crypto and hardened attributes, never a random restart key. |
| OAuth login CSRF or test dependence on GitHub | Private short-lived `state`, PKCE, fixed local return route, HTTPS GitHub defaults, and a local Rust stub covering failure paths. |
| Hidden snippets leak through new HTML or pagination | Shared domain visibility rules plus anonymous/non-admin/admin tests for list counts, detail, edit, and mutation endpoints. |
| Tailwind misses generated classes | Literal class names only, explicit `@source`, no runtime class assembly, and browser checks of generated production CSS. |
| Unnecessary JavaScript reintroduces SPA complexity | Prefer HTML/PRG, leave the runtime unused when unnecessary, test baseline flows without JavaScript, and require a brief rationale for localized runtime use; do not pursue zero JavaScript at the cost of excessive complexity. |
| Playwright tests deadlock or become flaky | Fresh browser per Tokio runtime, isolated DB/server/context, no sleeps/evaluate/live OAuth, semantic auto-waiting locators, traces on failure. |
| Internal API removal breaks unknown consumers | Retain compatible endpoints for the first release and gate removal on external evidence. |
| Competing deployment paths cause an incomplete release | Keep the existing systemd path authoritative; repair/test the container separately; do not rely on unfinished `just deploy`. |

Migration is complete only when React/Bootstrap/Rocket and npm build requirements are gone (except any intentionally retained compatibility behavior), the release contains its matching assets, baseline no-JavaScript checks and tests for any intentional enhancements pass, and production cutover/rollback has been rehearsed against representative data.

## Primary references

Pinned implementation documentation used for this plan:

- [Topcoat 0.12.0 upgrade guide](https://github.com/tokio-rs/topcoat/releases/tag/v0.12.0) and [0.11.0 release notes](https://github.com/tokio-rs/topcoat/releases/tag/v0.11.0) — review breaking and behavioral changes before feature migration.
- [Topcoat 0.12.1 crate documentation](https://docs.rs/topcoat/0.12.1/topcoat/) — experimental status, views, components, routing, assets, and feature boundaries.
- [Topcoat 0.12.1 getting started](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/getting_started.md) and [module routing](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/router/module.md).
- [Topcoat 0.12.1 forms and responses](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/router/content.md), [errors/PRG](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/router/error.md), [cookies](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/cookie.md), and [request context](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/context.md).
- [Topcoat 0.12.1 Tailwind](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/tailwind.md), [assets](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/asset.md), [runtime](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/runtime.md), [metadata](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/metadata.md), and [formatting](https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/cli/fmt.md).
- [`playwright-rs` 0.22 documentation](https://docs.rs/crate/playwright-rs/0.22.0) and [official guide](https://playwright-rust.dev/v0.22.0/) — Rust API, bundled driver, browser installation, isolation, and route interception.
- [`playwright-rs` browser runtime constraints](https://docs.rs/playwright-rs/0.22.0/playwright_rs/protocol/struct.Browser.html), [browser installer example](https://github.com/padamson/playwright-rust/blob/v0.22.0/crates/playwright/examples/install-browsers.rs), and [trace-on-failure example](https://github.com/padamson/playwright-rust/blob/v0.22.0/crates/playwright/examples/trace_on_failure.rs).
- [GitHub OAuth web application flow](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps) — callback, `state`, PKCE, token exchange, and identity revalidation.
