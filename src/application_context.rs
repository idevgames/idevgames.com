use crate::github_client::GithubClient;
use toasty::Db;

/// Shared state every HTTP request and CLI command can read.
#[derive(Clone)]
pub struct ApplicationContext {
    pub db: Db,
    pub github_client: GithubClient,
}

pub type CommandError = Box<dyn std::error::Error>;
