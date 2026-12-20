use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::model::user::UserId;
use crate::model::{validate_string_length, Validator};
use crate::model::member::MemberId;
use crate::model::sync_v2::Syncable;

pub type ChatChannelId = i64;
pub type ChatMessageId = i64;

#[derive(Debug, Deserialize)]
pub struct ChatMessagesQuery {
    pub before: ChatMessageId,
    pub limit: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChatChannel {
    #[serde(default)]
    pub id: ChatChannelId,
    #[serde(skip)]
    pub user_id: UserId,
    pub name: String,
    pub sort: u16,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    #[serde(default)]
    pub id: ChatMessageId,
    #[serde(skip)]
    pub user_id: UserId,
    #[serde(rename = "chatId")]
    pub chat_id: ChatChannelId,
    #[serde(rename = "memberId")]
    pub member_id: MemberId,
    pub left: bool,
    pub content: String,
    #[serde(rename = "sentAt")]
    pub sent_at: DateTime<Utc>,
    #[serde(rename = "editedAt")]
    pub edited_at: Option<DateTime<Utc>>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: DateTime<Utc>,
}

impl Syncable for ChatChannel {
    fn id(&self) -> i64 {
        self.id
    }

    fn set_user(&mut self, user_id: UserId) {
        self.user_id = user_id;
    }

    fn updated_at(&self) -> &DateTime<Utc> {
        &self.updated_at
    }
}

impl Validator for ChatChannel {
    fn validate(&self) -> Result<(), String> {
        validate_string_length("ChatChannel", "name", &self.name, Some(1), Some(255), false)?;
        Ok(())
    }
}

impl Syncable for ChatMessage {
    fn id(&self) -> i64 {
        self.id
    }

    fn set_user(&mut self, user_id: UserId) {
        self.user_id = user_id;
    }

    fn updated_at(&self) -> &DateTime<Utc> {
        &self.updated_at
    }
}

impl Validator for ChatMessage {
    fn validate(&self) -> Result<(), String> {
        validate_string_length("ChatMessage", "content", &self.content, Some(1), Some(1000), true)?;
        Ok(())
    }
}