//! Model helpers own persistence and the consistency rules shared by CLI
//! commands and HTTP handlers.

pub mod github_user_records;
pub mod permissions;
pub mod snippets;
pub mod users;

pub use github_user_records::GithubUserRecord;
pub use permissions::Permission;
pub use snippets::Snippet;
pub use users::User;

/// A database operation failed, or a required relationship was missing.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("database operation failed: {0}")]
    Database(#[from] toasty::Error),

    #[error("the associated user was not found")]
    UserNotFound,
}

#[cfg(test)]
mod tests;
