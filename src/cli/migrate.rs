use clap::Parser;
use idevgames::application_context::{ApplicationContext, CommandError};

/// Migrate the iDevGames database to the current schema.
#[derive(Parser, Debug)]
pub struct Migrate {}

impl Migrate {
    pub async fn migrate(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let outcome = crate::db::migrate(&ctxt.db).await?;
        if outcome.adopted_legacy_database {
            println!("Adopted the existing database schema.");
        }
        println!(
            "Migration complete: {} applied, {} already applied, {} snippet timestamps checked.",
            outcome.report.applied, outcome.report.skipped, outcome.converted_timestamps
        );
        Ok(())
    }
}
