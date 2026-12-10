mod cli;

use clap::Parser;
use cli::Opts;
use dotenvy::dotenv;
use idevgames::{
    application_context::ApplicationContext,
    db,
    github_client::{Endpoints, GithubClient},
};
use std::{any::type_name, env, str::FromStr};

#[tokio::main]
async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), idevgames::application_context::CommandError> {
    let opts = Opts::parse();
    let context = ApplicationContext {
        db: db::open(
            &env_str("DATABASE_URL"),
            env_parse::<usize>("IDG_MAXDBCONNS"),
        )
        .await
        .expect("Could not open the database"),
        github_client: GithubClient::with_endpoints(
            &env_str("GH_CLIENT_ID"),
            &env_str("GH_CLIENT_SECRET"),
            Endpoints::from_env(),
        ),
    };
    opts.do_the_thing(&context).await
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
