use crate::model::member::MemberId;
use crate::model::sync_v2::Syncable;
use crate::model::user::UserId;
use crate::model::{Validator, validate_string_length};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub type MemberBoardMessageId = i64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberBoardMessage {
    #[serde(default)]
    pub id: MemberBoardMessageId,
    #[serde(skip)]
    pub user_id: UserId,
    #[serde(rename = "memberId", default)]
    pub member_id: MemberId,
    #[serde(rename = "authorId", default)]
    pub author_id: MemberId,
    pub text: String,
    #[serde(rename = "hasRead")]
    pub has_read: bool,
    #[serde(rename = "sentAt", default)]
    pub sent_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: DateTime<Utc>,
}

impl Syncable for MemberBoardMessage {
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

impl Validator for MemberBoardMessage {
    fn validate(&self) -> Result<(), String> {
        validate_string_length("MemberBoardMessage", "text", &self.text, Some(1), Some(1000), false)?;
        Ok(())
    }
}