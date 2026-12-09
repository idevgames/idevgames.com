use super::ModelError;
use toasty::Executor;

/// A named capability granted to a local user.
#[derive(Debug, toasty::Model)]
#[unique(user_id, name)]
pub struct Permission {
    #[key]
    #[auto]
    pub id: i32,

    #[index]
    pub user_id: i32,

    #[index]
    pub name: String,
}

impl Permission {
    pub async fn find_by_user_id(
        executor: &mut dyn Executor,
        user_id: i32,
    ) -> Result<Vec<Self>, ModelError> {
        Ok(Self::filter_by_user_id(user_id).exec(executor).await?)
    }

    pub async fn find_by_name(
        executor: &mut dyn Executor,
        name: &str,
    ) -> Result<Vec<Self>, ModelError> {
        Ok(Self::filter_by_name(name).exec(executor).await?)
    }

    pub async fn find_by_user_id_and_name(
        executor: &mut dyn Executor,
        user_id: i32,
        name: &str,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_user_id_and_name(user_id, name)
            .first()
            .exec(executor)
            .await?)
    }

    /// Granting an existing permission is a no-op, including under concurrent
    /// writers: the composite unique index is the source of truth.
    pub async fn grant_permission(
        executor: &mut dyn Executor,
        user_id: i32,
        name: &str,
    ) -> Result<(), ModelError> {
        Self::upsert_by_user_id_and_name(user_id, name)
            .or_ignore()
            .exec(executor)
            .await?;
        Ok(())
    }

    pub async fn revoke_permission(
        executor: &mut dyn Executor,
        user_id: i32,
        name: &str,
    ) -> Result<(), ModelError> {
        Self::filter_by_user_id_and_name(user_id, name)
            .delete()
            .exec(executor)
            .await?;
        Ok(())
    }
}
