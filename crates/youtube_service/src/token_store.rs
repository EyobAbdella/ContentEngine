use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

use crate::config::YoutubeConfig;
use crate::error::AppError;

/// Stored OAuth2 token data for an authenticated YouTube / Google account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToken {
    /// Google OAuth2 access token (short-lived, ~1 hour)
    pub access_token: String,
    /// Google OAuth2 refresh token (long-lived, survives access token expiry)
    pub refresh_token: String,
    /// YouTube channel ID
    pub channel_id: String,
    /// YouTube channel title (display name)
    pub channel_title: String,
    /// When the token was last refreshed (Unix timestamp seconds)
    pub updated_at: u64,
    /// Access token lifetime in seconds (typically 3600)
    pub expires_in: u64,
}

#[derive(Clone)]
pub struct TokenStore {
    pool: SqlitePool,
}

impl TokenStore {
    /// Create a new token store backed by a SQLite database.
    /// Automatically runs migrations to create the required table.
    pub async fn new(db_url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(db_url)
            .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS youtube_users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                channel_id TEXT UNIQUE NOT NULL,
                channel_title TEXT NOT NULL,
                access_token TEXT NOT NULL,
                refresh_token TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                expires_in INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    /// Save or update a token for a YouTube channel.
    pub async fn save_token(&self, token: &StoredToken) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO youtube_users (channel_id, channel_title, access_token, refresh_token, updated_at, expires_in)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(channel_id) DO UPDATE SET
                channel_title = excluded.channel_title,
                access_token  = excluded.access_token,
                refresh_token = excluded.refresh_token,
                updated_at    = excluded.updated_at,
                expires_in    = excluded.expires_in",
        )
        .bind(&token.channel_id)
        .bind(&token.channel_title)
        .bind(&token.access_token)
        .bind(&token.refresh_token)
        .bind(token.updated_at as i64)
        .bind(token.expires_in as i64)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Retrieve a stored token by YouTube channel ID.
    pub async fn get_token(&self, channel_id: &str) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT channel_id, channel_title, access_token, refresh_token, updated_at, expires_in
             FROM youtube_users WHERE channel_id = ?",
        )
        .bind(channel_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            channel_id: r.0,
            channel_title: r.1,
            access_token: r.2,
            refresh_token: r.3,
            updated_at: r.4 as u64,
            expires_in: r.5 as u64,
        }))
    }

    /// Retrieve the first stored token (convenience for single-user setups).
    pub async fn get_default_token(&self) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT channel_id, channel_title, access_token, refresh_token, updated_at, expires_in
             FROM youtube_users ORDER BY updated_at DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            channel_id: r.0,
            channel_title: r.1,
            access_token: r.2,
            refresh_token: r.3,
            updated_at: r.4 as u64,
            expires_in: r.5 as u64,
        }))
    }

    /// List all connected YouTube channels.
    pub async fn list_channels(&self) -> Result<Vec<StoredToken>, sqlx::Error> {
        let rows: Vec<(String, String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT channel_id, channel_title, access_token, refresh_token, updated_at, expires_in
             FROM youtube_users ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| StoredToken {
                channel_id: r.0,
                channel_title: r.1,
                access_token: r.2,
                refresh_token: r.3,
                updated_at: r.4 as u64,
                expires_in: r.5 as u64,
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
    // Consider expired if less than 5 minutes of validity remain
    (token.updated_at + token.expires_in) < now + 300
}

/// Refresh an expired access token using the stored refresh token.
///
/// Updates both the in-memory token struct and the database row.
pub async fn refresh_access_token(
    token: &StoredToken,
    config: &YoutubeConfig,
    store: &TokenStore,
) -> Result<StoredToken, AppError> {
    let client = reqwest::Client::new();

    tracing::info!(
        "Refreshing access token for channel {}...",
        token.channel_id
    );

    let params = [
        ("client_id", config.client_id.as_str()),
        ("client_secret", config.client_secret.as_str()),
        ("refresh_token", token.refresh_token.as_str()),
        ("grant_type", "refresh_token"),
    ];
    let form_body = serde_urlencoded::to_string(&params)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let resp = client
        .post("https://oauth2.googleapis.com/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| AppError::Auth(format!("Token refresh request failed: {e}")))?;

    let body = resp
        .text()
        .await
        .map_err(|e| AppError::Auth(format!("Failed to read refresh response: {e}")))?;

    tracing::debug!("Token refresh response: {}", body);

    #[derive(Deserialize)]
    struct RefreshResponse {
        access_token: String,
        expires_in: Option<u64>,
    }

    let parsed: RefreshResponse = serde_json::from_str(&body)
        .map_err(|e| AppError::Auth(format!("Failed to parse refresh response: {e} — body: {body}")))?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let refreshed = StoredToken {
        access_token: parsed.access_token,
        refresh_token: token.refresh_token.clone(),
        channel_id: token.channel_id.clone(),
        channel_title: token.channel_title.clone(),
        updated_at: now,
        expires_in: parsed.expires_in.unwrap_or(3600),
    };

    store.save_token(&refreshed).await.map_err(|e| {
        AppError::Database(format!("Failed to save refreshed token: {e}"))
    })?;

    tracing::info!(
        "Successfully refreshed access token for channel {}",
        refreshed.channel_id
    );

    Ok(refreshed)
}

/// Get a valid (non-expired) access token for a channel, auto-refreshing if needed.
///
/// This is the main entry point for any code that needs an access token.
pub async fn get_valid_token(
    channel_id: Option<&str>,
    config: &YoutubeConfig,
    store: &TokenStore,
) -> Result<StoredToken, AppError> {
    let token = if let Some(id) = channel_id {
        store.get_token(id).await?.ok_or_else(|| {
            AppError::Auth(format!("No stored token for channel {id}. Visit /auth/youtube to connect."))
        })?
    } else {
        store.get_default_token().await?.ok_or_else(|| {
            AppError::Auth("No YouTube accounts connected. Visit /auth/youtube to connect.".to_string())
        })?
    };

    if is_token_expired(&token) {
        tracing::info!("Token for channel {} has expired, refreshing...", token.channel_id);
        refresh_access_token(&token, config, store).await
    } else {
        Ok(token)
    }
}
