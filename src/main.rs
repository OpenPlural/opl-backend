#![feature(trait_alias)]

use token_source::TokenSourceProvider;
mod database;
mod security;
mod web;
mod model;
mod error;
mod middleware;
mod notification;
mod frontwatch;
mod numberstring;
mod list_map;
mod pluralkit;
mod cdn_extract;

use crate::database::DatabasePool;
use crate::middleware::authenticator_mw;
use crate::web::api::folder::{create_folder, delete_folder, edit_folder, get_folder, get_folder_privacy, get_folders, set_folder_privacy};
use crate::web::api::friend::{accept_friend_request, cancel_friend_request, decline_friend_request, get_friend_privacy, get_friends, get_incoming_friend_requests, get_outgoing_friend_requests, get_settings, send_friend_request, unfriend, update_settings};
use crate::web::api::front::{add_front_entry, delete_front_entry, edit_front_entry, get_front_entries, get_front_entry, get_front_history, get_front_history_by_date_range};
use crate::web::api::member::{create_member, create_member_board_message, create_member_note, create_photo_album, delete_member, delete_member_board_message, delete_member_note, delete_photo_album, delete_photo_album_by_id, edit_member, edit_member_board_message, edit_member_folders, edit_member_note, edit_photo_album, get_member, get_member_board_messages, get_member_field_values, get_member_fields, get_member_front_entry, get_member_front_history, get_member_gallery, get_member_notes, get_member_privacy, get_members, get_photo_album_privacy};
use crate::web::api::session::{get_sessions, initialize_virtual_session, invalidate_current_session, invalidate_session};
use crate::web::api::sync::sync;
use crate::web::api::user::{change_badge_visibility, change_friend_code, change_visible_badges, edit_user, get_self_user, get_user, get_username};
use crate::web::auth::{change_password, delete_account, login, register, reset_password};
use crate::web::version::{app_update, version};
use actix_web::dev::Service;
use actix_web::web::{scope, Data, PayloadConfig};
use actix_web::{App, HttpServer};
use sqlx::mysql::MySqlConnectOptions;
use sqlx::{migrate, MySqlPool};
use std::env::var;
use std::sync::Arc;
use std::time::Duration;
use actix_web::middleware::from_fn;
use gcloud_auth::project::Config;
use gcloud_auth::token::DefaultTokenSourceProvider;
use tokio::spawn;
use tokio::time::interval;
use crate::frontwatch::watch_front_changes;
use crate::web::admin::password::{force_change_password, make_password_reset_token, revoke_password_reset_token};
use crate::web::admin::regenerate_admin_token;
use crate::web::admin::stats::get_statistics;
use crate::web::admin::user::{add_user_badge, disable_user, enable_user, export_user, get_all_users, get_user_by_id, remove_user_badge};
use crate::web::api::analytics::get_analytics;
use crate::web::api::apikey::{create_api_key, delete_api_key, get_api_keys};
use crate::web::api::cdn::{get_avatar, upload_avatar};
use crate::web::api::chat::{create_chat_channel, create_chat_message, delete_chat_channel, delete_chat_message, edit_chat_channel, edit_chat_message, get_chat_channel, get_chat_channels, get_chat_messages};
use crate::web::api::export::export;
use crate::web::api::fields::{clear_field_value, create_field, create_field_value, delete_field, edit_field, get_field, get_field_privacy, get_field_value, get_field_values, get_fields, get_specific_field_values, update_field_value};
use crate::web::api::import::import;
use crate::web::api::notification::{subscribe_web_push, subscribe_fcm};
use crate::web::api::pluralkit::{get_pk_config, sync_pk, update_pk_config};
use crate::web::api::poll::{create_poll, create_poll_answer, delete_poll, delete_poll_answer, edit_poll, edit_poll_answer, get_poll, get_poll_answers, get_polls};
use crate::web::api::privacy::{add_privacy_bucket_custom_field, add_privacy_bucket_folder, add_privacy_bucket_friend, add_privacy_bucket_member, add_privacy_bucket_photo_album, create_privacy_bucket, delete_privacy_bucket, edit_privacy_bucket, edit_privacy_bucket_members, get_privacy_bucket, get_privacy_buckets, remove_privacy_bucket_custom_field, remove_privacy_bucket_folder, remove_privacy_bucket_friend, remove_privacy_bucket_member, remove_privacy_bucket_photo_album, reorder_privacy_buckets};
use crate::web::api::sync_v2::{sync_front, sync_v2};

