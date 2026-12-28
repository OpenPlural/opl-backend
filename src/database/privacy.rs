use crate::database::{assert_sql_safe, DatabaseExecutor, DatabasePool, DatabaseResult, DatabaseRow, DatabaseConnection};
use crate::model::privacy::{PrivacyBucket, PrivacyBucketId, SimplePrivacyBucket};
use crate::model::user::UserId;
use sqlx::mysql::MySqlRow;
use sqlx::{query, Row};
use crate::model::fields::CustomFieldId;
use crate::model::folder::FolderId;
use crate::model::gallery::PhotoAlbumId;
use crate::model::member::MemberId;

const MAX_PRIVACY_PREVIEW_LENGTH: usize = 3;

pub async fn get_privacy_buckets(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<PrivacyBucket>> {
    let buckets = query("SELECT ID, UserId, Sort, Name, Description, Emoji, Color FROM PrivacyBucket WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;
    let mut buckets: Vec<PrivacyBucket> = buckets.into_iter().map(|row| bucket(row, vec![], vec![], vec![])).collect();

    if !buckets.is_empty() {
        let folders = {
            let placeholders = buckets.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
            let sql = format!("SELECT BucketId, FolderId FROM PrivacyBucketFolder WHERE BucketId IN ({placeholders})");
            let mut query = query(assert_sql_safe(sql));
            for bucket in &buckets {
                query = query.bind(bucket.id);
            }
            query
                .fetch_all(pool.as_ref())
                .await?
        };
        let members = {
            let placeholders = buckets.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
            let sql = format!("SELECT BucketId, MemberId FROM PrivacyBucketMember WHERE BucketId IN ({placeholders})");
            let mut query = query(assert_sql_safe(sql));
            for bucket in &buckets {
                query = query.bind(bucket.id);
            }
            query
                .fetch_all(pool.as_ref())
                .await?
        };
        let friends = {
            let placeholders = buckets.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
            let sql = format!("SELECT BucketId, FriendId FROM PrivacyBucketFriend WHERE BucketId IN ({placeholders})");
            let mut query = query(assert_sql_safe(sql));
            for bucket in &buckets {
                query = query.bind(bucket.id);
            }
            query
                .fetch_all(pool.as_ref())
                .await?
        };

        for bucket in buckets.iter_mut() {
            bucket.folders = folders.iter()
                .filter(|row| row.get::<PrivacyBucketId, _>("BucketId") == bucket.id)
                .map(|row| row.get("FolderId"))
                .collect();
            bucket.members = members.iter()
                .filter(|row| row.get::<PrivacyBucketId, _>("BucketId") == bucket.id)
                .map(|row| row.get("MemberId"))
                .collect();
            bucket.friends = friends.iter()
                .filter(|row| row.get::<PrivacyBucketId, _>("BucketId") == bucket.id)
                .map(|row| row.get("FriendId"))
                .collect();
        }
    }

    Ok(buckets)
}

pub async fn get_privacy_bucket(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId) -> DatabaseResult<Option<PrivacyBucket>> {
    let res = query("SELECT ID, UserId, Sort, Name, Description, Emoji, Color FROM PrivacyBucket WHERE ID = ? AND UserId = ?")
        .bind(bucket_id)
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;
    if res.is_none() {
        return Ok(None);
    }

    let folders = query("SELECT FolderId FROM PrivacyBucketFolder WHERE BucketId = ?")
        .bind(bucket_id)
        .fetch_all(pool.as_ref())
        .await?;
    let members = query("SELECT MemberId FROM PrivacyBucketMember WHERE BucketId = ?")
        .bind(bucket_id)
        .fetch_all(pool.as_ref())
        .await?;
    let friends = query("SELECT FriendId FROM PrivacyBucketFriend WHERE BucketId = ?")
        .bind(bucket_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(Some(bucket(res.unwrap(), folders, members, friends)))
}

pub async fn get_simple_privacy_bucket(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId) -> DatabaseResult<Option<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucket WHERE ID = ? AND UserId = ?")
        .bind(bucket_id)
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(res.map(simple_bucket))
}

pub async fn create_privacy_bucket<'a, E: DatabaseExecutor<'a>>(executor: E, bucket: &PrivacyBucket) -> DatabaseResult<PrivacyBucketId> {
    let id = query("INSERT INTO PrivacyBucket (UserId, Sort, Name, Description, Emoji) VALUES (?, ?, ?, ?, ?) RETURNING ID")
        .bind(bucket.user_id)
        .bind(bucket.sort)
        .bind(&bucket.name)
        .bind(&bucket.description)
        .bind(&bucket.emoji)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_privacy_bucket(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId) -> DatabaseResult<()> {
    let mut tx = pool.begin().await?;

    let (folder_ids, member_ids, field_ids, album_ids, friend_ids) = get_bucket_privacy_resources(tx.as_mut(), user_id, bucket_id).await?;

    query("DELETE FROM PrivacyBucket WHERE ID = ? AND UserId = ?")
        .bind(bucket_id)
        .bind(user_id)
        .execute(tx.as_mut())
        .await?;

    for folder_id in folder_ids {
        recompute_folder_privacy_preview(tx.as_mut(), user_id, folder_id).await?;
    }
    for member_id in member_ids {
        recompute_member_privacy_preview(tx.as_mut(), user_id, member_id).await?;
    }
    for field_id in field_ids {
        recompute_custom_field_privacy_preview(tx.as_mut(), user_id, field_id).await?;
    }
    for album_id in album_ids {
        recompute_photo_album_privacy_preview(tx.as_mut(), user_id, album_id).await?;
    }
    for friend_id in friend_ids {
        recompute_friend_privacy_preview(tx.as_mut(), user_id, friend_id).await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn edit_privacy_bucket(pool: &DatabasePool, bucket: &PrivacyBucket) -> DatabaseResult<()> {
    let mut tx = pool.begin().await?;

    query("UPDATE PrivacyBucket SET Name = ?, Description = ?, Emoji = ?, Color = ? WHERE ID = ? AND UserId = ?")
        .bind(&bucket.name)
        .bind(&bucket.description)
        .bind(&bucket.emoji)
        .bind(bucket.color)
        .bind(bucket.id)
        .bind(bucket.user_id)
        .execute(tx.as_mut())
        .await?;

    let (folder_ids, member_ids, field_ids, album_ids, friend_ids) = get_bucket_privacy_resources(tx.as_mut(), bucket.user_id, bucket.id).await?;
    for folder_id in folder_ids {
        recompute_folder_privacy_preview(tx.as_mut(), bucket.user_id, folder_id).await?;
    }
    for member_id in member_ids {
        recompute_member_privacy_preview(tx.as_mut(), bucket.user_id, member_id).await?;
    }
    for field_id in field_ids {
        recompute_custom_field_privacy_preview(tx.as_mut(), bucket.user_id, field_id).await?;
    }
    for album_id in album_ids {
        recompute_photo_album_privacy_preview(tx.as_mut(), bucket.user_id, album_id).await?;
    }
    for friend_id in friend_ids {
        recompute_friend_privacy_preview(tx.as_mut(), bucket.user_id, friend_id).await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn reorder_privacy_buckets(pool: &DatabasePool, ids: Vec<PrivacyBucketId>, user_id: UserId) -> DatabaseResult<()> {
    let placeholders = ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("UPDATE PrivacyBucket SET Sort=field(ID, {placeholders}) WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in &ids {
        query = query.bind(id);
    }
    for id in &ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;
    Ok(())
}

pub async fn set_folder_privacy(pool: &DatabasePool, user_id: UserId, folder_id: FolderId, bucket_ids: Vec<PrivacyBucketId>) -> DatabaseResult<String> {
    set_resource_privacy(pool, user_id, folder_id, bucket_ids, "PrivacyBucketFolder", "FolderId", "Folder", "ID").await
}

pub async fn set_member_privacy(pool: &DatabasePool, user_id: UserId, member_id: MemberId, bucket_ids: Vec<PrivacyBucketId>) -> DatabaseResult<String> {
    set_resource_privacy(pool, user_id, member_id, bucket_ids, "PrivacyBucketMember", "MemberId", "Member", "ID").await
}

pub async fn set_custom_field_privacy(pool: &DatabasePool, user_id: UserId, field_id: CustomFieldId, bucket_ids: Vec<PrivacyBucketId>) -> DatabaseResult<String> {
    set_resource_privacy(pool, user_id, field_id, bucket_ids, "PrivacyBucketCustomField", "FieldId", "CustomField", "ID").await
}

pub async fn set_photo_album_privacy(pool: &DatabasePool, user_id: UserId, album_id: PhotoAlbumId, bucket_ids: Vec<PrivacyBucketId>) -> DatabaseResult<String> {
    set_resource_privacy(pool, user_id, album_id, bucket_ids, "PrivacyBucketPhotoAlbum", "PhotoAlbumId", "PhotoAlbum", "ID").await
}

pub async fn set_friend_privacy(pool: &DatabasePool, user_id: UserId, friend_id: UserId, bucket_ids: Vec<PrivacyBucketId>) -> DatabaseResult<String> {
    set_resource_privacy(pool, user_id, friend_id as i64, bucket_ids, "PrivacyBucketFriend", "FriendId", "Friend", "FriendId").await
}

pub async fn recompute_folder_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, folder_id: FolderId) -> DatabaseResult<String> {
    recompute_privacy_preview(tx, user_id, folder_id, "PrivacyBucketFolder", "FolderId", "Folder", "ID").await
}

pub async fn recompute_member_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, member_id: MemberId) -> DatabaseResult<String> {
    recompute_privacy_preview(tx, user_id, member_id, "PrivacyBucketMember", "MemberId", "Member", "ID").await
}

pub async fn recompute_custom_field_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, custom_field_id: CustomFieldId) -> DatabaseResult<String> {
    recompute_privacy_preview(tx, user_id, custom_field_id, "PrivacyBucketCustomField", "FieldId", "CustomField", "ID").await
}

pub async fn recompute_photo_album_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, photo_album_id: PhotoAlbumId) -> DatabaseResult<String> {
    recompute_privacy_preview(tx, user_id, photo_album_id, "PrivacyBucketPhotoAlbum", "PhotoAlbumId", "PhotoAlbum", "ID").await
}

pub async fn recompute_friend_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, friend_id: UserId) -> DatabaseResult<String> {
    recompute_privacy_preview(tx, user_id, friend_id as i64, "PrivacyBucketFriend", "FriendId", "Friend", "FriendId").await
}

async fn recompute_privacy_preview(tx: &mut DatabaseConnection, user_id: UserId, resource_id: i64, privacy_table: &str, privacy_column: &str, resource_table: &str, resource_column: &str) -> DatabaseResult<String> {
    let emojis: Vec<DatabaseRow> = {
        let sql = format!("SELECT b.Emoji FROM {privacy_table} br JOIN PrivacyBucket b ON b.ID = br.BucketId WHERE br.UserId=? AND br.{privacy_column}=? ORDER BY b.Sort, b.Name");
        let query = query(assert_sql_safe(sql));
        query
            .bind(user_id)
            .bind(resource_id)
            .fetch_all(&mut *tx)
            .await?
    };

    let mut emojis: Vec<String> = emojis.into_iter().filter_map(|row| row.get("Emoji")).collect();
    let emojis = if emojis.len() > MAX_PRIVACY_PREVIEW_LENGTH {
        let len = emojis.len();
        emojis.truncate(MAX_PRIVACY_PREVIEW_LENGTH);
        format!("{}+{}", emojis.join(""), len - MAX_PRIVACY_PREVIEW_LENGTH)
    } else {
        emojis.join("")
    };

    let sql = format!("UPDATE {resource_table} SET PrivacyPreview = ? WHERE {resource_column}=? AND UserId=?");
    let query = query(assert_sql_safe(sql));
    query
        .bind(&emojis)
        .bind(resource_id)
        .bind(user_id)
        .execute(tx)
        .await?;

    Ok(emojis)
}

async fn get_bucket_privacy_resources(tx: &mut DatabaseConnection, user_id: UserId, bucket_id: PrivacyBucketId) -> DatabaseResult<(Vec<FolderId>, Vec<MemberId>, Vec<CustomFieldId>, Vec<PhotoAlbumId>, Vec<UserId>)> {
    let folder_ids = query("SELECT FolderId FROM PrivacyBucketFolder WHERE UserId=? AND BucketId=?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(&mut *tx)
        .await?;
    let member_ids = query("SELECT MemberId FROM PrivacyBucketMember WHERE UserId=? AND BucketId=?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(&mut *tx)
        .await?;
    let field_ids = query("SELECT FieldId FROM PrivacyBucketCustomField WHERE UserId=? AND BucketId=?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(&mut *tx)
        .await?;
    let album_ids = query("SELECT PhotoAlbumId FROM PrivacyBucketPhotoAlbum WHERE UserId=? AND BucketId=?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(&mut *tx)
        .await?;
    let friend_ids = query("SELECT FriendId FROM PrivacyBucketFriend WHERE UserId=? AND BucketId=?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(&mut *tx)
        .await?;

    let folder_ids = folder_ids.into_iter().map(|row| row.get("FolderId")).collect();
    let member_ids = member_ids.into_iter().map(|row| row.get("MemberId")).collect();
    let field_ids = field_ids.into_iter().map(|row| row.get("FieldId")).collect();
    let album_ids = album_ids.into_iter().map(|row| row.get("PhotoAlbumId")).collect();
    let friend_ids = friend_ids.into_iter().map(|row| row.get("FriendId")).collect();

    Ok((folder_ids, member_ids, field_ids, album_ids, friend_ids))
}

pub async fn set_resource_privacy(pool: &DatabasePool, user_id: UserId, resource_id: i64, bucket_ids: Vec<PrivacyBucketId>, privacy_table: &str, privacy_column: &str, resource_table: &str, resource_column: &str) -> DatabaseResult<String> {
    let mut tx = pool.begin().await?;

    if bucket_ids.is_empty() {
        let sql = format!("DELETE FROM {privacy_table} WHERE UserId=? AND {privacy_column}=?");
        let query = query(assert_sql_safe(sql));
        query
            .bind(user_id)
            .bind(resource_id)
            .execute(tx.as_mut())
            .await?;
    } else {
        {
            let placeholders = bucket_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
            let sql = format!("DELETE FROM {privacy_table} WHERE BucketId NOT IN ({placeholders}) AND UserId=? AND {privacy_column}=?");
            let mut query = query(assert_sql_safe(sql));
            for id in &bucket_ids {
                query = query.bind(id);
            }
            query
                .bind(user_id)
                .bind(resource_id)
                .execute(tx.as_mut())
                .await?;
        }

        let placeholders = bucket_ids.iter().map(|_| "(?, ?, ?)").collect::<Vec<&str>>().join(", ");
        let sql = format!("INSERT IGNORE INTO {privacy_table} (UserId, BucketId, {privacy_column}) VALUES {placeholders}");
        let mut query = query(assert_sql_safe(sql));
        for id in bucket_ids {
            query = query
                .bind(user_id)
                .bind(id)
                .bind(resource_id);
        }
        query.execute(tx.as_mut()).await?;
    }

    let preview = recompute_privacy_preview(tx.as_mut(), user_id, resource_id, privacy_table, privacy_column, resource_table, resource_column).await?;

    tx.commit().await?;
    Ok(preview)
}

pub async fn add_privacy_bucket_folder<'a, E: DatabaseExecutor<'a>>(executor: E, bucket_id: PrivacyBucketId, user_id: UserId, folder_id: FolderId) -> DatabaseResult<()> {
    query("INSERT INTO PrivacyBucketFolder (UserId, BucketId, FolderId) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(bucket_id)
        .bind(folder_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn get_folder_privacy_buckets(pool: &DatabasePool, folder_id: FolderId, user_id: UserId) -> DatabaseResult<Vec<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucketFolder f JOIN PrivacyBucket p ON p.ID = f.BucketId WHERE f.FolderId = ? AND f.UserId = ?")
        .bind(folder_id)
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(simple_bucket).collect())
}

pub async fn get_folder_privacy_entries(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<(FolderId, PrivacyBucketId)>> {
    let res = query("SELECT FolderId, BucketId FROM PrivacyBucketFolder WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(|row| (row.get(0), row.get(1))).collect())
}

pub async fn add_privacy_bucket_member<'a, E: DatabaseExecutor<'a>>(executor: E, bucket_id: PrivacyBucketId, user_id: UserId, member_id: MemberId) -> DatabaseResult<()> {
    query("INSERT INTO PrivacyBucketMember (UserId, BucketId, MemberId) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(bucket_id)
        .bind(member_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn edit_privacy_bucket_members(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId, member_ids: &Vec<MemberId>) -> DatabaseResult<()> {
    let mut tx = pool.begin().await?;

    let changed_member_ids = query("SELECT MemberId FROM PrivacyBucketMember WHERE UserId = ? AND BucketId = ?")
        .bind(user_id)
        .bind(bucket_id)
        .fetch_all(tx.as_mut())
        .await?;
    let mut changed_member_ids: Vec<MemberId> = changed_member_ids.into_iter().map(|row| row.get("MemberId")).collect();

    if member_ids.is_empty() {
        query("DELETE FROM PrivacyBucketMember WHERE UserId = ? AND BucketId = ?")
            .bind(user_id)
            .bind(bucket_id)
            .execute(tx.as_mut())
            .await?;
    } else {
        changed_member_ids.extend(member_ids);
        {
            let placeholders = member_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
            let sql = format!("DELETE FROM PrivacyBucketMember WHERE MemberId NOT IN ({placeholders}) AND UserId = ? AND BucketId = ?");
            let mut query = query(assert_sql_safe(sql));
            for id in member_ids {
                query = query.bind(id);
            }
            query
                .bind(user_id)
                .bind(bucket_id)
                .execute(tx.as_mut())
                .await?;
        }

        let placeholders = member_ids.iter().map(|_| "(?, ?, ?)").collect::<Vec<&str>>().join(", ");
        let sql = format!("INSERT IGNORE INTO PrivacyBucketMember (UserId, BucketId, MemberId) VALUES {placeholders}");
        let mut query = query(assert_sql_safe(sql));
        for id in member_ids {
            query = query
                .bind(user_id)
                .bind(bucket_id)
                .bind(id);
        }
        query.execute(tx.as_mut()).await?;
    }

    for member_id in changed_member_ids {
        recompute_member_privacy_preview(tx.as_mut(), user_id, member_id).await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn get_member_privacy_buckets(pool: &DatabasePool, member_id: MemberId, user_id: UserId) -> DatabaseResult<Vec<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucketMember m JOIN PrivacyBucket p ON p.ID = m.BucketId WHERE m.MemberId = ? AND m.UserId = ?")
        .bind(member_id)
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(simple_bucket).collect())
}

pub async fn get_member_privacy_entries(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<(MemberId, PrivacyBucketId)>> {
    let res = query("SELECT MemberId, BucketId FROM PrivacyBucketMember WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(|row| (row.get(0), row.get(1))).collect())
}

pub async fn add_privacy_bucket_custom_field<'a, E: DatabaseExecutor<'a>>(executor: E, bucket_id: PrivacyBucketId, user_id: UserId, field_id: CustomFieldId) -> DatabaseResult<()> {
    query("INSERT INTO PrivacyBucketCustomField (UserId, BucketId, FieldId) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(bucket_id)
        .bind(field_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn get_custom_field_privacy_buckets(pool: &DatabasePool, field_id: CustomFieldId, user_id: UserId) -> DatabaseResult<Vec<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucketCustomField c JOIN PrivacyBucket p ON p.ID = c.BucketId WHERE c.FieldId = ? AND c.UserId = ?")
        .bind(field_id)
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(simple_bucket).collect())
}

pub async fn get_custom_field_privacy_entries(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<(CustomFieldId, PrivacyBucketId)>> {
    let res = query("SELECT FieldId, BucketId FROM PrivacyBucketCustomField WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(|row| (row.get(0), row.get(1))).collect())
}

pub async fn add_privacy_bucket_photo_album<'a, E: DatabaseExecutor<'a>>(executor: E, bucket_id: PrivacyBucketId, user_id: UserId, album_id: PhotoAlbumId) -> DatabaseResult<()> {
    query("INSERT INTO PrivacyBucketPhotoAlbum (UserId, BucketId, PhotoAlbumId) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(bucket_id)
        .bind(album_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn get_photo_album_privacy_buckets(pool: &DatabasePool, album_id: PhotoAlbumId, user_id: UserId) -> DatabaseResult<Vec<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucketPhotoAlbum a JOIN PrivacyBucket p ON p.ID = a.BucketId WHERE a.PhotoAlbumId = ? AND a.UserId = ?")
        .bind(album_id)
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(simple_bucket).collect())
}

pub async fn get_photo_album_privacy_entries(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<(PhotoAlbumId, PrivacyBucketId)>> {
    let res = query("SELECT PhotoAlbumId, BucketId FROM PrivacyBucketPhotoAlbum WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(|row| (row.get(0), row.get(1))).collect())
}

pub async fn add_privacy_bucket_friend(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId, friend_id: UserId) -> DatabaseResult<()> {
    let mut tx = pool.begin().await?;

    query("INSERT INTO PrivacyBucketFriend (UserId, BucketId, FriendId) VALUES (?, ?, ?)")
        .bind(user_id)
        .bind(bucket_id)
        .bind(friend_id)
        .execute(tx.as_mut())
        .await?;

    recompute_friend_privacy_preview(tx.as_mut(), user_id, friend_id).await?;

    tx.commit().await?;
    Ok(())
}

pub async fn remove_privacy_bucket_friend(pool: &DatabasePool, bucket_id: PrivacyBucketId, user_id: UserId, friend_id: UserId) -> DatabaseResult<()> {
    let mut tx = pool.begin().await?;

    query("DELETE FROM PrivacyBucketFriend WHERE UserId = ? AND BucketId = ? AND FriendId = ?")
        .bind(user_id)
        .bind(bucket_id)
        .bind(friend_id)
        .execute(tx.as_mut())
        .await?;

    recompute_friend_privacy_preview(tx.as_mut(), user_id, friend_id).await?;

    tx.commit().await?;
    Ok(())
}

pub async fn get_friend_privacy_buckets(pool: &DatabasePool, friend_id: UserId, user_id: UserId) -> DatabaseResult<Vec<SimplePrivacyBucket>> {
    let res = query("SELECT ID, Sort, Name, Emoji, Color FROM PrivacyBucketFriend f JOIN PrivacyBucket p ON p.ID = f.BucketId WHERE f.FriendId = ? AND f.UserId = ?")
        .bind(friend_id)
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(simple_bucket).collect())
}

fn bucket(row: MySqlRow, folders: Vec<MySqlRow>, members: Vec<MySqlRow>, friends: Vec<MySqlRow>) -> PrivacyBucket {
    let id = row.get("ID");
    let user_id = row.get("UserId");
    let sort = row.get("Sort");
    let name = row.get("Name");
    let description = row.get("Description");
    let emoji = row.get("Emoji");
    let color = row.get("Color");
    let folders = folders.into_iter().map(|row| row.get(0)).collect();
    let members = members.into_iter().map(|row| row.get(0)).collect();
    let friends = friends.into_iter().map(|row| row.get(0)).collect();

    PrivacyBucket {
        id,
        user_id,
        sort,
        name,
        description,
        emoji,
        color,
        folders,
        members,
        friends,
    }
}

fn simple_bucket(row: MySqlRow) -> SimplePrivacyBucket {
    let id = row.get("ID");
    let sort = row.get("Sort");
    let name = row.get("Name");
    let emoji = row.get("Emoji");
    let color = row.get("Color");

    SimplePrivacyBucket {
        id,
        sort,
        name,
        emoji,
        color,
    }
}