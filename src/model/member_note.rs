use crate::model::member::MemberId;
use crate::model::sync_v2::Syncable;
use crate::model::user::UserId;
use crate::model::{Validator, validate_string_length};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub type MemberNoteId = i64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberNote {
    #[serde(default)]
    pub id: MemberNoteId,
    #[serde(skip)]
    pub user_id: UserId,
    #[serde(rename = "memberId", default)]
    pub member_id: MemberId,
    pub sort: u16,
    pub text: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: DateTime<Utc>,
}

impl Syncable for MemberNote {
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

impl Validator for MemberNote {
    fn validate(&self) -> Result<(), String> {
        validate_string_length("MemberNote", "text", &self.text, Some(1), Some(65535), false)?;
        Ok(())
    }
}