#[derive(Clone)]
pub struct AppState {
    pub pool: DatabasePool
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let pool = Arc::new(
        MySqlPool::connect_with(MySqlConnectOptions::new()
            .host(var("DB_HOST").expect("DB_HOST not set").as_str())
            .port(var("DB_PORT").expect("DB_PORT not set").parse().expect("DB_PORT not parseable"))
            .database(var("DB_NAME").expect("DB_NAME not set").as_str())
            .username(var("DB_USER").expect("DB_USER not set").as_str())
            .password(var("DB_PASS").expect("DB_PASS not set").as_str())
        ).await.expect("Failed to connect to database"));

    migrate!()
        .run(&*pool)
        .await
        .expect("Failed to run database migrations");

    let fcm_scopes = vec![
        "https://www.googleapis.com/auth/firebase.messaging"
    ];
    let fcm_token = DefaultTokenSourceProvider::new(Config::default().with_scopes(&fcm_scopes)).await
        .expect("Failed to create default token source for FCM");
    let fcm_token = fcm_token.token_source();

    let db_pool = pool.clone();
    watch_front_changes(db_pool.clone(), fcm_token).await;
    spawn(async move {
        let mut interval = interval(Duration::from_hours(6));
        loop {
            interval.tick().await;
            if let Err(err) = database::session::clear_expired_sessions(&db_pool).await {
                eprintln!("Failed to clear expired sessions: {:?}", err);
            }
            if let Err(err) = database::deletion::clear_old_deletions(&db_pool).await {
                eprintln!("Failed to clear old deletions: {:?}", err);
            }
            if let Err(err) = database::user::clear_expired_password_reset_tokens(&db_pool).await {
                eprintln!("Failed to clear expired password reset tokens: {:?}", err);
            }
            if let Err(err) = database::user::decrease_wrong_password_entries_counter(&db_pool).await {
                eprintln!("Failed to decrease wrong password entries counter: {:?}", err);
            }
            if let Err(err) = database::cdn::delete_unused_cdn_files(&db_pool).await {
                eprintln!("Failed to delete unused cdn files: {:?}", err);
            }
        }
    });

