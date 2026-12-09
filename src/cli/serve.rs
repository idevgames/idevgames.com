use crate::application_context::{ApplicationContext, CommandError};
use clap::Parser;
use rocket::{config::Config as RocketConfig, figment::Figment, routes};

/// Start the iDevGames website.
#[derive(Parser, Debug)]
pub struct Serve {}

impl Serve {
    pub async fn serve(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let config = Figment::from(RocketConfig::default())
            .merge(("address", crate::env_str("IDG_ADDRESS")))
            .merge(("port", crate::env_parse::<u16>("IDG_PORT")))
            .merge(("secret_key", crate::env_str("IDG_COOKIE_SECRET")));

        rocket::custom(config)
            .manage(ctxt.clone())
            .mount(
                "/api",
                routes![
                    crate::controllers::auth::get_session,
                    crate::controllers::auth::get_github_authorization_url,
                    crate::controllers::auth::github_callback,
                    crate::controllers::auth::delete,
                    crate::controllers::snippets::get_snippets,
                    crate::controllers::snippets::create_snippet,
                    crate::controllers::snippets::get_snippet,
                    crate::controllers::snippets::update_snippet,
                    crate::controllers::snippets::delete_snippet,
                ],
            )
            .launch()
            .await?;
        Ok(())
    }
}
