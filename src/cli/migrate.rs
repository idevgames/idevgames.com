use clap::Parser;

/// Migrates the iDevGames database to the current schema
#[derive(Parser, Debug)]
pub struct Migrate {}

impl Migrate {
    pub fn migrate(&self) {
        println!("Migrating the database!");
        todo!();
    }
}
