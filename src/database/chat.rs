use crate::database::{DatabaseExecutor, DatabasePool, DatabaseResult, assert_sql_safe};
use crate::model::chat::{ChatChannel, ChatChannelId, ChatMessage, ChatMessageId};
use crate::model::poll::PollId;
use crate::model::user::UserId;
use chrono::{DateTime, Utc};
use sqlx::mysql::MySqlRow;
use sqlx::{Row, query};

pub async fn get_chat_channel_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<PollId>> {
    let ids = query("SELECT ID FROM ChatChannel WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_updated_chat_channels(pool: &DatabasePool, user_id: UserId, newer_than: &DateTime<Utc>) -> DatabaseResult<Vec<ChatChannel>> {
    let updated = query("SELECT ID, UserId, Name, Sort, UpdatedAt FROM ChatChannel WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(newer_than)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(|row| chat_channel(row)).collect())
}

pub async fn get_chat_channels(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<ChatChannel>> {
    let channels = query("SELECT ID, UserId, Name, Sort, UpdatedAt FROM ChatChannel WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(channels.into_iter().map(|row| chat_channel(row)).collect())
}

pub async fn get_chat_channel_by_id(pool: &DatabasePool, channel_id: ChatChannelId, user_id: UserId) -> DatabaseResult<Option<ChatChannel>> {
    let row = query("SELECT ID, UserId, Name, Sort, UpdatedAt FROM ChatChannel WHERE ID = ? AND UserId = ?")
        .bind(channel_id)
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(row.map(|row| chat_channel(row)))
}

pub async fn get_chat_channels_by_ids(pool: &DatabasePool, channel_ids: &Vec<ChatChannelId>, user_id: UserId) -> DatabaseResult<Vec<ChatChannel>> {
    if channel_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = channel_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, Name, Sort, UpdatedAt FROM ChatChannel WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in channel_ids {
        query = query.bind(id);
    }
    let channels = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(channels.into_iter().map(chat_channel).collect())
}

pub async fn create_chat_channel<'a, E: DatabaseExecutor<'a>>(executor: E, channel: &ChatChannel) -> DatabaseResult<ChatChannelId> {
    let id = query("INSERT INTO ChatChannel (UserId, Name, Sort) VALUES (?, ?, ?) RETURNING ID")
        .bind(channel.user_id)
        .bind(&channel.name)
        .bind(channel.sort)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_chat_channel(pool: &DatabasePool, channel_id: ChatChannelId, user_id: UserId) -> DatabaseResult<()> {
    query("DELETE FROM ChatChannel WHERE ID = ? AND UserId = ?")
        .bind(channel_id)
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn delete_chat_channels<'a, E: DatabaseExecutor<'a>>(executor: E, channel_ids: Vec<ChatChannelId>, user_id: UserId) -> DatabaseResult<()> {
    if channel_ids.is_empty() {
        return Ok(());
    }
    let placeholders = channel_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM ChatChannel WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in channel_ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn edit_chat_channel<'a, E: DatabaseExecutor<'a>>(executor: E, channel: &ChatChannel) -> DatabaseResult<()> {
    query("UPDATE ChatChannel SET Name = ?, Sort = ? WHERE ID = ? AND UserId = ?")
        .bind(&channel.name)
        .bind(channel.sort)
        .bind(channel.id)
        .bind(channel.user_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn get_chat_message_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<ChatMessageId>> {
    let ids = query("SELECT ID FROM ChatMessage WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_updated_chat_messages(pool: &DatabasePool, user_id: UserId, newer_than: &DateTime<Utc>) -> DatabaseResult<Vec<ChatMessage>> {
    let updated = query("SELECT ID, UserId, ChatId, MemberId, LeftSide, Content, SentAt, EditedAt, UpdatedAt FROM ChatMessage WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(newer_than)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(|row| chat_message(row)).collect())
}

pub async fn get_chat_messages(pool: &DatabasePool, channel_id: ChatChannelId, user_id: UserId, before: ChatMessageId, limit: u32) -> DatabaseResult<Vec<ChatMessage>> {
    let messages = query("SELECT ID, UserId, ChatId, MemberId, LeftSide, Content, SentAt, EditedAt, UpdatedAt FROM ChatMessage WHERE ChatId = ? AND UserId = ? AND ID < ? ORDER BY ID DESC LIMIT ?")
        .bind(channel_id)
        .bind(user_id)
        .bind(before)
        .bind(limit)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(messages.into_iter().map(|row| chat_message(row)).collect())
}

pub async fn get_chat_messages_by_ids(pool: &DatabasePool, message_ids: &Vec<ChatMessageId>, user_id: UserId) -> DatabaseResult<Vec<ChatMessage>> {
    if message_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = message_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, ChatId, MemberId, LeftSide, Content, SentAt, EditedAt, UpdatedAt FROM ChatMessage WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in message_ids {
        query = query.bind(id);
    }
    let channels = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(channels.into_iter().map(chat_message).collect())
}

pub async fn create_chat_message<'a, E: DatabaseExecutor<'a>>(executor: E, message: &ChatMessage) -> DatabaseResult<ChatMessageId> {
    let id = query("INSERT INTO ChatMessage (UserId, ChatId, MemberId, LeftSide, Content, SentAt, EditedAt) VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING ID")
        .bind(message.user_id)
        .bind(message.chat_id)
        .bind(message.member_id)
        .bind(message.left)
        .bind(&message.content)
        .bind(&message.sent_at)
        .bind(&message.edited_at)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_chat_message(pool: &DatabasePool, id: ChatMessageId, user_id: UserId) -> DatabaseResult<()> {
    query("DELETE FROM ChatMessage WHERE ID = ? AND UserId = ?")
        .bind(id)
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn delete_chat_messages<'a, E: DatabaseExecutor<'a>>(executor: E, message_ids: Vec<ChatMessageId>, user_id: UserId) -> DatabaseResult<()> {
    if message_ids.is_empty() {
        return Ok(());
    }
    let placeholders = message_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM ChatMessage WHERE ID IN ({placeholders}) AND UserId = ?");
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

pub async fn edit_chat_message<'a, E: DatabaseExecutor<'a>>(executor: E, message: &ChatMessage) -> DatabaseResult<()> {
    query("UPDATE ChatMessage SET LeftSide = ?, Content = ?, SentAt = ?, EditedAt = ? WHERE ID = ? AND UserId = ?")
        .bind(message.left)
        .bind(&message.content)
        .bind(&message.sent_at)
        .bind(&message.edited_at)
        .bind(message.id)
        .bind(message.user_id)
        .execute(executor)
        .await?;

    Ok(())
}

fn chat_channel(row: MySqlRow) -> ChatChannel {
    ChatChannel {
        id: row.get("ID"),
        user_id: row.get("UserId"),
        name: row.get("Name"),
        sort: row.get("Sort"),
        updated_at: row.get("UpdatedAt"),
    }
}

fn chat_message(row: MySqlRow) -> ChatMessage {
    ChatMessage {
        id: row.get("ID"),
        user_id: row.get("UserId"),
        chat_id: row.get("ChatId"),
        member_id: row.get("MemberId"),
        left: row.get("LeftSide"),
        content: row.get("Content"),
        sent_at: row.get("SentAt"),
        edited_at: row.get("EditedAt"),
        updated_at: row.get("UpdatedAt"),
    }
}