use crate::database::{assert_sql_safe, DatabaseExecutor, DatabasePool, DatabaseResult};
use crate::model::fields::{CustomField, CustomFieldDataId, CustomFieldDataType, CustomFieldDataValue, CustomFieldId, ViewedCustomFieldDataValue};
use crate::model::member::MemberId;
use crate::model::user::UserId;
use chrono::{DateTime, Utc};
use sqlx::mysql::MySqlRow;
use sqlx::{query, Row};

pub async fn get_field_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<CustomFieldId>> {
    let ids = query("SELECT ID FROM CustomField WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_updated_fields(pool: &DatabasePool, user_id: UserId, since: &DateTime<Utc>) -> DatabaseResult<Vec<CustomField>> {
    let updated = query("SELECT ID, UserId, Sort, Name, DataType, Config, PrivacyPreview, UpdatedAt FROM CustomField WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(since)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(field).collect())
}

pub async fn get_fields(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<CustomField>> {
    let fields = query("SELECT ID, UserId, Sort, Name, DataType, Config, PrivacyPreview, UpdatedAt FROM CustomField WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(fields.into_iter().map(field).collect())
}

pub async fn get_field_by_id(pool: &DatabasePool, field_id: CustomFieldId, user_id: UserId) -> DatabaseResult<Option<CustomField>> {
    let res = query("SELECT ID, UserId, Sort, Name, DataType, Config, PrivacyPreview, UpdatedAt FROM CustomField WHERE ID = ? AND UserId = ?")
        .bind(field_id)
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(res.map(field))
}

pub async fn get_fields_by_ids(pool: &DatabasePool, field_ids: &Vec<CustomFieldId>, user_id: UserId) -> DatabaseResult<Vec<CustomField>> {
    if field_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = field_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, Sort, Name, DataType, Config, PrivacyPreview, UpdatedAt FROM CustomField WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in field_ids {
        query = query.bind(id);
    }
    let fields = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(fields.into_iter().map(field).collect())
}

pub async fn create_field<'a, E: DatabaseExecutor<'a>>(executor: E, field: &CustomField) -> DatabaseResult<CustomFieldId> {
    let id = query("INSERT INTO CustomField (UserId, Sort, Name, DataType, Config) VALUES (?, ?, ?, ?, ?) RETURNING ID")
        .bind(field.user_id)
        .bind(field.sort)
        .bind(&field.name)
        .bind(field.data_type as u8)
        .bind(&field.config)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn delete_field(pool: &DatabasePool, field_id: CustomFieldId, user_id: UserId) -> DatabaseResult<()> {
    query("DELETE FROM CustomField WHERE ID = ? AND UserId = ?")
        .bind(field_id)
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn delete_fields<'a, E: DatabaseExecutor<'a>>(executor: E, field_ids: Vec<CustomFieldId>, user_id: UserId) -> DatabaseResult<()> {
    if field_ids.is_empty() {
        return Ok(());
    }
    let placeholders = field_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM CustomField WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in field_ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn edit_field<'a, E: DatabaseExecutor<'a>>(executor: E, field: &CustomField) -> DatabaseResult<()> {
    query("UPDATE CustomField SET Sort = ?, Name = ?, DataType = ?, Config = ? WHERE ID = ? AND UserId = ?")
        .bind(field.sort)
        .bind(&field.name)
        .bind(field.data_type as u8)
        .bind(&field.config)
        .bind(field.id)
        .bind(field.user_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn get_field_value_ids(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<CustomFieldDataId>> {
    let ids = query("SELECT ID FROM CustomFieldData WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(ids.into_iter().map(|row| row.get(0)).collect())
}

pub async fn get_field_values(pool: &DatabasePool, user_id: UserId) -> DatabaseResult<Vec<CustomFieldDataValue>> {
    let updated = query("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE UserId = ?")
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(field_value).collect())
}

pub async fn get_updated_field_values(pool: &DatabasePool, user_id: UserId, since: &DateTime<Utc>) -> DatabaseResult<Vec<CustomFieldDataValue>> {
    let updated = query("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE UserId = ? AND UpdatedAt > ?")
        .bind(user_id)
        .bind(since)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(updated.into_iter().map(field_value).collect())
}

pub async fn get_field_values_for_field(pool: &DatabasePool, user_id: UserId, field_id: CustomFieldId) -> DatabaseResult<Vec<CustomFieldDataValue>> {
    let res = query("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE UserId = ? AND FieldId = ?")
        .bind(user_id)
        .bind(field_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(field_value).collect())
}

pub async fn get_field_values_for_member(pool: &DatabasePool, user_id: UserId, member_id: MemberId) -> DatabaseResult<Vec<CustomFieldDataValue>> {
    let res = query("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE UserId = ? AND MemberId = ?")
        .bind(user_id)
        .bind(member_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(res.into_iter().map(field_value).collect())
}

pub async fn get_viewed_field_values_for_member(pool: &DatabasePool, user_id: UserId, member_id: MemberId, friend_viewer: Option<UserId>) -> DatabaseResult<Vec<ViewedCustomFieldDataValue>> {
    let res = if let Some(friend_viewer) = friend_viewer {
        query(r#"
SELECT cf.ID, Sort, Name, DataType, Config, DataValue
FROM CustomField cf
INNER JOIN CustomFieldData cfd
ON cfd.FieldId = cf.ID
WHERE cf.UserId = ? AND cfd.MemberId = ? AND EXISTS (
    SELECT 1 FROM PrivacyBucketCustomField pcf
             INNER JOIN PrivacyBucketFriend pf
             ON pf.BucketId = pcf.BucketId AND pf.UserId = pcf.UserId
             WHERE pcf.FieldId = cf.ID AND pf.FriendId = ?
)
"#)
            .bind(user_id)
            .bind(member_id)
            .bind(friend_viewer)
            .fetch_all(pool.as_ref())
            .await?
    } else {
        query("SELECT cf.ID, Sort, Name, DataType, Config, DataValue FROM CustomField cf INNER JOIN CustomFieldData cfd ON cfd.FieldId = cf.ID WHERE cf.UserId = ? AND cfd.MemberId = ?")
            .bind(user_id)
            .bind(member_id)
            .fetch_all(pool.as_ref())
            .await?
    };

    Ok(res.into_iter().map(|row| {
        let id = row.get("ID");
        let sort = row.get("Sort");
        let name = row.get("Name");
        let data_type = row.get("DataType");
        let data_type = CustomFieldDataType::from_repr(data_type).unwrap();
        let config = row.get("Config");
        let value = row.get("DataValue");
        ViewedCustomFieldDataValue {
            id,
            sort,
            name,
            data_type,
            config,
            value,
        }
    }).collect())
}

pub async fn get_field_value_by_id(pool: &DatabasePool, value_id: CustomFieldDataId, user_id: UserId) -> DatabaseResult<Option<CustomFieldDataValue>> {
    let res = query("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE ID = ? AND UserId = ?")
        .bind(value_id)
        .bind(user_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(res.map(field_value))
}

pub async fn get_field_values_by_ids(pool: &DatabasePool, value_ids: &Vec<CustomFieldDataId>, user_id: UserId) -> DatabaseResult<Vec<CustomFieldDataValue>> {
    if value_ids.is_empty() {
        return Ok(vec![]);
    }
    let placeholders = value_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("SELECT ID, UserId, FieldId, MemberId, DataValue, UpdatedAt FROM CustomFieldData WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in value_ids {
        query = query.bind(id);
    }
    let values = query
        .bind(user_id)
        .fetch_all(pool.as_ref())
        .await?;

    Ok(values.into_iter().map(field_value).collect())
}

pub async fn create_field_value<'a, E: DatabaseExecutor<'a>>(executor: E, value: &CustomFieldDataValue) -> DatabaseResult<CustomFieldDataId> {
    let id = query("INSERT INTO CustomFieldData (UserId, FieldId, MemberId, DataValue) VALUES (?, ?, ?, ?) RETURNING ID")
        .bind(value.user_id)
        .bind(value.field_id)
        .bind(value.member_id)
        .bind(&value.value)
        .fetch_one(executor)
        .await?;

    Ok(id.get(0))
}

pub async fn edit_field_value<'a, E: DatabaseExecutor<'a>>(executor: E, value: &CustomFieldDataValue) -> DatabaseResult<()> {
    query("UPDATE CustomFieldData SET DataValue = ? WHERE ID = ? AND UserId = ?")
        .bind(&value.value)
        .bind(value.id)
        .bind(value.user_id)
        .execute(executor)
        .await?;

    Ok(())
}

pub async fn clear_field_values<'a, E: DatabaseExecutor<'a>>(executor: E, data_ids: Vec<CustomFieldDataId>, user_id: UserId) -> DatabaseResult<()> {
    if data_ids.is_empty() {
        return Ok(());
    }
    let placeholders = data_ids.iter().map(|_| "?").collect::<Vec<&str>>().join(", ");
    let sql = format!("DELETE FROM CustomFieldData WHERE ID IN ({placeholders}) AND UserId = ?");
    let mut query = query(assert_sql_safe(sql));
    for id in data_ids {
        query = query.bind(id);
    }
    query
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn clear_field_value(pool: &DatabasePool, data_id: CustomFieldDataId, user_id: UserId) -> DatabaseResult<()> {
    query("DELETE FROM CustomFieldData WHERE ID = ? AND UserId = ?")
        .bind(data_id)
        .bind(user_id)
        .execute(pool.as_ref())
        .await?;

    Ok(())
}

pub async fn get_field_owner(pool: &DatabasePool, field_id: CustomFieldId) -> DatabaseResult<Option<UserId>> {
    let owner = query("SELECT UserId FROM CustomField WHERE ID = ?")
        .bind(field_id)
        .fetch_optional(pool.as_ref())
        .await?;

    Ok(owner.map(|row| row.get("UserId")))
}

fn field(row: MySqlRow) -> CustomField {
    let id = row.get("ID");
    let user_id = row.get("UserId");
    let sort = row.get("Sort");
    let name = row.get("Name");
    let data_type = row.get("DataType");
    let data_type = CustomFieldDataType::from_repr(data_type).unwrap();
    let config = row.get("Config");
    let privacy_preview = row.get("PrivacyPreview");
    let updated_at = row.get("UpdatedAt");

    CustomField {
        id,
        user_id,
        sort,
        name,
        data_type,
        config,
        privacy_preview,
        updated_at,
    }
}

fn field_value(row: MySqlRow) -> CustomFieldDataValue {
    let id = row.get("ID");
    let user_id = row.get("UserId");
    let field_id = row.get("FieldId");
    let member_id = row.get("MemberId");
    let value = row.get("DataValue");
    let updated_at = row.get("UpdatedAt");

    CustomFieldDataValue {
        id,
        user_id,
        field_id,
        member_id,
        value,
        updated_at,
    }
}