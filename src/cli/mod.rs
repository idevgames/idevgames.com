//! The command-line interface: migrations, permissions, snippets, and serving.

mod migrate;
mod permission;
mod serve;
mod snippet;

use clap::Parser;
use idevgames::application_context::{ApplicationContext, CommandError};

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
    /// The command to run; serving the site when omitted, which is how
    /// `topcoat dev` launches the binary.
    #[command(subcommand)]
    subcmd: Option<SubCommand>,
}

impl Opts {
    pub async fn do_the_thing(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        match self.subcmd.as_ref() {
            None | Some(SubCommand::Serve(_)) => Serve {}.serve(ctxt).await?,
            Some(SubCommand::Migrate(migrate)) => migrate.migrate(ctxt).await?,
            Some(SubCommand::Permission(permission)) => permission.do_the_thing(ctxt).await?,
            Some(SubCommand::Snippet(snippet)) => snippet.do_the_thing(ctxt).await?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
