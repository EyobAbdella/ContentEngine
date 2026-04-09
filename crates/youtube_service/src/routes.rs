use axum::{
    Json,
    extract::{Query, State, Multipart},
    response::Redirect,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::config::YoutubeConfig;
use crate::error::AppError;
use crate::oauth;
use crate::token_store;
use crate::youtube_api;

/// Shared application state.
pub struct AppState {
    pub config: YoutubeConfig,
    pub token_store: token_store::TokenStore,
}

// ─── Request / Response Types ─────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackParams {
    pub code: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AuthStatusParams {
    pub channel_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthStatusResponse {
    pub authenticated: bool,
    pub channel_id: Option<String>,
    pub channel_title: Option<String>,
    pub token_valid: bool,
}

#[derive(Debug, Serialize)]
pub struct UploadResponse {
    pub success: bool,
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListVideosParams {
    pub channel_id: Option<String>,
    pub max_results: Option<u32>,
    pub page_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateVideoRequest {
    pub video_id: String,
    pub channel_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct AnalyticsParams {
    pub channel_id: Option<String>,
}

// ─── Route Handlers ───────────────────────────────────────────

/// GET /auth/youtube
///
/// Redirects the user to Google's OAuth2 consent screen.
pub async fn auth_redirect(
    State(state): State<Arc<AppState>>,
) -> Redirect {
    let url = state.config.oauth_url();
    tracing::info!("Redirecting to Google OAuth: {}", url);
    Redirect::temporary(&url)
}

/// GET /auth/youtube/callback?code=...
///
/// Handles the OAuth callback from Google.
/// Exchanges the authorization code for tokens and resolves the YouTube channel.
pub async fn auth_callback(
    State(state): State<Arc<AppState>>,
    Query(params): Query<OAuthCallbackParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    if let Some(error) = &params.error {
        tracing::error!("OAuth error: {}", error);
        return Ok(Json(serde_json::json!({
            "success": false,
            "error": error,
        })));
    }

    let code = params.code.as_deref().ok_or_else(|| {
        AppError::Validation("No authorization code received".to_string())
    })?;

    let token = oauth::exchange_code_for_token(code, &state.config, &state.token_store).await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "channel_id": token.channel_id,
        "channel_title": token.channel_title,
        "message": "YouTube channel connected successfully! You can now upload videos.",
    })))
}

/// GET /auth/youtube/status?channel_id=...
///
/// Check if there's a valid stored token.
pub async fn auth_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AuthStatusParams>,
) -> Json<AuthStatusResponse> {
    let token_res = if let Some(id) = &params.channel_id {
        state.token_store.get_token(id).await.unwrap_or(None)
    } else {
        state.token_store.get_default_token().await.unwrap_or(None)
    };

    match token_res {
        Some(token) => {
            let valid = !token_store::is_token_expired(&token);
            Json(AuthStatusResponse {
                authenticated: true,
                channel_id: Some(token.channel_id),
                channel_title: Some(token.channel_title),
                token_valid: valid,
            })
        }
        None => Json(AuthStatusResponse {
            authenticated: false,
            channel_id: None,
            channel_title: None,
            token_valid: false,
        }),
    }
}

/// GET /youtube/channels
///
/// List all connected YouTube channels.
pub async fn list_channels(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let channels = state.token_store.list_channels().await?;
    let list: Vec<serde_json::Value> = channels
        .iter()
        .map(|t| {
            serde_json::json!({
                "channel_id": t.channel_id,
                "channel_title": t.channel_title,
                "token_valid": !token_store::is_token_expired(t),
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "success": true,
        "channels": list,
    })))
}

