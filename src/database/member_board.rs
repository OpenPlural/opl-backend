use chrono::{DateTime, Utc};
use crate::database::{DatabaseExecutor, assert_sql_safe};
use crate::database::{DatabasePool, DatabaseResult};
use crate::model::member::MemberId;
use crate::model::user::UserId;
use sqlx::mysql::MySqlRow;
use sqlx::{Row, query};
use crate::model::member_board::{MemberBoardMessage, MemberBoardMessageId};

pub async fn get_member_board_message_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<MemberBoardMessageId>> {
    let ids = query("SELECT ID FROM MemberBoardMessage WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_updated_member_board_messages(pool: &DatabasePool, user_id: UserId, newer_than: &DateTime<Utc>) -> DatabaseResult<Vec<MemberBoardMessage>> {
    let updated = query("SELECT ID, UserId, MemberId, AuthorId, Text, HasRead, SentAt, UpdatedAt FROM MemberBoardMessage WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(newer_than)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(board_message).collect())
}

pub async fn get_member_board_messages_by_ids(pool: &DatabasePool, message_ids: &Vec<MemberBoardMessageId>, user_id: UserId) -> DatabaseResult<Vec<MemberBoardMessage>> {
    if message_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = message_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, MemberId, AuthorId, Text, HasRead, SentAt, UpdatedAt FROM MemberBoardMessage WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in message_ids {
        query = query.bind(id);
    }
    let messages = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(messages.into_iter().map(board_message).collect())
}

pub async fn get_member_board_messages(pool: &DatabasePool, user_id: UserId, member_id: MemberId) -> DatabaseResult<Vec<MemberBoardMessage>> {
    let messages = query("SELECT ID, UserId, MemberId, AuthorId, Text, HasRead, SentAt, UpdatedAt FROM MemberBoardMessage WHERE UserId = ? AND MemberId = ?")
        .bind(user_id)
        .bind(member_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(messages.into_iter().map(board_message).collect())
}

pub async fn create_member_board_message<'a, E: DatabaseExecutor<'a>>(executor: E, message: &MemberBoardMessage) -> DatabaseResult<MemberBoardMessageId> {
    let id = query("INSERT INTO MemberBoardMessage (UserId, MemberId, AuthorId, Text, HasRead, SentAt) VALUES (?, ?, ?, ?, ?, ?) RETURNING ID")
        .bind(message.user_id)
        .bind(message.member_id)
        .bind(message.author_id)
        .bind(&message.text)
        .bind(message.has_read)
        .bind(&message.sent_at)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_member_board_message(pool: &DatabasePool, message_id: MemberBoardMessageId, user_id: UserId, member_id: MemberId) -> DatabaseResult<()> {
    query("DELETE FROM MemberBoardMessage WHERE ID = ? AND UserId = ? AND MemberId = ?")
        .bind(message_id)
        .bind(user_id)
        .bind(member_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn delete_member_board_messages<'a, E: DatabaseExecutor<'a>>(executor: E, message_ids: Vec<MemberBoardMessageId>, user_id: UserId) -> DatabaseResult<()> {
    if message_ids.is_empty() {
        return Ok(());
    }
    let placeholders = message_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM MemberBoardMessage WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in message_ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn edit_member_board_message<'a, E: DatabaseExecutor<'a>>(executor: E, message: &MemberBoardMessage) -> DatabaseResult<()> {
    query("UPDATE MemberBoardMessage SET Text = ?, HasRead = ? WHERE ID = ? AND UserId = ? AND MemberId = ?")
        .bind(&message.text)
        .bind(message.has_read)
        .bind(message.id)
        .bind(message.user_id)
        .bind(message.member_id)
        .execute(executor)
        .await?;

    Ok(())
}

fn board_message(row: MySqlRow) -> MemberBoardMessage {
    let id = row.get("ID");
    let user_id = row.get("UserId");
    let member_id = row.get("MemberId");
    let author_id = row.get("AuthorId");
    let text = row.get("Text");
    let has_read = row.get("HasRead");
    let sent_at = row.get("SentAt");
    let updated_at = row.get("UpdatedAt");

    MemberBoardMessage {
        id,
        user_id,
        member_id,
        author_id,
        text,
        has_read,
        sent_at,
        updated_at,
    }
}