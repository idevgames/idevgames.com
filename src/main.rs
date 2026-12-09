mod application_context;
mod cli;
mod controllers;
mod helpers;
mod views;

use application_context::ApplicationContext;
use clap::Parser;
use cli::Opts;
use dotenvy::dotenv;
use idevgames::{db, github_client::GithubClient};
use std::{any::type_name, env, str::FromStr};

#[tokio::main]
async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let context = ApplicationContext {
        db: db::open(
            &env_str("DATABASE_URL"),
            env_parse::<usize>("IDG_MAXDBCONNS"),
        )
        .await
        .expect("Could not open the database"),
        github_client: make_github_client(),
    };

    if let Err(error) = Opts::parse().do_the_thing(&context).await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

pub fn make_github_client() -> GithubClient {
    GithubClient::new(&env_str("GH_CLIENT_ID"), &env_str("GH_CLIENT_SECRET"))
}

fn env_str(var: &str) -> String {
    env::var(var)
        .unwrap_or_else(|_| panic!("Please provide {var} as an environment var or in a .env"))
}

fn env_parse<T: FromStr>(var: &str) -> T {
    let value = env_str(var);
    value
        .parse()
        .unwrap_or_else(|_| panic!("String {value} was not parsable as {}", type_name::<T>()))
}
