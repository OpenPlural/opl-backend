use actix_web::{delete, get, patch, put, HttpRequest};
use actix_web::web::{Data, Json, Path, Query};
use crate::AppState;
use crate::database::to_web_error;
use crate::error::WebError;
use crate::middleware::get_token;
use crate::model::{IdResponse, Validator};
use crate::model::chat::{ChatChannel, ChatChannelId, ChatMessage, ChatMessageId, ChatMessagesQuery};
use crate::web::{not_found, ok, ok_none, validation_error, WebResult};

#[get("/")]
pub async fn get_chat_channels(req: HttpRequest, data: Data<AppState>) -> WebResult {
    let token = get_token(&req).unwrap();

    let channels = crate::database::chat::get_chat_channels(&data.pool, token.user_id).await.map_err(to_web_error)?;
    ok(channels)
}

#[get("/{id}")]
pub async fn get_chat_channel(req: HttpRequest, data: Data<AppState>, path: Path<ChatChannelId>) -> WebResult {
    let token = get_token(&req).unwrap();

    let channel_id = path.into_inner();

    if let Some(poll) = crate::database::chat::get_chat_channel_by_id(&data.pool, channel_id, token.user_id).await.map_err(to_web_error)? {
        ok(poll)
    } else {
        not_found()
    }
}

#[put("/")]
pub async fn create_chat_channel(req: HttpRequest, data: Data<AppState>, body: Json<ChatChannel>) -> WebResult {
    let token = get_token(&req).unwrap();
    token.require_write()?;

    let mut body = body.into_inner();
    body.validate().map_err(validation_error)?;
    body.user_id = token.user_id;

    let id = crate::database::chat::create_chat_channel(&*data.pool, &body).await.map_err(to_web_error)?;
    ok(IdResponse {
        id
    })
}

#[delete("/{id}")]
pub async fn delete_chat_channel(req: HttpRequest, data: Data<AppState>, path: Path<ChatChannelId>) -> WebResult {
    let token = get_token(&req).unwrap();
    token.require_write()?;

    let channel_id = path.into_inner();
    crate::database::chat::delete_chat_channel(&data.pool, channel_id, token.user_id).await.map_err(to_web_error)?;
    ok_none()
}

#[patch("/{id}")]
pub async fn edit_chat_channel(req: HttpRequest, data: Data<AppState>, path: Path<ChatChannelId>, body: Json<ChatChannel>) -> WebResult {
    let token = get_token(&req).unwrap();
    token.require_write()?;

    let mut body = body.into_inner();
    body.validate().map_err(validation_error)?;

    let channel_id = path.into_inner();
    body.id = channel_id;
    body.user_id = token.user_id;

    crate::database::chat::edit_chat_channel(&*data.pool, &body).await.map_err(to_web_error)?;
    ok_none()
}

#[get("/{id}/messages")]
pub async fn get_chat_messages(req: HttpRequest, data: Data<AppState>, path: Path<ChatChannelId>, query: Query<ChatMessagesQuery>) -> WebResult {
    let token = get_token(&req).unwrap();

    let channel_id = path.into_inner();

    if query.limit > 100 {
        return Err(WebError::LimitTooBig(100));
    }

    let messages = crate::database::chat::get_chat_messages(&data.pool, channel_id, token.user_id, query.before, query.limit).await.map_err(to_web_error)?;
    ok(messages)
}

#[put("/message/")]
pub async fn create_chat_message(req: HttpRequest, data: Data<AppState>, body: Json<ChatMessage>) -> WebResult {
    let token = get_token(&req).unwrap();

    let mut body = body.into_inner();
    body.validate().map_err(validation_error)?;
    body.user_id = token.user_id;

    let id = crate::database::chat::create_chat_message(&*data.pool, &body).await.map_err(to_web_error)?;
    ok(IdResponse {
        id
    })
}

#[delete("/message/{id}")]
pub async fn delete_chat_message(req: HttpRequest, data: Data<AppState>, path: Path<ChatMessageId>) -> WebResult {
    let token = get_token(&req).unwrap();
    token.require_write()?;

    let message_id = path.into_inner();
    crate::database::chat::delete_chat_message(&data.pool, message_id, token.user_id).await.map_err(to_web_error)?;
    ok_none()
}

#[patch("/message/{id}")]
pub async fn edit_chat_message(req: HttpRequest, data: Data<AppState>, path: Path<ChatMessageId>, body: Json<ChatMessage>) -> WebResult {
    let token = get_token(&req).unwrap();
    token.require_write()?;

    let mut body = body.into_inner();
    body.validate().map_err(validation_error)?;

    let message_id = path.into_inner();
    body.id = message_id;
    body.user_id = token.user_id;

    crate::database::chat::edit_chat_message(&*data.pool, &body).await.map_err(to_web_error)?;
    ok_none()
}