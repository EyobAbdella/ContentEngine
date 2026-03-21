use axum::{
    Json,
    extract::{Query, State, Multipart},
    response::Redirect,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::TikTokConfig;
use crate::error::AppError;
use crate::oauth;
use crate::tiktok_api;
use crate::token_store;

/// Shared application state.
pub struct AppState {
    pub config: TikTokConfig,
    pub token_store: token_store::TokenStore,
    pub pkce_store: Arc<std::sync::Mutex<std::collections::HashMap<String, String>>>,
}

// ─── Request / Response Types ─────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackParams {
    pub code: Option<String>,
    pub error: Option<String>,
    #[allow(dead_code)]
    pub state: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuthStatusParams {
    pub open_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub open_id: Option<String>,
    pub display_name: Option<String>,
    pub token_valid: bool,
}

#[derive(Debug, Serialize)]
pub struct UploadResponse {
    pub success: bool,
    pub publish_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListVideosParams {
    pub open_id: Option<String>,
    pub max_count: Option<u32>,
    pub cursor: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PublishStatusParams {
    pub publish_id: String,
    pub open_id: Option<String>,
}

// ─── Route Handlers ───────────────────────────────────────────

/// GET /auth/tiktok
///
/// Redirects the user to TikTok's OAuth2 consent screen.
pub async fn auth_redirect(
    State(state): State<Arc<AppState>>,
) -> Redirect {
    let csrf_state = uuid::Uuid::new_v4().to_string();
    let (url, verifier) = state.config.oauth_url(&csrf_state);
    
    // Store the verifier keyed by state
    if let Ok(mut store) = state.pkce_store.lock() {
        store.insert(csrf_state, verifier);
    }
    
    tracing::info!("Redirecting to TikTok OAuth: {}", url);
    Redirect::temporary(&url)
}

/// GET /auth/tiktok/callback?code=...
///
/// Handles the OAuth callback from TikTok.
pub async fn auth_callback(
    State(state): State<Arc<AppState>>,
    Query(params): Query<OAuthCallbackParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    if let Some(error) = &params.error {
        tracing::error!("TikTok OAuth error: {}", error);
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": error,
        })));
    }

    let code = params.code.as_deref().ok_or_else(|| {
        AppError::Validation("No authorization code received".to_string())
    })?;

    let csrf_state = params.state.as_deref().unwrap_or("");
    let code_verifier = {
        let mut store = state.pkce_store.lock().unwrap();
        store.remove(csrf_state).unwrap_or_default()
    };

    if code_verifier.is_empty() {
        return Err(AppError::Auth("Missing state or PKCE code_verifier expired".to_string()));
    }

    let token = oauth::exchange_code_for_token(code, &code_verifier, &state.config, &state.token_store).await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "open_id": token.open_id,
        "display_name": token.display_name,
        "message": "TikTok account connected successfully! You can now upload videos.",
    })))
}

/// GET /auth/tiktok/status?open_id=...
///
/// Check if there's a valid stored token.
pub async fn auth_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AuthStatusParams>,
) -> Json<AuthStatusResponse> {
    let token_res = if let Some(id) = &params.open_id {
        state.token_store.get_token(id).await.unwrap_or(None)
    } else {
        state.token_store.get_default_token().await.unwrap_or(None)
    };

    match token_res {
        Some(token) => {
            let valid = !token_store::is_token_expired(&token);
            Json(AuthStatusResponse {
                authenticated: true,
                open_id: Some(token.open_id),
                display_name: Some(token.display_name),
                token_valid: valid,
            })
        }
        None => Json(AuthStatusResponse {
            authenticated: false,
            open_id: None,
            display_name: None,
            token_valid: false,
        }),
    }
}

/// GET /tiktok/accounts
///
/// List all connected TikTok accounts.
pub async fn list_accounts(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let users = state.token_store.list_users().await?;
    let list: Vec<serde_json::Value> = users
        .iter()
        .map(|t| {
            serde_json::json!({
                "open_id": t.open_id,
                "display_name": t.display_name,
                "token_valid": !token_store::is_token_expired(t),
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "success": true,
        "accounts": list,
    })))
}

/// POST /tiktok/upload
///
/// Upload a video to TikTok.
///
/// Accepts `multipart/form-data`:
/// - `video` (file): The video file (MP4)
/// - `title` (text, required): Video title/description
/// - `open_id` (text, optional): Which TikTok account to post as
/// - `disable_comment` (text, optional): "true" or "false" (default: false)
/// - `disable_duet` (text, optional): "true" or "false" (default: false)
/// - `disable_stitch` (text, optional): "true" or "false" (default: false)
pub async fn upload_video(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, AppError> {
    let mut title = None;
    let mut open_id = None;
    let mut disable_comment = false;
    let mut disable_duet = false;
    let mut disable_stitch = false;
    let mut video_bytes: Option<Vec<u8>> = None;

    // Parse multipart fields
    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();

        match name.as_str() {
            "video" => {
                if let Ok(data) = field.bytes().await {
                    video_bytes = Some(data.to_vec());
                }
            }
            "title" => {
                if let Ok(text) = field.text().await {
                    title = Some(text);
                }
            }
            "open_id" => {
                if let Ok(text) = field.text().await {
                    open_id = Some(text);
                }
            }
            "disable_comment" => {
                if let Ok(text) = field.text().await {
                    disable_comment = text.to_lowercase() == "true";
                }
            }
            "disable_duet" => {
                if let Ok(text) = field.text().await {
                    disable_duet = text.to_lowercase() == "true";
                }
            }
            "disable_stitch" => {
                if let Ok(text) = field.text().await {
                    disable_stitch = text.to_lowercase() == "true";
                }
            }
            _ => {}
        }
    }

    // Validate required fields
    let video_data = video_bytes.ok_or_else(|| {
        AppError::Validation("No video file uploaded in the `video` field".to_string())
    })?;

    let title = title.ok_or_else(|| {
        AppError::Validation("Missing required `title` field".to_string())
    })?;

    // Get a valid token (auto-refreshes if expired)
    let token = token_store::get_valid_token(
        open_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    tracing::info!(
        "Uploading video \"{}\" ({} bytes) to TikTok user {}",
        title,
        video_data.len(),
        token.open_id
    );

    // Upload via TikTok API
    let publish_id = tiktok_api::upload_video(
        &token.access_token,
        video_data,
        &title,
        disable_comment,
        disable_duet,
        disable_stitch,
    )
    .await?;

    Ok(Json(UploadResponse {
        success: true,
        publish_id: Some(publish_id),
        error: None,
    }))
}

/// GET /tiktok/publish-status?publish_id=...&open_id=...
///
/// Check the status of a video publish.
pub async fn publish_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PublishStatusParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = token_store::get_valid_token(
        params.open_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    let status = tiktok_api::check_publish_status(&token.access_token, &params.publish_id).await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "publish_id": params.publish_id,
        "status": status.status,
        "video_id": status.video_id,
    })))
}

/// GET /tiktok/videos?open_id=...&max_count=10&cursor=...
///
/// List videos for the authenticated TikTok user.
pub async fn list_videos(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListVideosParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = token_store::get_valid_token(
        params.open_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    let max_count = params.max_count.unwrap_or(10).min(20); // TikTok max is 20
    let result = tiktok_api::list_videos(
        &token.access_token,
        max_count,
        params.cursor,
    )
    .await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "videos": result.videos,
        "cursor": result.cursor,
        "has_more": result.has_more,
    })))
}
