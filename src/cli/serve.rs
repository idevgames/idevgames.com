//! Start the iDevGames website.
//!
//! The process binds `IDG_ADDRESS`:`IDG_PORT` explicitly (never Topcoat's
//! `HOST`/`PORT` defaults) and logs the address it actually got, so tests can
//! ask for port zero and find the real port in the logs.

use clap::Parser;
use idevgames::application_context::{ApplicationContext, CommandError};
use idevgames::web::{self, cookie_key::CookieKey, session::CookieSecurity};
use tokio::net::TcpListener;

/// Start the iDevGames website.
#[derive(Parser, Debug)]
pub struct Serve {}

impl Serve {
    pub async fn serve(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let key = CookieKey::from_secret(&crate::env_str("IDG_COOKIE_SECRET"))?;
        let (address, port) = bind_address();
        let listener = TcpListener::bind((address.as_str(), port)).await?;
        let bound = listener.local_addr()?;
        println!("listening on http://{bound}");
        tracing::info!("listening on http://{bound}");

        let router = web::router_with(ctxt.clone(), CookieSecurity::from_env(), key);
        topcoat::serve(listener, router).await?;
        Ok(())
    }
}

/// `IDG_ADDRESS`/`IDG_PORT` in every real deployment. `topcoat dev` chooses a
/// free port itself and exports it as `HOST`/`PORT`, and only a process it
/// launched sees `TOPCOAT_DEV_URL`, so the development server honors those.
fn bind_address() -> (String, u16) {
    if let Ok(address) = std::env::var("HOST")
        && std::env::var_os("TOPCOAT_DEV_URL").is_some()
    {
        let port = crate::env_parse::<u16>("PORT");
        return (address, port);
    }
    let address = crate::env_str("IDG_ADDRESS");
    let port = crate::env_parse::<u16>("IDG_PORT");
    (address, port)
}
