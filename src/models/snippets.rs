use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, toasty::Model, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    #[key]
    #[auto]
    pub id: i32,
    pub creator_id: i32,

    pub taxonomy: String,
    pub hidden: bool,

    pub title: String,
    pub icon: String,
    pub shared_by: String,
    pub shared_on: Timestamp,
    pub summary: String,
    pub description: String,
    pub href: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
