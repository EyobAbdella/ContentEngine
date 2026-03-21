use std::env;

/// Configuration for TikTok API integration.
///
/// Required environment variables:
/// - `TIKTOK_CLIENT_KEY`      — TikTok app Client Key
/// - `TIKTOK_CLIENT_SECRET`   — TikTok app Client Secret
/// - `TIKTOK_REDIRECT_URI`    — OAuth2 callback URL (default: http://localhost:3002/auth/tiktok/callback)
#[derive(Debug, Clone)]
pub struct TikTokConfig {
    pub client_key: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

impl TikTokConfig {
    /// Load configuration from environment variables.
    pub fn from_env() -> Self {
        let redirect_uri = env::var("TIKTOK_REDIRECT_URI")
            .unwrap_or_else(|_| "http://localhost:3002/auth/tiktok/callback".to_string());

        Self {
            client_key: env::var("TIKTOK_CLIENT_KEY")
                .expect("TIKTOK_CLIENT_KEY must be set"),
            client_secret: env::var("TIKTOK_CLIENT_SECRET")
                .expect("TIKTOK_CLIENT_SECRET must be set"),
            redirect_uri,
        }
    }

    /// Build the TikTok OAuth2 authorization URL.
    ///
    /// Scopes requested:
    /// - `user.info.basic`  — Basic user profile
    /// - `video.publish`    — Publish videos
    /// - `video.list`       — List user videos
    pub fn oauth_url(&self, csrf_state: &str) -> String {
        let scopes = "user.info.basic,video.publish,video.list";

        format!(
            "https://www.tiktok.com/v2/auth/authorize/?\
             client_key={}\
             &response_type=code\
             &scope={}\
             &redirect_uri={}\
             &state={}",
            urlencoding(&self.client_key),
            urlencoding(scopes),
            urlencoding(&self.redirect_uri),
            urlencoding(csrf_state),
        )
    }
}

/// Percent-encode special URL characters.
fn urlencoding(s: &str) -> String {
    s.replace(' ', "%20")
        .replace("://", "%3A%2F%2F")
        .replace('/', "%2F")
        .replace(':', "%3A")
        .replace('?', "%3F")
        .replace('&', "%26")
        .replace('=', "%3D")
        .replace(',', "%2C")
}
