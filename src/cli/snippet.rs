use clap::Parser;
use idevgames::application_context::{ApplicationContext, CommandError};
use idevgames::models::Snippet as SnippetModel;

/// Manage snippets.
#[derive(Debug, Parser)]
pub enum SnippetCommand {
    Delete(Delete),
    SetTaxonomy(SetTaxonomy),
}

impl SnippetCommand {
    pub async fn do_the_thing(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let mut db = ctxt.db.clone();
        match self {
            Self::SetTaxonomy(command) => {
                let mut snippet = SnippetModel::find_by_id(&mut db, command.id)
                    .await?
                    .ok_or("Snippet not found")?;
                snippet.taxonomy = command.taxonomy.clone();
                snippet.save(&mut db).await?;
                println!("Snippet updated!");
            }
            Self::Delete(command) => {
                SnippetModel::find_by_id(&mut db, command.id)
                    .await?
                    .ok_or("Snippet not found")?
                    .remove(&mut db)
                    .await?;
                println!("Snippet deleted.");
            }
        }
        Ok(())
    }
}

pub use SnippetCommand as Snippet;

#[derive(Debug, Parser)]
pub struct SetTaxonomy {
    id: i32,
    taxonomy: String,
}

#[derive(Debug, Parser)]
pub struct Delete {
    id: i32,
}
