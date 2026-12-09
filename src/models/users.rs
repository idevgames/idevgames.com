use super::ModelError;
use toasty::Executor;

/// The local identity, independent of an external authentication provider.
#[derive(Debug, toasty::Model)]
pub struct User {
    #[key]
    #[auto]
    pub id: i32,

    pub preferred_name: String,
}

impl User {
    pub async fn create_local(executor: &mut dyn Executor) -> Result<Self, ModelError> {
        Ok(Self::create().preferred_name("Bob").exec(executor).await?)
    }

    pub async fn find_by_id(
        executor: &mut dyn Executor,
        id: i32,
    ) -> Result<Option<Self>, ModelError> {
        Ok(Self::filter_by_id(id).first().exec(executor).await?)
    }
}
