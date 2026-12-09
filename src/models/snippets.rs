use super::ModelError;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use toasty::{
    Executor,
    stmt::{IntoStatement, List, Query},
};

#[derive(Debug, Deserialize, toasty::Model, Serialize)]
#[index(taxonomy, shared_on)]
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

/// All writable fields accepted from a snippet form or command.
pub struct SnippetInput {
    pub taxonomy: String,
    pub hidden: bool,
    pub title: String,
    pub icon: String,
    pub shared_by: String,
    pub shared_on: Timestamp,
    pub summary: String,
    pub description: String,
    pub href: String,
}

impl Snippet {
    fn visible(query: Query<List<Self>>, visible_only: bool) -> Query<List<Self>> {
        if visible_only {
            query.filter(Self::fields().hidden().eq(false))
        } else {
            query
        }
    }

    pub async fn create_snippet(
        executor: &mut dyn Executor,
        creator_id: i32,
        input: SnippetInput,
    ) -> Result<Self, ModelError> {
        let now = Timestamp::now();
        Ok(Self::create()
            .creator_id(creator_id)
            .taxonomy(input.taxonomy)
            .hidden(input.hidden)
            .title(input.title)
            .icon(input.icon)
            .shared_by(input.shared_by)
            .shared_on(input.shared_on)
            .summary(input.summary)
            .description(input.description)
            .href(input.href)
            .created_at(now)
            .updated_at(now)
            .exec(executor)
            .await?)
    }

    pub async fn find_by_id(
        executor: &mut dyn Executor,
        id: i32,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_id(id).first().exec(executor).await?)
    }

    pub async fn find_all_by_taxonomy(
        executor: &mut dyn Executor,
        visible_only: bool,
        taxonomy: &str,
        page: i64,
        page_size: i64,
    ) -> Result<Vec<Self>, ModelError> {
        let offset = usize::try_from(page.saturating_mul(page_size).max(0))
            .expect("snippet page offset does not fit usize");
        let limit =
            usize::try_from(page_size.max(0)).expect("snippet page size does not fit usize");

        let query = Self::visible(
            Self::filter_by_taxonomy(taxonomy)
                .into_statement()
                .into_query()
                .unwrap(),
            visible_only,
        )
        .order_by(Self::fields().shared_on().desc())
        .limit(limit)
        .offset(offset);

        Ok(query.exec(executor).await?)
    }

    pub async fn count(
        executor: &mut dyn Executor,
        visible_only: bool,
        taxonomy: &str,
    ) -> Result<u64, ModelError> {
        Ok(Self::visible(
            Self::filter_by_taxonomy(taxonomy)
                .into_statement()
                .into_query()
                .unwrap(),
            visible_only,
        )
        .count()
        .exec(executor)
        .await?)
    }

    /// Preserve ownership and creation time; modification only advances
    /// `updated_at` in addition to the caller's field changes.
    pub async fn save(&mut self, executor: &mut dyn Executor) -> Result<(), ModelError> {
        self.updated_at = Timestamp::now();
        let taxonomy = self.taxonomy.clone();
        let hidden = self.hidden;
        let title = self.title.clone();
        let icon = self.icon.clone();
        let shared_by = self.shared_by.clone();
        let shared_on = self.shared_on;
        let summary = self.summary.clone();
        let description = self.description.clone();
        let href = self.href.clone();
        let updated_at = self.updated_at;
        self.update()
            .taxonomy(taxonomy)
            .hidden(hidden)
            .title(title)
            .icon(icon)
            .shared_by(shared_by)
            .shared_on(shared_on)
            .summary(summary)
            .description(description)
            .href(href)
            .updated_at(updated_at)
            .exec(executor)
            .await?;
        Ok(())
    }

    pub async fn remove(self, executor: &mut dyn Executor) -> Result<(), ModelError> {
        self.delete().exec(executor).await?;
        Ok(())
    }
}
