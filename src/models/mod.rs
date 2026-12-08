//! Models put an abstraction between controller or "business logic" code and
//! the database itself. They hide SQL queries and include logic which is
//! intended to keep the database consistent. You should never manipulate the
//! database directly from either command-line tool or controller code.

pub mod github_user_records;
pub mod permissions;
pub mod snippets;
pub mod users;

pub use github_user_records::GithubUserRecord;
pub use permissions::Permission;
pub use snippets::Snippet;
pub use users::User;
