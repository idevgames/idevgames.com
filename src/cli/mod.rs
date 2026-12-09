mod migrate;
mod permission;
mod serve;
mod snippet;

use crate::application_context::{ApplicationContext, CommandError};
use clap::Parser;

use self::{migrate::Migrate, permission::Permission, serve::Serve, snippet::Snippet};

#[derive(Parser, Debug)]
enum SubCommand {
    Migrate(Migrate),
    Permission(Permission),
    Serve(Serve),
    #[command(subcommand)]
    Snippet(Snippet),
}

#[derive(Parser, Debug)]
#[command(version, author)]
pub struct Opts {
    #[command(subcommand)]
    subcmd: SubCommand,
}

impl Opts {
    pub async fn do_the_thing(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        match &self.subcmd {
            SubCommand::Migrate(migrate) => migrate.migrate(ctxt).await?,
            SubCommand::Permission(permission) => permission.do_the_thing(ctxt).await?,
            SubCommand::Serve(serve) => serve.serve(ctxt).await?,
            SubCommand::Snippet(snippet) => snippet.do_the_thing(ctxt).await?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
