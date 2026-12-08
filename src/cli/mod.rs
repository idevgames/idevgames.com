mod migrate;
mod permission;
mod serve;
mod snippet;

use crate::application_context::ApplicationContext;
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
    pub fn do_the_thing(&self) {
        match &self.subcmd {
            SubCommand::Migrate(m) => m.migrate(),
            SubCommand::Permission(p) => p.do_the_thing(),
            SubCommand::Serve(s) => s.serve(),
            SubCommand::Snippet(s) => s.do_the_thing(),
        }
    }
}
