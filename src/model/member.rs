use crate::model::folder::{FolderId, ViewedFolder};
use crate::model::user::UserId;
use crate::model::{validate_color_range, validate_string_length, Validator};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::model::sync_v2::Syncable;

pub type MemberId = i64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    #[serde(default)]
    pub id: MemberId,
    #[serde(skip)]
    pub user_id: UserId,
    #[serde(rename = "pkId")]
    pub pk_id: Option<String>,
    pub sort: u16,
    pub name: String,
    pub pronouns: Option<String>,
    pub avatar: Option<String>,
    pub description: Option<String>,
    #[serde(deserialize_with = "crate::numberstring::deserialize")]
    pub color: u32,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub custom: bool,
    #[serde(rename = "privacyPreview", skip_deserializing)]
    pub privacy_preview: Option<String>,
    #[serde(rename = "createdAt", skip_deserializing)]
    pub created_at: DateTime<Utc>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub folders: Vec<FolderId>,
}

#[derive(Debug, Serialize)]
pub struct ViewedMember {
    pub id: MemberId,
    pub sort: u16,
    pub name: String,
    pub pronouns: Option<String>,
    pub avatar: Option<String>,
    pub description: Option<String>,
    pub color: u32,
    pub archived: bool,
    pub custom: bool,
    pub folders: Vec<FolderId>,
}

impl From<Member> for ViewedMember {
    fn from(member: Member) -> Self {
        Self {
            id: member.id,
            sort: member.sort,
            name: member.name,
            pronouns: member.pronouns,
            avatar: member.avatar,
            description: member.description,
            color: member.color,
            archived: member.archived,
            custom: member.custom,
            folders: member.folders,
        }
    }
}

impl Syncable for Member {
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

impl Validator for Member {
    fn validate(&self) -> Result<(), String> {
        if let Some(pk_id) = &self.pk_id {
            validate_string_length("Member", "pkId", pk_id, Some(1), Some(6), true)?;
        }
        validate_string_length("Member", "name", &self.name, Some(1), Some(255), false)?;
        if let Some(pronouns) = &self.pronouns {
            validate_string_length("Member", "pronouns", pronouns, Some(1), Some(255), true)?;
        }
        if let Some(avatar) = &self.avatar {
            validate_string_length("Member", "avatar", avatar, Some(1), Some(255), true)?;
        }
        if let Some(description) = &self.description {
            validate_string_length("Member", "description", description, Some(1), Some(65535), true)?;
        }
        validate_color_range("Member", "color", self.color)?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct ExtendedViewedMember {
    pub member: ViewedMember,
    pub folders: Vec<ViewedFolder>,
    #[serde(rename = "hasGallery")]
    pub has_gallery: bool,
}

#[derive(Debug, Deserialize)]
pub struct MemberQuery {
    #[serde(rename = "userId")]
    pub user_id: Option<UserId>,
    #[serde(default)]
    pub extended: bool,
}