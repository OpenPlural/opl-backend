use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::model::badge::UserBadge;
use crate::model::chat::{ChatChannel, ChatChannelId, ChatMessage, ChatMessageId};
use crate::model::fields::{CustomField, CustomFieldDataId, CustomFieldDataValue, CustomFieldId};
use crate::model::folder::{Folder, FolderId};
use crate::model::front::{FrontEntry, FrontEntryId};
use crate::model::gallery::{PhotoAlbum, PhotoAlbumId};
use crate::model::member::{Member, MemberId};
use crate::model::member_board::{MemberBoardMessage, MemberBoardMessageId};
use crate::model::member_note::{MemberNote, MemberNoteId};
use crate::model::poll::{Poll, PollAnswer, PollAnswerId, PollId};
use crate::model::user::{UserId, UserInfo};
use crate::model::Validator;

#[derive(Debug, Deserialize)]
pub struct SyncRequest {
    pub time: DateTime<Utc>,
    pub known: SyncIds,
    #[serde(default)]
    pub deleted: SyncIds,
    #[serde(default)]
    pub updated: SyncUpdates,
    pub front: Vec<FrontEntry>,
}

#[derive(Debug, Serialize)]
pub struct SyncResponse {
    pub time: DateTime<Utc>,
    pub user: UserInfo,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<UserBadge>,
    #[serde(rename = "friendCode")]
    pub friend_code: String,
    #[serde(skip_serializing_if = "is_empty")]
    pub delete: SyncIds,
    #[serde(skip_serializing_if = "is_empty")]
    pub assign: SyncIds,
    #[serde(skip_serializing_if = "is_empty")]
    pub update: SyncUpdates,
    #[serde(rename = "assignFront")]
    pub assign_front: Vec<FrontEntryId>,
    pub front: Vec<FrontEntry>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct SyncIds {
    pub folders: Vec<FolderId>,
    pub members: Vec<MemberId>,
    #[serde(rename = "memberBoardMessages")]
    pub member_board_messages: Vec<MemberBoardMessageId>,
    #[serde(rename = "memberNotes")]
    pub member_notes: Vec<MemberNoteId>,
    pub fields: Vec<CustomFieldId>,
    #[serde(rename = "fieldValues")]
    pub field_values: Vec<CustomFieldDataId>,
    pub polls: Vec<PollId>,
    #[serde(rename = "pollAnswers")]
    pub poll_answers: Vec<PollAnswerId>,
    #[serde(rename = "photoAlbums")]
    pub photo_albums: Vec<PhotoAlbumId>,
    #[serde(rename = "chatChannels")]
    pub chat_channels: Vec<ChatChannelId>,
    #[serde(rename = "chatMessages")]
    pub chat_messages: Vec<ChatMessageId>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct SyncUpdates {
    pub folders: Vec<Folder>,
    pub members: Vec<Member>,
    #[serde(rename = "memberBoardMessages")]
    pub member_board_messages: Vec<MemberBoardMessage>,
    #[serde(rename = "memberNotes")]
    pub member_notes: Vec<MemberNote>,
    pub fields: Vec<CustomField>,
    #[serde(rename = "fieldValues")]
    pub field_values: Vec<CustomFieldDataValue>,
    pub polls: Vec<Poll>,
    #[serde(rename = "pollAnswers")]
    pub poll_answers: Vec<PollAnswer>,
    #[serde(rename = "photoAlbums")]
    pub photo_albums: Vec<PhotoAlbum>,
    #[serde(rename = "chatChannels")]
    pub chat_channels: Vec<ChatChannel>,
    #[serde(rename = "chatMessages")]
    pub chat_messages: Vec<ChatMessage>,
}

#[derive(Debug, Deserialize)]
pub struct FrontSyncRequest {
    pub front: Vec<FrontEntry>,
}

#[derive(Debug, Serialize)]
pub struct FrontSyncResponse {
    #[serde(rename = "assignFront")]
    pub assign_front: Vec<FrontEntryId>,
    pub front: Vec<FrontEntry>,
}

impl Validator for SyncUpdates {
    fn validate(&self) -> Result<(), String> {
        self.folders.iter().try_for_each(|folder| folder.validate())?;
        self.members.iter().try_for_each(|member| member.validate())?;
        self.member_board_messages.iter().try_for_each(|message| message.validate())?;
        self.member_notes.iter().try_for_each(|note| note.validate())?;
        self.fields.iter().try_for_each(|field| field.validate())?;
        self.field_values.iter().try_for_each(|field| field.validate())?;
        self.polls.iter().try_for_each(|poll| poll.validate())?;
        self.poll_answers.iter().try_for_each(|poll| poll.validate())?;
        self.photo_albums.iter().try_for_each(|photo| photo.validate())?;
        self.chat_channels.iter().try_for_each(|chat| chat.validate())?;
        self.chat_messages.iter().try_for_each(|message| message.validate())?;
        Ok(())
    }
}

impl Validator for SyncRequest {
    fn validate(&self) -> Result<(), String> {
        self.updated.validate()?;
        self.front.iter().try_for_each(|entry| entry.validate())?;
        Ok(())
    }
}

impl Validator for FrontSyncRequest {
    fn validate(&self) -> Result<(), String> {
        self.front.iter().try_for_each(|entry| entry.validate())?;
        Ok(())
    }
}

pub trait Syncable: Validator {
    fn id(&self) -> i64;
    fn set_user(&mut self, user_id: UserId);
    fn updated_at(&self) -> &DateTime<Utc>;
}

trait MaybeEmpty {
    fn is_empty(&self) -> bool;
}

macro_rules! impl_maybe_empty {
    (for $($t:ty),+) => {
        $(impl MaybeEmpty for $t {
            fn is_empty(&self) -> bool {
                self.folders.is_empty() && self.members.is_empty() &&
                self.member_board_messages.is_empty() && self.member_notes.is_empty() &&
                self.fields.is_empty() && self.field_values.is_empty() &&
                self.polls.is_empty() && self.poll_answers.is_empty() &&
                self.photo_albums.is_empty() && self.chat_channels.is_empty() &&
                self.chat_messages.is_empty()
            }
        })*
    };
}

impl_maybe_empty!(for SyncIds, SyncUpdates);

fn is_empty<T: MaybeEmpty>(v: &T) -> bool {
    v.is_empty()
}