/// POST /youtube/upload
///
/// Upload a video to YouTube.
///
/// Accepts `multipart/form-data`:
/// - `video` (file): the video file (MP4, MOV, AVI, WMV)
/// - `title` (text, required): Video title
/// - `description` (text, optional): Video description
/// - `privacy` (text, optional): "private", "unlisted", or "public" (default: "private")
/// - `tags` (text, optional): Comma-separated tags
/// - `channel_id` (text, optional): Which channel to upload to
pub async fn upload_video(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, AppError> {
    let mut title = None;
    let mut description = None;
    let mut privacy = "private".to_string();
    let mut tags: Option<Vec<String>> = None;
    let mut channel_id = None;
    let mut video_temp_path: Option<String> = None;

    // Ensure uploads directory exists
    std::fs::create_dir_all("./uploads").ok();

    // Parse multipart fields — stream video to disk instead of holding in memory
    while let Ok(Some(mut field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();

        match name.as_str() {
            "video" => {
                let filename = format!("{}.mp4", uuid::Uuid::new_v4());
                let filepath = format!("./uploads/{}", filename);

                match tokio::fs::File::create(&filepath).await {
                    Ok(mut file) => {
                        use tokio::io::AsyncWriteExt;
                        let mut total_bytes: u64 = 0;
                        let mut write_error = false;

                        loop {
                            match field.chunk().await {
                                Ok(Some(chunk)) => {
                                    total_bytes += chunk.len() as u64;
                                    if let Err(e) = file.write_all(&chunk).await {
                                        tracing::error!("Error writing video chunk to disk: {}", e);
                                        write_error = true;
                                        break;
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => {
                                    tracing::error!("Error reading video chunk from multipart stream: {}", e);
                                    write_error = true;
                                    break;
                                }
                            }
                        }

                        if !write_error && total_bytes > 0 {
                            if let Err(e) = file.flush().await {
                                tracing::error!("Error flushing video file: {}", e);
                            } else {
                                tracing::info!("Successfully streamed video to disk: {} bytes", total_bytes);
                                video_temp_path = Some(filepath);
                            }
                        } else if total_bytes == 0 {
                            tracing::error!("Video field was empty (0 bytes received)");
                            let _ = tokio::fs::remove_file(&filepath).await;
                        }
                    }
                    Err(e) => tracing::error!("Failed to create upload file {}: {}", filepath, e),
                }
            }
            "title" => {
                if let Ok(text) = field.text().await {
                    title = Some(text);
                }
            }
            "description" => {
                if let Ok(text) = field.text().await {
                    description = Some(text);
                }
            }
            "privacy" => {
                if let Ok(text) = field.text().await {
                    privacy = text;
                }
            }
            "tags" => {
                if let Ok(text) = field.text().await {
                    tags = Some(text.split(',').map(|s| s.trim().to_string()).collect());
                }
            }
            "channel_id" => {
                if let Ok(text) = field.text().await {
                    channel_id = Some(text);
                }
            }
            _ => {}
        }
    }

    // Read saved video from disk
    let video_path = video_temp_path.ok_or_else(|| {
        AppError::Validation("No video file uploaded in the `video` field".to_string())
    })?;

    let video_data = tokio::fs::read(&video_path).await.map_err(|e| {
        AppError::Validation(format!("Failed to read uploaded video from disk: {}", e))
    })?;

    let title = title.ok_or_else(|| {
        AppError::Validation("Missing required `title` field".to_string())
    })?;

    let description = description.unwrap_or_default();

    // Validate privacy value
    if !["private", "unlisted", "public"].contains(&privacy.as_str()) {
        return Err(AppError::Validation(format!(
            "Invalid privacy value '{}'. Must be 'private', 'unlisted', or 'public'.",
            privacy
        )));
    }

    // Get a valid token (auto-refreshes if expired)
    let token = token_store::get_valid_token(
        channel_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    tracing::info!(
        "Uploading video \"{}\" ({} bytes) to channel {}",
        title,
        video_data.len(),
        token.channel_id
    );

    // Upload via YouTube API
    let video = youtube_api::upload_video(
        &token.access_token,
        video_data,
        &title,
        &description,
        &privacy,
        tags,
    )
    .await;

    // Clean up temp file
    let _ = tokio::fs::remove_file(&video_path).await;

    let video = video?;

    Ok(Json(UploadResponse {
        success: true,
        video_id: video.id,
        title: video.snippet.and_then(|s| s.title),
        error: None,
    }))
}

/// GET /youtube/videos?channel_id=...&max_results=10&page_token=...
///
/// List videos for the authenticated channel.
pub async fn list_videos(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListVideosParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = token_store::get_valid_token(
        params.channel_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    let max_results = params.max_results.unwrap_or(10).min(50);
    let result = youtube_api::list_my_videos(
        &token.access_token,
        max_results,
        params.page_token.as_deref(),
    )
    .await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "videos": result.items,
        "next_page_token": result.next_page_token,
        "page_info": result.page_info,
    })))
}

/// PUT /youtube/videos
///
/// Update video metadata (title, description, tags).
pub async fn update_video(
    State(state): State<Arc<AppState>>,
    Json(req): Json<UpdateVideoRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    if req.title.is_none() && req.description.is_none() && req.tags.is_none() {
        return Err(AppError::Validation(
            "At least one of title, description, or tags must be provided".to_string(),
        ));
    }

    let token = token_store::get_valid_token(
        req.channel_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    let video = youtube_api::update_video_metadata(
        &token.access_token,
        &req.video_id,
        req.title.as_deref(),
        req.description.as_deref(),
        req.tags,
    )
    .await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "video_id": video.id,
        "title": video.snippet.and_then(|s| s.title),
    })))
}

/// GET /youtube/analytics?channel_id=...
///
/// Get basic channel analytics (view count, subscriber count, video count).
pub async fn channel_analytics(
    State(state): State<Arc<AppState>>,
    Query(params): Query<AnalyticsParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = token_store::get_valid_token(
        params.channel_id.as_deref(),
        &state.config,
        &state.token_store,
    )
    .await?;

    let channel = youtube_api::get_channel_analytics(&token.access_token).await?;

    Ok(Json(serde_json::json!({
        "success": true,
        "channel": {
            "id": channel.id,
            "title": channel.snippet.as_ref().and_then(|s| s.title.as_deref()),
            "description": channel.snippet.as_ref().and_then(|s| s.description.as_deref()),
            "statistics": {
                "view_count": channel.statistics.as_ref().and_then(|s| s.view_count.as_deref()),
                "subscriber_count": channel.statistics.as_ref().and_then(|s| s.subscriber_count.as_deref()),
                "video_count": channel.statistics.as_ref().and_then(|s| s.video_count.as_deref()),
            }
        }
    })))
}
