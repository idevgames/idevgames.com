use super::{ModelError, User};
use crate::github_client::UserDetailResponse;
use toasty::Executor;

/// The cached GitHub identity associated with a local user.
#[derive(Debug, toasty::Model)]
pub struct GithubUserRecord {
    /// GitHub owns this identifier; it is not database-generated.
    #[key]
    pub id: i64,

    #[index]
    pub user_id: i32,

    #[index]
    pub login: String,

    pub avatar_url: String,

    pub html_url: String,
}

impl GithubUserRecord {
    pub async fn find_by_id(
        executor: &mut dyn Executor,
        id: i64,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_id(id).first().exec(executor).await?)
    }

    pub async fn find_by_login(
        executor: &mut dyn Executor,
        login: &str,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_login(login).first().exec(executor).await?)
    }

    pub async fn find_by_user_id(
        executor: &mut dyn Executor,
        user_id: i32,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_user_id(user_id)
            .first()
            .exec(executor)
            .await?)
    }

    /// Create an external identity, or refresh its cached GitHub fields without
    /// changing its local user ownership.
    pub async fn upsert(
        executor: &mut dyn Executor,
        user_id: i32,
        details: &UserDetailResponse,
    ) -> Result<Self, ModelError> {
        Ok(Self::upsert_by_id(details.id)
            .on_create(|create| {
                create
                    .user_id(user_id)
                    .login(details.login.clone())
                    .avatar_url(details.avatar_url.clone())
                    .html_url(details.html_url.clone())
            })
            .on_update(|update| {
                update
                    .login(details.login.clone())
                    .avatar_url(details.avatar_url.clone())
                    .html_url(details.html_url.clone())
            })
            .exec(executor)
            .await?)
    }

    pub async fn get_user(&self, executor: &mut dyn Executor) -> Result<User, ModelError> {
        User::find_by_id(executor, self.user_id)
            .await?
            .ok_or(ModelError::UserNotFound)
    }
}
