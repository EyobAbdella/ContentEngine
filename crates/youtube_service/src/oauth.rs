use crate::config::YoutubeConfig;
use crate::error::AppError;
use crate::token_store::StoredToken;
use serde::Deserialize;

// ─── OAuth Response Types ─────────────────────────────────────

#[derive(Debug, Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    token_type: Option<String>,
    #[allow(dead_code)]
    scope: Option<String>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct GoogleUserInfo {
    name: Option<String>,
    #[allow(dead_code)]
    picture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct YouTubeChannelListResponse {
    items: Option<Vec<YouTubeChannelItem>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct YouTubeChannelItem {
    id: String,
    snippet: Option<YouTubeChannelSnippet>,
}

#[derive(Debug, Deserialize)]
struct YouTubeChannelSnippet {
    title: Option<String>,
}

// ─── OAuth Flow ───────────────────────────────────────────────

/// Exchange the Google OAuth2 authorization code for tokens and resolve the YouTube channel.
///
/// Flow:
/// 1. Exchange `code` at `https://oauth2.googleapis.com/token` → access + refresh tokens
/// 2. Call YouTube Data API `channels.list?mine=true` to resolve the channel ID & title
/// 3. Persist the token to the database
pub async fn exchange_code_for_token(
    code: &str,
    config: &YoutubeConfig,
    token_store: &crate::token_store::TokenStore,
) -> Result<StoredToken, AppError> {
    let client = reqwest::Client::new();

    // ── Step 1: Exchange code for access + refresh token ──
    tracing::info!("Exchanging authorization code for Google tokens...");

    let params = [
        ("code", code),
        ("client_id", &config.client_id),
        ("client_secret", &config.client_secret),
        ("redirect_uri", &config.redirect_uri),
        ("grant_type", &"authorization_code".to_string()),
    ];
    let form_body = serde_urlencoded::to_string(&params)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let resp = client
        .post("https://oauth2.googleapis.com/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| AppError::Auth(format!("Token exchange request failed: {e}")))?;

    let body = resp
        .text()
        .await
        .map_err(|e| AppError::Auth(format!("Failed to read token response: {e}")))?;

    tracing::debug!("Token exchange response: {}", body);

    let token_resp: GoogleTokenResponse = serde_json::from_str(&body)
        .map_err(|e| AppError::Auth(format!("Failed to parse token response: {e} — body: {body}")))?;

    let refresh_token = token_resp.refresh_token.ok_or_else(|| {
        AppError::Auth(
            "No refresh token received. Make sure prompt=consent and access_type=offline \
             are set in the OAuth URL."
                .to_string(),
        )
    })?;

    tracing::info!(
        "Received tokens (type={:?}, expires_in={:?})",
        token_resp.token_type,
        token_resp.expires_in
    );

    // ── Step 2: Resolve YouTube channel ──
    tracing::info!("Resolving YouTube channel for authenticated user...");

    let channel_resp = client
        .get("https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true")
        .bearer_auth(&token_resp.access_token)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Channel list request failed: {e}")))?;

    let channel_body = channel_resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read channel response: {e}")))?;

    tracing::debug!("Channel list response: {}", channel_body);

    let channels: YouTubeChannelListResponse = serde_json::from_str(&channel_body)
        .map_err(|e| {
            AppError::YouTubeApi(format!(
                "Failed to parse channel response: {e} — body: {channel_body}"
            ))
        })?;

    let channel = channels
        .items
        .as_ref()
        .and_then(|items| items.first())
        .ok_or_else(|| {
            AppError::YouTubeApi(
                "No YouTube channel found for this Google account. \
                 The user must have a YouTube channel."
                    .to_string(),
            )
        })?;

    let channel_id = channel.id.clone();
    let channel_title = channel
        .snippet
        .as_ref()
        .and_then(|s| s.title.clone())
        .unwrap_or_else(|| channel_id.clone());

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let stored = StoredToken {
        access_token: token_resp.access_token,
        refresh_token,
        channel_id: channel_id.clone(),
        channel_title,
        updated_at: now,
        expires_in: token_resp.expires_in.unwrap_or(3600),
    };

    token_store.save_token(&stored).await.map_err(|e| {
        AppError::Database(format!("Failed to save token to database: {e}"))
    })?;

    tracing::info!(
        "Successfully authenticated YouTube channel: {} ({})",
        stored.channel_title,
        stored.channel_id
    );

    Ok(stored)
}
