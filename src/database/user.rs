use crate::database::{assert_sql_safe, to_web_error, DatabasePool, DatabaseResult};
use crate::model::auth::AccountInfo;
use crate::model::user::{UserId, UserInfo};
use crate::security::{hash, random_string, sha256, verify, SESSION_TOKEN_LENGTH};
use anyhow::anyhow;
use chrono::{DateTime, Utc};
use sqlx::mysql::{MySqlArguments, MySqlRow};
use sqlx::{query, Arguments, Executor, Row, Statement};
use uuid::Uuid;
use crate::error::WebError;
use crate::model::badge::{BadgeId, UserBadge};

pub async fn register(pool: &DatabasePool, user_name: &str, password: &str, system: bool) -> DatabaseResult<bool> {
    let user = query("SELECT 1 FROM User WHERE Name=?")
        .bind(user_name)
        .fetch_optional(pool.as_ref())
        .await?;

    if user.is_some() {
        return Ok(false);
    }

    let password_hash = hash(password).await.map_err(|e| anyhow!("{:?}", e))?;

    query("INSERT INTO User (Name, Password, System) VALUES (?, ?, ?)")
        .bind(user_name)
        .bind(password_hash)
        .bind(system)
        .execute(pool.as_ref())
        .await?;

    Ok(true)
}

pub async fn login(pool: &DatabasePool, device_name: &str, user_name: &str, password: &str) -> Result<(AccountInfo, String), WebError> {
    let user = query("SELECT ID, Name, Email, AvatarUrl, Description, Color, System, CreatedAt, FriendCode, Password, AccountDisabled, WrongPasswordEntries FROM User WHERE Name=?")
        .bind(user_name)
        .fetch_optional(pool.as_ref())
        .await
        .map_err(|err| to_web_error(anyhow!(err)))?;

    if let Some(user) = user {
        if user.get("AccountDisabled") {
            return Err(WebError::AccountDisabled);
        }

        let wrong_password_entries: u8 = user.get("WrongPasswordEntries");
        if wrong_password_entries >= 15 {
            return Err(WebError::AccountLoginBlocked);
        }

        let user_id: UserId = user.get("ID");
        let password_hash: String = user.get("Password");

        if verify(&password_hash, password).await.is_ok() {
            if wrong_password_entries >= 10 {
                return Err(WebError::AccountLoginBlocked);
            }

            let token = random_string(SESSION_TOKEN_LENGTH);
            let token_hash = sha256(&token);

            let token_id = query("INSERT INTO Session (UserID, Token, Name) VALUES (?, ?, ?) RETURNING ID")
                .bind(user_id)
                .bind(token_hash)
                .bind(device_name)
                .fetch_one(pool.as_ref())
                .await
                .map_err(|err| to_web_error(anyhow!(err)))?;
            let token_id = token_id.get(0);

            let created_at = user.get("CreatedAt");
            let friend_code: Uuid = user.get("FriendCode");
            let friend_code = friend_code.simple().to_string();
            let email = user.get("Email");
            let user = user_info(user, email);
            let badges = get_badges(pool, user.id).await.map_err(to_web_error)?;
            let badges = badges.into_iter().map(|(badge, _)| badge).collect();
            return Ok((AccountInfo {
                session: Some(token_id),
                created_at,
                friend_code,
                user,
                badges,
            }, token));
        } else {
            query("UPDATE User SET WrongPasswordEntries=WrongPasswordEntries+1 WHERE ID=?")
                .bind(user_id)
                .execute(pool.as_ref())
                .await
                .map_err(|err| to_web_error(anyhow!(err)))?;
        }
    }
    Err(WebError::InvalidCredentials)
}