    let port = var("BIND_PORT").ok()
        .map(|s| s.parse::<u16>())
        .transpose()
        .expect("Failed to parse BIND_PORT")
        .unwrap_or(11675);
    HttpServer::new(move || {
        App::new()
            .app_data(Data::new(AppState {
                pool: pool.clone()
            }))
            .wrap_fn(|req, route| {
                println!("{} {}", req.method(), req.path());

                let res = route.call(req);
                async {
                    let res = res.await?;
                    Ok(res)
                }
            })
            .service(
                scope("/api")
                    .wrap(from_fn(authenticator_mw))
                    .service(
                        scope("/v1")
                            .service(
                                scope("/analytics")
                                    .service(get_analytics)
                            )
                            .service(
                                scope("/api-key")
                                    .service(get_api_keys)
                                    .service(create_api_key)
                                    .service(delete_api_key)
                            )
                            .service(
                                scope("/cdn")
                                    .app_data(PayloadConfig::new(2097152))
                                    .service(upload_avatar)
                                    .service(get_avatar)
                            )
                            .service(
                                scope("/chat")
                                    .service(get_chat_channels)
                                    .service(get_chat_channel)
                                    .service(create_chat_channel)
                                    .service(delete_chat_channel)
                                    .service(edit_chat_channel)
                                    .service(get_chat_messages)
                                    .service(create_chat_message)
                                    .service(delete_chat_message)
                                    .service(edit_chat_message)
                            )
                            .service(
                                scope("/export")
                                    .service(export)
                            )
                            .service(
                                scope("/field")
                                    .service(get_fields)
                                    .service(get_field)
                                    .service(create_field)
                                    .service(delete_field)
                                    .service(edit_field)
                                    .service(get_specific_field_values)
                                    .service(get_field_values)
                                    .service(get_field_value)
                                    .service(create_field_value)
                                    .service(update_field_value)
                                    .service(clear_field_value)
                                    .service(get_field_privacy)
                            )
                            .service(
                                scope("/folder")
                                    .service(get_folders)
                                    .service(get_folder)
                                    .service(create_folder)
                                    .service(delete_folder)
                                    .service(edit_folder)
                                    .service(get_folder_privacy)
                                    .service(set_folder_privacy)
                            )
                            .service(
                                scope("/friend")
                                    .service(get_friends)
                                    .service(get_incoming_friend_requests)
                                    .service(get_outgoing_friend_requests)
                                    .service(send_friend_request)
                                    .service(cancel_friend_request)
                                    .service(accept_friend_request)
                                    .service(decline_friend_request)
                                    .service(unfriend)
                                    .service(get_settings)
                                    .service(update_settings)
                                    .service(get_friend_privacy)
                            )
                            .service(
                                scope("/front")
                                    .service(get_front_history_by_date_range)
                                    .service(get_front_history)
                                    .service(get_front_entries)
                                    .service(get_front_entry)
                                    .service(add_front_entry)
                                    .service(delete_front_entry)
                                    .service(edit_front_entry)
                            )
                            .service(
                                scope("/import")
                                    .service(import)
                            )
                            .service(
                                scope("/member")
                                    .service(get_members)
                                    .service(get_member)
                                    .service(create_member)
                                    .service(delete_member)
                                    .service(edit_member)
                                    .service(edit_member_folders)
                                    .service(get_member_field_values)
                                    .service(get_member_fields)
                                    .service(get_member_front_history)
                                    .service(get_member_front_entry)
                                    .service(get_member_notes)
                                    .service(create_member_note)
                                    .service(delete_member_note)
                                    .service(edit_member_note)
                                    .service(get_member_board_messages)
                                    .service(create_member_board_message)
                                    .service(delete_member_board_message)
                                    .service(edit_member_board_message)
                                    .service(get_member_gallery)
                                    .service(create_photo_album)
                                    .service(delete_photo_album)
                                    .service(delete_photo_album_by_id)
                                    .service(edit_photo_album)
                                    .service(get_photo_album_privacy)
                                    .service(get_member_privacy)
                            )
                            .service(
                                scope("/notification")
                                    .service(subscribe_fcm)
                                    .service(subscribe_web_push)
                            )
                            .service(
                                scope("/pluralkit")
                                    .service(get_pk_config)
                                    .service(update_pk_config)
                                    .service(sync_pk)
                            )
                            .service(
                                scope("/poll")
                                    .service(get_polls)
                                    .service(get_poll)
                                    .service(create_poll)
                                    .service(delete_poll)
                                    .service(edit_poll)
                                    .service(get_poll_answers)
                                    .service(create_poll_answer)
                                    .service(delete_poll_answer)
                                    .service(edit_poll_answer)
                            )
                            .service(
                                scope("/privacy")
                                    .service(get_privacy_buckets)
                                    .service(get_privacy_bucket)
                                    .service(create_privacy_bucket)
                                    .service(delete_privacy_bucket)
                                    .service(edit_privacy_bucket)
                                    .service(reorder_privacy_buckets)
                                    .service(add_privacy_bucket_folder)
                                    .service(add_privacy_bucket_member)
                                    .service(add_privacy_bucket_custom_field)
                                    .service(add_privacy_bucket_photo_album)
                                    .service(add_privacy_bucket_friend)
                                    .service(remove_privacy_bucket_folder)
                                    .service(remove_privacy_bucket_member)
                                    .service(remove_privacy_bucket_custom_field)
                                    .service(remove_privacy_bucket_photo_album)
                                    .service(remove_privacy_bucket_friend)
                                    .service(edit_privacy_bucket_members)
                            )
                            .service(
                                scope("/session")
                                    .service(get_sessions)
                                    .service(invalidate_current_session)
                                    .service(invalidate_session)
                                    .service(initialize_virtual_session)
                            )
                            .service(
                                scope("/sync")
                                    .service(sync)
                            )
                            .service(
                                scope("/user")
                                    .service(get_self_user)
                                    .service(get_user)
                                    .service(get_username)
                                    .service(edit_user)
                                    .service(change_friend_code)
                                    .service(change_badge_visibility)
                                    .service(change_visible_badges)
                            )
                    )
                    .service(
                        scope("/v2")
                            .service(
                                scope("/sync")
                                    .service(sync_v2)
                                    .service(sync_front)
                            )
                    )
            )
            .service(
                scope("/auth")
                    .service(register)
                    .service(login)
                    .service(delete_account)
                    .service(change_password)
                    .service(reset_password)
            )
            .service(
                scope("/admin")
                    .service(regenerate_admin_token)
                    .service(
                        scope("/password")
                            .service(make_password_reset_token)
                            .service(revoke_password_reset_token)
                            .service(force_change_password)
                    )
                    .service(
                        scope("/statistics")
                            .service(get_statistics)
                    )
                    .service(
                        scope("/user")
                            .service(get_all_users)
                            .service(get_user_by_id)
                            .service(add_user_badge)
                            .service(remove_user_badge)
                            .service(disable_user)
                            .service(enable_user)
                            .service(export_user)
                    )
            )
            .service(version)
            .service(app_update)
    }).bind(("0.0.0.0", port))?.run().await
}