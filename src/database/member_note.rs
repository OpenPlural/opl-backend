use chrono::{DateTime, Utc};
use crate::database::{DatabaseExecutor, assert_sql_safe};
use crate::database::{DatabasePool, DatabaseResult};
use crate::model::member::MemberId;
use crate::model::member_note::{MemberNote, MemberNoteId};
use crate::model::user::UserId;
use sqlx::mysql::MySqlRow;
use sqlx::{Row, query};

pub async fn get_member_note_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<MemberNoteId>> {
    let ids = query("SELECT ID FROM MemberNote WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_updated_member_notes(pool: &DatabasePool, user_id: UserId, newer_than: &DateTime<Utc>) -> DatabaseResult<Vec<MemberNote>> {
    let updated = query("SELECT ID, UserId, MemberId, Sort, Text, UpdatedAt FROM MemberNote WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(newer_than)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(note).collect())
}

pub async fn get_member_notes_by_ids(pool: &DatabasePool, note_ids: &Vec<MemberNoteId>, user_id: UserId) -> DatabaseResult<Vec<MemberNote>> {
    if note_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = note_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, MemberId, Sort, Text, UpdatedAt FROM MemberNote WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in note_ids {
        query = query.bind(id);
    }
    let notes = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(notes.into_iter().map(note).collect())
}

pub async fn get_member_notes(pool: &DatabasePool, user_id: UserId, member_id: MemberId) -> DatabaseResult<Vec<MemberNote>> {
    let notes = query("SELECT ID, UserId, MemberId, Sort, Text, UpdatedAt FROM MemberNote WHERE UserId = ? AND MemberId = ?")
        .bind(user_id)
        .bind(member_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(notes.into_iter().map(note).collect())
}

pub async fn create_member_note<'a, E: DatabaseExecutor<'a>>(executor: E, note: &MemberNote) -> DatabaseResult<MemberNoteId> {
    let id = query("INSERT INTO MemberNote (UserId, MemberId, Sort, Text) VALUES (?, ?, ?, ?) RETURNING ID")
        .bind(note.user_id)
        .bind(note.member_id)
        .bind(note.sort)
        .bind(&note.text)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_member_note(pool: &DatabasePool, note_id: MemberNoteId, user_id: UserId, member_id: MemberId) -> DatabaseResult<()> {
    query("DELETE FROM MemberNote WHERE ID = ? AND UserId = ? AND MemberId = ?")
        .bind(note_id)
        .bind(user_id)
        .bind(member_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn delete_member_notes<'a, E: DatabaseExecutor<'a>>(executor: E, note_ids: Vec<MemberNoteId>, user_id: UserId) -> DatabaseResult<()> {
    if note_ids.is_empty() {
        return Ok(());
    }
    let placeholders = note_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM MemberNote WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in note_ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn edit_member_note<'a, E: DatabaseExecutor<'a>>(executor: E, note: &MemberNote) -> DatabaseResult<()> {
    query("UPDATE MemberNote SET Sort = ?, Text = ? WHERE ID = ? AND UserId = ? AND MemberId = ?")
        .bind(note.sort)
        .bind(&note.text)
        .bind(note.id)
        .bind(note.user_id)
        .bind(note.member_id)
        .execute(executor)
        .await?;

    Ok(())
}

fn note(row: MySqlRow) -> MemberNote {
    let id = row.get("ID");
    let user_id = row.get("UserId");
    let member_id = row.get("MemberId");
    let sort = row.get("Sort");
    let text = row.get("Text");
    let updated_at = row.get("UpdatedAt");

    MemberNote {
        id,
        user_id,
        member_id,
        sort,
        text,
        updated_at,
    }
}