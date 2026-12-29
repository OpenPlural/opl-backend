use crate::database::to_web_error;
use crate::middleware::{get_token, RequestToken};
use crate::model::friend::{PERMISSION_LEVEL_FRONT, PERMISSION_LEVEL_MEMBERS};
use crate::model::front::ViewedFrontEntry;
use crate::model::user::{ExtendedUserInfo, UserId, UserInfo};
use crate::web::{not_found, ok, ok_none, validation_error, WebResult};
use crate::AppState;
use actix_web::web::{Data, Json, Path};
use actix_web::{get, patch, post, HttpRequest};
use serde_json::json;
use crate::model::badge::{BadgeId, UserBadge};
use crate::model::member::ViewedMember;

#[get("/self")]
pub async fn get_self_user(req: HttpRequest, data: Data<AppState>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();

    if let Some((user, _)) = crate::database::user::get_user_by_id(&data.pool, token.user_id, true).await.map_err(to_web_error)? {
        ok(user)
    } else {
        not_found()
    }
}

#[get("/{id}")]
pub async fn get_user(req: HttpRequest, data: Data<AppState>, path: Path<UserId>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    let user_id = path.into_inner();
    let permission_level = token.check_friendship(&data.pool, user_id).await?;
    let friend_viewer = token.as_friend_viewer(user_id);

    if let Some((user, _)) = crate::database::user::get_user_by_id(&data.pool, user_id, token.user_id == user_id).await.map_err(to_web_error)? {
        let (folders, members, galleries, front) = if permission_level >= PERMISSION_LEVEL_MEMBERS {
            let folders = crate::database::folder::get_folders(&data.pool, user_id, friend_viewer).await.map_err(to_web_error)?;
            let members = crate::database::member::get_members(&data.pool, user_id, friend_viewer).await.map_err(to_web_error)?;
            let galleries = crate::database::gallery::get_photo_album_member_ids(&data.pool, user_id).await.map_err(to_web_error)?;
            let front = if permission_level >= PERMISSION_LEVEL_FRONT {
                let front = crate::database::front::get_current_front_entries(&data.pool, user_id, friend_viewer).await.map_err(to_web_error)?;
                let front: Vec<ViewedFrontEntry> = front.into_iter().map(Into::into).collect();
                Some(front)
            } else {
                None
            };

            let folders = folders.into_iter().map(Into::into).collect();
            let members: Vec<ViewedMember> = members.into_iter()
                .filter(|m| {
                    if !m.custom {
                        return true;
                    }
                    if let Some(front) = &front && front.iter().find(|f| f.member_id == m.id).is_some() {
                        return true;
                    }
                    false
                })
                .map(Into::into)
                .collect();
            let galleries = galleries.into_iter()
                .filter(|id| members.iter().find(|m| m.id == *id).is_some())
                .collect();

            (Some(folders), Some(members), Some(galleries), front)
        } else {
            (None, None, None, None)
        };
        let badges = crate::database::user::get_badges(&data.pool, user_id).await.map_err(to_web_error)?;
        let badges = badges.into_iter().filter_map(|(badge, _)| {
            if badge.shown {
                Some(badge.id)
            } else {
                None
            }
        }).collect();

        ok(ExtendedUserInfo {
            user,
            badges,
            folders,
            members,
            front,
            galleries,
        })
    } else {
        not_found()
    }
}

#[get("/{id}/name")]
pub async fn get_username(req: HttpRequest, data: Data<AppState>, path: Path<UserId>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    let user_id = path.into_inner();
    token.check_friendship(&data.pool, user_id).await?;

    let username = crate::database::user::get_username(&data.pool, user_id).await.map_err(to_web_error)?;
    if let Some(username) = username {
        ok(username)
    } else {
        not_found()
    }
}

#[patch("/self")]
pub async fn edit_user(req: HttpRequest, data: Data<AppState>, body: Json<UserInfo>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    token.require_write()?;

    let mut body = body.into_inner();
    body.validate().map_err(validation_error)?;
    body.id = token.user_id;
    
    crate::database::user::update_user(&*data.pool, &body).await.map_err(to_web_error)?;
    ok_none()
}

#[post("/change-friend-code")]
pub async fn change_friend_code(req: HttpRequest, data: Data<AppState>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    token.require_session()?;

    crate::database::user::change_friend_code(&data.pool, token.user_id).await.map_err(to_web_error)?;
    if let Some(friend_code) = crate::database::user::get_friend_code(&data.pool, token.user_id).await.map_err(to_web_error)? {
        ok(json!({
            "friendCode": friend_code,
        }))
    } else {
        not_found()
    }
}

#[post("/change-badge-visibility")]
pub async fn change_badge_visibility(req: HttpRequest, data: Data<AppState>, body: Json<UserBadge>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    token.require_write()?;

    crate::database::user::set_badge_shown(&data.pool, token.user_id, body.id, body.shown).await.map_err(to_web_error)?;
    ok_none()
}

#[post("/change-visible-badges")]
pub async fn change_visible_badges(req: HttpRequest, data: Data<AppState>, body: Json<Vec<BadgeId>>) -> WebResult {
    let token: RequestToken = get_token(&req).unwrap();
    token.require_write()?;

    let badge_ids = body.into_inner();
    crate::database::user::set_badges_shown(&data.pool, token.user_id, badge_ids).await.map_err(to_web_error)?;
    ok_none()
}