use axum::{
    Json,
    extract::{Query, State, Multipart},
    response::Redirect,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::InstagramConfig;
use crate::instagram_api;
use crate::oauth;
use crate::token_store;

/// Shared application state
pub struct AppState {
    pub config: InstagramConfig,
    pub token_store: crate::token_store::TokenStore,
}

// ─── Request / Response Types ─────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackParams {
    pub code: Option<String>,
    pub error: Option<String>,
    pub error_reason: Option<String>,
    pub error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuthStatusParams {
    pub ig_user_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub ig_username: Option<String>,
    pub ig_user_id: Option<String>,
    pub token_valid: bool,
}

#[derive(Debug, Deserialize)]
pub struct PublishReelRequest {
    /// Publicly accessible URL to the video file (MP4/MOV)
    pub video_url: String,
    /// Which user to post as (default: first user found)
    pub ig_user_id: Option<String>,
    /// Caption for the reel (optional)
    pub caption: Option<String>,
    /// Whether to also share the reel to the main feed (default: true)
    pub share_to_feed: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct PublishReelResponse {
    pub success: bool,
    pub media_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ContainerStatusParams {
    pub container_id: String,
    pub ig_user_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ContainerStatusResponse {
    pub container_id: String,
    pub status: String,
}

// ─── Route Handlers ───────────────────────────────────────────

/// GET /auth/instagram
///
/// Redirects the user to Facebook's OAuth consent screen.
/// The user will log in with Facebook and grant permissions for
/// Instagram content publishing.
pub async fn auth_redirect(
    State(state): State<Arc<AppState>>,
) -> Redirect {
    let url = state.config.oauth_url();
    tracing::info!("Redirecting to OAuth: {}", url);
    Redirect::temporary(&url)
}

/// GET /auth/instagram/callback?code=...
///
/// Handles the OAuth callback from Facebook.
/// Exchanges the authorization code for access tokens and resolves
/// the Instagram Business Account ID.
pub async fn auth_callback(
    State(state): State<Arc<AppState>>,
    Query(params): Query<OAuthCallbackParams>,
) -> Json<serde_json::Value> {
    // Check for OAuth errors
    if let Some(error) = &params.error {
        let desc = params
            .error_description
            .as_deref()
            .unwrap_or("Unknown error");
        tracing::error!("OAuth error: {} — {}", error, desc);
        return Json(serde_json::json!({
            "success": false,
            "error": error,
            "error_description": desc
        }));
    }

    let code = match &params.code {
        Some(c) => c,
        None => {
            return Json(serde_json::json!({
                "success": false,
                "error": "No authorization code received"
            }));
        }
    };

    match oauth::exchange_code_for_token(code, &state.config, &state.token_store).await {
        Ok(token) => Json(serde_json::json!({
            "success": true,
            "ig_username": token.ig_username,
            "ig_user_id": token.ig_user_id,
            "message": "Instagram account connected successfully! You can now publish reels."
        })),
        Err(e) => {
            tracing::error!("Token exchange failed: {}", e);
            Json(serde_json::json!({
                "success": false,
                "error": e
            }))
        }
    }
}

/// GET /auth/instagram/status
///
/// Check if there's a valid stored token. Can optionally specify `?ig_user_id=123`.
pub async fn auth_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AuthStatusParams>,
) -> Json<AuthStatusResponse> {
    let token_res = if let Some(id) = params.ig_user_id {
        state.token_store.get_token(&id).await.unwrap_or(None)
    } else {
        state.token_store.get_default_token().await.unwrap_or(None)
    };

    match token_res {
        Some(token) => {
            let valid = token_store::is_token_valid(&token);
            Json(AuthStatusResponse {
                authenticated: true,
                ig_username: Some(token.ig_username),
                ig_user_id: Some(token.ig_user_id),
                token_valid: valid,
            })
        }
        None => Json(AuthStatusResponse {
            authenticated: false,
            ig_username: None,
            ig_user_id: None,
            token_valid: false,
        }),
    }
}

/// POST /instagram/publish-reel
///
/// Publish a video as an Instagram Reel using a direct file upload.
///
/// Accepts `multipart/form-data`:
/// - `video` (file): the MP4/MOV video file
/// - `caption` (text, optional): The caption
/// - `share_to_feed` (text, optional): "true" or "false"
/// - `ig_user_id` (text, optional): User ID to post for
pub async fn publish_reel(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Json<PublishReelResponse> {
    let mut caption = None;
    let mut share_to_feed = true;
    let mut ig_user_id = None;
    let mut video_filename = None;

    // Ensure uploads directory exists
    std::fs::create_dir_all("./uploads").ok();

    // Parse the multipart payload
    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();

        if name == "video" {
            let file_ext = field.file_name()
                .and_then(|n| n.split('.').last())
                .unwrap_or("mp4");
            
            let filename = format!("{}.{}", uuid::Uuid::new_v4(), file_ext);
            let filepath = format!("./uploads/{}", filename);

            if let Ok(data) = field.bytes().await {
                if std::fs::write(&filepath, data).is_ok() {
                    video_filename = Some(filename);
                }
            }
        } else if name == "caption" {
            if let Ok(text) = field.text().await {
                caption = Some(text);
            }
        } else if name == "share_to_feed" {
            if let Ok(text) = field.text().await {
                share_to_feed = text.to_lowercase() == "true";
            }
        } else if name == "ig_user_id" {
            if let Ok(text) = field.text().await {
                ig_user_id = Some(text);
            }
        }
    }

    // Verify we successfully accepted the video
    let filename = match video_filename {
        Some(f) => f,
        None => {
            return Json(PublishReelResponse {
                success: false,
                media_id: None,
                error: Some("No valid video file uploaded in the `video` field".to_string()),
            });
        }
    };

    let video_url = format!("{}/uploads/{}", state.config.public_url, filename);
    tracing::info!("Saved uploaded video to local disk. Public URL mapping: {}", video_url);

    // Load stored token
    let token_res = if let Some(id) = &ig_user_id {
        state.token_store.get_token(id).await.unwrap_or(None)
    } else {
        state.token_store.get_default_token().await.unwrap_or(None)
    };

    let token = match token_res {
        Some(t) => t,
        None => {
            return Json(PublishReelResponse {
                success: false,
                media_id: None,
                error: Some(
                    "Not authenticated. Visit /auth/instagram to connect your account.".to_string(),
                ),
            });
        }
    };

    // Check token validity
    if !token_store::is_token_valid(&token) {
        return Json(PublishReelResponse {
            success: false,
            media_id: None,
            error: Some(
                "Token expired. Visit /auth/instagram to re-authenticate.".to_string(),
            ),
        });
    }

    // Publish the reel (this blocks while polling for processing)
    let publish_result = instagram_api::publish_reel(
        &token.ig_user_id,
        &token.access_token,
        &video_url,
        caption.as_deref(),
        share_to_feed,
    )
    .await;

    // We can confidently leave the video file cached in `./uploads`, or optionally 
    // cleanup here: std::fs::remove_file(format!("./uploads/{}", filename)).ok();

    match publish_result {
        Ok(media_id) => Json(PublishReelResponse {
            success: true,
            media_id: Some(media_id),
            error: None,
        }),
        Err(e) => {
            tracing::error!("Reel publish failed: {}", e);
            Json(PublishReelResponse {
                success: false,
                media_id: None,
                error: Some(e),
            })
        }
    }
}

/// GET /instagram/container-status?container_id=...
///
/// Check the processing status of a media container.
/// Useful if you want to manually poll instead of waiting for the
/// publish-reel endpoint to complete.
pub async fn container_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ContainerStatusParams>,
) -> Json<ContainerStatusResponse> {
    let token_res = if let Some(id) = &params.ig_user_id {
        state.token_store.get_token(id).await.unwrap_or(None)
    } else {
        state.token_store.get_default_token().await.unwrap_or(None)
    };

    let token = match token_res {
        Some(t) => t,
        None => {
            return Json(ContainerStatusResponse {
                container_id: params.container_id,
                status: "ERROR: Not authenticated".to_string(),
            });
        }
    };

    match instagram_api::check_container_status(&params.container_id, &token.access_token).await {
        Ok(status) => Json(ContainerStatusResponse {
            container_id: params.container_id,
            status,
        }),
        Err(e) => Json(ContainerStatusResponse {
            container_id: params.container_id,
            status: format!("ERROR: {e}"),
        }),
    }
}
