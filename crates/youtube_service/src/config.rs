use std::env;

/// Configuration for Google / YouTube API integration.
///
/// Required environment variables:
/// - `YOUTUBE_CLIENT_ID`       — Google OAuth2 client ID
/// - `YOUTUBE_CLIENT_SECRET`   — Google OAuth2 client secret
/// - `YOUTUBE_REDIRECT_URI`    — OAuth2 callback URL (default: http://localhost:3001/auth/youtube/callback)
/// - `YOUTUBE_PUBLIC_URL`      — Public base URL for the service (default: derived from redirect URI)
#[derive(Debug, Clone)]
pub struct YoutubeConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub public_url: String,
}

impl YoutubeConfig {
    /// Load configuration from environment variables.
    pub fn from_env() -> Self {
        let redirect_uri = env::var("YOUTUBE_REDIRECT_URI")
            .unwrap_or_else(|_| "http://localhost:3001/auth/youtube/callback".to_string());

        let public_url = env::var("YOUTUBE_PUBLIC_URL").unwrap_or_else(|_| {
            redirect_uri
                .split("/auth/")
                .next()
                .unwrap_or("http://localhost:3001")
                .to_string()
        });

        Self {
            client_id: env::var("YOUTUBE_CLIENT_ID")
                .expect("YOUTUBE_CLIENT_ID must be set"),
            client_secret: env::var("YOUTUBE_CLIENT_SECRET")
                .expect("YOUTUBE_CLIENT_SECRET must be set"),
            redirect_uri,
            public_url,
        }
    }

    /// Build the Google OAuth2 authorization URL.
    ///
    /// Scopes requested:
    /// - `youtube.upload`        — Upload videos
    /// - `youtube`               — Manage account (update metadata)
    /// - `youtube.readonly`      — Read analytics, list videos
    /// - `userinfo.profile`      — Basic profile info
    pub fn oauth_url(&self) -> String {
        let scopes = [
            "https://www.googleapis.com/auth/youtube.upload",
            "https://www.googleapis.com/auth/youtube",
            "https://www.googleapis.com/auth/youtube.readonly",
            "https://www.googleapis.com/auth/userinfo.profile",
        ]
        .join(" ");

        format!(
            "https://accounts.google.com/o/oauth2/v2/auth?\
             client_id={}\
             &redirect_uri={}\
             &response_type=code\
             &scope={}\
             &access_type=offline\
             &prompt=consent",
            urlencoding(&self.client_id),
            urlencoding(&self.redirect_uri),
            urlencoding(&scopes),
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
}
