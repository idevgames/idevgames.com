use idevgames::github_client::GithubClient;
use toasty::Db;

#[derive(Clone)]
pub struct ApplicationContext {
    pub db: Db,
    pub github_client: GithubClient,
}

pub type CommandError = Box<dyn std::error::Error>;
