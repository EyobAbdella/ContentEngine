use crate::config::TikTokConfig;
use crate::error::AppError;
use crate::token_store::StoredToken;
use serde::Deserialize;

// ─── OAuth Response Types ─────────────────────────────────────

#[derive(Debug, Deserialize)]
struct TikTokTokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    open_id: Option<String>,
    expires_in: Option<u64>,
    refresh_expires_in: Option<u64>,
    #[allow(dead_code)]
    token_type: Option<String>,
    #[allow(dead_code)]
    scope: Option<String>,
    error: Option<String>,
    #[allow(dead_code)]
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TikTokUserInfoResponse {
    data: Option<TikTokUserData>,
    #[allow(dead_code)]
    error: Option<TikTokErrorResponse>,
}

#[derive(Debug, Deserialize)]
struct TikTokUserData {
    user: Option<TikTokUser>,
}

#[derive(Debug, Deserialize)]
struct TikTokUser {
    display_name: Option<String>,
    #[allow(dead_code)]
    avatar_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TikTokErrorResponse {
    #[allow(dead_code)]
    code: Option<String>,
    #[allow(dead_code)]
    message: Option<String>,
}

// ─── OAuth Flow ───────────────────────────────────────────────

/// Exchange the TikTok OAuth2 authorization code for tokens.
///
/// Flow:
/// 1. POST code to `https://open.tiktokapis.com/v2/oauth/token/` → access + refresh tokens
/// 2. GET user info from `https://open.tiktokapis.com/v2/user/info/` → display name
/// 3. Store the token to the database
pub async fn exchange_code_for_token(
    code: &str,
    code_verifier: &str,
    config: &TikTokConfig,
    token_store: &crate::token_store::TokenStore,
) -> Result<StoredToken, AppError> {
    let client = reqwest::Client::new();

    // ── Step 1: Exchange code for access + refresh token ──
    tracing::info!("Exchanging authorization code for TikTok tokens...");

    let params = [
        ("client_key", config.client_key.as_str()),
        ("client_secret", config.client_secret.as_str()),
        ("code", code),
        ("code_verifier", code_verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", config.redirect_uri.as_str()),
    ];
    let body_str = serde_urlencoded::to_string(&params).unwrap();

    let resp = client
        .post("https://open.tiktokapis.com/v2/oauth/token/")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body_str)
        .send()
        .await
        .map_err(|e| AppError::Auth(format!("Token exchange request failed: {e}")))?;

    let resp_text = resp
        .text()
        .await
        .map_err(|e| AppError::Auth(format!("Failed to read token response: {e}")))?;

    tracing::debug!("Token exchange response: {}", resp_text);

    let token_resp: TikTokTokenResponse = serde_json::from_str(&resp_text)
        .map_err(|e| AppError::Auth(format!("Failed to parse token response: {e} — body: {resp_text}")))?;

    // Check for error
    if let Some(err) = &token_resp.error {
        if err != "ok" && !err.is_empty() {
            return Err(AppError::Auth(format!("TikTok OAuth error: {err}")));
        }
    }

    let access_token = token_resp.access_token.ok_or_else(|| {
        AppError::Auth(format!("No access_token in token response: {resp_text}"))
    })?;

    let refresh_token = token_resp.refresh_token.ok_or_else(|| {
        AppError::Auth("No refresh_token in TikTok token response".to_string())
    })?;

    let open_id = token_resp.open_id.ok_or_else(|| {
        AppError::Auth("No open_id in TikTok token response".to_string())
    })?;

    tracing::info!("Received TikTok tokens for open_id: {}", open_id);

    // ── Step 2: Get user info for display name ──
    tracing::info!("Fetching TikTok user profile...");

    let user_resp = client
        .get("https://open.tiktokapis.com/v2/user/info/?fields=display_name,avatar_url")
        .header("Authorization", format!("Bearer {}", access_token))
        .send()
        .await;

    let display_name = if let Ok(resp) = user_resp {
        if let Ok(text) = resp.text().await {
            if let Ok(info) = serde_json::from_str::<TikTokUserInfoResponse>(&text) {
                info.data
                    .and_then(|d| d.user)
                    .and_then(|u| u.display_name)
                    .unwrap_or_else(|| open_id.clone())
            } else {
                open_id.clone()
            }
        } else {
            open_id.clone()
        }
    } else {
        open_id.clone()
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let stored = StoredToken {
        access_token,
        refresh_token,
        open_id: open_id.clone(),
        display_name,
        updated_at: now,
        expires_in: token_resp.expires_in.unwrap_or(86400),
        refresh_expires_in: token_resp.refresh_expires_in.unwrap_or(31536000),
    };

    token_store.save_token(&stored).await.map_err(|e| {
        AppError::Database(format!("Failed to save token to database: {e}"))
    })?;

    tracing::info!(
        "Successfully authenticated TikTok user: {} ({})",
        stored.display_name,
        stored.open_id
    );

    Ok(stored)
}
