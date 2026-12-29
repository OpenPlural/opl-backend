use crate::database::to_web_error;
use crate::model::admin::{AdminUserBadge, AdminUserInfo};
use crate::model::user::UserId;
use crate::web::admin::verify_admin_token;
use crate::web::{not_found, ok, ok_none, WebResult};
use crate::AppState;
use actix_web::web::{Data, Json, Path};
use actix_web::{get, post, HttpRequest, put, delete};
use crate::model::badge::BadgeId;
use crate::web::api::export::do_export;

#[get("/")]
pub async fn get_all_users(req: HttpRequest, data: Data<AppState>) -> WebResult {
    verify_admin_token(&req)?;

    let users = crate::database::admin::get_users(&data.pool).await.map_err(to_web_error)?;
    ok(users)
}

#[get("/{id}")]
pub async fn get_user_by_id(req: HttpRequest, data: Data<AppState>, id: Path<UserId>) -> WebResult {
    verify_admin_token(&req)?;

    let user_id = id.into_inner();

    if let Some((user, friend_code)) = crate::database::user::get_user_by_id(&data.pool, user_id, true).await.map_err(to_web_error)? {
        let disabled = crate::database::user::is_disabled(&data.pool, user_id).await.map_err(to_web_error)?;
        let can_reset_password = crate::database::user::can_reset_password(&data.pool, user_id).await.map_err(to_web_error)?;
        let created_at = crate::database::user::get_user_creation_date(&data.pool, user_id).await.map_err(to_web_error)?;
        let folders = crate::database::folder::get_folders(&data.pool, user_id, None).await.map_err(to_web_error)?;
        let members = crate::database::member::get_members(&data.pool, user_id, None).await.map_err(to_web_error)?;
        let front = crate::database::front::get_current_front_entries(&data.pool, user_id, None).await.map_err(to_web_error)?;

        let badges = crate::database::user::get_badges(&data.pool, user_id).await.map_err(to_web_error)?;
        let badges = badges.into_iter().map(|(badge, information)| AdminUserBadge {
            id: badge.id,
            shown: badge.shown,
            information,
        }).collect();

        ok(AdminUserInfo {
            created_at: created_at.unwrap(),
            disabled: disabled.unwrap(),
            can_reset_password: can_reset_password.unwrap(),
            friend_code,
            user,
            badges,
            folders,
            members,
            front,
        })
    } else {
        not_found()
    }
}

#[put("/{id}/badge")]
pub async fn add_user_badge(req: HttpRequest, data: Data<AppState>, id: Path<UserId>, badge: Json<AdminUserBadge>) -> WebResult {
    verify_admin_token(&req)?;

    let user_id = id.into_inner();
    crate::database::user::assign_badge_to_user(&data.pool, user_id, badge.id, &badge.information).await.map_err(to_web_error)?;
    ok_none()
}

#[delete("/{userId}/badge/{badgeId}")]
pub async fn remove_user_badge(req: HttpRequest, data: Data<AppState>, id: Path<(UserId, BadgeId)>) -> WebResult {
    verify_admin_token(&req)?;

    let (user_id, badge_id) = id.into_inner();
    crate::database::user::remove_badge_from_user(&data.pool, user_id, badge_id).await.map_err(to_web_error)?;
    ok_none()
}

#[post("/{id}/disable")]
pub async fn disable_user(req: HttpRequest, data: Data<AppState>, id: Path<UserId>) -> WebResult {
    verify_admin_token(&req)?;

    let user_id = id.into_inner();
    crate::database::user::set_disabled(&data.pool, user_id, true).await.map_err(to_web_error)?;
    ok_none()
}

#[post("/{id}/enable")]
pub async fn enable_user(req: HttpRequest, data: Data<AppState>, id: Path<UserId>) -> WebResult {
    verify_admin_token(&req)?;

    let user_id = id.into_inner();
    crate::database::user::set_disabled(&data.pool, user_id, false).await.map_err(to_web_error)?;
    ok_none()
}

#[post("/{id}/export")]
pub async fn export_user(req: HttpRequest, data: Data<AppState>, id: Path<UserId>) -> WebResult {
    verify_admin_token(&req)?;

    let user_id = id.into_inner();
    do_export(data, user_id).await
}