pub async fn delete(pool: &DatabasePool, id: UserId, password: &str) -> DatabaseResult<bool> {
    let user = query("SELECT Password FROM User WHERE ID=?")
        .bind(id)
        .fetch_optional(pool.as_ref())
        .await?;

    if let Some(user) = user {
        let password_hash: String = user.get("Password");
        if verify(&password_hash, password).await.is_ok() {
            query("DELETE FROM User WHERE ID=?")
                .bind(id)
                .execute(pool.as_ref())
                .await?;
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn verify_and_change_password(pool: &DatabasePool, id: UserId, old_password: &str, new_password: &str) -> DatabaseResult<bool> {
    let user = query("SELECT Password FROM User WHERE ID=?")
        .bind(id)
        .fetch_optional(pool.as_ref())
        .await?;

    if let Some(user) = user {
        let password_hash: String = user.get("Password");
        if verify(&password_hash, old_password).await.is_ok() {
            change_password(pool, id, new_password).await?;
            return Ok(true);
        }
    }
    Ok(false)
}

pub async fn change_password(pool: &DatabasePool, id: UserId, new_password: &str) -> DatabaseResult<()> {
    let password_hash = hash(new_password).await.map_err(|e| anyhow!("{:?}", e))?;

    query("UPDATE User SET Password = ? WHERE ID=?")
        .bind(password_hash)
        .bind(id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn reset_password(pool: &DatabasePool, name: &str, reset_token: &str, new_password: &str) -> DatabaseResult<bool> {
    let user = query("SELECT ID, PasswordResetToken FROM User WHERE Name=?")
        .bind(name)
        .fetch_optional(pool.as_ref())
        .await?;

    if let Some(user) = user {
        let id: UserId = user.get("ID");
        let token: Option<String> = user.get("PasswordResetToken");
        if let Some(token) = token {
            let reset_token = sha256(reset_token);
            if reset_token == token {
                let password_hash = hash(new_password).await.map_err(|e| anyhow!("{:?}", e))?;

                query("UPDATE User SET Password = ?, PasswordResetToken = NULL, PasswordResetTokenExpires = NULL WHERE ID=?")
                    .bind(password_hash)
                    .bind(id)
                    .execute(pool.as_ref())
                    .await?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub async fn is_disabled(pool: &DatabasePool, id: UserId) -> DatabaseResult<Option<bool>> {
    let user = query("SELECT AccountDisabled FROM User WHERE ID=?")
        .bind(id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(user.map(|row| row.get("AccountDisabled")))
}

pub async fn set_disabled(pool: &DatabasePool, id: UserId, disabled: bool) -> DatabaseResult<()> {
    query("UPDATE User SET AccountDisabled = ? WHERE ID=?")
        .bind(disabled)
        .bind(id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn can_reset_password(pool: &DatabasePool, id: UserId) -> DatabaseResult<Option<bool>> {
    let user = query("SELECT PasswordResetToken FROM User WHERE ID=?")
        .bind(id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(user.map(|row| {
        let token: Option<String> = row.get("PasswordResetToken");
        token.is_some()
    }))
}

pub async fn update_user<'a, E: crate::database::DatabaseExecutor<'a>>(executor: E, user: &UserInfo) -> DatabaseResult<()> {
    query("UPDATE User SET Name = ?, Email = ?, AvatarUrl = ?, Description = ?, Color = ?, System = ? WHERE ID=?")
        .bind(&user.name)
        .bind(&user.email)
        .bind(&user.avatar)
        .bind(&user.description)
        .bind(user.color)
        .bind(user.system)
        .bind(user.id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn resolve_friend_code(pool: &DatabasePool, friend_code: &Uuid) -> DatabaseResult<Option<UserId>> {
    let user_id = query("SELECT ID FROM User WHERE FriendCode=?")
        .bind(friend_code)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(user_id.map(|row| row.get(0)))
}

pub async fn get_user_by_id(pool: &DatabasePool, user_id: UserId, with_email: bool) -> DatabaseResult<Option<(UserInfo, String)>> {
    let user = query("SELECT ID, Name, Email, AvatarUrl, Description, Color, System, FriendCode FROM User WHERE ID=?")
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    if let Some(user) = user {
        let friend_code: Uuid = user.get("FriendCode");
        let friend_code = friend_code.simple().to_string();
        let email = if with_email {
            user.get("Email")
        } else {
            None
        };
        let user = user_info(user, email);
        Ok(Some((user, friend_code)))
    } else {
        Ok(None)
    }
}

pub async fn get_user_creation_date(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Option<DateTime<Utc>>> {
    let date = query("SELECT CreatedAt FROM User WHERE ID=?")
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    if let Some(date) = date {
        Ok(Some(date.get("CreatedAt")))
    } else {
        Ok(None)
    }
}

pub async fn get_username(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Option<String>> {
    let username = query("SELECT Name FROM User WHERE ID=?")
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(username.map(|row| row.get("Name")))
}

pub async fn get_users_by_ids(pool: &DatabasePool, user_ids: &[UserId]) -> DatabaseResult<Vec<UserInfo>> {
    if user_ids.is_empty() {
        return Ok(vec![]);
    }

    let placeholders = user_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, Name, AvatarUrl, Description, Color, System FROM User WHERE ID IN ({placeholders})");

    let mut args = MySqlArguments::default();
    for user_id in user_ids {
        args.add(*user_id).map_err(|e| anyhow!("{:?}", e))?;
    }
    let statement = pool.prepare(assert_sql_safe(sql)).await?;
    let users = statement.query_with(args).fetch_all(pool.as_ref()).await?;

    Ok(users.into_iter().map(|user| user_info(user, None)).collect())
}

pub async fn change_friend_code(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<()> {
    query("UPDATE User SET FriendCode = RANDOM_BYTES(16) WHERE ID=?")
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn get_friend_code(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Option<String>> {
    let row = query("SELECT FriendCode FROM User WHERE ID=?")
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;
    
    Ok(row.map(|row| {
        let friend_code: Uuid = row.get("FriendCode");
        friend_code.simple().to_string()
    }))
}

pub async fn get_badges(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<(UserBadge, Option<String>)>> {
    let badges = query("SELECT BadgeId, Shown, Information FROM Badge WHERE UserId=?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(badges.into_iter().map(|row| {
        let id = row.get("BadgeId");
        let shown = row.get("Shown");
        let info = row.get("Information");
        (UserBadge {
            id,
            shown,
        }, info)
    }).collect())
}

pub async fn set_badge_shown(pool: &DatabasePool, user_id: UserId, badge_id: BadgeId, shown: bool) -> DatabaseResult<()> {
    query("UPDATE Badge SET Shown = ? WHERE UserId=? AND BadgeId=?")
        .bind(shown)
        .bind(user_id)
        .bind(badge_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn set_badges_shown(pool: &DatabasePool, user_id: UserId, badge_ids: Vec<BadgeId>) -> DatabaseResult<()> {
    if badge_ids.is_empty() {
        query("UPDATE Badge SET Shown = FALSE WHERE UserId=?")
            .bind(user_id)
            .execute(pool.as_ref())
            .await?;
    } else {
        let placeholders = badge_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
        let sql = format!("UPDATE Badge SET Shown = BadgeId IN ({placeholders}) WHERE UserId=?");
        let mut query = query(assert_sql_safe(sql));
        for id in badge_ids {
            query = query.bind(id);
        }
        query
            .bind(user_id)
            .execute(pool.as_ref())
            .await?;
    }

    Ok(())
}

pub async fn assign_badge_to_user(pool: &DatabasePool, user_id: UserId, badge_id: BadgeId, info: &Option<String>) -> DatabaseResult<()> {
    query("INSERT INTO Badge (UserId, BadgeId, Information) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(badge_id)
        .bind(info)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn remove_badge_from_user(pool: &DatabasePool, user_id: UserId, badge_id: BadgeId) -> DatabaseResult<()> {
    query("DELETE FROM Badge WHERE UserId=? AND BadgeId=?")
        .bind(user_id)
        .bind(badge_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn clear_expired_password_reset_tokens(pool: &DatabasePool) -> DatabaseResult<()> {
    query("UPDATE User SET PasswordResetToken = NULL, PasswordResetTokenExpires = NULL WHERE PasswordResetToken IS NOT NULL AND PasswordResetTokenExpires IS NOT NULL AND PasswordResetTokenExpires < CURRENT_TIMESTAMP()")
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn decrease_wrong_password_entries_counter(pool: &DatabasePool) -> DatabaseResult<()> {
    query("UPDATE User SET WrongPasswordEntries = WrongPasswordEntries - 1 WHERE WrongPasswordEntries > 0")
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

fn user_info(row: MySqlRow, email: Option<String>) -> UserInfo {
    let user_id = row.get("ID");
    let user_name = row.get("Name");
    let avatar_url = row.get("AvatarUrl");
    let description = row.get("Description");
    let color = row.get("Color");
    let system = row.get("System");

    UserInfo {
        id: user_id,
        name: user_name,
        email,
        avatar: avatar_url,
        description,
        color,
        system,
    }
}