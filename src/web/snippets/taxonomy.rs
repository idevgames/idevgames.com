//! Module-derived routes under `/snippets/{taxonomy}`.
//!
//! The taxonomy is a URL label, not an authorization boundary: lookups are by
//! snippet id, exactly as the previous client behaved. Lists, however, are
//! filtered by visibility on the server.

pub mod page;
pub mod snippet_id;

use topcoat::router::module_param;

module_param!(pub taxonomy);

pub mod new;
