use serde::{Deserialize, Serialize};

pub type BadgeId = i32;

#[derive(Debug, Deserialize, Serialize)]
pub struct UserBadge {
    pub id: BadgeId,
    pub shown: bool,
}