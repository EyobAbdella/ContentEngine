use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

/// Stored token data for an authenticated Instagram Business account
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToken {
    /// Facebook User access token (long-lived, 60 days)
    pub access_token: String,
    /// Instagram Business Account ID
    pub ig_user_id: String,
    /// Instagram username (for display)
    pub ig_username: String,
    /// Facebook Page ID linked to the Instagram account
    pub page_id: String,
    /// When the token was stored (Unix timestamp)
    pub created_at: u64,
    /// Token expiry in seconds from creation
    pub expires_in: u64,
}

#[derive(Clone)]
pub struct TokenStore {
    pool: SqlitePool,
}

impl TokenStore {
    pub async fn new(db_url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(db_url)
            .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS instagram_users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ig_user_id TEXT UNIQUE NOT NULL,
                ig_username TEXT NOT NULL,
                access_token TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_in INTEGER NOT NULL
            )"
        )
        .execute(&pool)
        .await?;

        Ok(Self { pool })
    }

    pub async fn save_token(&self, token: &StoredToken) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO instagram_users (ig_user_id, ig_username, access_token, created_at, expires_in) 
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(ig_user_id) DO UPDATE SET 
             ig_username=excluded.ig_username,
             access_token=excluded.access_token,
             created_at=excluded.created_at,
             expires_in=excluded.expires_in"
        )
        .bind(&token.ig_user_id)
        .bind(&token.ig_username)
        .bind(&token.access_token)
        .bind(token.created_at as i64)
        .bind(token.expires_in as i64)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_token(&self, ig_user_id: &str) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT ig_user_id, ig_username, access_token, created_at, expires_in 
             FROM instagram_users WHERE ig_user_id = ?"
        )
        .bind(ig_user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            ig_user_id: r.0,
            ig_username: r.1,
            access_token: r.2,
            created_at: r.3 as u64,
            expires_in: r.4 as u64,
            page_id: "DIRECT_IG_LOGIN".to_string(),
        }))
    }

    pub async fn get_default_token(&self) -> Result<Option<StoredToken>, sqlx::Error> {
        let row: Option<(String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT ig_user_id, ig_username, access_token, created_at, expires_in 
             FROM instagram_users LIMIT 1"
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| StoredToken {
            ig_user_id: r.0,
            ig_username: r.1,
            access_token: r.2,
            created_at: r.3 as u64,
            expires_in: r.4 as u64,
            page_id: "DIRECT_IG_LOGIN".to_string(),
        }))
    }
}

/// Check if a token is still valid (has at least 1 hour before expiration)
pub fn is_token_valid(token: &StoredToken) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    (token.created_at + token.expires_in) > now + 3600
}
