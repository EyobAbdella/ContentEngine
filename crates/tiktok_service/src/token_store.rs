use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

use crate::config::TikTokConfig;
use crate::error::AppError;

/// Stored OAuth2 token data for an authenticated TikTok account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToken {
    /// TikTok OAuth2 access token (short-lived, ~24 hours)
    pub access_token: String,
    /// TikTok OAuth2 refresh token (long-lived, ~365 days)
    pub refresh_token: String,
    /// TikTok open_id (unique user identifier)
    pub open_id: String,
    /// TikTok display name
    pub display_name: String,
    /// When the token was last refreshed (Unix timestamp seconds)
    pub updated_at: u64,
    /// Access token lifetime in seconds (typically 86400 = 24h)
    pub expires_in: u64,
    /// Refresh token expiry in seconds (typically 31536000 = 365 days)
    pub refresh_expires_in: u64,
}

#[derive(Clone)]
pub struct TokenStore {
    pool: SqlitePool,
}

impl TokenStore {
    /// Create a new token store backed by a SQLite database.
    pub async fn new(db_url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(db_url)
            .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS tiktok_users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                open_id TEXT UNIQUE NOT NULL,
                display_name TEXT NOT NULL,
                access_token TEXT NOT NULL,
                refresh_token TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                expires_in INTEGER NOT NULL,
                refresh_expires_in INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    /// Save or update a token for a TikTok user.
    pub async fn save_token(&self, token: &StoredToken) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO tiktok_users (open_id, display_name, access_token, refresh_token, updated_at, expires_in, refresh_expires_in)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(open_id) DO UPDATE SET
                display_name = excluded.display_name,
                access_token  = excluded.access_token,
                refresh_token = excluded.refresh_token,
                updated_at    = excluded.updated_at,
                expires_in    = excluded.expires_in,
                refresh_expires_in = excluded.refresh_expires_in",
        )
        .bind(&token.open_id)
        .bind(&token.display_name)
        .bind(&token.access_token)
        .bind(&token.refresh_token)
        .bind(token.updated_at as i64)
        .bind(token.expires_in as i64)
        .bind(token.refresh_expires_in as i64)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Retrieve a stored token by TikTok open_id.
    pub async fn get_token(&self, open_id: &str) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT open_id, display_name, access_token, refresh_token, updated_at, expires_in, refresh_expires_in
             FROM tiktok_users WHERE open_id = ?",
        )
        .bind(open_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            open_id: r.0,
            display_name: r.1,
            access_token: r.2,
            refresh_token: r.3,
            updated_at: r.4 as u64,
            expires_in: r.5 as u64,
            refresh_expires_in: r.6 as u64,
        }))
    }

    /// Retrieve the first stored token (convenience for single-user setups).
    pub async fn get_default_token(&self) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT open_id, display_name, access_token, refresh_token, updated_at, expires_in, refresh_expires_in
             FROM tiktok_users ORDER BY updated_at DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            open_id: r.0,
            display_name: r.1,
            access_token: r.2,
            refresh_token: r.3,
            updated_at: r.4 as u64,
            expires_in: r.5 as u64,
            refresh_expires_in: r.6 as u64,
        }))
    }

    /// List all connected TikTok accounts.
    pub async fn list_users(&self) -> Result<Vec<StoredToken>, sqlx::Error> {
        let rows: Vec<(String, String, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT open_id, display_name, access_token, refresh_token, updated_at, expires_in, refresh_expires_in
             FROM tiktok_users ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| StoredToken {
                open_id: r.0,
                display_name: r.1,
                access_token: r.2,
                refresh_token: r.3,
                updated_at: r.4 as u64,
                expires_in: r.5 as u64,
                refresh_expires_in: r.6 as u64,
            })
            .collect())
    }
}

/// Check if an access token has expired (or will expire within 5 minutes).
pub fn is_token_expired(token: &StoredToken) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    (token.updated_at + token.expires_in) < now + 300
}

/// Refresh an expired access token using the stored refresh token.
///
/// TikTok refresh tokens last ~365 days. Access tokens last ~24 hours.
pub async fn refresh_access_token(
    token: &StoredToken,
    config: &TikTokConfig,
    store: &TokenStore,
) -> Result<StoredToken, AppError> {
    let client = reqwest::Client::new();

    tracing::info!(
        "Refreshing access token for TikTok user {}...",
        token.open_id
    );

    let params = [
        ("client_key", config.client_key.as_str()),
        ("client_secret", config.client_secret.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", token.refresh_token.as_str()),
    ];
    let body_str = serde_urlencoded::to_string(&params).unwrap();

    let resp = client
        .post("https://open.tiktokapis.com/v2/oauth/token/")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body_str)
        .send()
        .await
        .map_err(|e| AppError::Auth(format!("Token refresh request failed: {e}")))?;

    let resp_body = resp
        .text()
        .await
        .map_err(|e| AppError::Auth(format!("Failed to read refresh response: {e}")))?;

    tracing::debug!("Token refresh response: {}", resp_body);

    #[derive(Deserialize)]
    struct RefreshResponse {
        access_token: Option<String>,
        refresh_token: Option<String>,
        expires_in: Option<u64>,
        refresh_expires_in: Option<u64>,
        open_id: Option<String>,
        error: Option<String>,
        #[allow(dead_code)]
        error_description: Option<String>,
    }

    let parsed: RefreshResponse = serde_json::from_str(&resp_body)
        .map_err(|e| AppError::Auth(format!("Failed to parse refresh response: {e} — body: {resp_body}")))?;

    if let Some(err) = &parsed.error {
        if err != "ok" && !err.is_empty() {
            return Err(AppError::Auth(format!("TikTok token refresh error: {err}")));
        }
    }

    let access_token = parsed.access_token.ok_or_else(|| {
        AppError::Auth(format!("No access_token in refresh response: {resp_body}"))
    })?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let refreshed = StoredToken {
        access_token,
        refresh_token: parsed.refresh_token.unwrap_or_else(|| token.refresh_token.clone()),
        open_id: parsed.open_id.unwrap_or_else(|| token.open_id.clone()),
        display_name: token.display_name.clone(),
        updated_at: now,
        expires_in: parsed.expires_in.unwrap_or(86400),
        refresh_expires_in: parsed.refresh_expires_in.unwrap_or(31536000),
    };

    store.save_token(&refreshed).await.map_err(|e| {
        AppError::Database(format!("Failed to save refreshed token: {e}"))
    })?;

    tracing::info!(
        "Successfully refreshed access token for TikTok user {}",
        refreshed.open_id
    );

    Ok(refreshed)
}

/// Get a valid (non-expired) access token, auto-refreshing if needed.
pub async fn get_valid_token(
    open_id: Option<&str>,
    config: &TikTokConfig,
    store: &TokenStore,
) -> Result<StoredToken, AppError> {
    let token = if let Some(id) = open_id {
        store.get_token(id).await?.ok_or_else(|| {
            AppError::Auth(format!("No stored token for TikTok user {id}. Visit /auth/tiktok to connect."))
        })?
    } else {
        store.get_default_token().await?.ok_or_else(|| {
            AppError::Auth("No TikTok accounts connected. Visit /auth/tiktok to connect.".to_string())
        })?
    };

    if is_token_expired(&token) {
        tracing::info!("Token for TikTok user {} has expired, refreshing...", token.open_id);
        refresh_access_token(&token, config, store).await
    } else {
        Ok(token)
    }
}
