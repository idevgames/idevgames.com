//! HTTP composition: the router, the shared layout, and the pages that are not
//! part of the snippet subtree.
//!
//! The frontend is entirely server-rendered. Ordinary anchors and forms do the
//! navigation; a Topcoat runtime enhancement is added only where it earns its
//! place, documented at the call site.

pub mod api;
pub mod cookie_key;
pub mod dates;
pub mod errors;
pub mod icons;
pub mod public_files;
mod security_headers;
pub mod session;
pub mod snippets;
pub mod styles;

mod auth;

use crate::application_context::ApplicationContext;
use cookie_key::CookieKey;
use session::{CookieSecurity, viewer};
use topcoat::{
    Result,
    asset::{Asset, RouterBuilderAssetExt, asset},
    context::Cx,
    metadata::Metadata,
    router::{
        Router, RouterBuilderDiscoverExt, Slot, StatusCode, layout, module_router, not_found,
    },
    view::{View, error_boundary, view},
};

pub const DESCRIPTION: &str = "Community and resources for hobby video game developers";
const THEME_COLOR: &str = "#000000";

not_found!("/");

const HEADER_SMALL: Asset = asset!("src/assets/header_small.png");
pub const DISCORD: Asset = asset!("src/assets/discord.svg");

/// Builds the router around the application values it serves, loading the
/// bundle built for this profile.
pub fn router_with(ctxt: ApplicationContext, security: CookieSecurity, key: CookieKey) -> Router {
    router_with_bundle(ctxt, security, key, load_assets())
}

/// Builds the router with an explicit asset bundle, for tests that construct a
/// catalog instead of running the bundler.
pub fn router_with_bundle(
    ctxt: ApplicationContext,
    security: CookieSecurity,
    key: CookieKey,
    bundle: topcoat::asset::AssetBundle,
) -> Router {
    module_router!()
        .discover()
        .layer(security_headers::SecurityHeaders)
        .layer(topcoat::cookie::CookieLayer::new())
        .assets(bundle)
        .with(ctxt)
        .with(security)
        .with(key)
        .build()
}

/// The asset bundle for tests: every declared asset mapped to a placeholder
/// file, so URLs resolve without running the bundler in a unit test.
#[cfg(test)]
pub fn test_bundle() -> topcoat::asset::AssetBundle {
    use std::fmt::Write as _;
    let dir = std::env::temp_dir().join(format!(
        "idevgames-test-assets-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut manifest = String::from("version = 1\n");
    let mut ids = Vec::new();
    ids.extend(icons::ICONS.iter().map(|icon| icon.asset.id()));
    ids.push(HEADER_SMALL.id());
    ids.push(DISCORD.id());
    ids.push(topcoat::tailwind::stylesheet!().id());
    for (index, id) in ids.into_iter().enumerate() {
        let _ = write!(
            manifest,
            "\n[[assets]]\nid = {}\nfile = \"placeholder-{index}.bin\"\nhash = \"0\"\ncontent_type = \"application/octet-stream\"\n",
            id.as_u64()
        );
    }
    let path = dir.join(topcoat::asset::MANIFEST_NAME);
    std::fs::write(&path, manifest).unwrap();
    topcoat::asset::AssetBundle::load_dir(&dir).unwrap()
}

/// Loads the asset bundle built for this profile. `IDG_ASSETS_DIR` points at a
/// custom location for tests and container layouts; otherwise it is the
/// `assets` directory next to the executable.
fn load_assets() -> topcoat::asset::AssetBundle {
    match std::env::var("IDG_ASSETS_DIR") {
        Ok(dir) => topcoat::asset::AssetBundle::load_dir(&dir).unwrap_or_else(|error| {
            panic!("cannot load the asset bundle from IDG_ASSETS_DIR={dir}: {error}")
        }),
        Err(_) => topcoat::asset::AssetBundle::load().unwrap_or_else(|error| {
            panic!(
                "cannot load the asset bundle: {error}. Run `topcoat asset bundle` for \
                 this profile and deploy the assets directory next to the binary."
            )
        }),
    }
}

/// The header, content panel, and footer shared by every page, including the
/// branded error pages. Page metadata is rendered by the inner layout.
#[layout(
    with(Metadata::new()
        .title("iDevGames")
        .description(DESCRIPTION)
        .theme_color(THEME_COLOR)
        .viewport("width=device-width, initial-scale=1"))
)]
async fn shell(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    let year = current_year();
    let user = viewer(cx).await?;
    Ok(view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                topcoat::metadata::tags()
                <link rel="icon" href="/favicon.ico">
                <link rel="apple-touch-icon" href="/logo192.png">
                <link rel="manifest" href="/manifest.webmanifest">
                <link rel="stylesheet" href=(topcoat::tailwind::stylesheet!())>
                topcoat::dev::script()
            </head>
            <body class="bg-page text-page-foreground">
                <a
                    href="#main"
                    class="sr-only focus:not-sr-only focus:absolute focus:left-2 focus:top-2 focus:z-50 focus:rounded focus:bg-panel focus:px-3 focus:py-1 focus:text-panel-foreground"
                >
                    "Skip to content"
                </a>
                <header
                    class="relative bottom-[-8px] z-10 mx-auto w-full max-w-[960px] px-3"
                >
                    <a href=(topcoat::router::href!(home))>
                        <img src=(HEADER_SMALL) alt="Cmd-R is watching you!">
                    </a>
                </header>
                <div class="mx-auto w-full max-w-[960px]">
                    <main id="main" class="rounded bg-panel p-3 text-panel-foreground">
                        error_boundary(
                            fallback: |error| errors::fallback(cx, error),
                            (slot)
                        )
                    </main>
                    <footer class="mx-auto px-3 py-2 text-center text-sm text-muted">
                        <p>
                            "© 1998 - "
                            (year)
                            " "
                            <a href="https://www.idevgames.com/">"iDevGames"</a>
                            ". All rights reserved."
                        </p>
                        <p>
                            "Found a bug? Please report it either on "
                            <a href="https://discord.gg/r6fxVBH">"Discord"</a>
                            " or on "
                            <a href="https://github.com/idevgames/idevgames.com">
                                "Github"
                            </a>
                            ". Please responsibly disclose security issues directly to "
                            <abbr title="Necrothitude#0292">"@mysteriouspants"</abbr>
                            " over Discord Private Messaging."
                        </p>
                        <p>(auth::session_controls(cx, user))</p>
                    </footer>
                </div>
            </body>
        </html>
    })
}

