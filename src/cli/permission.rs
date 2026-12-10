use clap::Parser;
use idevgames::application_context::{ApplicationContext, CommandError};
use idevgames::models::{GithubUserRecord, Permission as PermissionModel, User};

#[derive(Debug, Parser)]
struct PermissionGrant {
    /// Existing GitHub login; local numeric IDs are accepted without an API call.
    #[clap(short, long)]
    user: String,

    #[clap(short, long)]
    permission: String,
}

impl PermissionGrant {
    async fn grant(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let mut db = ctxt.db.clone();
        if let Ok(user_id) = self.user.parse::<i32>() {
            if User::find_by_id(&mut db, user_id).await?.is_none() {
                return Err(format!("No local user {user_id} exists.").into());
            }
            PermissionModel::grant_permission(&mut db, user_id, &self.permission).await?;
            println!("Permission granted!");
            return Ok(());
        }

        let login = self.user.strip_prefix('@').unwrap_or(&self.user);
        if let Some(identity) = GithubUserRecord::find_by_login(&mut db, login).await? {
            PermissionModel::grant_permission(&mut db, identity.user_id, &self.permission).await?;
            println!("Permission granted!");
            return Ok(());
        }

        let details = ctxt.github_client.get_user_detail_by_login(login).await?;
        let mut tx = db.transaction().await?;
        let user = User::create_local(&mut tx).await?;
        GithubUserRecord::upsert(&mut tx, user.id, &details).await?;
        tx.commit().await?;

        PermissionModel::grant_permission(&mut db, user.id, &self.permission).await?;
        println!("Permission granted!");
        Ok(())
    }
}

#[derive(Debug, Parser)]
struct PermissionRevoke {
    #[clap(short, long)]
    user: String,

    #[clap(short, long)]
    permission: String,
}

impl PermissionRevoke {
    async fn revoke(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let mut db = ctxt.db.clone();
        let user = self.user.strip_prefix('@').unwrap_or(&self.user);
        let identity = GithubUserRecord::find_by_login(&mut db, user)
            .await?
            .ok_or_else(|| format!("No such user {user} exists in our records."))?;
        PermissionModel::revoke_permission(&mut db, identity.user_id, &self.permission).await?;
        println!("Permission revoked.");
        Ok(())
    }
}

#[derive(Debug, Parser)]
struct PermissionShow {
    #[clap(long, short)]
    user: Option<String>,

    #[clap(short, long)]
    permission: Option<String>,
}

impl PermissionShow {
    async fn show(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        let mut db = ctxt.db.clone();
        if let Some(user) = &self.user {
            let user = user.strip_prefix('@').unwrap_or(user);
            let identity = GithubUserRecord::find_by_login(&mut db, user)
                .await?
                .ok_or_else(|| format!("No such user {user} exists in our records."))?;
            println!("Permissions for user {}:", identity.login);
            for permission in PermissionModel::find_by_user_id(&mut db, identity.user_id).await? {
                println!("- {}", permission.name);
            }
        } else if let Some(permission) = &self.permission {
            println!("Users with permission {permission}:");
            for grant in PermissionModel::find_by_name(&mut db, permission).await? {
                match GithubUserRecord::find_by_user_id(&mut db, grant.user_id).await? {
                    Some(identity) => println!("- {}", identity.login),
                    None => println!("- missing user"),
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Parser)]
enum PermissionSubCommand {
    Grant(PermissionGrant),
    Revoke(PermissionRevoke),
    Show(PermissionShow),
}

/// Grant, revoke, and show permissions given to users.
#[derive(Debug, Parser)]
pub struct Permission {
    #[clap(subcommand)]
    subcmd: PermissionSubCommand,
}

impl Permission {
    pub async fn do_the_thing(&self, ctxt: &ApplicationContext) -> Result<(), CommandError> {
        match &self.subcmd {
            PermissionSubCommand::Grant(grant) => grant.grant(ctxt).await?,
            PermissionSubCommand::Revoke(revoke) => revoke.revoke(ctxt).await?,
            PermissionSubCommand::Show(show) => show.show(ctxt).await?,
        }
        Ok(())
    }
}
