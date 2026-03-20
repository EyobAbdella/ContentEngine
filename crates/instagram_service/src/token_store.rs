use serde::{Deserialize, Serialize};
use std::path::Path;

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

const TOKEN_FILE: &str = "instagram_tokens.json";

/// Load stored token from disk
pub fn load_token() -> Option<StoredToken> {
    let path = Path::new(TOKEN_FILE);
    if !path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

/// Save token to disk
pub fn save_token(token: &StoredToken) -> Result<(), String> {
    let json = serde_json::to_string_pretty(token)
        .map_err(|e| format!("Failed to serialize token: {e}"))?;
    std::fs::write(TOKEN_FILE, json)
        .map_err(|e| format!("Failed to write token file: {e}"))?;
    Ok(())
}

/// Check if the stored token is still valid (not expired)
pub fn is_token_valid(token: &StoredToken) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    // Add a 1-hour buffer before expiry
    now < token.created_at + token.expires_in - 3600
}