#[cfg(test)]
mod tests;

fn current_year() -> i32 {
    jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .year()
        .into()
}

#[topcoat::router::page(with(Metadata::new().title("iDevGames")))]
async fn home(cx: &Cx) -> Result<impl View> {
    let user = viewer(cx).await?;
    let admin = session::is_admin(user);
    let udevgames = snippets::load_page(cx, "udevgames", 0, false).await?;
    let links = snippets::load_page(cx, "links", 0, false).await?;
    Ok(view! {
        (StatusCode::OK)
        <div class="space-y-6">
            <section>
                <h2 class=(styles::H2)>"uDevGames"</h2>
                (snippets::list(cx, &udevgames, snippets::ListMode::More { admin }))
            </section>
            <section>
                <h2 class=(styles::H2)>"Links and news"</h2>
                (snippets::list(cx, &links, snippets::ListMode::More { admin }))
            </section>
            <div class="grid gap-6 md:grid-cols-2">
                <section>
                    <h2 class=(styles::H2)>"About"</h2>
                    <p>
                        "iDevGames is a community of game developers where we share ideas, "
                        "knowledge, code, graphics, audio, and a helping hand to each other "
                        "since it was founded by Carlos Camacho in 1998. Additionally we "
                        "periodically run or participate in game jams and contests to "
                        "encourage new game development and improve our own skills."
                    </p>
                </section>
                <section>
                    <h2 class=(styles::H2)>"Community"</h2>
                    // The Discord artwork is 800x272.1 with a wide margin
                    // around it: the icon occupies 200 units and the letters
                    // 92. The image is sized so the lockup reads inline with
                    // the paragraph while the negative block margins keep the
                    // line box at the 24px line height. Tune both together:
                    // wordmark px = image height * 92 / 272.1, and the
                    // vertical margin is -(image height - 24px) / 2.
                    <p>
                        "You can have a chat with the iDevGames community on our community"
                        <span class="whitespace-nowrap">
                            " "
                            <a
                                href="https://discord.gg/r6fxVBH"
                                title="Join our Discord server"
                            >
                                <img
                                    src=(DISCORD)
                                    width="118"
                                    height="40"
                                    alt="Discord"
                                    class="inline-block h-10 w-[118px] -my-2 align-middle"
                                >
                            </a>
                            "."
                        </span>
                        " Stop by, say hi, tell us what you're working on. We're big on "
                        "encouragement, whether your developing apps, websites, games, "
                        "making art, or music."
                    </p>
                </section>
            </div>
        </div>
        // A failed page rendered through this layout keeps its own status.
    })
}
