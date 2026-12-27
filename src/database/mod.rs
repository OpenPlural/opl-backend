pub mod user;
pub mod session;
pub mod friend;
pub mod member;
pub mod member_board;
pub mod member_note;
pub mod front;
pub mod folder;
pub mod fields;
pub mod privacy;
pub mod deletion;
pub mod time;
pub mod apikey;
pub mod notification;
pub mod admin;
pub mod poll;
pub mod analytics;
pub mod gallery;
pub mod cdn;
pub mod pluralkit;
pub mod chat;

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;
use anyhow::anyhow;
use sqlx::mysql::MySqlRow;
use sqlx::{AssertSqlSafe, Decode, Executor, MySql, MySqlConnection, MySqlPool, Row, SqlSafeStr, SqlStr, Transaction, Type};
use crate::error::WebError;
use crate::list_map::append;

pub type DatabaseConnection = MySqlConnection;
pub type DatabaseTransaction<'a> = Transaction<'a, MySql>;
pub type DatabasePool = Arc<MySqlPool>;
pub type DatabaseResult<T> = Result<T, anyhow::Error>;
pub type DatabaseRow = MySqlRow;
pub trait DatabaseExecutor<'a> = Executor<'a, Database = MySql>;

pub fn assert_sql_safe(s: String) -> SqlStr {
    AssertSqlSafe(s).into_sql_str()
}

pub fn to_web_error(err: anyhow::Error) -> WebError {
    WebError::DatabaseError(err)
}

fn list_to_map<'a, K, V>(rows: &'a Vec<MySqlRow>, key: &str, value: &str, capacity: usize) -> HashMap<K, Vec<V>>
where
    K: Type<MySql> + Decode<'a, MySql> + Eq + Hash,
    V: Type<MySql> + Decode<'a, MySql> + Ord + Eq + Hash,
{
    let mut map: HashMap<K, Vec<V>> = HashMap::with_capacity(capacity);
    for row in rows {
        let key: K = row.get(key);
        let value: V = row.get(value);
        append(&mut map, key, value);
    }
    map.values_mut().for_each(|list| list.sort());
    map
}

fn try_map_list<F, T>(rows: Vec<MySqlRow>, mapper: F) -> DatabaseResult<Vec<T>>
where
    F: Fn(MySqlRow) -> Result<T, serde_json::Error>,
{
    let len = rows.len();
    let res = rows.into_iter().try_fold(Vec::with_capacity(len), |mut acc, row| {
        match mapper(row) {
            Ok(t) => {
                acc.push(t);
                Ok(acc)
            }
            Err(err) => Err(err)
        }
    });
    res.map_err(|e| anyhow!(e))
}