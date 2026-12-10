//! Reusable application composition: the database, the GitHub client, and the
//! shared HTTP router. `main.rs` only supplies the environment and the CLI.

pub mod application_context;
pub mod db;
pub mod github_client;
pub mod models;
pub mod web;
