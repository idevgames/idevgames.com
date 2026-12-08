mod cli;
mod controllers;
mod db;
mod github_client;
mod helpers;
mod models;
mod schema;
mod views;

use application_context::ApplicationContext;
use clap::Parser;
use cli::Opts;
use db::get_pool;
use dotenvy::dotenv;
use github_client::GithubClient;
use std::{any::type_name, env, str::FromStr};
use toasty::Db;

async fn main() {
    dotenv().ok();
    tracing_subscriber::fmt::init();

    let opts = Opts::parse();

    opts.do_the_thing().await;
}

pub fn make_github_client() -> GithubClient {
    GithubClient::new(&env_str("GH_CLIENT_ID"), &env_str("GH_CLIENT_SECRET"))
}

pub async fn open_database() -> Result<Db, toasty::Error> {
    Db::builder()
        .models(toasty::models!(crate::*))
        .connect(&env_str("DATABASE_URL"))
        .await
}

fn env_str(var: &str) -> String {
    env::var(var).expect(&format!(
        "Please provide {} as an environment var or in a .env",
        var
    ))
}

fn env_parse<T: FromStr>(var: &str) -> T {
    let s = env_str(var);
    match s.parse() {
        Ok(a) => a,
        _ => panic!(
            "String {} was unparsable to some FromtStr type {}",
            s,
            type_name::<T>()
        ),
    }
}
